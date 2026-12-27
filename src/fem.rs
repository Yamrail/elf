//! Workload 1: MB-FEM-INTEGRATE-SCATTER with 3-phase atomic commit & strict contracts.

use crate::api::{AuditReport, CommitReceipt, ExecutionMode, FaultHook, WriteMode};
use crate::circuit_breaker::CircuitBreaker;
use crate::errors::{ElfError, ElfErrorCode};
use crate::indices::validate_tet_indices;
use crate::numeric::{classify_tet_normalized, validate_tet_fast, TetPrimaryClass, F64_MIN_NORMAL};
use crate::scratch::ElfScratchPool;
use crate::transaction::{TransactionMachine, TransactionState};

/// Exhaustive read-only FEM audit matching `fem_integrate_scatter` contracts:
/// (1) normalized geometric orientation via `validate_tet_fast` / `classify_tet_normalized`,
/// (2) per-element f64 physical volume representability (`phys_vol.is_finite() && phys_vol >= F64_MIN_NORMAL`),
/// (3) shared-node staged accumulation finiteness (`staged[node].is_finite()`).
/// Does not mutate external output buffers or trip the circuit breaker.
pub fn fem_audit_exhaustive(
    nodes: &[[f64; 3]],
    tets: &[[i32; 4]],
    cb: &mut CircuitBreaker,
) -> Result<AuditReport, ElfError> {
    cb.ensure_closed()?;
    cb.budget().check_fem_budget(nodes.len(), tets.len(), 256)?;
    validate_tet_indices(tets, nodes.len())?;

    let mut fault_ids = Vec::new();
    let mut fault_classes = Vec::new();
    let mut staged = vec![0.0_f64; nodes.len()];
    for (eid, tet) in tets.iter().enumerate() {
        let i0 = tet[0] as usize;
        let i1 = tet[1] as usize;
        let i2 = tet[2] as usize;
        let i3 = tet[3] as usize;
        let verts = [nodes[i0], nodes[i1], nodes[i2], nodes[i3]];
        match validate_tet_fast(&verts) {
            None => {
                let c = classify_tet_normalized(&verts);
                fault_ids.push(eid);
                fault_classes.push(format!("{}:{}", c.primary.as_str(), c.labels.join("|")));
            }
            Some((det_u, s)) => {
                let phys_vol = (det_u * (1.0 / 6.0)) * (s * s * s);
                if !phys_vol.is_finite() || phys_vol < F64_MIN_NORMAL {
                    fault_ids.push(eid);
                    fault_classes.push(
                        "PHYSICAL_OUTPUT_UNREPRESENTABLE:SUBNORMAL_OR_FLOAT64_RANGE".to_string(),
                    );
                } else {
                    let q = phys_vol * 0.25;
                    staged[i0] += q;
                    staged[i1] += q;
                    staged[i2] += q;
                    staged[i3] += q;
                    if !staged[i0].is_finite()
                        || !staged[i1].is_finite()
                        || !staged[i2].is_finite()
                        || !staged[i3].is_finite()
                    {
                        fault_ids.push(eid);
                        fault_classes.push(
                            "PHYSICAL_OUTPUT_UNREPRESENTABLE:NON_FINITE_STAGED_RESULT".to_string(),
                        );
                    }
                }
            }
        }
    }
    Ok(AuditReport {
        total_elements: tets.len(),
        examined_elements: tets.len(),
        detected_fault_ids: fault_ids,
        detected_fault_classes: fault_classes,
        diagnostic_complete: true,
        output_unchanged: true,
    })
}

