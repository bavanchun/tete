//! The machine and its vital signs.

/// Facts that do not change while the program runs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Machine {
    pub name: String,
    /// Short enough for a label: `Ryzen 7 170`.
    pub cpu: String,
    pub gpu: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Vitals {
    /// Load of all cores together, 0 to 100.
    pub cpu: f32,
    pub memory_used: u64,
    pub memory_total: u64,
    pub gpu: Option<Gpu>,
    pub battery: Option<Battery>,
    pub drives: Vec<Drive>,
    /// The programs that hold the most memory, largest first.
    pub top: Vec<ProcessMemory>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Gpu {
    pub load: f32,
    pub celsius: Option<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Battery {
    pub percent: u8,
    pub charging: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drive {
    /// `C` on Windows, the mount point elsewhere.
    pub name: String,
    pub root: std::path::PathBuf,
    pub total: u64,
    pub free: u64,
    /// The drive the operating system runs from.
    pub system: bool,
}

/// Memory of one program, all of its processes added up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessMemory {
    /// Readable name: `Revit 2027`, not `Revit.exe`.
    pub name: String,
    pub bytes: u64,
}
