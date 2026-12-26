//! The drawings on the invented PC: the user's own, from the prototype, and the
//! samples that come with Autodesk software.

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use tete_core::{Drawing, DrawingKind};

use crate::plan::{Layout, layouts};

#[derive(Debug, Clone)]
pub struct Sheet {
    pub drawing: Drawing,
    /// Draws what its preview shows.
    pub plan: fn() -> Layout,
}

const CONCRETE: (&str, &str) = (r"D:\Đồ án\BTCT 2", r"D:\Đồ án\BTCT 2");
const FOUNDATIONS: (&str, &str) = (r"D:\Đồ án\Nền móng", r"D:\Đồ án\Nền móng");
const ROADS: (&str, &str) = (r"D:\Đồ án\Đường", r"D:\Đồ án\Đường");
const LIBRARY: (&str, &str) = (r"D:\Thư viện", r"D:\Thư viện");
/// The folder as shown to people, and where it really is.
const DOWNLOADS: (&str, &str) = ("Downloads", r"C:\Users\an\Downloads");
const REVIT_SAMPLES: (&str, &str) = (r"Revit 2027\Samples", r"C:\Program Files\Autodesk\Revit 2027\Samples");
const AUTOCAD_SAMPLES: (&str, &str) =
    (r"AutoCAD 2027\Sample", r"C:\Program Files\Autodesk\AutoCAD 2027\Sample");

/// In the three batches a search reports them: what was opened lately, then the
/// other drives, then the samples.
pub fn batches(now: SystemTime) -> [Vec<Sheet>; 3] {
    let sheet = |(folder, directory): (&str, &str), name: &str, release, kib: u64, days: u64, plan| {
        let kind = if name.ends_with(".rvt") { DrawingKind::Revit } else { DrawingKind::AutoCad };
        let drawing = Drawing {
            path: PathBuf::from(format!("{directory}\\{name}")),
            name: name.to_owned(),
            kind,
            release: Some(release),
            bytes: kib << 10,
            modified: now - Duration::from_secs(days * 86_400),
            folder: folder.to_owned(),
            sample: false,
            backups: 0,
        };
        Sheet { drawing, plan }
    };

    let mut house = sheet(CONCRETE, "Đồ án BTCT 2 - Nhà 5 tầng.rvt", 2027, 192_400, 1, layouts::townhouse);
    house.drawing.backups = 7;
    let recent = vec![
        house,
        sheet(CONCRETE, "Khung trục 3 - bố trí thép.dwg", 2018, 2_480, 2, layouts::framing),
        sheet(DOWNLOADS, "Nhóm 4 - Chung cư, thầy gửi.rvt", 2024, 98_600, 8, layouts::apartments),
    ];
    let elsewhere = vec![
        sheet(FOUNDATIONS, "Mặt bằng móng M1 đến M4.dwg", 2018, 1_860, 5, layouts::footings),
        sheet(ROADS, "Trắc dọc tuyến Km0 đến Km2.dwg", 2018, 3_120, 17, layouts::villa),
        sheet(LIBRARY, "Thư viện cửa và lan can.rvt", 2027, 41_200, 27, layouts::offices),
        sheet(ROADS, "Bình đồ khảo sát.dwg", 2013, 5_210, 45, layouts::school),
    ];
    let mut samples = vec![
        sheet(REVIT_SAMPLES, "rac_basic_sample_project.rvt", 2027, 18_900, 270, || {
            layouts::townhouse().mirrored()
        }),
        sheet(REVIT_SAMPLES, "rac_advanced_sample_project.rvt", 2027, 34_300, 270, || {
            layouts::apartments().mirrored()
        }),
        sheet(REVIT_SAMPLES, "rst_basic_sample_project.rvt", 2027, 14_200, 270, || {
            layouts::framing().mirrored()
        }),
        sheet(AUTOCAD_SAMPLES, "blocks_and_tables_-_metric.dwg", 2018, 250, 270, || {
            layouts::school().mirrored()
        }),
    ];
    samples.iter_mut().for_each(|sample| sample.drawing.sample = true);
    [recent, elsewhere, samples]
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn paths_are_unique_and_end_with_the_name() {
        let sheets: Vec<Sheet> = batches(SystemTime::now()).into_iter().flatten().collect();
        let paths: HashSet<&PathBuf> = sheets.iter().map(|sheet| &sheet.drawing.path).collect();
        assert_eq!(paths.len(), sheets.len());
        for sheet in &sheets {
            assert!(sheet.drawing.path.to_string_lossy().ends_with(&sheet.drawing.name));
        }
        assert_eq!(sheets.iter().filter(|sheet| !sheet.drawing.sample).count(), 7);
    }
}