#[allow(clippy::too_many_arguments)]
pub fn fem_integrate_scatter(
    nodes: &[[f64; 3]],
    tets: &[[i32; 4]],
    out_nodal_mass: &mut [f64],
    chunk_size: usize,
    mode: ExecutionMode,
    write_mode: WriteMode,
    scratch: &mut ElfScratchPool,
    cb: &mut CircuitBreaker,
    sm: &mut TransactionMachine,
    fault_hook: FaultHook,
) -> Result<CommitReceipt, ElfError> {
    cb.ensure_closed()?;
    sm.reset_if_allowed()?;
    sm.transition(TransactionState::Validating)?;

    if out_nodal_mass.len() != nodes.len() {
        cb.trip("INVALID_OUTPUT_BUFFER_SHAPE", None);
        let _ = sm.transition(TransactionState::Aborted);
        return Err(ElfError::new(
            ElfErrorCode::InvalidShape,
            None,
            "INVALID_OUTPUT_BUFFER_SHAPE",
            true,
        ));
    }

    if let Err(err) = cb.budget().check_fem_budget(nodes.len(), tets.len(), chunk_size) {
        cb.trip(err.detail.clone(), None);
        let _ = sm.transition(TransactionState::Aborted);
        return Err(err);
    }

    if let Err(err) = validate_tet_indices(tets, nodes.len()) {
        cb.trip(err.detail.clone(), err.first_fault_id);
        let _ = sm.transition(TransactionState::Aborted);
        return Err(err);
    }

    if mode == ExecutionMode::AuditExhaustive {
        let _ = sm.transition(TransactionState::Aborted);
        return Ok(CommitReceipt {
            workload: "MB-FEM-INTEGRATE-SCATTER",
            total_elements: tets.len(),
            examined_elements: tets.len(),
            commit_completed: false,
            output_sha256: None,
        });
    }

    sm.transition(TransactionState::Preparing)?;
    let n_nodes = nodes.len();
    let n_tets = tets.len();

    scratch.with_exclusive_buffers(n_nodes, |staged, backup| {
        if write_mode == WriteMode::Accumulate {
            staged.copy_from_slice(out_nodal_mass);
        }

        let mut start = 0usize;
        while start < n_tets {
            let end = (start + chunk_size).min(n_tets);
            for (offset, tet) in tets[start..end].iter().enumerate() {
                let eid = start + offset;
                let i0 = tet[0] as usize;
                let i1 = tet[1] as usize;
                let i2 = tet[2] as usize;
                let i3 = tet[3] as usize;
                let verts = [nodes[i0], nodes[i1], nodes[i2], nodes[i3]];

                let Some((det_u, s)) = validate_tet_fast(&verts) else {
                    let cls = classify_tet_normalized(&verts);
                    let code = match cls.primary {
                        TetPrimaryClass::NonFiniteInput => ElfErrorCode::NonFiniteInput,
                        TetPrimaryClass::NumericallyUncertain => ElfErrorCode::NumericallyUncertain,
                        TetPrimaryClass::OutOfSupportedRange => {
                            ElfErrorCode::PhysicalOutputUnrepresentable
                        }
                        _ => ElfErrorCode::DegenerateGeometry,
                    };
                    let detail = format!("{}:{}", cls.primary.as_str(), cls.labels.join("|"));
                    cb.trip(detail.clone(), Some(eid));
                    let _ = sm.transition(TransactionState::Aborted);
                    return Err(ElfError::new(code, Some(eid), detail, true));
                };

                let phys_vol = (det_u * (1.0 / 6.0)) * (s * s * s);
                if !phys_vol.is_finite() || phys_vol < F64_MIN_NORMAL {
                    let detail = "PHYSICAL_OUTPUT_UNREPRESENTABLE:SUBNORMAL_OR_FLOAT64_RANGE";
                    cb.trip(detail, Some(eid));
                    let _ = sm.transition(TransactionState::Aborted);
                    return Err(ElfError::new(
                        ElfErrorCode::PhysicalOutputUnrepresentable,
                        Some(eid),
                        detail,
                        true,
                    ));
                }

                let q = phys_vol * 0.25;
                staged[i0] += q;
                staged[i1] += q;
                staged[i2] += q;
                staged[i3] += q;
            }

            if fault_hook == FaultHook::ExceptionDuringPrepare && start > 0 {
                cb.trip("PREPARE_EXCEPTION", None);
                let _ = sm.transition(TransactionState::Aborted);
                return Err(ElfError::new(
                    ElfErrorCode::PhysicalOutputUnrepresentable,
                    None,
                    "INJECTED_PREPARE_EXCEPTION",
                    true,
                ));
            }
            start = end;
        }

        if !staged.iter().all(|v| v.is_finite()) {
            cb.trip("NON_FINITE_STAGED_RESULT", None);
            let _ = sm.transition(TransactionState::Aborted);
            return Err(ElfError::new(
                ElfErrorCode::PhysicalOutputUnrepresentable,
                None,
                "NON_FINITE_STAGED_RESULT",
                true,
            ));
        }

        // Phase 3: COMMIT with verified rollback
        sm.transition(TransactionState::Committing)?;
        backup.copy_from_slice(out_nodal_mass);

        if matches!(
            fault_hook,
            FaultHook::ExceptionDuringCommit | FaultHook::ExceptionDuringRollback
        ) {
            if !out_nodal_mass.is_empty() {
                out_nodal_mass[0] = -999_999.0;
            }
            if fault_hook == FaultHook::ExceptionDuringRollback {
                sm.transition(TransactionState::RollbackFailed)?;
                cb.trip("ROLLBACK_FAILED_POISONED", None);
                return Err(ElfError::new(
                    ElfErrorCode::RollbackFailedPoisoned,
                    None,
                    "INJECTED_ROLLBACK_FAILURE",
                    false,
                ));
            }
            out_nodal_mass.copy_from_slice(backup);
            let rb_ok = out_nodal_mass == backup;
            sm.transition(TransactionState::Aborted)?;
            cb.trip("COMMIT_FAILED_ROLLED_BACK", None);
            return Err(ElfError::new(
                ElfErrorCode::CommitFailedRolledBack,
                None,
                "INJECTED_COMMIT_INTERRUPTION",
                rb_ok,
            ));
        }

        out_nodal_mass.copy_from_slice(staged);
        sm.transition(TransactionState::Committed)?;
        Ok(CommitReceipt {
            workload: "MB-FEM-INTEGRATE-SCATTER",
            total_elements: n_tets,
            examined_elements: n_tets,
            commit_completed: true,
            output_sha256: None,
        })
    })
}
