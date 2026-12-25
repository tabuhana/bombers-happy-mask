// Draws what is on a terminal's screen, every letter in a cell of its own.

use std::collections::HashMap;

use alacritty_terminal::Term;
use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::term::TermMode;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::color::Colors;
use alacritty_terminal::vte::ansi::{Color, CursorShape, NamedColor, Rgb};
use gpui::{
    App, BorderStyle, Bounds, Font, FontFeatures, FontStyle, FontWeight, PathBuilder, Pixels, Rgba, ShapedLine, SharedString, StrikethroughStyle, TextRun,
    UnderlineStyle, Window, black, fill, outline, point, px, size,
};

use super::signs::{self, Shape};
use crate::theme::{Lines, blend, contrast, readable};

const LETTERS: f32 = 14.0;
// A program's words stay as they are down to this, and closer to what is under them than that they are moved well clear of it.
const LEAST: f32 = 3.0;
const CLEAR: f32 = 4.5;

// How big a cell is. It is a whole number of the screen's dots each way, so lines drawn with letters meet.
#[derive(Clone, PartialEq)]
pub struct Cells {
    font: String,
    pub scale: f32,
    size: f32,
    pub wide: f32,
    pub high: f32,
    base: f32,
}

impl Cells {
    pub fn new(font: &str, scale: f32, window: &Window) -> Cells {
        let text = window.text_system();
        let id = text.resolve_font(&face(font, false, false));
        let dots = |n: f32| (n * scale).round().max(1.0) / scale;
        let one = text.advance(id, px(LETTERS), 'm').map_or(LETTERS * 0.58, |far| f32::from(far.width));
        Cells::as_wide_as(font, dots(one), window)
    }

    fn as_wide_as(font: &str, wide: f32, window: &Window) -> Cells {
        let (text, scale) = (window.text_system(), window.scale_factor());
        let id = text.resolve_font(&face(font, false, false));
        let dots = |n: f32| (n * scale).round().max(1.0) / scale;
        let one = text.advance(id, px(LETTERS), 'm').map_or(LETTERS * 0.58, |far| f32::from(far.width));
        let size = LETTERS * wide / one;
        let (up, down) = (f32::from(text.ascent(id, px(size))), f32::from(text.descent(id, px(size))).abs());
        Cells { font: font.into(), scale, size, wide, high: dots(up + down), base: dots(up) }
    }

    pub fn many(&self, w: f32, h: f32) -> (usize, usize) {
        ((w / self.wide).max(2.0) as usize, (h / self.high).max(1.0) as usize)
    }
}

fn face(family: &str, bold: bool, slanted: bool) -> Font {
    Font {
        family: SharedString::from(family.to_owned()),
        features: FontFeatures::disable_ligatures(),
        fallbacks: None,
        weight: if bold { FontWeight::BOLD } else { FontWeight::NORMAL },
        style: if slanted { FontStyle::Italic } else { FontStyle::Normal },
    }
}

struct Spot {
    column: usize,
    // Where it starts in the line's text.
    from: usize,
    ink: Rgba,
}

struct Patch {
    columns: std::ops::Range<usize>,
    colour: Rgba,
}

enum Under {
    Line { double: bool, wavy: bool },
    Through,
}

struct Row {
    y: f32,
    text: Option<ShapedLine>,
    spots: Vec<Spot>,
    signs: Vec<(usize, char, Rgba)>,
    grounds: Vec<Patch>,
    under: Vec<(Patch, Under)>,
}

struct Cursor {
    shape: CursorShape,
    column: usize,
    y: f32,
    wide: usize,
}

// One frame of it.
pub struct Sight {
    cells: Cells,
    rows: Vec<Row>,
    cursor: Option<Cursor>,
    ink: Rgba,
}

// A theme's colours, as programs name them.
pub fn named(lines: &Lines, nth: usize) -> Rgba {
    let sixteen = lines.sixteen();
    match nth {
        0..=15 => sixteen[nth],
        16..=255 => from(indexed(nth as u8)),
        257 => lines.paper,
        259..=266 => blend(sixteen[nth - 259], lines.paper, 0.34),
        268 => blend(lines.ink, lines.paper, 0.34),
        _ => lines.ink,
    }
}

// The ones every terminal has, past the first sixteen.
fn indexed(nth: u8) -> Rgb {
    if nth >= 232 {
        let grey = 8 + (nth - 232) * 10;
        return Rgb { r: grey, g: grey, b: grey };
    }
    let step = |part: u8| if part == 0 { 0 } else { 55 + part * 40 };
    let nth = nth - 16;
    Rgb { r: step(nth / 36), g: step(nth / 6 % 6), b: step(nth % 6) }
}

