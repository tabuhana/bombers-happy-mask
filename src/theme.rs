// Themes. One is a folder with a `colors.toml`, read just as Omarchy writes it. Its names are turned into the window's own
// parts here, and nowhere else. Nothing in a theme's folder is ever run.

use std::collections::HashMap;
use std::path::Path;

use gpui::{Background, Rgba, linear_color_stop, linear_gradient, rgb};
use serde::{Deserialize, Serialize};

// What bars, frames, panels and keys are made of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Made {
    #[default]
    Solid,
    // Flat, with a drawn border.
    Terminal,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Font {
    #[default]
    Plain,
    Mono,
}

macro_rules! colours {
    ($(#[$note:meta])* $name:ident { $($part:ident),* $(,)? }) => {
        $(#[$note])*
        #[derive(Clone, Copy, Debug, PartialEq)]
        pub struct $name { $(pub $part: Rgba),* }

        impl $name {
            pub fn toward(self, to: $name, along: f32) -> $name {
                $name { $($part: blend(self.$part, to.$part, along)),* }
            }
        }
    };
}

colours!(
    // The window's own: bars, frames, panels and keys.
    Colours {
        plate, item, item_in_use, ink, ink_soft, hover, on, well, edge, edge_in_use, accent, accent_lit, danger, marker, grip, selected,
    }
);

colours!(
    // What an app is drawn on and with. The paper goes from one colour to another, or stays the same.
    Sheet { top, end, ink, soft, edge, card, tint, tint_on, mark, red, orange, yellow, green, blue, magenta }
);

impl Sheet {
    pub fn paper(&self) -> Background {
        if self.top == self.end {
            return self.top.into();
        }
        linear_gradient(165.0, linear_color_stop(self.top, 0.0), linear_color_stop(self.end, 1.0))
    }
}

// Everything that is drawn is drawn wearing this.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Worn {
    pub colours: Colours,
    pub sheet: Sheet,
    pub round: f32,
    pub border: f32,
    pub gap: f32,
    // How much of a shadow things cast.
    pub casts: f32,
    pub font: Font,
}

impl Worn {
    pub fn toward(self, to: Worn, along: f32) -> Worn {
        let mix = |from: f32, to: f32| from + (to - from) * along;
        Worn {
            colours: self.colours.toward(to.colours, along),
            sheet: self.sheet.toward(to.sheet, along),
            round: mix(self.round, to.round),
            border: mix(self.border, to.border),
            gap: mix(self.gap, to.gap),
            casts: mix(self.casts, to.casts),
            font: to.font,
        }
    }
}

// A theme's own colours, by Omarchy's names.
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    is_light: bool,
    pub accent: Rgba,
    selection: Rgba,
    muted: Rgba,
    pub background: Rgba,
    pub lighter_background: Rgba,
    pub foreground: Rgba,
    dark_foreground: Rgba,
    pub red: Rgba,
    orange: Rgba,
    pub yellow: Rgba,
    pub green: Rgba,
    pub blue: Rgba,
    pub magenta: Rgba,
}

pub struct Theme {
    pub id: String,
    pub palette: Palette,
}

// The look Happy Mask came with. In it every app has a paper of its own.
pub const FIRST: &str = "happy-mask";

macro_rules! built_in {
    ($($id:literal),* $(,)?) => {
        const BUILT_IN: &[(&str, &str)] = &[$(($id, include_str!(concat!("../themes/", $id, "/colors.toml")))),*];
    };
}

built_in!(
    "happy-mask", "afterglow", "anduril-bluechip", "catppuccin", "catppuccin-latte", "ethereal", "everforest", "flexoki-light", "gruvbox",
    "hackerman", "jade-horse", "kanagawa", "last-horizon", "lumon", "lupine", "matte-black", "miasma", "nord", "ristretto", "rose-pine",
    "solitude", "starship", "tokyo-night", "vantablack", "white",
);

impl Theme {
    pub fn has_own_sheets(&self) -> bool {
        self.id == FIRST
    }

    // "tokyo-night" is Tokyo Night.
    pub fn name(&self) -> String {
        let word = |word: &str| {
            let mut letters = word.chars();
            letters.next().map(|first| first.to_uppercase().chain(letters).collect::<String>()).unwrap_or_default()
        };
        self.id.split(['-', '_']).map(word).collect::<Vec<_>>().join(" ")
    }

