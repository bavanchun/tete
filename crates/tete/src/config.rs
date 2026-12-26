//! Settings on disk.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tete_app::Settings;
use tete_core::Lang;

const FILE: &str = "settings.json";

/// How the file looks. Unknown fields are ignored and missing ones are filled
/// in, so that older and newer versions can share it.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Stored {
    lang: Option<String>,
    still: bool,
    pins: Vec<String>,
}

pub struct Config {
    dir: PathBuf,
}

impl Config {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    /// A missing or broken file means default settings, never a refusal to start.
    pub fn load(&self) -> Settings {
        let stored: Stored = fs::read(self.dir.join(FILE))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        let lang = match stored.lang.as_deref() {
            Some("vi") => Lang::Vi,
            Some("en") => Lang::En,
            _ => system_language(),
        };
        Settings { lang, still: stored.still, pins: stored.pins }
    }

    /// Replaces the file in one step, so that a crash cannot leave half of it.
    pub fn save(&self, settings: &Settings) -> io::Result<()> {
        let stored = Stored {
            lang: Some(settings.lang.code().to_owned()),
            still: settings.still,
            pins: settings.pins.clone(),
        };
        fs::create_dir_all(&self.dir)?;
        let fresh = self.dir.join("settings.json.new");
        fs::write(&fresh, serde_json::to_vec_pretty(&stored)?)?;
        fs::rename(&fresh, self.dir.join(FILE))
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }
}

pub fn system_language() -> Lang {
    match sys_locale::get_locale() {
        Some(tag) if tag.to_ascii_lowercase().starts_with("vi") => Lang::Vi,
        _ => Lang::En,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of its own for each test, removed afterwards.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("tete-config-{name}-{}", std::process::id()));
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn settings_come_back_as_they_were() {
        let scratch = Scratch::new("round");
        let config = Config::new(scratch.0.join("new folder"));
        let settings = Settings { lang: Lang::Vi, still: true, pins: vec!["run:UniKey".to_owned()] };
        config.save(&settings).unwrap();
        config.save(&settings).unwrap();
        assert_eq!(config.load(), settings);
    }

    #[test]
    fn a_broken_file_is_not_the_end() {
        let scratch = Scratch::new("broken");
        fs::write(scratch.0.join(FILE), b"{ \"still\": tru").unwrap();
        assert_eq!(Config::new(scratch.0.clone()).load().pins, Vec::<String>::new());
        fs::write(scratch.0.join(FILE), b"{ \"still\": true, \"later\": 1 }").unwrap();
        assert!(Config::new(scratch.0.clone()).load().still);
    }
}