fn from(Rgb { r, g, b }: Rgb) -> Rgba {
    gpui::rgb(u32::from_be_bytes([0, r, g, b]))
}

// Lines, blocks and the signs made for prompts have to be the very colour they say, to go over into what is beside them.
fn is_drawing(letter: char) -> bool {
    signs::is_one(letter) || matches!(letter, '\u{E000}'..='\u{F8FF}' | '\u{F0000}'..='\u{10FFFF}')
}

struct Paint<'a> {
    lines: &'a Lines,
    // What a program has changed.
    changed: &'a Colors,
    read: HashMap<[u32; 2], Rgba>,
}

impl Paint<'_> {
    fn colour(&self, colour: Color, bold: bool) -> Rgba {
        let nth = match colour {
            Color::Spec(rgb) => return from(rgb),
            // Bold is brighter too.
            Color::Named(name) if bold && (name as usize) < 8 => name as usize + 8,
            Color::Named(name) => name as usize,
            Color::Indexed(nth) => nth.into(),
        };
        self.changed[nth].map_or_else(|| named(self.lines, nth), from)
    }

    fn read(&mut self, ink: Rgba, on: Rgba) -> Rgba {
        *self.read.entry([ink.into(), on.into()]).or_insert_with(|| if contrast(ink, on) < LEAST { readable(ink, on, CLEAR) } else { ink })
    }
}

pub struct Marks {
    // Lines it has still to move to where it is scrolled to.
    pub slips: f32,
    pub has_keys: bool,
}

pub fn look<T: EventListener>(term: &Term<T>, cells: &Cells, lines: &Lines, marks: Marks, window: &Window) -> Sight {
    let grid = term.grid();
    let scrolled = grid.display_offset() as f32 + marks.slips;
    let first = ((-scrolled).floor() as i32).max(-(grid.history_size() as i32));
    let last = ((-scrolled).ceil() as i32 + term.screen_lines() as i32 - 1).min(term.screen_lines() as i32 - 1);
    let y = |line: i32| (((line as f32 + scrolled) * cells.high) * cells.scale).round() / cells.scale;
    let chosen = term.selection.as_ref().and_then(|chosen| chosen.to_range(term));
    let mut paint = Paint { lines, changed: term.colors(), read: HashMap::new() };
    let paper = paint.colour(Color::Named(NamedColor::Background), false);

    let mut at = grid.cursor.point;
    if grid[at].flags.contains(Flags::WIDE_CHAR_SPACER) && at.column.0 > 0 {
        at.column -= 1;
    }
    let shape = match term.cursor_style().shape {
        _ if !term.mode().contains(TermMode::SHOW_CURSOR) => CursorShape::Hidden,
        CursorShape::Block if !marks.has_keys => CursorShape::HollowBlock,
        shape => shape,
    };
    let is_over = |point: Point| point == at && shape == CursorShape::Block;
    let cursor_ink = paint.changed[NamedColor::Cursor].map_or(lines.ink, from);

    let rows = (first..=last).map(|line| {
        let (mut text, mut runs) = (String::new(), Vec::<TextRun>::new());
        let mut row = Row { y: y(line), text: None, spots: Vec::new(), signs: Vec::new(), grounds: Vec::new(), under: Vec::new() };
        let mut kind = None;
        for column in 0..term.columns() {
            let point = Point::new(Line(line), Column(column));
            let cell = &grid[point];
            if cell.flags.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER) {
                continue;
            }
            let columns = column..column + if cell.flags.contains(Flags::WIDE_CHAR) { 2 } else { 1 };
            let bold = cell.flags.contains(Flags::BOLD);
            let (mut ink, mut ground) = (paint.colour(cell.fg, bold), paint.colour(cell.bg, false));
            if cell.flags.contains(Flags::INVERSE) {
                (ink, ground) = (ground, ink);
            }
            if chosen.is_some_and(|chosen| chosen.contains(point)) {
                ground = lines.chosen;
            }
            let is_spec = matches!(cell.fg, Color::Spec(_)) && matches!(cell.bg, Color::Spec(_));
            if is_over(point) {
                (ink, ground) = (paper, cursor_ink);
            } else if !is_drawing(cell.c) && !is_spec && cell.c != ' ' {
                ink = paint.read(ink, ground);
            }
            if cell.flags.contains(Flags::DIM) {
                ink = blend(ink, ground, 0.34);
            }
            if ground != paper {
                match row.grounds.last_mut() {
                    Some(last) if last.colour == ground && last.columns.end == column => last.columns.end = columns.end,
                    _ => row.grounds.push(Patch { columns: columns.clone(), colour: ground }),
                }
            }
            if cell.flags.contains(Flags::HIDDEN) {
                continue;
            }
            if cell.flags.intersects(Flags::ALL_UNDERLINES) {
                let colour = cell.underline_color().map_or(ink, |colour| paint.colour(colour, false));
                let under = Under::Line { double: cell.flags.contains(Flags::DOUBLE_UNDERLINE), wavy: cell.flags.contains(Flags::UNDERCURL) };
                row.under.push((Patch { columns: columns.clone(), colour }, under));
            }
            if cell.flags.contains(Flags::STRIKEOUT) {
                row.under.push((Patch { columns, colour: ink }, Under::Through));
            }
            if cell.c == ' ' || cell.c.is_control() {
                continue;
            }
            if signs::is_one(cell.c) {
                row.signs.push((column, cell.c, ink));
                continue;
            }
            row.spots.push(Spot { column, from: text.len(), ink });
            let from = text.len();
            text.push(cell.c);
            text.extend(cell.zerowidth().into_iter().flatten());
            let is = (bold, cell.flags.contains(Flags::ITALIC));
            match runs.last_mut().filter(|_| kind == Some(is)) {
                Some(run) => run.len += text.len() - from,
                None => runs.push(TextRun {
                    len: text.len() - from,
                    font: face(&cells.font, is.0, is.1),
                    // Each letter gets its own when it is drawn.
                    color: black(),
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                }),
            }
            kind = Some(is);
        }
        if !text.is_empty() {
            row.text = Some(window.text_system().shape_line(text.into(), px(cells.size), &runs, None));
        }
        row
    });
    let rows = rows.collect();
    let wide = if grid[at].flags.contains(Flags::WIDE_CHAR) { 2 } else { 1 };
    let cursor = (shape != CursorShape::Hidden).then(|| Cursor { shape, column: at.column.0, y: y(at.line.0), wide });
    Sight { cells: cells.clone(), rows, cursor, ink: cursor_ink }
}

