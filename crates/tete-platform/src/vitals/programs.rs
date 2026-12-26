//! The programs that hold the most memory.

use std::collections::HashMap;
use std::path::Path;

use tete_core::ProcessMemory;

use super::{WINDOWS_SERVICES, names, version};

const SHOWN: usize = 10;

/// Processes the Windows kernel runs without a program file of their own.
/// `svchost.exe` is here in case its file cannot be asked for.
const KERNEL: [&str; 5] = [
    "system",
    "registry",
    "memory compression",
    "secure system",
    "svchost.exe",
];

/// One running process.
#[derive(Debug)]
pub struct Sample {
    /// File name of the program: `revit.exe`.
    pub exe: String,
    pub image: Option<String>,
    pub bytes: u64,
}

/// Names programs and adds their processes up. Each program file is read once.
#[derive(Default)]
pub struct Programs {
    names: HashMap<String, String>,
}

impl Programs {
    pub fn largest(&mut self, samples: &[Sample]) -> Vec<ProcessMemory> {
        let system_root = std::env::var("SystemRoot").ok();
        let mut totals: HashMap<String, u64> = HashMap::new();
        for sample in samples {
            let file = sample.image.as_ref().unwrap_or(&sample.exe);
            let name = self
                .names
                .entry(file.clone())
                .or_insert_with(|| name(sample, system_root.as_deref()));
            *totals.entry(name.clone()).or_default() += sample.bytes;
        }
        ranked(totals)
    }
}

fn name(sample: &Sample, system_root: Option<&str>) -> String {
    let Some(image) = sample.image.as_deref() else {
        return if KERNEL.iter().any(|k| sample.exe.eq_ignore_ascii_case(k)) {
            WINDOWS_SERVICES.to_owned()
        } else {
            names::program(&sample.exe, None, None)
        };
    };
    let info = version::read(Path::new(image));
    let company = info.as_ref().and_then(|info| info.company.as_deref());
    if system_root.is_some_and(|root| is_part_of_windows(image, root, company)) {
        WINDOWS_SERVICES.to_owned()
    } else {
        names::program(&sample.exe, Some(image), info.as_ref())
    }
}

/// Lives in the Windows folder and was made by Microsoft. Drivers of other
/// makers live there too, and keep their own names.
fn is_part_of_windows(image: &str, system_root: &str, company: Option<&str>) -> bool {
    let inside = format!("{}\\", within_volume(system_root)).to_lowercase();
    company.is_some_and(|company| company.contains("Microsoft"))
        && within_volume(image).to_lowercase().starts_with(&inside)
}

/// The path without its drive: `C:\Windows` and
/// `\\?\GLOBALROOT\Device\HarddiskVolume3\Windows` both become `\Windows`.
fn within_volume(path: &str) -> &str {
    if let Some(device) = path.strip_prefix(r"\\?\GLOBALROOT\Device\") {
        device.find('\\').map_or("", |at| &device[at..])
    } else {
        path.split_once(':').map_or(path, |(_, rest)| rest)
    }
}

fn ranked(totals: HashMap<String, u64>) -> Vec<ProcessMemory> {
    let mut programs: Vec<ProcessMemory> = totals
        .into_iter()
        .map(|(name, bytes)| ProcessMemory { name, bytes })
        .collect();
    programs.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.name.cmp(&b.name)));
    programs.truncate(SHOWN);
    programs
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(exe: &str, bytes: u64) -> Sample {
        Sample {
            exe: exe.to_owned(),
            image: None,
            bytes,
        }
    }

    #[test]
    fn processes_of_one_program_add_up_largest_first() {
        let samples = [
            sample("editor.exe", 10),
            sample("svchost.exe", 7),
            sample("editor.exe", 30),
            sample("System", 5),
        ];
        let largest = Programs::default().largest(&samples);
        let listed: Vec<(&str, u64)> = largest
            .iter()
            .map(|program| (program.name.as_str(), program.bytes))
            .collect();
        assert_eq!(listed, [("editor", 40), (WINDOWS_SERVICES, 12)]);
    }

    #[test]
    fn only_the_ten_largest_are_kept() {
        let samples: Vec<Sample> = (1..=12).map(|n| sample(&format!("p{n}.exe"), n)).collect();
        let largest = Programs::default().largest(&samples);
        assert_eq!(largest.len(), SHOWN);
        assert_eq!(largest[0].bytes, 12);
    }

    #[test]
    fn windows_is_what_microsoft_put_in_the_windows_folder() {
        let image = r"\\?\GLOBALROOT\Device\HarddiskVolume3\Windows\System32\svchost.exe";
        let root = r"C:\Windows";
        let microsoft = Some("Microsoft Corporation");
        assert!(is_part_of_windows(image, root, microsoft));
        assert!(is_part_of_windows(r"c:\windows\explorer.exe", root, microsoft));
        assert!(!is_part_of_windows(image, root, Some("Realtek Semiconductor")));
        assert!(!is_part_of_windows(
            r"C:\Program Files\Microsoft Office\winword.exe",
            root,
            microsoft
        ));
        assert!(!is_part_of_windows(r"C:\WindowsApps\a.exe", root, microsoft));
    }
}
