//! Whole-crate Rust integration & adversarial regression tests for ELF R003H.
#![forbid(unsafe_code)]

use elf::api::{ExecutionMode, FaultHook, WriteMode};
use elf::circuit_breaker::{CbState, CircuitBreaker};
use elf::closest::closest_sign_query;
use elf::errors::ElfErrorCode;
use elf::evidence::sha256_f64_slice;
use elf::fem::{fem_audit_exhaustive, fem_integrate_scatter};
use elf::hashgrid::bvh_hashgrid_query;
use elf::intersect::ray_tri_intersect;
use elf::memory_budget::MemoryBudget;
use elf::numeric::{classify_tet_normalized, validate_tet_fast, TetPrimaryClass};
use elf::scratch::ElfScratchPool;
use elf::sparse::sparse_bsr_solve;
use elf::transaction::{TransactionMachine, TransactionState};

fn make_clean_mesh(n_tets: usize, scale: f64) -> (Vec<[f64; 3]>, Vec<[i32; 4]>) {
    let mut nodes = Vec::with_capacity(n_tets * 4);
    let mut tets = Vec::with_capacity(n_tets);
    for i in 0..n_tets {
        let ox = ((i % 17) as f64 - 8.0) * 0.5 * scale;
        let oy = (((i / 17) % 13) as f64 - 6.0) * 0.5 * scale;
        let oz = ((i / 221) as f64) * 0.5 * scale;
        let base = (i * 4) as i32;
        nodes.push([ox, oy, oz]);
        nodes.push([ox + scale, oy, oz]);
        nodes.push([ox, oy + scale, oz]);
        nodes.push([ox, oy, oz + scale]);
        tets.push([base, base + 1, base + 2, base + 3]);
    }
    (nodes, tets)
}

#[test]
fn test_r003c_ce001_to_ce003_fem() {
    // CE-001: micro scale 1e-5 valid positive
    let (nodes, tets) = make_clean_mesh(1, 1e-5);
    let mut out = vec![0.0; 4];
    let mut pool = ElfScratchPool::new(4, 1024, 65536).unwrap();
    let mut cb = CircuitBreaker::default();
    let mut sm = TransactionMachine::new();
    let rec = fem_integrate_scatter(
        &nodes,
        &tets,
        &mut out,
        64,
        ExecutionMode::RuntimeFailClosed,
        WriteMode::Overwrite,
        &mut pool,
        &mut cb,
        &mut sm,
        FaultHook::None,
    )
    .unwrap();
    assert!(rec.commit_completed);

    // CE-002: inverted at idx=64 leaves output byte-identical under chunk_size=64
    let (mut n2, t2) = make_clean_mesh(128, 1.0);
    n2.swap(64 * 4 + 1, 64 * 4 + 2);
    let mut out2 = vec![13.5; n2.len()];
    let pre = sha256_f64_slice(&out2);
    let mut pool2 = ElfScratchPool::new(n2.len(), 10_000, 1_000_000).unwrap();
    let mut cb2 = CircuitBreaker::default();
    let mut sm2 = TransactionMachine::new();
    let err = fem_integrate_scatter(
        &n2,
        &t2,
        &mut out2,
        64,
        ExecutionMode::RuntimeFailClosed,
        WriteMode::Overwrite,
        &mut pool2,
        &mut cb2,
        &mut sm2,
        FaultHook::None,
    )
    .unwrap_err();
    assert_eq!(err.first_fault_id, Some(64));
    assert_eq!(sha256_f64_slice(&out2), pre);

    // CE-003: coplanar idx=2 + secondary NaN idx=70 both reported in exhaustive audit
    let (mut n3, t3) = make_clean_mesh(128, 1.0);
    let p0 = n3[2 * 4];
    let p1 = n3[2 * 4 + 1];
    let p2 = n3[2 * 4 + 2];
    n3[2 * 4 + 3] = [
        p0[0] + 0.25 * (p1[0] - p0[0]) + 0.25 * (p2[0] - p0[0]),
        p0[1] + 0.25 * (p1[1] - p0[1]) + 0.25 * (p2[1] - p0[1]),
        p0[2] + 0.25 * (p1[2] - p0[2]) + 0.25 * (p2[2] - p0[2]),
    ];
    n3[70 * 4][0] = f64::NAN;
    let mut cb3 = CircuitBreaker::default();
    let rep = fem_audit_exhaustive(&n3, &t3, &mut cb3).unwrap();
    assert_eq!(rep.detected_fault_ids, vec![2, 70]);
    assert!(rep.detected_fault_classes[0].contains("COPLANAR_TET_VERTICES"));
    assert!(rep.detected_fault_classes[1].contains("NON_FINITE"));
}

