// Words over many lines: how they are laid out, drawn and pressed. field.rs takes the keys.

use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

use gpui::{
    AnyElement, App, AvailableSpace, Bounds, CursorStyle, DispatchPhase, Element, ElementId, Entity, Font, FontStyle, FontWeight, GlobalElementId,
    InspectorElementId, InteractiveElement, IntoElement, LayoutId, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement,
    Pixels, Rgba, SharedString, Size, StrikethroughStyle, Style, Styled, TextAlign, TextRun, UnderlineStyle, Window, WrappedLine, div, fill,
    point, px, relative, size,
};

use crate::field::Field;
use crate::look::{colours, display, sans, serif};
use crate::theme::faint;

// The caret is as tall as this much of a line.
const CARET: f32 = 0.78;

// How a stretch of the words looks. What none covers looks plain.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Looks {
    pub bold: bool,
    pub slanted: bool,
    pub struck: bool,
    pub under: bool,
    pub code: bool,
    // The marks that make the others, such as the stars round what is bold.
    pub is_mark: bool,
    pub is_link: bool,
    // Somebody, on a small round plate.
    pub is_chip: bool,
    // What was looked for, or leads here.
    pub is_lit: bool,
}

pub type Dress = Rc<dyn Fn(&str) -> Vec<(Range<usize>, Looks)>>;

struct Piece {
    begins: usize,
    // From the top of all of it.
    y: f32,
    line: WrappedLine,
}

// The lines as they were drawn. Everything is from the top left of them.
#[derive(Clone)]
pub struct Laid {
    pieces: Rc<Vec<Piece>>,
    pub high: f32,
    origin: (f32, f32),
}

impl Laid {
    fn new(lines: impl IntoIterator<Item = WrappedLine>, high: f32, origin: (f32, f32)) -> Laid {
        let (mut begins, mut y) = (0, 0.0);
        let pieces = lines.into_iter().map(|line| {
            let piece = Piece { begins, y, line };
            begins += piece.line.len() + 1;
            y += high * (piece.line.wrap_boundaries().len() + 1) as f32;
            piece
        });
        Laid { pieces: Rc::new(pieces.collect()), high, origin }
    }

    pub fn tall(&self) -> f32 {
        self.pieces.last().map_or(self.high, |last| last.y + self.high * (last.line.wrap_boundaries().len() + 1) as f32)
    }

    fn wide(&self) -> f32 {
        self.pieces.iter().map(|piece| f32::from(piece.line.size(px(self.high)).width)).fold(0.0, f32::max)
    }

    // The top left of the letter that begins there.
    pub fn spot(&self, at: usize) -> Option<(f32, f32)> {
        let piece = self.pieces.iter().rev().find(|piece| piece.begins <= at)?;
        let spot = piece.line.position_for_index(at - piece.begins, px(self.high))?;
        Some((spot.x.into(), piece.y + f32::from(spot.y)))
    }

    pub fn nearest(&self, x: f32, y: f32) -> usize {
        let Some(piece) = self.pieces.iter().rev().find(|piece| piece.y <= y).or(self.pieces.first()) else { return 0 };
        let within = point(px(x.max(0.0)), px((y - piece.y).max(0.0)));
        let (Ok(at) | Err(at)) = piece.line.closest_index_for_position(within, px(self.high));
        // Under the last line there is nothing to find, and that is its end.
        let is_below = y - piece.y >= self.high * (piece.line.wrap_boundaries().len() + 1) as f32;
        piece.begins + if is_below { piece.line.len() } else { at }
    }

    // What is on the same line as it, as it is drawn.
    pub fn line_of(&self, at: usize) -> Option<Range<usize>> {
        let (_, y) = self.spot(at)?;
        let middle = y + self.high / 2.0;
        Some(self.nearest(0.0, middle)..self.nearest(1e6, middle))
    }

    pub fn from_window(&self, at: gpui::Point<Pixels>) -> usize {
        self.nearest(f32::from(at.x) - self.origin.0, f32::from(at.y) - self.origin.1)
    }

    // The same in the window, for what is shown beside a letter.
    pub fn in_window(&self, at: usize) -> Option<(f32, f32)> {
        self.spot(at).map(|(x, y)| (x + self.origin.0, y + self.origin.1))
    }

