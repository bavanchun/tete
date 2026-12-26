//! Everything that is invented about the PC, with both languages side by side.
//! None of it was read from a real machine.

pub mod drawings;
pub mod findings;
pub mod journal;
pub mod machine;
pub mod replies;
pub mod startup;

pub const fn mib(n: u64) -> u64 {
    n << 20
}
