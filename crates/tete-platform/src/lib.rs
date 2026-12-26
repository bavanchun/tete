//! Everything Tê Tê asks of the operating system.
//!
//! This is the only crate that may use `unsafe`. Where a system cannot answer,
//! the answer is `None` or "not supported", never a made-up value.

#![allow(unsafe_code)]

pub mod dirs;
pub mod host;
pub mod shell;
pub mod startup;
pub mod trash;
pub mod vitals;
