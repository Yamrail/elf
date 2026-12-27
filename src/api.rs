//! Public API modes, receipts, and fault-injection hooks for controlled IV&V.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteMode {
    Overwrite,
    Accumulate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExecutionMode {
    RuntimeFailClosed,
    AuditExhaustive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaultHook {
    None,
    ExceptionDuringPrepare,
    ExceptionDuringCommit,
    ExceptionDuringRollback,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitReceipt {
    pub workload: &'static str,
    pub total_elements: usize,
    pub examined_elements: usize,
    pub commit_completed: bool,
    pub output_sha256: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditReport {
    pub total_elements: usize,
    pub examined_elements: usize,
    pub detected_fault_ids: Vec<usize>,
    pub detected_fault_classes: Vec<String>,
    pub diagnostic_complete: bool,
    pub output_unchanged: bool,
}
