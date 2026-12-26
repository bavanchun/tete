//! Shortens the names that hardware, programs and their makers give themselves.

use super::version::VersionInfo;

#[cfg(windows)]
pub const NVIDIA: u16 = 0x10DE;
#[cfg(windows)]
pub const AMD: u16 = 0x1002;
#[cfg(windows)]
pub const INTEL: u16 = 0x8086;

/// Longer than this is a sentence about the program, not its name.
const LONGEST_NAME: usize = 40;

/// Programs whose file says too little, or names a part instead of the whole.
const BY_FILE: [(&str, &str); 5] = [
    ("steamwebhelper.exe", "Steam"),
    ("nvidia overlay.exe", "NVIDIA Overlay"),
    ("nvcontainer.exe", "NVIDIA Container"),
    ("msmpeng.exe", "Windows Defender"),
    ("vmmemwsl", "WSL"),
];

const RENAMES: [(&str, &str); 4] = [
    ("Brave Browser", "Brave"),
    ("UniKey Program", "UniKey"),
    ("Node.js JavaScript Runtime", "Node.js"),
    ("Windows Terminal Host", "Windows Terminal"),
];

/// Products that are known without the maker's name in front.
const AUTODESK_PRODUCTS: [&str; 6] = [
    "Revit",
    "AutoCAD",
    "Inventor",
    "Maya",
    "3ds Max",
    "Navisworks",
];

#[cfg(windows)]
const COMPANY_SUFFIXES: [&str; 17] = [
    "ab",
    "ag",
    "bv",
    "co",
    "company",
    "corp",
    "corporation",
    "gmbh",
    "inc",
    "limited",
    "llc",
    "ltd",
    "pte",
    "pty",
    "sa",
    "semiconductor",
    "sro",
];

/// `AMD Ryzen 7 170 w/ Radeon 680M Graphics` → `Ryzen 7 170`.
pub fn cpu(brand: &str) -> String {
    let clean = without_marks(brand);
    // The graphics part and the clock speed say nothing about the processor.
    let end = [" w/", " with ", " @", " - "]
        .iter()
        .filter_map(|cut| clean.find(cut))
        .min()
        .unwrap_or(clean.len());
    let mut words: Vec<&str> = clean[..end]
        .split(' ')
        .filter(|word| !is_cpu_filler(word))
        .collect();
    if words.get(1) == Some(&"Gen") {
        words.drain(..2);
    }
    // The maker goes when the family name already says who it is.
    if matches!(words.first(), Some(&("AMD" | "Intel")))
        && words.get(1).is_some_and(|word| is_cpu_family(word))
    {
        words.remove(0);
    }
    if words.is_empty() {
        clean
    } else {
        words.join(" ")
    }
}

fn is_cpu_filler(word: &str) -> bool {
    matches!(word, "CPU" | "Processor" | "APU")
        || word.ends_with("-Core")
        || word.ends_with("-Cores")
}

fn is_cpu_family(word: &str) -> bool {
    [
        "Ryzen", "Athlon", "EPYC", "FX-", "Core", "Xeon", "Pentium", "Celeron", "Atom",
    ]
    .iter()
    .any(|family| word.starts_with(family))
}

#[cfg(windows)]
/// `NVIDIA GeForce RTX 4050 Laptop GPU` → `RTX 4050`.
pub fn gpu(model: &str) -> String {
    let clean = without_marks(model);
    let words: Vec<&str> = clean
        .split(' ')
        .take_while(|word| *word != "with")
        .filter(|word| {
            !matches!(
                *word,
                "NVIDIA" | "AMD" | "Intel" | "GeForce" | "Laptop" | "GPU" | "Graphics" | "Max-Q"
            ) && !is_memory_size(word)
        })
        .collect();
    let words = match words.as_slice() {
        ["Radeon", rest @ ..] if rest.first() == Some(&"RX") => rest,
        all => all,
    };
    if words.is_empty() {
        clean
    } else {
        words.join(" ")
    }
}

#[cfg(windows)]
fn is_memory_size(word: &str) -> bool {
    word.strip_suffix("GB")
        .is_some_and(|size| size.parse::<u32>().is_ok())
}

#[cfg(windows)]
/// Whether a display adapter is a card of its own, judged by maker and model.
pub fn discrete(vendor: u16, model: &str) -> bool {
    let clean = without_marks(model);
    let mut words = clean.split(' ');
    match vendor {
        NVIDIA => true,
        // Graphics inside a processor are sold as "… Graphics" or a bare number.
        AMD => words.any(|word| word == "RX" || word == "Pro") && !clean.ends_with("Graphics"),
        // Intel's cards are the Arc A and B series. The Arc in a processor is not.
        INTEL => words.any(is_arc_card),
        _ => false,
    }
}