impl Sight {
    // Where the next letter goes, for an input method to put its list by.
    pub fn next(&self) -> (f32, f32) {
        self.cursor.as_ref().map_or((0.0, 0.0), |cursor| (cursor.column as f32 * self.cells.wide, cursor.y))
    }

    pub fn paint(&self, at: gpui::Point<Pixels>, window: &mut Window, _: &mut App) {
        let Cells { scale, wide, high, base, size: letters, .. } = self.cells;
        // It starts on a whole dot, or every letter would be a little blurred.
        let dots = |n: Pixels| (f32::from(n) * scale).round() / scale;
        let (left, top) = (dots(at.x), dots(at.y));
        let spot = |column: usize, y: f32| point(px(left + column as f32 * wide), px(top + y));
        let part = |columns: &std::ops::Range<usize>, y: f32, h: f32| {
            Bounds::new(spot(columns.start, y), size(px(columns.len() as f32 * wide), px(h)))
        };
        let thin = (1.0 * scale).round().max(1.0) / scale;
        for row in &self.rows {
            for ground in &row.grounds {
                window.paint_quad(fill(part(&ground.columns, row.y, high), ground.colour));
            }
        }
        for row in &self.rows {
            for (column, sign, ink) in &row.signs {
                self.sign(*sign, spot(*column, row.y), *ink, window);
            }
            if let Some(text) = &row.text {
                self.letters(row, text, |column| spot(column, row.y + base), px(letters), window);
            }
            for (patch, under) in &row.under {
                let across = px(patch.columns.len() as f32 * wide);
                let below = spot(patch.columns.start, row.y + (base + thin * 2.0).min(high - thin));
                match under {
                    Under::Line { double, wavy } => {
                        let style = UnderlineStyle { thickness: px(thin), color: Some(patch.colour.into()), wavy: *wavy };
                        window.paint_underline(below, across, &style);
                        if *double {
                            window.paint_underline(point(below.x, below.y - px(thin * 2.0)), across, &style);
                        }
                    }
                    Under::Through => {
                        let style = StrikethroughStyle { thickness: px(thin), color: Some(patch.colour.into()) };
                        window.paint_strikethrough(spot(patch.columns.start, row.y + base - letters * 0.3), across, &style);
                    }
                }
            }
        }
        let Some(cursor) = &self.cursor else { return };
        let columns = cursor.column..cursor.column + cursor.wide;
        let whole = part(&columns, cursor.y, high);
        match cursor.shape {
            // Its letter is already drawn on it.
            CursorShape::Block | CursorShape::Hidden => {}
            CursorShape::HollowBlock => window.paint_quad(outline(whole, self.ink, BorderStyle::Solid)),
            CursorShape::Beam => window.paint_quad(fill(Bounds::new(whole.origin, size(px(thin * 2.0), px(high))), self.ink)),
            CursorShape::Underline => window.paint_quad(fill(part(&columns, cursor.y + high - thin * 2.0, thin * 2.0), self.ink)),
        }
    }

