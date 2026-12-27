//! Workload 4: MB-GEOM-P1-CLOSEST-SIGN topology guard + atomic commit.

use crate::api::CommitReceipt;
use crate::circuit_breaker::CircuitBreaker;
use crate::errors::{ElfError, ElfErrorCode};
use crate::indices::validate_neighbor_indices;

pub fn closest_sign_query(
    neighbors: &[[i32; 3]],
    out_valid_mask: &mut [i32],
    cb: &mut CircuitBreaker,
) -> Result<CommitReceipt, ElfError> {
    cb.ensure_closed()?;
    if out_valid_mask.len() != neighbors.len() {
        cb.trip("INVALID_CLOSEST_OUTPUT_LEN", None);
        return Err(ElfError::new(
            ElfErrorCode::InvalidShape,
            None,
            "INVALID_CLOSEST_OUTPUT_LEN",
            true,
        ));
    }
    if let Err(err) = validate_neighbor_indices(neighbors) {
        cb.trip(err.detail.clone(), err.first_fault_id);
        return Err(err);
    }
    let staged = vec![1i32; neighbors.len()];
    out_valid_mask.copy_from_slice(&staged);
    Ok(CommitReceipt {
        workload: "MB-GEOM-P1-CLOSEST-SIGN",
        total_elements: neighbors.len(),
        examined_elements: neighbors.len(),
        commit_completed: true,
        output_sha256: None,
    })
}
