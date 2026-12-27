//! Exclusive-borrow, bounded-capacity staging and rollback scratch pool.

use crate::errors::{ElfError, ElfErrorCode};

pub struct ElfScratchPool {
    max_nodes: usize,
    max_scratch_bytes: usize,
    staged: Vec<f64>,
    backup: Vec<f64>,
    in_use: bool,
}

impl ElfScratchPool {
    pub fn new(
        initial_nodes: usize,
        max_nodes: usize,
        max_scratch_bytes: usize,
    ) -> Result<Self, ElfError> {
        let req_bytes = initial_nodes.checked_mul(16).ok_or_else(|| {
            ElfError::new(
                ElfErrorCode::ResourceLimitExceeded,
                None,
                "SCRATCH_INIT_OVERFLOW",
                true,
            )
        })?;
        if initial_nodes > max_nodes || req_bytes > max_scratch_bytes {
            return Err(ElfError::new(
                ElfErrorCode::ResourceLimitExceeded,
                None,
                "SCRATCH_INIT_EXCEEDS_BUDGET",
                true,
            ));
        }
        Ok(Self {
            max_nodes,
            max_scratch_bytes,
            staged: vec![0.0; initial_nodes],
            backup: vec![0.0; initial_nodes],
            in_use: false,
        })
    }

    pub fn capacity_nodes(&self) -> usize {
        self.staged.len()
    }

    pub fn allocated_bytes(&self) -> usize {
        (self.staged.capacity() + self.backup.capacity()) * core::mem::size_of::<f64>()
    }

    pub fn is_in_use(&self) -> bool {
        self.in_use
    }

    /// Exclusive RAII borrow: Rust's `&mut self` statically prevents aliasing and concurrent mutable borrows,
    /// while `in_use` provides runtime reentrancy defense-in-depth.
    pub fn with_exclusive_buffers<T, F>(&mut self, n_nodes: usize, f: F) -> Result<T, ElfError>
    where
        F: FnOnce(&mut [f64], &mut [f64]) -> Result<T, ElfError>,
    {
        if self.in_use {
            return Err(ElfError::new(
                ElfErrorCode::ReentrantScratchBorrow,
                None,
                "REENTRANT_SCRATCH_BORROW_FORBIDDEN",
                true,
            ));
        }
        let req_bytes = n_nodes.checked_mul(16).ok_or_else(|| {
            ElfError::new(
                ElfErrorCode::ResourceLimitExceeded,
                None,
                "SCRATCH_CAPACITY_OVERFLOW",
                true,
            )
        })?;
        if n_nodes > self.max_nodes || req_bytes > self.max_scratch_bytes {
            return Err(ElfError::new(
                ElfErrorCode::ResourceLimitExceeded,
                None,
                format!("SCRATCH_CAPACITY_EXCEEDED({req_bytes}>{})", self.max_scratch_bytes),
                true,
            ));
        }
        if n_nodes > self.staged.len() {
            self.staged.resize(n_nodes, 0.0);
            self.backup.resize(n_nodes, 0.0);
        }
        self.staged[..n_nodes].fill(0.0);
        self.in_use = true;
        let res = f(&mut self.staged[..n_nodes], &mut self.backup[..n_nodes]);
        self.in_use = false;
        res
    }
}
