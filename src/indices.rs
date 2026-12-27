//! Shared index piping validation and monotonic routing version tokens.

use crate::errors::{ElfError, ElfErrorCode};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoutingVersion(pub u64);

pub fn validate_tet_indices(tets: &[[i32; 4]], n_nodes: usize) -> Result<(), ElfError> {
    for (eid, tet) in tets.iter().enumerate() {
        for &vid in tet {
            if vid < 0 || (vid as usize) >= n_nodes {
                return Err(ElfError::new(
                    ElfErrorCode::IndexOutOfBounds,
                    Some(eid),
                    format!("TET_INDEX_OOB(eid={eid}, vid={vid}, n_nodes={n_nodes})"),
                    true,
                ));
            }
        }
    }
    Ok(())
}

pub fn validate_neighbor_indices(neighbors: &[[i32; 3]]) -> Result<(), ElfError> {
    let n_faces = neighbors.len();
    for (fid, row) in neighbors.iter().enumerate() {
        for &nb in row {
            if nb < 0 {
                return Err(ElfError::new(
                    ElfErrorCode::DegenerateGeometry,
                    Some(fid),
                    format!("OPEN_MESH_BOUNDARY(fid={fid}, nb={nb})"),
                    true,
                ));
            }
            if (nb as usize) >= n_faces {
                return Err(ElfError::new(
                    ElfErrorCode::IndexOutOfBounds,
                    Some(fid),
                    format!("NEIGHBOR_INDEX_OOB(fid={fid}, nb={nb}, n_faces={n_faces})"),
                    true,
                ));
            }
            if (nb as usize) == fid {
                return Err(ElfError::new(
                    ElfErrorCode::DegenerateGeometry,
                    Some(fid),
                    format!("NON_MANIFOLD_SELF_REF(fid={fid})"),
                    true,
                ));
            }
        }
    }
    Ok(())
}
