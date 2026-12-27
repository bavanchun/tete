//! The vocabulary shared by every part of Tê Tê.
//!
//! Nothing here touches the disk, the clock, the terminal or the operating
//! system. The other crates speak to each other through these types.

pub mod drawing;
pub mod finding;
pub mod host;
pub mod journal;
pub mod machine;
pub mod startup;
pub mod text;

pub use drawing::{Drawing, DrawingKind, Image, Sketch};
pub use finding::{Action, Area, Companion, Evidence, FileEntry, Finding, Group, Guard, Part, Target};
pub use host::{ExpectedFile, ExpectedItem, Host, Identity, Trash, TrashError, TrashRef};
pub use journal::{Record, RecordKind, RecordState};
pub use machine::{Battery, Drive, Gpu, Machine, ProcessMemory, Vitals};
pub use startup::{Scope, StartupApp, Switch};
pub use text::{Lang, Phrase};
