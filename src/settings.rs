// What the user has chosen for the whole of Happy Mask.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::screens::Screen;
use crate::theme::{FIRST, Font, Made, Theme};

pub const ROUNDEST: f32 = 20.0;
pub const THICKEST: f32 = 4.0;
pub const GAPS: (f32, f32) = (2.0, 24.0);

// Corners, borders, gaps and font. Solid, glass and terminal each remember their own.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shape {
    pub round: f32,
    pub border: f32,
    pub gap: f32,
    pub font: Font,
    // How much it is glass and how frosted that is, from 0 to 1.
    #[serde(default)]
    pub glass: f32,
    #[serde(default)]
    pub frost: f32,
}

// The two ways to see Home.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum HomeView {
    Flat,
    Town,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub view: HomeView,
    // Bars sit on the outside, on the frames, with what they belong to starting under them. Otherwise they float inside.
    pub bars_outside: bool,
    pub theme: String,
    // Apps with a theme of their own.
    pub own_themes: BTreeMap<Screen, String>,
    pub made: Made,
    solid: Shape,
    glass: Shape,
    terminal: Shape,
    // What things were made of before a theme said so, for when a theme that doesn't is chosen.
    before: Option<(Made, Shape)>,
}

const FLAT: Shape = Shape { round: 0.0, border: 1.0, gap: 8.0, font: Font::Plain, glass: 0.0, frost: 0.0 };

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            view: HomeView::Flat,
            bars_outside: false,
            theme: FIRST.into(),
            own_themes: BTreeMap::new(),
            made: Made::Solid,
            solid: Shape { round: 12.0, ..FLAT },
            glass: Shape { round: 18.0, glass: 1.0, frost: 0.08, ..FLAT },
            terminal: Shape { border: 2.0, font: Font::Mono, ..FLAT },
            before: None,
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
            Made::Glass => self.glass,
            Made::Terminal => self.terminal,
        }
    }

    pub fn shape_mut(&mut self) -> &mut Shape {
        match self.made {
            Made::Solid => &mut self.solid,
            Made::Glass => &mut self.glass,
            Made::Terminal => &mut self.terminal,
        }
    }

    // The user's own choice stays, whatever theme comes next.
    pub fn make_of(&mut self, made: Made) {
        self.made = made;
        self.before = None;
    }

    pub fn wear_theme(&mut self, theme: &Theme) {
        self.theme = theme.id.clone();
        if let Some(says) = &theme.says {
            self.before.get_or_insert((self.made, self.glass));
            self.made = says.made;
            (self.glass.glass, self.glass.frost) = (says.glass(), says.frost());
        } else if let Some((made, glass)) = self.before.take() {
            (self.made, self.glass) = (made, glass);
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
        // From before glass.
        let old = r#"{"made":"Terminal","terminal":{"round":3.0,"border":2.0,"gap":8.0,"font":"Mono"}}"#;
        assert_eq!(serde_json::from_str::<Settings>(old).unwrap().shape().round, 3.0);
    }

    #[test]
    fn a_glass_theme_leaves_no_glass_behind() {
        let all = Theme::all(Path::new("no such folder"));
        let find = |id: &str| all.iter().find(|theme| theme.id == id).unwrap();
        let mut settings = Settings::default();
        for id in ["glass", "acrylic"] {
            settings.wear_theme(find(id));
            assert_eq!(settings.made, Made::Glass);
        }
        settings.wear_theme(find("nord"));
        assert_eq!(settings, Settings { theme: "nord".into(), ..Settings::default() });
        // Chosen by the user, it stays.
        settings.wear_theme(find("glass"));
        settings.make_of(Made::Glass);
        settings.wear_theme(find("nord"));
        assert_eq!(settings.made, Made::Glass);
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
