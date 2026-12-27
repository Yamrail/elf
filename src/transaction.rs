//! Explicit 7-state transaction state machine with permanent RollbackFailed poisoning.

use crate::errors::{ElfError, ElfErrorCode};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransactionState {
    Idle,
    Validating,
    Preparing,
    Committing,
    Committed,
    Aborted,
    RollbackFailed,
}

#[derive(Debug, Clone)]
pub struct TransactionMachine {
    state: TransactionState,
    history: Vec<TransactionState>,
}

impl Default for TransactionMachine {
    fn default() -> Self {
        Self::new()
    }
}

impl TransactionMachine {
    pub fn new() -> Self {
        Self {
            state: TransactionState::Idle,
            history: vec![TransactionState::Idle],
        }
    }

    pub fn state(&self) -> TransactionState {
        self.state
    }

    pub fn history(&self) -> &[TransactionState] {
        &self.history
    }

    pub fn transition(&mut self, target: TransactionState) -> Result<(), ElfError> {
        let allowed = matches!(
            (self.state, target),
            (TransactionState::Idle, TransactionState::Validating)
                | (TransactionState::Validating, TransactionState::Preparing)
                | (TransactionState::Validating, TransactionState::Aborted)
                | (TransactionState::Preparing, TransactionState::Committing)
                | (TransactionState::Preparing, TransactionState::Aborted)
                | (TransactionState::Committing, TransactionState::Committed)
                | (TransactionState::Committing, TransactionState::Aborted)
                | (TransactionState::Committing, TransactionState::RollbackFailed)
                | (TransactionState::Committed, TransactionState::Idle)
                | (TransactionState::Aborted, TransactionState::Idle)
                | (TransactionState::Aborted, TransactionState::Aborted)
        );
        if !allowed {
            return Err(ElfError::new(
                ElfErrorCode::InvalidStateTransition,
                None,
                format!("INVALID_TRANSITION:{:?}->{:?}", self.state, target),
                true,
            ));
        }
        self.state = target;
        self.history.push(target);
        Ok(())
    }

    pub fn reset_if_allowed(&mut self) -> Result<(), ElfError> {
        match self.state {
            TransactionState::RollbackFailed => Err(ElfError::new(
                ElfErrorCode::RollbackFailedPoisoned,
                None,
                "ROLLBACK_FAILED_POISONED:REUSE_PROHIBITED",
                false,
            )),
            TransactionState::Committed | TransactionState::Aborted => {
                self.transition(TransactionState::Idle)
            }
            TransactionState::Idle => Ok(()),
            other => Err(ElfError::new(
                ElfErrorCode::InvalidStateTransition,
                None,
                format!("CANNOT_RESET_FROM_{other:?}"),
                true,
            )),
        }
    }
}
