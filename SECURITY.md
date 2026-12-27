# Security & Fail-Closed Scope Policy (R003P)

- **Safety Certification**: `NOT_GRANTED` (`production_readiness: NOT_ESTABLISHED`). Do **not** deploy this pre-release research artifact in safety-critical or production environments.
- **Verified Invariants (Scoped to R003H–R003O Tests)**: `#![forbid(unsafe_code)]`, zero external registry dependencies, checked `MemoryBudget`, stateful `CircuitBreaker`, 3-phase atomic `fem_integrate_scatter` commit/rollback, and `validate_tet_indices` bounds checks prior to indexing.
- **Known Boundaries**: See `KNOWN_LIMITATIONS.md` (`CE-R003M-002`, `OBS-R003M-SIBLING-001`, `FAIRY_DOWNSTREAM_REACHABILITY_UNKNOWN`, `OQ-002_MEASURED_PENDING`).
- **Disclosure**: Report any newly discovered counterexamples or security/numerical faults with exact IEEE-754 bit patterns and reproducible inputs to the repository maintainers.