#[test]
fn test_r003c_ce004_to_ce008_non_fem() {
    // CE-004: unit-det ill-conditioned BSR block rejected
    let mut blks = vec![[[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]; 8];
    blks[5] = [[1e6, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1e-6]];
    let rhs = vec![[1.0, 1.0, 1.0]; 8];
    let mut out = vec![[9.0; 3]; 8];
    let mut cb = CircuitBreaker::default();
    assert!(sparse_bsr_solve(&blks, &rhs, &mut out, 1e8, &mut cb).is_err());
    assert_eq!(out[0], [9.0; 3]);

    // CE-005: scaled SPD block diag(1e-5) accepted
    let blks5 = vec![[[1e-5, 0.0, 0.0], [0.0, 1e-5, 0.0], [0.0, 0.0, 1e-5]]; 8];
    let mut out5 = vec![[0.0; 3]; 8];
    let mut cb5 = CircuitBreaker::default();
    let rec5 = sparse_bsr_solve(&blks5, &rhs, &mut out5, 1e8, &mut cb5).unwrap();
    assert!(rec5.commit_completed);
    assert!((out5[0][0] - 1e5).abs() < 1e-6);

    // CE-006: reversed BVH AABB & NaN point rejected
    let mut pts = vec![[0.0, 0.0, 0.0]; 32];
    pts[17][0] = f64::NAN;
    let lo = vec![[5.0; 3]; 10];
    let hi = vec![[1.0; 3]; 10];
    let mut cnts = vec![-1i32; 32];
    let mut cb6 = CircuitBreaker::default();
    assert!(bvh_hashgrid_query(&pts, &lo, &hi, &mut cnts, 1.0, 256, &mut cb6).is_err());
    assert_eq!(cnts[0], -1);

    // CE-007: self-referencing neighbor rejected
    let mut nb: Vec<[i32; 3]> = (0..10)
        .map(|i| [(i + 1) % 10, (i + 2) % 10, (i + 3) % 10])
        .collect();
    nb[7][0] = 7;
    let mut mask = vec![0i32; 10];
    let mut cb7 = CircuitBreaker::default();
    assert!(closest_sign_query(&nb, &mut mask, &mut cb7).is_err());
    assert_eq!(mask[0], 0);

    // CE-008: valid micro-triangle 1e-7 accepted
    let tri = [[[0.0, 0.0, 0.0], [1e-7, 0.0, 0.0], [0.0, 1e-7, 0.0]]];
    let mut qual = vec![0.0; 1];
    let mut cb8 = CircuitBreaker::default();
    let rec8 = ray_tri_intersect(&tri, &mut qual, &mut cb8).unwrap();
    assert!(rec8.commit_completed);
    assert!(qual[0] > 0.4);
}

#[test]
fn test_r003d_and_r003f_numerical_boundaries() {
    // CE-R003D-001 (1e-120) & META_EXTREME_1e-100 & 1e-300 & 1e+300
    for &sc in &[1e-300, 1e-120, 1e-100, 1e+100, 1e+300] {
        let v = [[0.0, 0.0, 0.0], [sc, 0.0, 0.0], [0.0, sc, 0.0], [0.0, 0.0, sc]];
        let c = classify_tet_normalized(&v);
        assert_eq!(c.primary, TetPrimaryClass::ValidPositive, "scale={sc:e}");
        assert!(validate_tet_fast(&v).is_some());
    }

    // CE-R003F-005: anisotropic (1, 1e-100, 1e-100) must NOT emit COLLAPSED_FACE
    let v_aniso = [
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.0, 1e-100, 0.0],
        [0.0, 0.0, 1e-100],
    ];
    let ca = classify_tet_normalized(&v_aniso);
    assert!(!ca.labels.contains(&"COLLAPSED_FACE"));
    assert_eq!(ca.primary, TetPrimaryClass::NumericallyUncertain);

    // CE-R003F-006: subnormal physical volume (1e-105) rejected without commit
    let (n_sub, t_sub) = make_clean_mesh(1, 1e-105);
    let mut out_sub = vec![3.5; 4];
    let pre = sha256_f64_slice(&out_sub);
    let mut pool = ElfScratchPool::new(4, 16, 1024).unwrap();
    let mut cb = CircuitBreaker::default();
    let mut sm = TransactionMachine::new();
    let err = fem_integrate_scatter(
        &n_sub,
        &t_sub,
        &mut out_sub,
        4,
        ExecutionMode::RuntimeFailClosed,
        WriteMode::Overwrite,
        &mut pool,
        &mut cb,
        &mut sm,
        FaultHook::None,
    )
    .unwrap_err();
    assert_eq!(err.code, ElfErrorCode::PhysicalOutputUnrepresentable);
    assert_eq!(sha256_f64_slice(&out_sub), pre);
}