    fn sign(&self, sign: char, at: gpui::Point<Pixels>, ink: Rgba, window: &mut Window) {
        let Cells { scale, wide, high, .. } = self.cells;
        draw_sign(sign, at, ((wide * scale).round() as i32, (high * scale).round() as i32), ink, window);
    }

    // A letter that came from another font, for want of it in this one, can be wider or narrower, and still starts at its cell.
    fn letters(&self, row: &Row, text: &ShapedLine, start: impl Fn(usize) -> gpui::Point<Pixels>, size: Pixels, window: &mut Window) {
        let mut of = None;
        for run in &text.runs {
            for glyph in run.glyphs.iter() {
                let nth = row.spots.partition_point(|spot| spot.from <= glyph.index).saturating_sub(1);
                let Some(spot) = row.spots.get(nth) else { continue };
                // A mark over a letter keeps its place to it.
                let from = match of {
                    Some((known, from)) if known == nth => from,
                    _ => glyph.position.x,
                };
                of = Some((nth, from));
                let cell = start(spot.column);
                let at = point(cell.x + glyph.position.x - from, cell.y + glyph.position.y);
                let drawn = if glyph.is_emoji {
                    window.paint_emoji(at, run.font_id, glyph.id, size)
                } else {
                    window.paint_glyph(at, run.font_id, glyph.id, size, spot.ink.into())
                };
                if let Err(error) = drawn {
                    eprintln!("a letter in a terminal can't be drawn: {error}");
                }
            }
        }
    }
}

fn draw_sign(sign: char, at: gpui::Point<Pixels>, (w, h): (i32, i32), ink: Rgba, window: &mut Window) {
    let scale = window.scale_factor();
    let thin = scale.round().max(1.0);
    let dot = |x: f32, y: f32| point(at.x + px(x / scale), at.y + px(y / scale));
    for shape in signs::made_of(sign, (w, h), thin as i32) {
        let (points, is_filled) = match shape {
            Shape::Part([left, top, right, bottom]) => {
                window.paint_quad(fill(Bounds::from_corners(dot(left as f32, top as f32), dot(right as f32, bottom as f32)), ink));
                continue;
            }
            Shape::Shade(much) => {
                window.paint_quad(fill(Bounds::from_corners(at, dot(w as f32, h as f32)), Rgba { a: ink.a * much, ..ink }));
                continue;
            }
            Shape::Filled(points) => (points, true),
            Shape::Line(points) => (points, false),
        };
        let mut path = if is_filled { PathBuilder::fill() } else { PathBuilder::stroke(px(thin / scale)) };
        path.add_polygon(&points.into_iter().map(|(x, y)| dot(x, y)).collect::<Vec<_>>(), is_filled);
        match path.build() {
            Ok(path) => window.paint_path(path, ink),
            Err(error) => eprintln!("{sign} can't be drawn: {error}"),
        }
    }
}

// One letter at a time, anywhere: what a cell of that many of the screen's dots would show.
pub struct Stamps {
    cell: (i32, i32),
    cells: Cells,
}

impl Stamps {
    pub fn new(cell: (i32, i32), window: &Window) -> Stamps {
        Stamps { cell, cells: Cells::as_wide_as("Cascadia Mono", cell.0 as f32 / window.scale_factor(), window) }
    }

    pub fn paint(&self, sign: char, at: gpui::Point<Pixels>, ink: Rgba, window: &mut Window, cx: &mut App) {
        if signs::is_one(sign) {
            return draw_sign(sign, at, self.cell, ink, window);
        }
        let run = TextRun {
            len: sign.len_utf8(),
            font: face(&self.cells.font, false, false),
            color: ink.into(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let high = px(self.cell.1 as f32 / self.cells.scale);
        let line = window.text_system().shape_line(sign.to_string().into(), px(self.cells.size), &[run], None);
        if let Err(error) = line.paint(at, high, gpui::TextAlign::Left, None, window, cx) {
            eprintln!("{sign} can't be drawn: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_other_colours_are_the_ones_every_terminal_has() {
        for (nth, colour) in [(16, 0x000000), (21, 0x0000FF), (196, 0xFF0000), (231, 0xFFFFFF), (232, 0x080808), (255, 0xEEEEEE)] {
            assert_eq!(from(indexed(nth)), gpui::rgb(colour), "{nth}");
        }
    }
}