    // The built-in ones, then those the user put in the folder. One of the same name takes the built-in one's place.
    pub fn all(folder: &Path) -> Vec<Theme> {
        let mut all: Vec<Theme> = Vec::new();
        let mut add = |id: &str, palette: anyhow::Result<Palette>| match palette {
            Ok(palette) => {
                let theme = Theme { id: id.into(), palette };
                match all.iter_mut().find(|known| known.id == id) {
                    Some(known) => *known = theme,
                    None => all.push(theme),
                }
            }
            Err(error) => eprintln!("the theme {id} could not be read: {error}"),
        };
        for (id, text) in BUILT_IN {
            add(id, Palette::read(text));
        }
        let folders = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path());
        let mut folders: Vec<_> = folders.filter(|path| path.is_dir()).collect();
        folders.sort();
        for folder in folders {
            let id = folder.file_name().unwrap_or_default().to_string_lossy();
            if let Ok(text) = std::fs::read_to_string(folder.join("colors.toml")) {
                add(&id, Palette::read(&text));
            } else if let Ok(text) = std::fs::read_to_string(folder.join("alacritty.toml")) {
                add(&id, Palette::read_alacritty(&text));
            }
        }
        all
    }
}

impl Palette {
    fn read(text: &str) -> anyhow::Result<Palette> {
        let file: toml::Table = toml::from_str(text)?;
        let words = file.into_iter().filter_map(|(name, value)| Some((name, value.as_str()?.to_owned())));
        Palette::from_names(&words.collect())
    }

    // Themes from before Omarchy 4 can have only the colours of one terminal.
    fn read_alacritty(text: &str) -> anyhow::Result<Palette> {
        const NAMES: [&str; 8] = ["black", "red", "green", "yellow", "blue", "magenta", "cyan", "white"];
        let file: toml::Table = toml::from_str(text)?;
        let colours = file.get("colors");
        let said = |group: &str, name: &str| Some(colours?.get(group)?.get(name)?.as_str()?.to_owned());
        let mut names = HashMap::new();
        for (nth, name) in NAMES.into_iter().enumerate() {
            let normal = said("normal", name);
            names.insert(format!("color{}", nth + 8), said("bright", name).or_else(|| normal.clone()));
            names.insert(format!("color{nth}"), normal);
        }
        names.insert("background".into(), said("primary", "background"));
        names.insert("foreground".into(), said("primary", "foreground"));
        names.insert("selection".into(), said("selection", "background"));
        Palette::from_names(&names.into_iter().filter_map(|(name, colour)| Some((name, colour?))).collect())
    }

    // What is left out comes from the same places Omarchy takes it from.
    fn from_names(names: &HashMap<String, String>) -> anyhow::Result<Palette> {
        let said = |wanted: &[&str]| wanted.iter().find_map(|name| names.get(*name).and_then(|colour| colour_of(colour)));
        let needed = |wanted: &[&str]| said(wanted).ok_or_else(|| anyhow::anyhow!("it has no {}", wanted[0]));
        let background = needed(&["background", "bg", "color0"])?;
        let foreground = needed(&["foreground", "fg", "color7"])?;
        let dark_foreground = said(&["dark_foreground", "dark_fg", "color8"]).unwrap_or(foreground);
        let blue = said(&["blue", "color4"]);
        let accent = said(&["accent"]).or(blue).unwrap_or(foreground);
        let yellow = said(&["yellow", "color3"]).unwrap_or(accent);
        let mode = names.get("mode").or_else(|| names.get("theme_type"));
        Ok(Palette {
            is_light: mode.map_or(background.r + background.g + background.b > 1.5, |mode| mode == "light"),
            accent,
            selection: said(&["selection", "selection_background", "color8", "color0"]).unwrap_or(background),
            muted: said(&["muted", "color8"]).unwrap_or(dark_foreground),
            background,
            lighter_background: said(&["lighter_background", "lighter_bg", "color0"]).unwrap_or(background),
            foreground,
            dark_foreground,
            red: said(&["red", "color1"]).unwrap_or(accent),
            orange: said(&["orange"]).unwrap_or(yellow),
            yellow,
            green: said(&["green", "color2"]).unwrap_or(accent),
            blue: blue.unwrap_or(accent),
            magenta: said(&["magenta", "color5", "purple"]).unwrap_or(accent),
        })
    }

