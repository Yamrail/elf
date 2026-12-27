//! BVH AABB finiteness and ordering validation.

use crate::errors::{ElfError, ElfErrorCode};

pub fn validate_bvh_aabbs(lower: &[[f64; 3]], upper: &[[f64; 3]]) -> Result<(), ElfError> {
    if lower.len() != upper.len() {
        return Err(ElfError::new(
            ElfErrorCode::InvalidShape,
            None,
            "BVH_AABB_LEN_MISMATCH",
            true,
        ));
    }
    for (i, (lo, hi)) in lower.iter().zip(upper.iter()).enumerate() {
        for axis in 0..3 {
            if !lo[axis].is_finite() || !hi[axis].is_finite() {
                return Err(ElfError::new(
                    ElfErrorCode::NonFiniteInput,
                    Some(i),
                    "NON_FINITE_BVH_AABB",
                    true,
                ));
            }
            if lo[axis] > hi[axis] {
                return Err(ElfError::new(
                    ElfErrorCode::DegenerateGeometry,
                    Some(i),
                    "REVERSED_BVH_AABB",
                    true,
                ));
            }
        }
    }
    Ok(())
}
