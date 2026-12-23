// What the user has chosen for the whole of Happy Mask.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    // Bars sit on the outside, on the frames, with what they belong to starting under them. Otherwise they float inside.
    pub bars_outside: bool,
}

fn file() -> PathBuf {
    crate::saves().join("settings.json")
}

impl Settings {
    pub fn load() -> Settings {
        let Ok(saved) = std::fs::read(file()) else { return Settings::default() };
        serde_json::from_slice(&saved).unwrap_or_else(|error| {
            eprintln!("the settings could not be read: {error}");
            Settings::default()
        })
    }

    pub fn save(self) {
        if let Err(error) = write(&file(), &self) {
            eprintln!("the settings could not be saved: {error}");
        }
    }
}

// Written beside it first, so a crash halfway never leaves half a file.
pub fn write(file: &Path, what: &impl Serialize) -> anyhow::Result<()> {
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let beside = file.with_extension("new");
    std::fs::write(&beside, serde_json::to_vec_pretty(what)?)?;
    Ok(std::fs::rename(beside, file)?)
}