#[test]
fn test_state_integrity_108_combinations_and_rollback_poison() {
    let chunk_sizes = [1, 2, 3, 7, 16, 32, 64, 128, 256];
    let fault_sets: Vec<&[usize]> = vec![
        &[0],
        &[255],
        &[511],
        &[63],
        &[64],
        &[127],
        &[128],
        &[0, 511],
        &[10, 200, 450],
        &[254, 255, 256, 257],
        &[63, 127, 191, 255, 319, 383, 447, 511],
        &[100, 300],
    ];
    let mut combos = 0usize;
    for fset in &fault_sets {
        let (mut nodes, tets) = make_clean_mesh(512, 1.0);
        for &fid in *fset {
            nodes.swap(fid * 4 + 1, fid * 4 + 2);
        }
        for &cs in &chunk_sizes {
            combos += 1;
            let mut out = vec![42.125; nodes.len()];
            let pre = sha256_f64_slice(&out);
            let mut pool = ElfScratchPool::new(nodes.len(), 10_000, 1_000_000).unwrap();
            let mut cb = CircuitBreaker::default();
            let mut sm = TransactionMachine::new();
            let err = fem_integrate_scatter(
                &nodes,
                &tets,
                &mut out,
                cs,
                ExecutionMode::RuntimeFailClosed,
                WriteMode::Overwrite,
                &mut pool,
                &mut cb,
                &mut sm,
                FaultHook::None,
            )
            .unwrap_err();
            assert_eq!(err.first_fault_id, Some(fset[0]));
            assert_eq!(sha256_f64_slice(&out), pre);
            assert_eq!(sm.state(), TransactionState::Aborted);
            assert_eq!(cb.state(), CbState::Open);
        }
    }
    assert_eq!(combos, 108);

    // Rollback failure poisons state machine permanently
    let (nodes, tets) = make_clean_mesh(4, 1.0);
    let mut out = vec![1.0; nodes.len()];
    let mut pool = ElfScratchPool::new(nodes.len(), 64, 4096).unwrap();
    let mut cb = CircuitBreaker::default();
    let mut sm = TransactionMachine::new();
    let err = fem_integrate_scatter(
        &nodes,
        &tets,
        &mut out,
        4,
        ExecutionMode::RuntimeFailClosed,
        WriteMode::Overwrite,
        &mut pool,
        &mut cb,
        &mut sm,
        FaultHook::ExceptionDuringRollback,
    )
    .unwrap_err();
    assert_eq!(err.code, ElfErrorCode::RollbackFailedPoisoned);
    assert_eq!(sm.state(), TransactionState::RollbackFailed);
    assert_eq!(
        sm.reset_if_allowed().unwrap_err().code,
        ElfErrorCode::RollbackFailedPoisoned
    );

    // MemoryBudget overflow & CB authorized reset
    let tight = MemoryBudget {
        max_nodes: 16,
        max_elements: 4,
        max_chunk_bytes: 65536,
        max_scratch_bytes: 256,
        max_total_working_set_bytes: 4096,
    };
    assert_eq!(
        tight.check_fem_budget(usize::MAX, 4, 4).unwrap_err().code,
        ElfErrorCode::ResourceLimitExceeded
    );
    let mut cb_r = CircuitBreaker::new(tight);
    cb_r.trip("TEST", None);
    cb_r.request_reset();
    assert!(cb_r.confirm_reset(false).is_err());
    cb_r.confirm_reset(true).unwrap();
    assert_eq!(cb_r.state(), CbState::Closed);
}

#[test]
fn test_r003l_ce_r003k_001_subnormal_and_non_finite_guards() {
    use elf::numeric::{classify_tet_normalized, validate_tet_fast, TetPrimaryClass};

    // 1. ADV_SUBNORMAL (1e-315): now both classify & fast agree on VALID_POSITIVE with finite det_u=1.0
    let adv_sub = [[0.0, 0.0, 0.0], [1e-315, 0.0, 0.0], [0.0, 1e-315, 0.0], [0.0, 0.0, 1e-315]];
    let c_sub = classify_tet_normalized(&adv_sub);
    assert_eq!(c_sub.primary, TetPrimaryClass::ValidPositive);
    assert!(c_sub.det_u.is_finite());
    assert!(validate_tet_fast(&adv_sub).is_some());

    // 2. K04_12: Inverted subnormal MUST be INVERTED (was CRITICAL FALSE_NEGATIVE in R003K)
    let inv_sub = [[0.0, 0.0, 0.0], [0.0, 1e-315, 0.0], [1e-315, 0.0, 0.0], [0.0, 0.0, 1e-315]];
    let c_inv = classify_tet_normalized(&inv_sub);
    assert_eq!(c_inv.primary, TetPrimaryClass::Inverted);
    assert!(validate_tet_fast(&inv_sub).is_none());

    // 3. K04_15: Coplanar subnormal MUST be Collapsed (was CRITICAL FALSE_NEGATIVE in R003K)
    let cop_sub = [[0.0, 0.0, 0.0], [1e-315, 0.0, 0.0], [0.0, 1e-315, 0.0], [0.5e-315, 0.5e-315, 0.0]];
    let c_cop = classify_tet_normalized(&cop_sub);
    assert_eq!(c_cop.primary, TetPrimaryClass::Collapsed);
    assert!(validate_tet_fast(&cop_sub).is_none());

    // 4. K04_10: Anisotropic subnormal MUST NOT be ValidPositive (was CRITICAL FALSE_NEGATIVE in R003K)
    let aniso_sub = [[0.0, 0.0, 0.0], [1e-310, 0.0, 0.0], [0.0, 1e-320, 0.0], [0.0, 0.0, 1e-320]];
    let c_aniso = classify_tet_normalized(&aniso_sub);
    assert_ne!(c_aniso.primary, TetPrimaryClass::ValidPositive);
    assert!(validate_tet_fast(&aniso_sub).is_none());

    // 5. Minimum positive subnormal (5e-324): finite & consistent
    let min_sub = [[0.0, 0.0, 0.0], [5e-324, 0.0, 0.0], [0.0, 5e-324, 0.0], [0.0, 0.0, 5e-324]];
    let c_min = classify_tet_normalized(&min_sub);
    assert_eq!(c_min.primary, TetPrimaryClass::ValidPositive);
    assert!(validate_tet_fast(&min_sub).is_some());
}

