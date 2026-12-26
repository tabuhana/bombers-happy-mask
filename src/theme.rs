// Themes. Bombers' brain reads them, and this turns Omarchy's names for colours into the window's own parts, here and nowhere else.

use bombers_shared::Colour;
use gpui::{Background, Rgba, linear_color_stop, linear_gradient, rgb};

// What bars, frames, panels and keys are made of.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Made {
    #[default]
    Solid,
    // It shows what is behind it, bent or frosted. It is never plain see-through.
    Glass,
    // Flat, with a drawn border.
    Terminal,
}

impl Made {
    pub const ALL: [Made; 3] = [Made::Solid, Made::Glass, Made::Terminal];

    pub fn id(self) -> &'static str {
        match self {
            Made::Solid => "solid",
            Made::Glass => "glass",
            Made::Terminal => "terminal",
        }
    }

    pub fn of(id: &str) -> Option<Made> {
        Made::ALL.into_iter().find(|made| made.id() == id)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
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

colours!(
    // A terminal's: the sixteen every program knows by name, and what they are on.
    Lines {
        paper, ink, chosen,
        black, red, green, yellow, blue, magenta, cyan, white,
        bright_black, bright_red, bright_green, bright_yellow, bright_blue, bright_magenta, bright_cyan, bright_white,
    }
);

impl Lines {
    pub fn sixteen(&self) -> [Rgba; 16] {
        [
            self.black, self.red, self.green, self.yellow, self.blue, self.magenta, self.cyan, self.white,
            self.bright_black, self.bright_red, self.bright_green, self.bright_yellow, self.bright_blue, self.bright_magenta, self.bright_cyan, self.bright_white,
        ]
    }
}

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
    pub lines: Lines,
    pub round: f32,
    pub border: f32,
    pub gap: f32,
    // How much of a shadow things cast.
    pub casts: f32,
    // How much things are glass and how frosted that is, from 0 to 1.
    pub glass: f32,
    pub frost: f32,
    // As dark and as light as glass may get for its words to be read.
    pub reads: (f32, f32),
    pub scenery: Scenery,
    pub font: Font,
}

// What a scene stands on, and its sky at noon. Only a theme taken from a painting says so.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Scenery {
    pub ground: Option<Rgba>,
    pub sky: Option<Rgba>,
}

impl Worn {
    // Its paper, and what lies on that, lean to a colour. As far as they can while the words stay as easy to read as they need.
    pub fn leaning(self, to: Option<Rgba>) -> Worn {
        let Some(to) = to else { return self };
        let is = self.sheet;
        let lean = |from: Rgba, by: f32| Rgba { a: from.a, ..blend(from, to, by) };
        let soft_needs = contrast(is.soft, Rgba { a: 1.0, ..is.top }).min(3.4);
        let reads = |by: &f32| [is.top, is.end].into_iter().all(|paper| contrast(is.ink, lean(paper, *by)) >= 5.0 && contrast(is.soft, lean(paper, *by)) >= soft_needs);
        let by = (0..=14).rev().map(|step| step as f32 * 0.025).find(reads).unwrap_or(0.0);
        let sheet = Sheet {
            top: lean(is.top, by),
            end: lean(is.end, by),
            card: lean(is.card, by * 0.55),
            tint: lean(is.tint, by * 0.9),
            tint_on: lean(is.tint_on, by * 0.9),
            edge: lean(is.edge, by * 1.2),
            ..is
        };
        Worn { sheet, ..self }
    }

    pub fn toward(self, to: Worn, along: f32) -> Worn {
        let mix = |from: f32, to: f32| from + (to - from) * along;
        Worn {
            colours: self.colours.toward(to.colours, along),
            sheet: self.sheet.toward(to.sheet, along),
            lines: self.lines.toward(to.lines, along),
            round: mix(self.round, to.round),
            border: mix(self.border, to.border),
            gap: mix(self.gap, to.gap),
            casts: mix(self.casts, to.casts),
            glass: mix(self.glass, to.glass),
            frost: mix(self.frost, to.frost),
            reads: (mix(self.reads.0, to.reads.0), mix(self.reads.1, to.reads.1)),
            scenery: to.scenery,
            font: to.font,
        }
    }
}

// A theme's own colours, by Omarchy's names.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    is_light: bool,
    pub accent: Rgba,
    selection: Rgba,
    muted: Rgba,
    pub background: Rgba,
    pub lighter_background: Rgba,
    pub foreground: Rgba,
    dark_foreground: Rgba,
    bright_foreground: Rgba,
    pub red: Rgba,
    orange: Rgba,
    pub yellow: Rgba,
    pub green: Rgba,
    cyan: Rgba,
    pub blue: Rgba,
    pub magenta: Rgba,
    bright_red: Rgba,
    bright_yellow: Rgba,
    bright_green: Rgba,
    bright_cyan: Rgba,
    bright_blue: Rgba,
    bright_magenta: Rgba,
    pub scenery: Scenery,
}

// What a theme says things are made of. Only a few do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Says {
    pub made: Made,
    pub glass: f32,
    pub frost: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    pub id: String,
    pub name: String,
    pub palette: Palette,
    pub says: Option<Says>,
}

