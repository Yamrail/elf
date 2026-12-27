//! Exhaustive fail-closed error contract for ELF.

use core::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElfErrorCode {
    InvalidShape,
    InvalidDtype,
    ReadOnlyOutputBuffer,
    AliasingDetected,
    IndexOutOfBounds,
    ReentrantScratchBorrow,
    ResourceLimitExceeded,
    CircuitBreakerOpen,
    InvalidStateTransition,
    StaleValidationSnapshot,
    DegenerateGeometry,
    NumericallyUncertain,
    NonFiniteInput,
    PhysicalOutputUnrepresentable,
    CommitFailedRolledBack,
    RollbackFailedPoisoned,
    UnsupportedBackendHold,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElfError {
    pub code: ElfErrorCode,
    pub first_fault_id: Option<usize>,
    pub detail: String,
    pub output_unchanged: bool,
}

impl ElfError {
    pub fn new(
        code: ElfErrorCode,
        first_fault_id: Option<usize>,
        detail: impl Into<String>,
        output_unchanged: bool,
    ) -> Self {
        Self {
            code,
            first_fault_id,
            detail: detail.into(),
            output_unchanged,
        }
    }
}

impl fmt::Display for ElfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "ELF_FAIL_CLOSED[{:?}] id={:?} unchanged={}: {}",
            self.code, self.first_fault_id, self.output_unchanged, self.detail
        )
    }
}

impl std::error::Error for ElfError {}
