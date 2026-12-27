//! Stateful fail-closed Circuit Breaker (Closed / Open / ResetPending).

use crate::errors::{ElfError, ElfErrorCode};
use crate::memory_budget::MemoryBudget;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CbState {
    Closed,
    Open,
    ResetPending,
}

#[derive(Debug, Clone)]
pub struct CircuitBreaker {
    budget: MemoryBudget,
    state: CbState,
    trip_count: u64,
    last_trigger: Option<String>,
    last_fault_id: Option<usize>,
}

impl Default for CircuitBreaker {
    fn default() -> Self {
        Self::new(MemoryBudget::default())
    }
}

impl CircuitBreaker {
    pub fn new(budget: MemoryBudget) -> Self {
        Self {
            budget,
            state: CbState::Closed,
            trip_count: 0,
            last_trigger: None,
            last_fault_id: None,
        }
    }

    pub fn budget(&self) -> MemoryBudget {
        self.budget
    }

    pub fn state(&self) -> CbState {
        self.state
    }

    pub fn trip_count(&self) -> u64 {
        self.trip_count
    }

    pub fn ensure_closed(&self) -> Result<(), ElfError> {
        if self.state != CbState::Closed {
            return Err(ElfError::new(
                ElfErrorCode::CircuitBreakerOpen,
                self.last_fault_id,
                format!("CB_NOT_CLOSED:{:?}", self.state),
                true,
            ));
        }
        Ok(())
    }

    pub fn trip(&mut self, trigger: impl Into<String>, fault_id: Option<usize>) {
        self.state = CbState::Open;
        self.trip_count = self.trip_count.saturating_add(1);
        self.last_trigger = Some(trigger.into());
        self.last_fault_id = fault_id;
    }

    pub fn request_reset(&mut self) {
        if self.state == CbState::Open {
            self.state = CbState::ResetPending;
        }
    }

    pub fn confirm_reset(&mut self, authorized: bool) -> Result<(), ElfError> {
        if !authorized {
            return Err(ElfError::new(
                ElfErrorCode::CircuitBreakerOpen,
                self.last_fault_id,
                "UNAUTHORIZED_CB_RESET_PROHIBITED",
                true,
            ));
        }
        if self.state != CbState::ResetPending {
            return Err(ElfError::new(
                ElfErrorCode::InvalidStateTransition,
                self.last_fault_id,
                format!("RESET_REQUIRES_RESET_PENDING(actual={:?})", self.state),
                true,
            ));
        }
        self.state = CbState::Closed;
        Ok(())
    }
}