const LIT_GLASS: f32 = 0.14;

// The look Happy Mask came with. In it every app has a paper of its own.
pub const FIRST: &str = "happy-mask";

impl Theme {
    pub fn has_own_sheets(&self) -> bool {
        self.id == FIRST
    }

    // There is always one.
    pub fn all(known: &[bombers_shared::Theme]) -> Vec<Theme> {
        let mut all: Vec<Theme> = known.iter().map(Theme::of).collect();
        if all.is_empty() {
            all.push(Theme::first());
        }
        all
    }

    fn of(theme: &bombers_shared::Theme) -> Theme {
        let (is, of) = (&theme.palette, |colour: Colour| rgb(colour.0));
        Theme {
            id: theme.id.clone(),
            name: theme.name.clone(),
            palette: Palette {
                is_light: theme.is_light,
                accent: of(is.accent),
                selection: of(is.selection),
                muted: of(is.muted),
                background: of(is.background),
                lighter_background: of(is.lighter_background),
                foreground: of(is.foreground),
                dark_foreground: of(is.dark_foreground),
                bright_foreground: of(is.bright_foreground),
                red: of(is.red),
                orange: of(is.orange),
                yellow: of(is.yellow),
                green: of(is.green),
                cyan: of(is.cyan),
                blue: of(is.blue),
                magenta: of(is.magenta),
                bright_red: of(is.bright_red),
                bright_yellow: of(is.bright_yellow),
                bright_green: of(is.bright_green),
                bright_cyan: of(is.bright_cyan),
                bright_blue: of(is.bright_blue),
                bright_magenta: of(is.bright_magenta),
                scenery: Scenery { ground: is.ground.map(of), sky: is.sky.map(of) },
            },
            says: theme.made_of.as_ref().and_then(|says| {
                Some(Says { made: Made::of(&says.items)?, glass: says.glass as f32, frost: says.frost as f32 })
            }),
        }
    }

    // For when the brain has never been reached. It is the brain's own Happy Mask.
    pub fn first() -> Theme {
        Theme {
            id: FIRST.into(),
            name: "Happy Mask".into(),
            palette: Palette {
                is_light: false,
                accent: rgb(0xF2B36F),
                selection: rgb(0x423A4D),
                muted: rgb(0x5B5267),
                background: rgb(0x19171C),
                lighter_background: rgb(0x231F29),
                foreground: rgb(0xF4F0F7),
                dark_foreground: rgb(0xA39DAB),
                bright_foreground: rgb(0xF4F0F7),
                red: rgb(0xC8584F),
                orange: rgb(0xE08F5C),
                yellow: rgb(0xF2BE57),
                green: rgb(0x9FCB8C),
                cyan: rgb(0x8CC7C4),
                blue: rgb(0x93B6DC),
                magenta: rgb(0xB9A3DD),
                bright_red: rgb(0xC8584F),
                bright_yellow: rgb(0xF2BE57),
                bright_green: rgb(0x9FCB8C),
                bright_cyan: rgb(0x8CC7C4),
                bright_blue: rgb(0x93B6DC),
                bright_magenta: rgb(0xB9A3DD),
                scenery: Scenery::default(),
            },
            says: None,
        }
    }
}

impl Palette {
    // As dark and as light as glass may get, so that words can be read on it, and on a lit key on it.
    pub fn reads(&self) -> (f32, f32) {
        let ink = self.foreground;
        let greys = (0..=200).map(|step| grey(step as f32 / 200.0));
        let mut fits = greys.filter(|grey| contrast(ink, *grey) >= 4.7 && contrast(ink, blend(*grey, ink, LIT_GLASS)) >= 4.7);
        if light(ink) > light(self.background) {
            (0.0, fits.next_back().map_or(0.0, light))
        } else {
            (fits.next().map_or(1.0, light), 1.0)
        }
    }

    // The glass its words are hardest to read on.
    fn hardest(&self) -> Rgba {
        let (darkest, lightest) = self.reads();
        let shade = |light: f32| if light <= 0.0031308 { light * 12.92 } else { 1.055 * light.powf(1.0 / 2.4) - 0.055 };
        grey(shade(if darkest > 0.0 { darkest } else { lightest }))
    }

    pub fn colours(&self, made: Made) -> Colours {
        let flat = made == Made::Terminal;
        let item = if flat { self.background } else { apart(self.lighter_background, self.background, self.foreground, 1.1) };
        let on = self.lit(item);
        let hover = blend(item, on, 0.55);
        let accent = apart(self.accent, item, self.foreground, 2.6);
        let colours = Colours {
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
            accent,
            accent_lit: if self.is_light { blend(accent, rgb(0x000000), 0.14) } else { blend(accent, rgb(0xFFFFFF), 0.22) },
            danger: self.red,
            marker: faint(self.accent, 0.3),
            grip: faint(blend(self.accent, rgb(0xFFFFFF), 0.8), 0.85),
            selected: faint(self.accent, 0.4),
        };
        if made != Made::Glass {
            return colours;
        }
        // A key is a lighter patch of the glass it is on.
        Colours {
            ink_soft: apart(self.dark_foreground, self.hardest(), self.foreground, 4.5),
            hover: faint(self.foreground, 0.08),
            on: faint(self.foreground, LIT_GLASS),
            well: faint(self.foreground, 0.07),
            edge_in_use: faint(self.accent, 0.8),
            ..colours
        }
    }