    pub fn colours(&self, made: Made) -> Colours {
        let flat = made == Made::Terminal;
        let item = if flat { self.background } else { apart(self.lighter_background, self.background, self.foreground, 1.1) };
        let on = self.lit(item);
        let hover = blend(item, on, 0.55);
        Colours {
            plate: self.background,
            item,
            item_in_use: if flat { item } else { hover },
            ink: self.foreground,
            ink_soft: apart(self.dark_foreground, item, self.foreground, 4.5),
            hover,
            on,
            well: blend(item, on, 0.42),
            edge: if flat { apart(self.muted, item, self.foreground, 1.7) } else { faint(self.foreground, 0.16) },
            edge_in_use: if flat { self.accent } else { faint(self.accent, 0.42) },
            accent: self.accent,
            accent_lit: if self.is_light { blend(self.accent, rgb(0x000000), 0.14) } else { blend(self.accent, rgb(0xFFFFFF), 0.22) },
            danger: self.red,
            marker: faint(self.accent, 0.3),
            grip: faint(blend(self.accent, rgb(0xFFFFFF), 0.8), 0.85),
            selected: faint(self.accent, 0.4),
        }
    }

    pub fn sheet(&self, made: Made) -> Sheet {
        let paper = self.background;
        let tint = blend(paper, self.foreground, 0.07);
        let tint_on = apart(self.lit(paper), tint, self.foreground, 1.15);
        let [red, orange, yellow, green, blue, magenta] = self.hues();
        let card = match made {
            Made::Terminal => paper,
            Made::Solid if self.is_light => blend(paper, rgb(0xFFFFFF), 0.6),
            Made::Solid => blend(paper, apart(self.lighter_background, paper, self.foreground, 1.1), 0.6),
        };
        let soft = [paper, card, tint].into_iter().fold(self.dark_foreground, |soft, on| apart(soft, on, self.foreground, 4.5));
        Sheet {
            top: paper,
            end: paper,
            ink: self.foreground,
            soft: apart(soft, tint_on, self.foreground, 3.0),
            edge: blend(paper, self.foreground, 0.18),
            card,
            tint,
            tint_on,
            mark: self.accent,
            red,
            orange,
            yellow,
            green,
            blue,
            magenta,
        }
    }

    // A theme that is all greys has them from light to dark, so what an app says with colour can still be told apart.
    fn hues(&self) -> [Rgba; 6] {
        let hues = [self.red, self.orange, self.yellow, self.green, self.blue, self.magenta];
        let is_grey = |c: &Rgba| c.r.max(c.g).max(c.b) - c.r.min(c.g).min(c.b) < 0.06;
        if !hues.iter().all(is_grey) {
            return hues;
        }
        [0.95, 0.35, 0.2, 0.4, 0.6, 0.78].map(|along| blend(self.background, self.foreground, along))
    }

    // What is chosen: the theme's own colour for it, if it shows there and can be written on.
    fn lit(&self, on: Rgba) -> Rgba {
        let shows = contrast(self.selection, on) >= 1.15 && contrast(self.foreground, self.selection) >= 4.5;
        if shows { self.selection } else { blend(on, self.foreground, 0.16) }
    }
}

fn colour_of(word: &str) -> Option<Rgba> {
    let digits = word.trim().trim_start_matches('#').trim_start_matches("0x");
    // Eight digits have how see-through it is at the end, which only their glassy windows use.
    let digits = digits.get(..6).filter(|_| matches!(digits.len(), 6 | 8))?;
    u32::from_str_radix(digits, 16).ok().map(rgb)
}

pub fn blend(from: Rgba, to: Rgba, along: f32) -> Rgba {
    let mix = |from: f32, to: f32| from + (to - from) * along;
    Rgba { r: mix(from.r, to.r), g: mix(from.g, to.g), b: mix(from.b, to.b), a: mix(from.a, to.a) }
}

pub fn faint(colour: Rgba, shows: f32) -> Rgba {
    Rgba { a: colour.a * shows, ..colour }
}