    // Whether that is on these letters, and not only nearest to them.
    pub fn is_on(&self, range: &Range<usize>, at: gpui::Point<Pixels>) -> bool {
        let (x, y) = (f32::from(at.x) - self.origin.0, f32::from(at.y) - self.origin.1);
        self.boxes(range).into_iter().any(|(left, top, wide)| (left..left + wide).contains(&x) && (top..top + self.high).contains(&y))
    }

    // Every line of a stretch of it, as a box.
    fn boxes(&self, range: &Range<usize>) -> Vec<(f32, f32, f32)> {
        let (Some((from, top)), Some((to, bottom))) = (self.spot(range.start), self.spot(range.end)) else { return Vec::new() };
        if top == bottom {
            return vec![(from, top, to - from)];
        }
        let mut boxes = Vec::new();
        let mut y = top;
        while y <= bottom + 0.5 {
            let middle = y + self.high / 2.0;
            let ends = self.spot(self.nearest(1e6, middle)).filter(|(_, at)| (at - y).abs() < 1.0).map_or(self.wide(), |(x, _)| x);
            let (begins, ends) = (if y == top { from } else { 0.0 }, if (y - bottom).abs() < 1.0 { to } else { ends });
            // An empty line that is picked shows a little too.
            boxes.push((begins, y, (ends - begins).max(4.0)));
            y += self.high;
        }
        boxes
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Face {
    #[default]
    Text,
    // For what is big.
    Display,
    Serif,
    Mono,
}

// Where words that are only read were drawn last, for whoever is pressed there.
pub type Told = Rc<RefCell<Option<Laid>>>;

// How all of it is drawn.
#[derive(Clone)]
pub struct Letters {
    pub size: f32,
    pub high: f32,
    pub weight: FontWeight,
    pub face: Face,
    pub ink: Rgba,
    pub soft: Rgba,
    pub accent: Rgba,
}

impl Letters {
    fn font(&self, looks: Looks) -> Font {
        let family = match self.face {
            _ if looks.code => crate::look::MONO,
            Face::Text => sans(),
            Face::Display => display(),
            Face::Serif => serif(),
            Face::Mono => crate::look::MONO,
        };
        let weight = if looks.bold { FontWeight::BOLD.0.max(self.weight.0) } else { self.weight.0 };
        let style = if looks.slanted { FontStyle::Italic } else { FontStyle::Normal };
        Font { weight: FontWeight(weight), style, ..gpui::font(family) }
    }

    fn run(&self, long: usize, looks: Looks) -> TextRun {
        let ink = if looks.is_chip || looks.is_lit { self.ink } else if looks.is_link { self.accent } else if looks.is_mark { self.soft } else { self.ink };
        TextRun {
            len: long,
            font: self.font(looks),
            color: ink.into(),
            background_color: None,
            underline: (looks.under || (looks.is_link && !looks.is_chip && !looks.is_lit)).then(|| {
                let ink = if looks.under { ink } else { faint(ink, 0.45) };
                UnderlineStyle { thickness: px(1.0), color: Some(ink.into()), wavy: false }
            }),
            strikethrough: looks.struck.then(|| StrikethroughStyle { thickness: px(1.0), color: Some(ink.into()) }),
        }
    }

    // Every letter is in one of them. Where two stretches are over the same letters, it has the looks of both.
    fn runs(&self, long: usize, stretches: &[(Range<usize>, Looks)], marked: Option<Range<usize>>) -> Vec<TextRun> {
        let marked = marked.map(|range| (range, Looks { under: true, ..Looks::default() }));
        let all: Vec<_> = stretches.iter().cloned().chain(marked).filter(|(range, _)| range.start < range.end && range.end <= long).collect();
        let mut cuts: Vec<usize> = all.iter().flat_map(|(range, _)| [range.start, range.end]).chain([0, long]).collect();
        cuts.sort_unstable();
        cuts.dedup();
        let both = |one: Looks, two: Looks| Looks {
            bold: one.bold || two.bold,
            slanted: one.slanted || two.slanted,
            struck: one.struck || two.struck,
            under: one.under || two.under,
            code: one.code || two.code,
            is_mark: one.is_mark || two.is_mark,
            is_link: one.is_link || two.is_link,
            is_chip: one.is_chip || two.is_chip,
            is_lit: one.is_lit || two.is_lit,
        };
        cuts.windows(2)
            .map(|cut| {
                let looks = all.iter().filter(|(range, _)| range.start <= cut[0] && cut[1] <= range.end).fold(Looks::default(), |sum, (_, looks)| both(sum, *looks));
                self.run(cut[1] - cut[0], looks)
            })
            .collect()
    }

    fn lay(&self, text: &SharedString, runs: &[TextRun], wide: Option<Pixels>, origin: (f32, f32), window: &Window) -> Laid {
        let lines = window.text_system().shape_text(text.clone(), px(self.size), runs, wide, None).unwrap_or_default();
        Laid::new(lines, self.high, origin)
    }
}

// Words that are only read, with their looks.
pub fn reads(text: impl Into<SharedString>, letters: Letters, stretches: Vec<(Range<usize>, Looks)>) -> Lines {
    Lines { field: None, text: text.into(), hint: None, letters, stretches, marked: None, told: None }
}

// Words to type in. They grow downwards with what is typed. The hint is there until something is.
pub fn area(id: impl Into<ElementId>, field: &Entity<Field>, hint: Option<&'static str>, letters: Letters, dress: Option<Dress>, cx: &App) -> AnyElement {
    let is = field.read(cx);
    let text = SharedString::from(is.text().to_owned());
    let stretches = dress.map(|dress| dress(&text)).unwrap_or_default();
    let lines = Lines { field: Some(field.clone()), hint, letters, stretches, marked: is.marked(), told: None, text };
    let (pressed, focus) = (field.clone(), is.focus.clone());
    div()
        .id(id.into())
        .relative()
        .w_full()
        .cursor(CursorStyle::IBeam)
        // It takes the keys, and lies under the words.
        .child(div().absolute().inset_0().child(field.clone()))
        .child(lines)
        .on_mouse_down(MouseButton::Left, move |press: &MouseDownEvent, window, cx| {
            window.focus(&focus, cx);
            pressed.update(cx, |field, cx| {
                let Some(at) = field.laid.as_ref().map(|laid| laid.from_window(press.position)) else { return };
                field.held = true;
                field.press_in_many(at, press.modifiers.shift, press.click_count, window, cx);
            });
            cx.stop_propagation();
        })
        .into_any_element()
}

pub struct Lines {
    field: Option<Entity<Field>>,
    text: SharedString,
    hint: Option<&'static str>,
    letters: Letters,
    stretches: Vec<(Range<usize>, Looks)>,
    marked: Option<Range<usize>>,
    told: Option<Told>,
}

impl Lines {
    // It says there where it was drawn.
    pub fn tells(self, told: Told) -> Lines {
        Lines { told: Some(told), ..self }
    }

    // What is drawn: the words, or the hint in their place.
    fn shown(&self) -> (SharedString, Vec<TextRun>) {
        match self.hint.filter(|_| self.text.is_empty()) {
            Some(hint) => (hint.into(), vec![self.letters.run(hint.len(), Looks { is_mark: true, ..Looks::default() })]),
            None => (self.text.clone(), self.letters.runs(self.text.len(), &self.stretches, self.marked.clone())),
        }
    }
}

impl Element for Lines {
    type RequestLayoutState = ();
    type PrepaintState = Laid;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, window: &mut Window, _: &mut App) -> (LayoutId, ()) {
        let (text, runs) = self.shown();
        let letters = self.letters.clone();
        // Typed in, all of it can be pressed. Only read, it is as wide as its words.
        let fills = self.field.is_some();
        let mut style = Style::default();
        if fills {
            style.size.width = relative(1.0).into();
        }
        let id = window.request_measured_layout(style, move |known: Size<Option<Pixels>>, room: Size<AvailableSpace>, window, _| {
            let wide = known.width.or(match room.width {
                AvailableSpace::Definite(wide) => Some(wide),
                AvailableSpace::MinContent | AvailableSpace::MaxContent => None,
            });
            let laid = letters.lay(&text, &runs, wide, (0.0, 0.0), window);
            let own = px(laid.wide().ceil());
            size(known.width.unwrap_or(wide.map_or(own, |wide| own.min(wide))), px(laid.tall()))
        });
        (id, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Laid {
        let origin = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
        // A little more than it is wide: rounding must not break a line that fits.
        let wide = Some(bounds.size.width + px(0.5));
        let (text, runs) = self.shown();
        let laid = self.letters.lay(&text, &runs, wide, origin, window);
        if let Some(field) = &self.field {
            // Under a hint the caret is where nothing is typed yet.
            let own = if self.text.is_empty() { self.letters.lay(&self.text, &[], wide, origin, window) } else { laid.clone() };
            field.update(cx, |field, _| field.laid = Some(own));
        }
        if let Some(told) = &self.told {
            *told.borrow_mut() = Some(laid.clone());
        }
        laid
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        laid: &mut Laid,
        window: &mut Window,
        cx: &mut App,
    ) {
        let high = laid.high;
        let at = |x: f32, y: f32| bounds.origin + point(px(x), px(y));
        let mut caret = None;
        if let Some(field) = &self.field {
            let is = field.read(cx);
            if is.focus.is_focused(window) {
                let selected = is.selected();
                if selected.is_empty() {
                    caret = is.laid.as_ref().and_then(|own| own.spot(selected.start));
                } else {
                    for (x, y, w) in laid.boxes(&selected) {
                        window.paint_quad(fill(Bounds::new(at(x, y), size(px(w), px(high))), colours().selected));
                    }
                }
            }
        }
        for (range, looks) in self.stretches.iter().filter(|(range, looks)| (looks.code || looks.is_chip || looks.is_lit) && range.end <= self.text.len()) {
            let (tall, round) = if looks.is_chip { (0.92, high * 0.46) } else { (0.8, 4.0) };
            for (x, y, w) in laid.boxes(range) {
                let on = Bounds::new(at(x - 3.0, y + high * (1.0 - tall) / 2.0), size(px(w + 6.0), px(high * tall)));
                let colour = if looks.is_lit { self.letters.accent } else { self.letters.soft };
                window.paint_quad(fill(on, faint(colour, 0.18)).corner_radii(px(round)));
            }
        }
        for piece in laid.pieces.iter() {
            let _ = piece.line.paint(at(0.0, piece.y), px(high), TextAlign::Left, None, window, cx);
        }
        if let Some((x, y)) = caret {
            let tall = high * CARET;
            window.paint_quad(fill(Bounds::new(at(x - 0.75, y + (high - tall) / 2.0), size(px(1.5), px(tall))), self.letters.accent));
        }
        let Some(field) = self.field.clone() else { return };
        if !field.read(cx).held {
            return;
        }
        // The mouse may leave the words while it picks letters.
        let dragged = field.clone();
        window.on_mouse_event(move |mouse: &MouseMoveEvent, phase, _, cx| {
            if phase == DispatchPhase::Capture && mouse.dragging() {
                dragged.update(cx, |field, cx| {
                    if let Some(at) = field.laid.as_ref().map(|laid| laid.from_window(mouse.position)) {
                        field.drag(at, cx);
                    }
                });
            }
        });
        window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
            if phase == DispatchPhase::Capture {
                field.update(cx, |field, cx| {
                    field.held = false;
                    cx.notify();
                });
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn letters() -> Letters {
        let ink = gpui::rgb(0);
        Letters { size: 14.0, high: 20.0, weight: FontWeight::NORMAL, face: Face::Text, ink, soft: ink, accent: ink }
    }

    #[test]
    fn every_letter_is_in_one_run() {
        let bold = Looks { bold: true, ..Looks::default() };
        let slanted = Looks { slanted: true, ..Looks::default() };
        // One in the other, one past the end, one that is empty.
        let marks = [(2..10, bold), (4..6, slanted), (15..30, bold), (12..12, bold)];
        let worn = crate::desk::dress::worn_by(&crate::brain::nothing());
        let runs = crate::look::wearing(worn, || letters().runs(20, &marks, Some(18..20)));
        assert_eq!(runs.iter().map(|run| run.len).collect::<Vec<_>>(), [2, 2, 2, 4, 8, 2]);
        assert_eq!(runs[2].font.weight, FontWeight::BOLD);
        assert_eq!(runs[2].font.style, FontStyle::Italic);
        assert!(runs[5].underline.is_some() && runs[4].underline.is_none());
    }

    #[test]
    fn nothing_typed_has_no_runs() {
        assert!(letters().runs(0, &[], None).is_empty());
    }
}
