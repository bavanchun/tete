//! The gates, the journal and the way back, on real files in folders that the
//! tests make themselves. The host tells the truth about files, everything
//! else about the system is made up. Nothing is ever cleaned on other systems,
//! where `Trash` answers "unsupported".

#![cfg(windows)]

mod gates;
mod interrupted;
mod random;
mod runs;
mod undoing;
mod world;
