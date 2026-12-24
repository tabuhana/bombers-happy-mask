// What the user has chosen, as the window needs it. Bombers' brain keeps it.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use bombers_shared::Chosen;
use serde::{Deserialize, Serialize};

use crate::screens::Screen;
use crate::theme::{FIRST, Font, Made};

// In the brain's own numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub corners: f32,
    pub border: f32,
    pub gaps: f32,
    // How much it is glass and how frosted that is, from 0 to 100.
    pub glass: f32,
    pub frost: f32,
    pub font: Font,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    // Bars sit on the outside, on the frames, with what they belong to starting under them. Otherwise they float inside.
    pub bars_outside: bool,
    pub theme: String,
    // Apps with a theme of their own.
    pub own_themes: BTreeMap<Screen, String>,
    pub made: Made,
    pub shape: Shape,
}

impl Shape {
    pub fn number(&mut self, id: &str) -> Option<&mut f32> {
        match id {
            "corners" => Some(&mut self.corners),
            "border" => Some(&mut self.border),
            "gaps" => Some(&mut self.gaps),
            "glass" => Some(&mut self.glass),
            "frost" => Some(&mut self.frost),
            _ => None,
        }
    }
}

impl Settings {
    // Without a word from the brain, ever, it is the look Happy Mask came with.
    pub fn of(chosen: &Chosen) -> Settings {
        let mut shape = Shape { corners: 12.0, border: 1.0, gaps: 8.0, glass: 100.0, frost: 8.0, font: Font::Plain };
        for id in ["corners", "border", "gaps", "glass", "frost"] {
            if let (Some(number), Some(is)) = (shape.number(id), chosen.number(id)) {
                *number = is as f32;
            }
        }
        if chosen.word("font") == Some("mono") {
            shape.font = Font::Mono;
        }
        let own = chosen.themes.iter().filter_map(|(app, theme)| Some((Screen::of(app)?, theme.clone())));
        Settings {
            bars_outside: chosen.word("bars") == Some("outside"),
            theme: chosen.word("theme").unwrap_or(FIRST).into(),
            own_themes: own.collect(),
            made: chosen.word("items").and_then(Made::of).unwrap_or_default(),
            shape,
        }
    }
}

// The two ways to see Home. The 3D one is still being tried, so the brain doesn't have it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum HomeView {
    #[default]
    Flat,
    Town,
}

fn view() -> PathBuf {
    crate::saves().join("view.json")
}

impl HomeView {
    pub fn load() -> HomeView {
        std::fs::read(view()).ok().and_then(|saved| serde_json::from_slice(&saved).ok()).unwrap_or_default()
    }

    pub fn save(self) {
        if let Err(error) = write(&view(), &self) {
            eprintln!("the way Home is seen could not be saved: {error}");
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_brain_says_is_what_is_worn() {
        let chosen = r#"{"values":{"theme":"nord","items":"terminal","corners":3,"border":1.5,"font":"mono","bars":"outside"},
            "themes":{"food":"white","an-app-from-later":"nord"},"keys":{},"troubles":[]}"#;
        let settings = Settings::of(&serde_json::from_str(chosen).unwrap());
        assert_eq!((settings.theme.as_str(), settings.made, settings.bars_outside), ("nord", Made::Terminal, true));
        assert_eq!((settings.shape.corners, settings.shape.border, settings.shape.font), (3.0, 1.5, Font::Mono));
        assert_eq!(settings.shape.gaps, 8.0);
        assert_eq!(settings.own_themes, BTreeMap::from([(Screen::Food, "white".into())]));
    }
}
