// What was chosen before Bombers' brain kept it, in `settings.json`. It is handed over once, and the file is kept beside the rest.

use std::collections::BTreeMap;
use std::path::PathBuf;

use bombers_shared::{Bring, Value};
use serde::Deserialize;

use crate::screens::Screen;
use crate::settings::HomeView;
use crate::theme::{FIRST, Font, Made};

#[derive(Clone, Deserialize)]
struct Shape {
    round: f64,
    border: f64,
    gap: f64,
    font: Font,
    #[serde(default)]
    glass: f64,
    #[serde(default)]
    frost: f64,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Old {
    view: HomeView,
    bars_outside: bool,
    theme: Option<String>,
    own_themes: BTreeMap<Screen, String>,
    made: Made,
    solid: Option<Shape>,
    glass: Option<Shape>,
    terminal: Option<Shape>,
    before: Option<(Made, Shape)>,
}

type Values = BTreeMap<String, Value>;

fn file() -> PathBuf {
    crate::saves().join("settings.json")
}

fn word(word: &str) -> Value {
    Value::Word(word.into())
}

fn glassy(shape: &Shape) -> Values {
    let part = |part: f64| Value::Number((part * 100.0).round());
    BTreeMap::from([("glass".into(), part(shape.glass)), ("frost".into(), part(shape.frost))])
}

impl Shape {
    fn values(&self) -> Values {
        let font = if self.font == Font::Mono { "mono" } else { "plain" };
        let numbers = [("corners", self.round), ("border", self.border), ("gaps", self.gap)];
        let numbers = numbers.map(|(id, number)| (id.to_owned(), Value::Number(number)));
        numbers.into_iter().chain([("font".into(), word(font))]).collect()
    }
}

impl Old {
    fn bring(self) -> Bring {
        let bars = if self.bars_outside { "outside" } else { "inside" };
        let values = [("bars", word(bars)), ("theme", word(self.theme.as_deref().unwrap_or(FIRST))), ("items", word(self.made.id()))];
        let mut made_of = BTreeMap::new();
        for (made, shape) in [(Made::Solid, &self.solid), (Made::Glass, &self.glass), (Made::Terminal, &self.terminal)] {
            if let Some(shape) = shape {
                let mut values = shape.values();
                if made == Made::Glass {
                    values.extend(glassy(shape));
                }
                made_of.insert(made.id().to_owned(), values);
            }
        }
        Bring {
            values: values.map(|(id, value)| (id.to_owned(), value)).into(),
            made_of,
            themes: self.own_themes.iter().map(|(screen, theme)| (screen.id().to_owned(), theme.clone())).collect(),
            before: self.before.map(|(made, shape)| {
                let mut before = glassy(&shape);
                before.insert("items".into(), word(made.id()));
                before
            }),
        }
    }
}

fn read() -> Option<Old> {
    let saved = std::fs::read(file()).ok()?;
    serde_json::from_slice(&saved).inspect_err(|error| eprintln!("the settings from before could not be read: {error}")).ok()
}

pub fn settings() -> Option<Bring> {
    read().map(Old::bring)
}

// The brain has them now. How Home is seen isn't one of its settings.
pub fn is_moved() {
    if let Some(old) = read() {
        old.view.save();
    }
    if let Err(error) = std::fs::rename(file(), file().with_file_name("settings-before-bombers.json")) {
        eprintln!("the settings from before stay where they are: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_that_was_chosen_comes_along() {
        let old = r#"{"bars_outside":true,"theme":"glass","own_themes":{"Food":"white"},"made":"Glass",
            "solid":{"round":3.0,"border":1.5,"gap":9.0,"font":"Mono"},
            "glass":{"round":18.0,"border":1.0,"gap":8.0,"font":"Plain","glass":1.0,"frost":0.07},
            "before":["Terminal",{"round":18.0,"border":1.0,"gap":8.0,"font":"Plain","glass":0.29,"frost":0.08}]}"#;
        let bring = serde_json::from_str::<Old>(old).unwrap().bring();
        assert_eq!(bring.values["bars"], word("outside"));
        assert_eq!((&bring.values["theme"], &bring.values["items"]), (&word("glass"), &word("glass")));
        assert_eq!(bring.themes["food"], "white");
        let solid = &bring.made_of["solid"];
        assert_eq!((&solid["corners"], &solid["border"], &solid["font"]), (&Value::Number(3.0), &Value::Number(1.5), &word("mono")));
        assert!(!solid.contains_key("glass") && !bring.made_of.contains_key("terminal"));
        assert_eq!(bring.made_of["glass"]["frost"], Value::Number(7.0));
        let before = bring.before.unwrap();
        assert_eq!((&before["items"], &before["glass"]), (&word("terminal"), &Value::Number(29.0)));
    }

    #[test]
    fn a_file_from_before_glass_can_be_brought_too() {
        let old = r#"{"bars_outside":false,"theme":"jade-horse","own_themes":{},"made":"Solid",
            "terminal":{"round":0.0,"border":2.0,"gap":8.0,"font":"Mono"}}"#;
        let bring = serde_json::from_str::<Old>(old).unwrap().bring();
        assert_eq!(bring.values["theme"], word("jade-horse"));
        assert!(bring.before.is_none() && !bring.made_of.contains_key("glass"));
    }
}