#[cfg(windows)]
fn is_arc_card(word: &str) -> bool {
    let Some(number) = word.strip_prefix(['A', 'B']) else {
        return false;
    };
    let number = number.strip_suffix('M').unwrap_or(number);
    number.len() == 3 && number.bytes().all(|byte| byte.is_ascii_digit())
}

/// What to call a running or starting program, given its file and what its
/// maker wrote inside it.
pub fn program(exe: &str, path: Option<&str>, info: Option<&VersionInfo>) -> String {
    if let Some((_, name)) = BY_FILE
        .iter()
        .find(|(file, _)| exe.eq_ignore_ascii_case(file))
    {
        return (*name).to_owned();
    }
    let name = info.and_then(title).unwrap_or_else(|| stem(exe).to_owned());
    path.and_then(|path| release_folder(path, &name))
        .unwrap_or(name)
}

/// The program's own name as written in its file, if it wrote a usable one.
pub fn title(info: &VersionInfo) -> Option<String> {
    [&info.description, &info.product]
        .into_iter()
        .flatten()
        .map(|text| tidy(text))
        .find(|text| {
            !text.is_empty()
                && text.chars().count() <= LONGEST_NAME
                && !text.to_ascii_lowercase().ends_with(".exe")
        })
}

fn tidy(text: &str) -> String {
    let mut name = without_marks(text);
    // `Internet Download Manager (IDM)`, `Google Updater (x86)`.
    if name.ends_with(')')
        && let Some(open) = name.rfind(" (")
    {
        name.truncate(open);
    }
    if let Some(shorter) = name.strip_suffix(" Application") {
        name = shorter.to_owned();
    }
    if let Some(product) = name.strip_prefix("Autodesk ")
        && AUTODESK_PRODUCTS
            .iter()
            .any(|known| product.starts_with(known))
    {
        name = product.to_owned();
    }
    match RENAMES.iter().find(|(long, _)| *long == name) {
        Some((_, short)) => (*short).to_owned(),
        None => name,
    }
}

/// `…\Revit 2027\Revit.exe` says which release `Revit` is.
fn release_folder(path: &str, name: &str) -> Option<String> {
    let folder = path.rsplit(['\\', '/']).nth(1)?;
    let year = folder.strip_prefix(name)?.strip_prefix(' ')?;
    let is_year =
        year.len() == 4 && year.starts_with("20") && year.bytes().all(|byte| byte.is_ascii_digit());
    is_year.then(|| folder.to_owned())
}

/// The file name without `.exe`.
pub fn stem(exe: &str) -> &str {
    match exe.len().checked_sub(4).and_then(|at| exe.split_at_checked(at)) {
        Some((stem, end)) if end.eq_ignore_ascii_case(".exe") => stem,
        _ => exe,
    }
}

#[cfg(windows)]
/// `Autodesk, Inc.` → `Autodesk`.
pub fn publisher(company: &str) -> String {
    let clean = without_marks(company);
    let mut words: Vec<&str> = clean.split(' ').collect();
    while words.len() > 1 && words.last().is_some_and(|word| is_company_suffix(word)) {
        words.pop();
    }
    words.join(" ").trim_end_matches([',', ' ']).to_owned()
}

#[cfg(windows)]
fn is_company_suffix(word: &str) -> bool {
    let plain: String = word
        .chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect();
    plain.is_empty() || COMPANY_SUFFIXES.contains(&plain.as_str())
}

