//! Bounded memory budget with checked integer arithmetic (zero overflow).

use crate::errors::{ElfError, ElfErrorCode};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryBudget {
    pub max_nodes: usize,
    pub max_elements: usize,
    pub max_chunk_bytes: usize,
    pub max_scratch_bytes: usize,
    pub max_total_working_set_bytes: usize,
}

impl Default for MemoryBudget {
    fn default() -> Self {
        Self {
            max_nodes: 1_000_000,
            max_elements: 1_000_000,
            max_chunk_bytes: 2 * 1024 * 1024,
            max_scratch_bytes: 16 * 1024 * 1024,
            max_total_working_set_bytes: 32 * 1024 * 1024,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BudgetEstimate {
    pub chunk_bytes: usize,
    pub scratch_bytes: usize,
    pub total_ws_bytes: usize,
}

impl MemoryBudget {
    pub fn check_fem_budget(
        &self,
        n_nodes: usize,
        n_tets: usize,
        chunk_size: usize,
    ) -> Result<BudgetEstimate, ElfError> {
        if chunk_size == 0 {
            return Err(ElfError::new(
                ElfErrorCode::InvalidShape,
                None,
                "ZERO_CHUNK_SIZE",
                true,
            ));
        }
        if n_nodes > self.max_nodes {
            return Err(ElfError::new(
                ElfErrorCode::ResourceLimitExceeded,
                None,
                format!("MAX_NODES_EXCEEDED({n_nodes}>{})", self.max_nodes),
                true,
            ));
        }
        if n_tets > self.max_elements {
            return Err(ElfError::new(
                ElfErrorCode::ResourceLimitExceeded,
                None,
                format!("MAX_ELEMENTS_EXCEEDED({n_tets}>{})", self.max_elements),
                true,
            ));
        }
        let chunk_bytes = chunk_size
            .checked_mul(4 * 3 * 8 * 4)
            .ok_or_else(|| {
                ElfError::new(
                    ElfErrorCode::ResourceLimitExceeded,
                    None,
                    "CHUNK_BYTES_OVERFLOW",
                    true,
                )
            })?;
        let scratch_bytes = n_nodes.checked_mul(16).ok_or_else(|| {
            ElfError::new(
                ElfErrorCode::ResourceLimitExceeded,
                None,
                "SCRATCH_BYTES_OVERFLOW",
                true,
            )
        })?;
        let node_bytes = n_nodes.checked_mul(24).ok_or_else(|| {
            ElfError::new(
                ElfErrorCode::ResourceLimitExceeded,
                None,
                "NODE_BYTES_OVERFLOW",
                true,
            )
        })?;
        let tet_bytes = n_tets.checked_mul(16).ok_or_else(|| {
            ElfError::new(
                ElfErrorCode::ResourceLimitExceeded,
                None,
                "TET_BYTES_OVERFLOW",
                true,
            )
        })?;
        let total_ws_bytes = chunk_bytes
            .checked_add(scratch_bytes)
            .and_then(|v| v.checked_add(node_bytes))
            .and_then(|v| v.checked_add(tet_bytes))
            .ok_or_else(|| {
                ElfError::new(
                    ElfErrorCode::ResourceLimitExceeded,
                    None,
                    "TOTAL_WS_OVERFLOW",
                    true,
                )
            })?;

        if chunk_bytes > self.max_chunk_bytes {
            return Err(ElfError::new(
                ElfErrorCode::ResourceLimitExceeded,
                None,
                format!("MAX_CHUNK_BYTES_EXCEEDED({chunk_bytes}>{})", self.max_chunk_bytes),
                true,
            ));
        }
        if scratch_bytes > self.max_scratch_bytes {
            return Err(ElfError::new(
                ElfErrorCode::ResourceLimitExceeded,
                None,
                format!("MAX_SCRATCH_BYTES_EXCEEDED({scratch_bytes}>{})", self.max_scratch_bytes),
                true,
            ));
        }
        if total_ws_bytes > self.max_total_working_set_bytes {
            return Err(ElfError::new(
                ElfErrorCode::ResourceLimitExceeded,
                None,
                format!(
                    "MAX_WORKING_SET_EXCEEDED({total_ws_bytes}>{})",
                    self.max_total_working_set_bytes
                ),
                true,
            ));
        }
        Ok(BudgetEstimate {
            chunk_bytes,
            scratch_bytes,
            total_ws_bytes,
        })
    }

    pub fn check_bytes(&self, bytes: usize, label: &str) -> Result<(), ElfError> {
        if bytes > self.max_total_working_set_bytes {
            return Err(ElfError::new(
                ElfErrorCode::ResourceLimitExceeded,
                None,
                format!("{label}_BUDGET_EXCEEDED({bytes}>{})", self.max_total_working_set_bytes),
                true,
            ));
        }
        Ok(())
    }
}
