//! What the user chose, in `~/.config/bluezdualpair/settings.json`.

use crate::text::Language;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// `None` follows the system.
    pub language: Option<Language>,
    /// Backups to keep for each device. 0 keeps all of them.
    pub keep: usize,
    /// The partition of the Windows to use, when there is more than one.
    pub windows: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: None,
            keep: 10,
            windows: None,
        }
    }
}

impl Settings {
    /// A missing or broken file means the defaults.
    pub fn load() -> Self {
        file()
            .and_then(|path| fs::read(path).ok())
            .and_then(|content| serde_json::from_slice(&content).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> io::Result<()> {
        let path = file().ok_or_else(|| io::Error::other("there is no home folder"))?;
        fs::create_dir_all(path.parent().unwrap_or(&path))?;
        let temporary = path.with_extension("json.new");
        fs::write(&temporary, serde_json::to_vec_pretty(self)?)?;
        fs::rename(temporary, path)
    }

    pub fn language(&self) -> Language {
        self.language.unwrap_or_else(Language::of_the_system)
    }
}

fn file() -> Option<PathBuf> {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| Some(std::env::home_dir()?.join(".config")))?;
    Some(config.join("bluezdualpair/settings.json"))
}
