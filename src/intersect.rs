//! Workload 5: MB-GEOM-P0-INTERSECT per-triangle L_inf scale-normalized quality guard.

use crate::api::CommitReceipt;
use crate::circuit_breaker::CircuitBreaker;
use crate::errors::{ElfError, ElfErrorCode};

pub fn ray_tri_intersect(
    tris: &[[[f64; 3]; 3]],
    out_quality: &mut [f64],
    cb: &mut CircuitBreaker,
) -> Result<CommitReceipt, ElfError> {
    cb.ensure_closed()?;
    if out_quality.len() != tris.len() {
        cb.trip("INVALID_INTERSECT_OUTPUT_LEN", None);
        return Err(ElfError::new(
            ElfErrorCode::InvalidShape,
            None,
            "INVALID_INTERSECT_OUTPUT_LEN",
            true,
        ));
    }
    let mut staged = vec![0.0_f64; tris.len()];
    for (i, tri) in tris.iter().enumerate() {
        for v in tri {
            if !v.iter().all(|c| c.is_finite()) {
                cb.trip("NON_FINITE_TRI", Some(i));
                return Err(ElfError::new(
                    ElfErrorCode::NonFiniteInput,
                    Some(i),
                    "NON_FINITE_TRI",
                    true,
                ));
            }
        }
        let e1 = [
            tri[1][0] - tri[0][0],
            tri[1][1] - tri[0][1],
            tri[1][2] - tri[0][2],
        ];
        let e2 = [
            tri[2][0] - tri[0][0],
            tri[2][1] - tri[0][1],
            tri[2][2] - tri[0][2],
        ];
        let e3 = [
            tri[2][0] - tri[1][0],
            tri[2][1] - tri[1][1],
            tri[2][2] - tri[1][2],
        ];
        let s = e1[0]
            .abs()
            .max(e1[1].abs())
            .max(e1[2].abs())
            .max(e2[0].abs())
            .max(e2[1].abs())
            .max(e2[2].abs())
            .max(e3[0].abs())
            .max(e3[1].abs())
            .max(e3[2].abs());
        if !s.is_finite() || s == 0.0 {
            cb.trip("COLLAPSED_TRI_EDGE", Some(i));
            return Err(ElfError::new(
                ElfErrorCode::DegenerateGeometry,
                Some(i),
                "COLLAPSED_TRI_EDGE",
                true,
            ));
        }
        let inv_s = 1.0 / s;
        let u1 = [e1[0] * inv_s, e1[1] * inv_s, e1[2] * inv_s];
        let u2 = [e2[0] * inv_s, e2[1] * inv_s, e2[2] * inv_s];
        let u3 = [e3[0] * inv_s, e3[1] * inv_s, e3[2] * inv_s];
        let l1 = u1[0] * u1[0] + u1[1] * u1[1] + u1[2] * u1[2];
        let l2 = u2[0] * u2[0] + u2[1] * u2[1] + u2[2] * u2[2];
        let l3 = u3[0] * u3[0] + u3[1] * u3[1] + u3[2] * u3[2];
        if l1 == 0.0 || l2 == 0.0 || l3 == 0.0 {
            cb.trip("COLLAPSED_TRI_EDGE", Some(i));
            return Err(ElfError::new(
                ElfErrorCode::DegenerateGeometry,
                Some(i),
                "COLLAPSED_TRI_EDGE",
                true,
            ));
        }
        let cx = u1[1] * u2[2] - u1[2] * u2[1];
        let cy = u1[2] * u2[0] - u1[0] * u2[2];
        let cz = u1[0] * u2[1] - u1[1] * u2[0];
        let area2 = (cx * cx + cy * cy + cz * cz).sqrt();
        let rel_area = area2 / l1.max(l2).max(l3);
        if rel_area < 1e-12 {
            cb.trip("DEGENERATE_OR_COLLINEAR_TRI", Some(i));
            return Err(ElfError::new(
                ElfErrorCode::DegenerateGeometry,
                Some(i),
                "DEGENERATE_OR_COLLINEAR_TRI",
                true,
            ));
        }
        staged[i] = rel_area;
    }
    out_quality.copy_from_slice(&staged);
    Ok(CommitReceipt {
        workload: "MB-GEOM-P0-INTERSECT",
        total_elements: tris.len(),
        examined_elements: tris.len(),
        commit_completed: true,
        output_sha256: None,
    })
}
