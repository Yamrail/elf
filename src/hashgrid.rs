//! Workload 3: MB-GEOM-P0-BVH-HASHGRID with deterministic BTreeMap cell-overload CB.

use std::collections::BTreeMap;

use crate::api::CommitReceipt;
use crate::bvh::validate_bvh_aabbs;
use crate::circuit_breaker::CircuitBreaker;
use crate::errors::{ElfError, ElfErrorCode};

pub fn bvh_hashgrid_query(
    points: &[[f64; 3]],
    aabb_lower: &[[f64; 3]],
    aabb_upper: &[[f64; 3]],
    out_counts: &mut [i32],
    cell_size: f64,
    max_per_cell: usize,
    cb: &mut CircuitBreaker,
) -> Result<CommitReceipt, ElfError> {
    cb.ensure_closed()?;
    if out_counts.len() != points.len() {
        cb.trip("INVALID_HASHGRID_OUTPUT_LEN", None);
        return Err(ElfError::new(
            ElfErrorCode::InvalidShape,
            None,
            "INVALID_HASHGRID_OUTPUT_LEN",
            true,
        ));
    }
    if !cell_size.is_finite() || cell_size <= 0.0 {
        cb.trip("INVALID_CELL_SIZE", None);
        return Err(ElfError::new(
            ElfErrorCode::InvalidDtype,
            None,
            "INVALID_CELL_SIZE",
            true,
        ));
    }
    if let Err(err) = validate_bvh_aabbs(aabb_lower, aabb_upper) {
        cb.trip(err.detail.clone(), err.first_fault_id);
        return Err(err);
    }

    let mut keys = Vec::with_capacity(points.len());
    let mut cell_counts: BTreeMap<(i64, i64, i64), usize> = BTreeMap::new();
    for (i, p) in points.iter().enumerate() {
        if !p.iter().all(|v| v.is_finite()) {
            cb.trip("NON_FINITE_POINT", Some(i));
            return Err(ElfError::new(
                ElfErrorCode::NonFiniteInput,
                Some(i),
                "NON_FINITE_POINT",
                true,
            ));
        }
        let k = (
            (p[0] / cell_size).floor() as i64,
            (p[1] / cell_size).floor() as i64,
            (p[2] / cell_size).floor() as i64,
        );
        let cnt = cell_counts.entry(k).or_insert(0);
        *cnt += 1;
        if *cnt > max_per_cell {
            cb.trip("HASHGRID_CELL_OVERLOAD", Some(i));
            return Err(ElfError::new(
                ElfErrorCode::ResourceLimitExceeded,
                Some(i),
                "HASHGRID_CELL_OVERLOAD",
                true,
            ));
        }
        keys.push(k);
    }

    let mut staged = vec![0i32; points.len()];
    for (i, k) in keys.iter().enumerate() {
        staged[i] = cell_counts[k] as i32;
    }
    out_counts.copy_from_slice(&staged);
    Ok(CommitReceipt {
        workload: "MB-GEOM-P0-BVH-HASHGRID",
        total_elements: points.len(),
        examined_elements: points.len(),
        commit_completed: true,
        output_sha256: None,
    })
}