#[test]
fn test_r003n_ce_r003m_001_audit_execution_contract_parity() {
    // 1. Volume underflow (1e-315) and overflow (1e150): both audit and execute MUST flag/reject
    for &scale in &[1e-315_f64, 1e-103_f64, 1e150_f64] {
        let nodes = vec![
            [0.0, 0.0, 0.0],
            [scale, 0.0, 0.0],
            [0.0, scale, 0.0],
            [0.0, 0.0, scale],
        ];
        let tets = vec![[0i32, 1, 2, 3]];
        let mut cb_aud = CircuitBreaker::default();
        let rep = fem_audit_exhaustive(&nodes, &tets, &mut cb_aud).unwrap();
        assert_eq!(rep.detected_fault_ids, vec![0]);
        assert_eq!(
            rep.detected_fault_classes[0],
            "PHYSICAL_OUTPUT_UNREPRESENTABLE:SUBNORMAL_OR_FLOAT64_RANGE"
        );

        let mut out = vec![1.0_f64; 4];
        let mut pool = ElfScratchPool::new(4, 1000, 1024 * 1024).unwrap();
        let mut cb_run = CircuitBreaker::default();
        let mut sm = TransactionMachine::new();
        let err = fem_integrate_scatter(
            &nodes,
            &tets,
            &mut out,
            16,
            ExecutionMode::RuntimeFailClosed,
            WriteMode::Overwrite,
            &mut pool,
            &mut cb_run,
            &mut sm,
            FaultHook::None,
        )
        .unwrap_err();
        assert_eq!(err.code, ElfErrorCode::PhysicalOutputUnrepresentable);
        assert_eq!(out, vec![1.0_f64; 4]);
    }

    // 2. Shared-node accumulation overflow: both audit and execute MUST flag/reject
    let s = 4.64e102_f64;
    let mut nodes = vec![[0.0, 0.0, 0.0]];
    let mut shared_tets = Vec::new();
    for _ in 0..50usize {
        let b = nodes.len() as i32;
        nodes.push([s, 0.0, 0.0]);
        nodes.push([0.0, s, 0.0]);
        nodes.push([0.0, 0.0, s]);
        shared_tets.push([0i32, b, b + 1, b + 2]);
    }
    let mut cb_aud = CircuitBreaker::default();
    let rep = fem_audit_exhaustive(&nodes, &shared_tets, &mut cb_aud).unwrap();
    assert!(!rep.detected_fault_ids.is_empty());
    assert!(rep
        .detected_fault_classes
        .iter()
        .any(|c| c == "PHYSICAL_OUTPUT_UNREPRESENTABLE:NON_FINITE_STAGED_RESULT"));

    let mut out = vec![5.0_f64; nodes.len()];
    let mut pool = ElfScratchPool::new(nodes.len(), 1000, 1024 * 1024).unwrap();
    let mut cb_run = CircuitBreaker::default();
    let mut sm = TransactionMachine::new();
    let err = fem_integrate_scatter(
        &nodes,
        &shared_tets,
        &mut out,
        4,
        ExecutionMode::RuntimeFailClosed,
        WriteMode::Overwrite,
        &mut pool,
        &mut cb_run,
        &mut sm,
        FaultHook::None,
    )
    .unwrap_err();
    assert_eq!(err.code, ElfErrorCode::PhysicalOutputUnrepresentable);
    assert!(out.iter().all(|&v| v == 5.0_f64));
}
