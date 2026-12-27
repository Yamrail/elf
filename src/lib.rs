//! ELF (Edge / Legacy Fail-closed) Single Rust Crate.
//! Strictly `#![forbid(unsafe_code)]`, zero external registry dependencies.

#![forbid(unsafe_code)]

pub mod api;
pub mod bvh;
pub mod circuit_breaker;
pub mod closest;
pub mod errors;
pub mod evidence;
pub mod fem;
pub mod hashgrid;
pub mod indices;
pub mod intersect;
pub mod memory_budget;
pub mod numeric;
pub mod scratch;
pub mod sparse;
pub mod transaction;