// How far apart two colours are to the eye, as the web's rules for readable text count it: 1 is the same, 21 black on white.
fn contrast(a: Rgba, b: Rgba) -> f32 {
    let light = |colour: Rgba| {
        let part = |part: f32| if part <= 0.04045 { part / 12.92 } else { ((part + 0.055) / 1.055).powf(2.4) };
        0.2126 * part(colour.r) + 0.7152 * part(colour.g) + 0.0722 * part(colour.b)
    };
    let (a, b) = (light(a), light(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

// The colour, moved as little as it takes to be that far from what it is on.
fn apart(colour: Rgba, on: Rgba, toward: Rgba, least: f32) -> Rgba {
    (0..=20).map(|step| blend(colour, toward, step as f32 / 20.0)).find(|colour| contrast(*colour, on) >= least).unwrap_or(toward)
}

// What to write with on any colour.
pub fn ink_on(colour: Rgba) -> Rgba {
    let better = |dark: u32, light: u32| {
        let (dark, light) = (rgb(dark), rgb(light));
        if contrast(dark, colour) >= contrast(light, colour) { dark } else { light }
    };
    let soft = better(0x19171C, 0xFCFAFF);
    // On a middling colour only the real black or white is enough.
    if contrast(soft, colour) >= 4.5 { soft } else { better(0x000000, 0xFFFFFF) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_can_be_read_in_every_theme() {
        let all = Theme::all(Path::new("no such folder"));
        assert_eq!(all.len(), BUILT_IN.len());
        for theme in all {
            for made in [Made::Solid, Made::Terminal] {
                let (window, app) = (theme.palette.colours(made), theme.palette.sheet(made));
                let told = |what: &str, ink: Rgba, on: Rgba, least: f32| {
                    let is = contrast(ink, on);
                    assert!(is >= least, "{} {made:?}, {what}: {is:.2}", theme.id);
                };
                for (what, on) in [("a bar", window.item), ("a key under the mouse", window.hover), ("a lit key", window.on), ("a well", window.well)] {
                    told(what, window.ink, on, 4.5);
                }
                told("what is said softly", window.ink_soft, window.item, 4.5);
                told("a lit key on its bar", window.on, window.item, 1.1);
                told("a key under the mouse on its bar", window.hover, window.item, 1.04);
                told("the accent's own words", ink_on(window.accent), window.accent, 4.5);
                told("the accent on a bar", window.accent, window.item, 2.6);
                for (what, on) in [("paper", app.top), ("a card", app.card), ("a tint", app.tint)] {
                    told(what, app.ink, on, 4.5);
                    told(what, app.soft, on, 4.4);
                }
                told("what is chosen", app.ink, app.tint_on, 4.5);
                told("what is chosen from what isn't", app.tint_on, app.tint, 1.15);
                told("what is chosen, softly", app.soft, app.tint_on, 2.9);
                if made == Made::Terminal {
                    told("a border", window.edge, window.item, 1.7);
                }
            }
        }
    }

    #[test]
    fn older_themes_are_read_too() {
        let short = Palette::read("bg = '#101010'\nfg = \"#eeeeee\"\ncolor4 = \"#4488ff\"\ncolor3 = \"#ddaa33\"").unwrap();
        assert_eq!(short.accent, rgb(0x4488FF));
        assert_eq!(short.orange, rgb(0xDDAA33));
        assert!(!short.is_light);
        let terminal = "[colors.primary]\nbackground = \"0xfafafa\"\nforeground = '#222222'\n[colors]\nnormal.red = \"#cc0000\"\nnormal.blue = '#0055cc'";
        let terminal = Palette::read_alacritty(terminal).unwrap();
        assert_eq!((terminal.red, terminal.accent), (rgb(0xCC0000), rgb(0x0055CC)));
        assert!(terminal.is_light);
        assert!(Palette::read("accent = \"#ffffff\"").is_err());
    }

    #[test]
    fn a_theme_has_a_name_to_show() {
        let theme = Theme { id: "tokyo-night".into(), palette: Palette::read(BUILT_IN[0].1).unwrap() };
        assert_eq!(theme.name(), "Tokyo Night");
    }
}