/// Drops trademark signs and doubled spaces.
fn without_marks(text: &str) -> String {
    let mut clean = text.to_owned();
    for mark in ["(R)", "(r)", "(TM)", "(tm)", "(C)", "®", "™", "©"] {
        clean = clean.replace(mark, "");
    }
    clean.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn described(description: &str) -> VersionInfo {
        VersionInfo {
            description: Some(description.to_owned()),
            ..VersionInfo::default()
        }
    }

    #[test]
    fn processor_names_keep_the_family_and_the_model() {
        for (brand, short) in [
            ("AMD Ryzen 7 170 w/ Radeon 680M Graphics", "Ryzen 7 170"),
            ("AMD Ryzen 7 170 with Radeon Graphics    ", "Ryzen 7 170"),
            ("13th Gen Intel(R) Core(TM) i5-13420H", "Core i5-13420H"),
            ("Intel(R) Core(TM) i7-8700K CPU @ 3.70GHz", "Core i7-8700K"),
            ("Intel(R) Core(TM) Ultra 7 155H", "Core Ultra 7 155H"),
            ("AMD Ryzen 7 5800X 8-Core Processor", "Ryzen 7 5800X"),
            ("AMD FX(tm)-8350 Eight-Core Processor", "FX-8350"),
            ("AMD Ryzen AI 9 HX 370 w/ Radeon 890M", "Ryzen AI 9 HX 370"),
            ("Intel(R) Xeon(R) CPU E5-2680 v4 @ 2.40GHz", "Xeon E5-2680 v4"),
            ("Intel(R) N100", "Intel N100"),
            ("Apple M2 Pro", "Apple M2 Pro"),
        ] {
            assert_eq!(cpu(brand), short, "{brand}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn card_names_keep_the_model() {
        for (model, short) in [
            ("NVIDIA GeForce RTX 4050 Laptop GPU", "RTX 4050"),
            ("NVIDIA GeForce GTX 1650 Ti with Max-Q Design", "GTX 1650 Ti"),
            ("NVIDIA RTX A2000 8GB Laptop GPU", "RTX A2000"),
            ("AMD Radeon RX 7800 XT", "RX 7800 XT"),
            ("AMD Radeon Pro W6600", "Radeon Pro W6600"),
            ("Intel(R) Arc(TM) A770 Graphics", "Arc A770"),
        ] {
            assert_eq!(gpu(model), short, "{model}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn graphics_inside_a_processor_are_not_a_card() {
        assert!(discrete(NVIDIA, "NVIDIA GeForce RTX 4050 Laptop GPU"));
        assert!(discrete(AMD, "AMD Radeon RX 6600M"));
        assert!(discrete(INTEL, "Intel(R) Arc(TM) B580 Graphics"));
        assert!(!discrete(AMD, "AMD Radeon(TM) 680M"));
        assert!(!discrete(AMD, "AMD Radeon RX Vega 10 Graphics"));
        assert!(!discrete(INTEL, "Intel(R) Arc(TM) 140V GPU (16GB)"));
        assert!(!discrete(INTEL, "Intel(R) UHD Graphics"));
    }

    #[test]
    fn programs_are_called_what_their_maker_calls_them() {
        let name = |exe, path, info| program(exe, path, Some(&info));
        assert_eq!(name("brave.exe", None, described("Brave Browser")), "Brave");
        assert_eq!(
            name("IDMan.exe", None, described("Internet Download Manager (IDM)")),
            "Internet Download Manager"
        );
        assert_eq!(
            name("acad.exe", None, described("AutoCAD Application")),
            "AutoCAD"
        );
        assert_eq!(
            name(
                "AdskAccessService.exe",
                None,
                described("Autodesk Desktop Agent")
            ),
            "Autodesk Desktop Agent"
        );
        assert_eq!(
            name("steamwebhelper.exe", None, described("Steam Client WebHelper")),
            "Steam"
        );
    }

    #[test]
    fn a_release_comes_from_the_folder_named_after_the_program() {
        let revit = described("Autodesk Revit");
        let inside = r"C:\Program Files\Autodesk\Revit 2027\Revit.exe";
        assert_eq!(program("Revit.exe", Some(inside), Some(&revit)), "Revit 2027");
        let elsewhere = r"D:\Backup 2027\Revit.exe";
        assert_eq!(program("Revit.exe", Some(elsewhere), Some(&revit)), "Revit");
    }

    #[test]
    fn a_file_without_a_usable_name_is_called_after_itself() {
        let sentence = described("This utility controls special keyboard functions like hotkeys");
        assert_eq!(program("Hotkeys.EXE", None, Some(&sentence)), "Hotkeys");
        assert_eq!(program("crashpad_handler.exe", None, None), "crashpad_handler");
        let product = VersionInfo {
            product: Some("Lenovo Hotkeys".to_owned()),
            ..sentence
        };
        assert_eq!(program("Hotkeys.exe", None, Some(&product)), "Lenovo Hotkeys");
    }

    #[cfg(windows)]
    #[test]
    fn publishers_lose_their_legal_form() {
        for (company, short) in [
            ("Microsoft Corporation", "Microsoft"),
            ("Autodesk, Inc.", "Autodesk"),
            ("Google LLC", "Google"),
            ("Realtek Semiconductor Corp.", "Realtek"),
            ("Contoso Co., Ltd.", "Contoso"),
            ("Valve", "Valve"),
            ("", ""),
        ] {
            assert_eq!(publisher(company), short, "{company}");
        }
    }
}
