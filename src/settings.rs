// What the user has chosen for the whole of Happy Mask.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::screens::Screen;
use crate::theme::{FIRST, Font, Made};

pub const ROUNDEST: f32 = 20.0;
pub const THICKEST: f32 = 4.0;
pub const GAPS: (f32, f32) = (2.0, 24.0);

// Corners, borders, gaps and font. Solid and terminal each remember their own.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shape {
    pub round: f32,
    pub border: f32,
    pub gap: f32,
    pub font: Font,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    // Bars sit on the outside, on the frames, with what they belong to starting under them. Otherwise they float inside.
    pub bars_outside: bool,
    pub theme: String,
    // Apps with a theme of their own.
    pub own_themes: BTreeMap<Screen, String>,
    pub made: Made,
    solid: Shape,
    terminal: Shape,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            bars_outside: false,
            theme: FIRST.into(),
            own_themes: BTreeMap::new(),
            made: Made::Solid,
            solid: Shape { round: 12.0, border: 1.0, gap: 8.0, font: Font::Plain },
            terminal: Shape { round: 0.0, border: 2.0, gap: 8.0, font: Font::Mono },
        }
    }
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

    pub fn save(&self) {
        if let Err(error) = write(&file(), self) {
            eprintln!("the settings could not be saved: {error}");
        }
    }

    pub fn shape(&self) -> Shape {
        match self.made {
            Made::Solid => self.solid,
            Made::Terminal => self.terminal,
        }
    }

    pub fn shape_mut(&mut self) -> &mut Shape {
        match self.made {
            Made::Solid => &mut self.solid,
            Made::Terminal => &mut self.terminal,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_from_before_themes_still_open() {
        let old: Settings = serde_json::from_str(r#"{"bars_outside":true}"#).unwrap();
        assert_eq!(old, Settings { bars_outside: true, ..Settings::default() });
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