    pub fn sheet(&self, made: Made) -> Sheet {
        let paper = self.background;
        let tint = blend(paper, self.foreground, 0.07);
        let tint_on = apart(self.lit(paper), tint, self.foreground, 1.15);
        let [red, orange, yellow, green, blue, magenta] = self.hues();
        let card = match made {
            Made::Terminal => paper,
            _ if self.is_light => blend(paper, rgb(0xFFFFFF), 0.6),
            _ => blend(paper, apart(self.lighter_background, paper, self.foreground, 1.1), 0.6),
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

    // The theme's own, as its terminal has them.
    pub fn lines(&self) -> Lines {
        Lines {
            paper: self.background,
            ink: self.foreground,
            chosen: self.lit(self.background),
            black: self.lighter_background,
            red: self.red,
            green: self.green,
            yellow: self.yellow,
            blue: self.blue,
            magenta: self.magenta,
            cyan: self.cyan,
            white: self.foreground,
            bright_black: self.muted,
            bright_red: self.bright_red,
            bright_green: self.bright_green,
            bright_yellow: self.bright_yellow,
            bright_blue: self.bright_blue,
            bright_magenta: self.bright_magenta,
            bright_cyan: self.bright_cyan,
            bright_white: self.bright_foreground,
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

pub fn blend(from: Rgba, to: Rgba, along: f32) -> Rgba {
    let mix = |from: f32, to: f32| from + (to - from) * along;
    Rgba { r: mix(from.r, to.r), g: mix(from.g, to.g), b: mix(from.b, to.b), a: mix(from.a, to.a) }
}

pub fn faint(colour: Rgba, shows: f32) -> Rgba {
    Rgba { a: colour.a * shows, ..colour }
}

// How light a colour is to the eye, from 0 to 1.
pub fn light(colour: Rgba) -> f32 {
    let part = |part: f32| if part <= 0.04045 { part / 12.92 } else { ((part + 0.055) / 1.055).powf(2.4) };
    0.2126 * part(colour.r) + 0.7152 * part(colour.g) + 0.0722 * part(colour.b)
}

fn grey(light: f32) -> Rgba {
    Rgba { r: light, g: light, b: light, a: 1.0 }
}

// How far apart two colours are to the eye, as the web's rules for readable text count it: 1 is the same, 21 black on white.
pub fn contrast(a: Rgba, b: Rgba) -> f32 {
    let (a, b) = (light(a), light(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

// The colour, moved as little as it takes to be that far from what it is on.
fn apart(colour: Rgba, on: Rgba, toward: Rgba, least: f32) -> Rgba {
    (0..=20).map(|step| blend(colour, toward, step as f32 / 20.0)).find(|colour| contrast(*colour, on) >= least).unwrap_or(toward)
}

// The colour, or as near to it as can be read there.
pub fn readable(colour: Rgba, on: Rgba, least: f32) -> Rgba {
    apart(colour, on, ink_on(on), least)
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

// What can't be read well enough in a theme, or told apart, for the self-check to go through every theme there is.
pub fn too_faint(theme: &Theme) -> Vec<String> {
    let mut faint = Vec::new();
    for made in Made::ALL {
        let (window, app) = (theme.palette.colours(made), theme.palette.sheet(made));
        let mut told = |what: &str, ink: Rgba, on: Rgba, least: f32| {
            let is = contrast(ink, on);
            if is < least {
                faint.push(format!("{} {made:?}, {what}: {is:.2}", theme.id));
            }
        };
        // On glass its keys are a lighter patch of the glass, which is itself as hard to read on as it can get.
        let bar = if made == Made::Glass { theme.palette.hardest() } else { window.item };
        let over = |colour: Rgba| blend(bar, Rgba { a: 1.0, ..colour }, colour.a);
        for (what, on) in [("a bar", bar), ("a key under the mouse", over(window.hover)), ("a lit key", over(window.on)), ("a well", over(window.well))] {
            told(what, window.ink, on, 4.5);
        }
        told("what is said softly", window.ink_soft, bar, 4.5);
        told("a lit key on its bar", over(window.on), bar, 1.1);
        told("a key under the mouse on its bar", over(window.hover), bar, 1.04);
        told("the accent's own words", ink_on(window.accent), window.accent, 4.5);
        if made != Made::Glass {
            told("the accent on a bar", window.accent, window.item, 2.6);
        }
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
    faint
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_look_it_came_with_can_be_read() {
        assert_eq!(too_faint(&Theme::first()), Vec::<String>::new());
    }

    #[test]
    fn without_any_themes_there_is_still_one() {
        assert_eq!(Theme::all(&[]), [Theme::first()]);
    }
}
