//! Workload 2: MB-SPARSE-BSR-SOLVER (zero-dependency 3x3 scale-normalized Jacobi SVD cond check).

use crate::api::CommitReceipt;
use crate::circuit_breaker::CircuitBreaker;
use crate::errors::{ElfError, ElfErrorCode};

/// Computes eigenvalues of a 3x3 symmetric matrix via cyclic Jacobi rotations (std-only).
fn sym3_eigenvalues(mut a: [[f64; 3]; 3]) -> [f64; 3] {
    for _ in 0..32 {
        for (p, q) in [(0, 1), (0, 2), (1, 2)] {
            let apq = a[p][q];
            if apq.abs() <= 1e-30 {
                continue;
            }
            let tau = (a[q][q] - a[p][p]) / (2.0 * apq);
            let t = if tau >= 0.0 {
                1.0 / (tau + (1.0 + tau * tau).sqrt())
            } else {
                -1.0 / (-tau + (1.0 + tau * tau).sqrt())
            };
            let c = 1.0 / (1.0 + t * t).sqrt();
            let s = t * c;
            let app = a[p][p] - t * apq;
            let aqq = a[q][q] + t * apq;
            a[p][p] = app;
            a[q][q] = aqq;
            a[p][q] = 0.0;
            a[q][p] = 0.0;
            for r in 0..3 {
                if r != p && r != q {
                    let arp = a[r][p];
                    let arq = a[r][q];
                    a[r][p] = c * arp - s * arq;
                    a[p][r] = a[r][p];
                    a[r][q] = s * arp + c * arq;
                    a[q][r] = a[r][q];
                }
            }
        }
    }
    [a[0][0], a[1][1], a[2][2]]
}

fn cond_3x3_normalized(m: &[[f64; 3]; 3]) -> Option<(f64, f64)> {
    let mut s = 0.0_f64;
    for row in m {
        for &v in row {
            if !v.is_finite() {
                return None;
            }
            s = s.max(v.abs());
        }
    }
    if s == 0.0 {
        return Some((0.0, f64::INFINITY));
    }
    let inv_s = 1.0 / s;
    let mut n = [[0.0_f64; 3]; 3];
    for r in 0..3 {
        for c in 0..3 {
            n[r][c] = m[r][c] * inv_s;
        }
    }
    // Gram matrix G = N^T N
    let mut g = [[0.0_f64; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            g[i][j] = n[0][i] * n[0][j] + n[1][i] * n[1][j] + n[2][i] * n[2][j];
        }
    }
    let ev = sym3_eigenvalues(g);
    let max_ev = ev[0].max(ev[1]).max(ev[2]).max(0.0);
    let min_ev = ev[0].min(ev[1]).min(ev[2]).max(0.0);
    if min_ev <= 0.0 {
        return Some((s, f64::INFINITY));
    }
    Some((s, (max_ev / min_ev).sqrt()))
}

fn solve_3x3(mut a: [[f64; 3]; 3], mut b: [f64; 3]) -> Option<[f64; 3]> {
    for col in 0..3 {
        let mut piv = col;
        let mut best = a[col][col].abs();
        for (r, row) in a.iter().enumerate().skip(col + 1) {
            if row[col].abs() > best {
                best = row[col].abs();
                piv = r;
            }
        }
        if best == 0.0 {
            return None;
        }
        if piv != col {
            a.swap(col, piv);
            b.swap(col, piv);
        }
        let diag = a[col][col];
        for r in (col + 1)..3 {
            let factor = a[r][col] / diag;
            for c in col..3 {
                a[r][c] -= factor * a[col][c];
            }
            b[r] -= factor * b[col];
        }
    }
    let mut x = [0.0_f64; 3];
    for r in (0..3).rev() {
        let mut sum = b[r];
        for c in (r + 1)..3 {
            sum -= a[r][c] * x[c];
        }
        x[r] = sum / a[r][r];
        if !x[r].is_finite() {
            return None;
        }
    }
    Some(x)
}

pub fn sparse_bsr_solve(
    diag_blocks: &[[[f64; 3]; 3]],
    rhs: &[[f64; 3]],
    out_x: &mut [[f64; 3]],
    max_cond: f64,
    cb: &mut CircuitBreaker,
) -> Result<CommitReceipt, ElfError> {
    cb.ensure_closed()?;
    let n = diag_blocks.len();
    if rhs.len() != n || out_x.len() != n {
        cb.trip("INVALID_BSR_SHAPE", None);
        return Err(ElfError::new(
            ElfErrorCode::InvalidShape,
            None,
            "INVALID_BSR_SHAPE",
            true,
        ));
    }
    cb.budget().check_bytes(n.saturating_mul(72), "BSR")?;

    let mut staged = vec![[0.0_f64; 3]; n];
    for i in 0..n {
        if !rhs[i].iter().all(|v| v.is_finite()) {
            cb.trip("NON_FINITE_BSR_RHS", Some(i));
            return Err(ElfError::new(
                ElfErrorCode::NonFiniteInput,
                Some(i),
                "NON_FINITE_BSR_RHS",
                true,
            ));
        }
        let Some((s, cond)) = cond_3x3_normalized(&diag_blocks[i]) else {
            cb.trip("NON_FINITE_BSR_BLOCK", Some(i));
            return Err(ElfError::new(
                ElfErrorCode::NonFiniteInput,
                Some(i),
                "NON_FINITE_BSR_BLOCK",
                true,
            ));
        };
        if s == 0.0 || !cond.is_finite() || cond > max_cond {
            cb.trip("ILL_CONDITIONED_OR_SINGULAR_BLOCK", Some(i));
            return Err(ElfError::new(
                ElfErrorCode::DegenerateGeometry,
                Some(i),
                format!("ILL_CONDITIONED_OR_SINGULAR_BLOCK(cond={cond:.3e})"),
                true,
            ));
        }
        let inv_s = 1.0 / s;
        let mut norm_blk = [[0.0_f64; 3]; 3];
        for r in 0..3 {
            for c in 0..3 {
                norm_blk[r][c] = diag_blocks[i][r][c] * inv_s;
            }
        }
        let Some(sol_n) = solve_3x3(norm_blk, rhs[i]) else {
            cb.trip("BSR_SOLVE_FAILED", Some(i));
            return Err(ElfError::new(
                ElfErrorCode::DegenerateGeometry,
                Some(i),
                "BSR_SOLVE_FAILED",
                true,
            ));
        };
        let sol = [sol_n[0] * inv_s, sol_n[1] * inv_s, sol_n[2] * inv_s];
        if !sol.iter().all(|v| v.is_finite()) {
            cb.trip("NON_FINITE_BSR_SOLUTION", Some(i));
            return Err(ElfError::new(
                ElfErrorCode::PhysicalOutputUnrepresentable,
                Some(i),
                "NON_FINITE_BSR_SOLUTION",
                true,
            ));
        }
        staged[i] = sol;
    }

    out_x.copy_from_slice(&staged);
    Ok(CommitReceipt {
        workload: "MB-SPARSE-BSR-SOLVER",
        total_elements: n,
        examined_elements: n,
        commit_completed: true,
        output_sha256: None,
    })
}
