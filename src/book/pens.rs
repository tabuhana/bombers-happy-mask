// Drawing on a page. A line belongs to the block it was drawn on, so it goes along when that moves, and the words under it stay words.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;
use std::time::{Duration, Instant};

use bombers_shared::Colour;
use bombers_shared::parts::{Note, Pen, Stroke, Write};
use gpui::{AppContext, Context, Pixels, Point, Rgba, Task};

use super::{Notebook, Tells, Then, Types, at_window};
use crate::ink::{Hand, Sheet, is_at};
use crate::look::sheet;
use crate::theme::Sheet as Colours;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tool {
    Pen,
    Brush,
    Marker,
    Line,
    Box,
    Oval,
    Fill,
    Eraser,
}

pub const TOOLS: [(Tool, &str); 8] = [
    (Tool::Pen, "pen"),
    (Tool::Brush, "brush"),
    (Tool::Marker, "marker"),
    (Tool::Line, "line"),
    (Tool::Box, "boxpen"),
    (Tool::Oval, "oval"),
    (Tool::Fill, "fill"),
    (Tool::Eraser, "eraser"),
];

pub const HUES: usize = 6;
// Held this long, the eraser offers its second one.
const HOLDS: Duration = Duration::from_millis(350);
// A line is caught by the eraser from this far.
const REACH: f32 = 6.0;
// Colours that differ by less than this are one, for filling.
const ALIKE: u8 = 16;

pub fn hues(colours: &Colours) -> [Rgba; HUES] {
    [colours.red, colours.orange, colours.yellow, colours.green, colours.blue, colours.magenta]
}

fn colour_of(colour: Rgba) -> Colour {
    let part = |part: f32| (part.clamp(0.0, 1.0) * 255.0).round() as u32;
    Colour(part(colour.r) << 16 | part(colour.g) << 8 | part(colour.b))
}

struct Down {
    hand: Hand,
    stroke: Stroke,
    corner: (f32, f32),
}

pub struct Pens {
    out: bool,
    pub tool: Tool,
    // None is the colour of the words.
    pub hue: Option<usize>,
    pub width: usize,
    pub fills: bool,
    // The eraser rubs out what is under it, instead of taking whole lines.
    pub is_soft: bool,
    pub offers: bool,
    holds: Option<Task<()>>,
    down: Option<Down>,
    // What the eraser took, until Bombers says so too.
    erases: bool,
    gone: HashSet<String>,
    // Sent, and not said back yet.
    sent: Vec<Stroke>,
    // How many steps can be taken back.
    pub steps: usize,
    pub sheet: Rc<RefCell<Sheet>>,
    // What lies on the sheet, and from which corners.
    laid: Vec<(Stroke, (i32, i32))>,
    lays: Option<Task<()>>,
    // What the page is drawn in, which a press has to know too.
    colours: Option<Colours>,
}

impl Default for Pens {
    fn default() -> Pens {
        Pens {
            out: false,
            tool: Tool::Pen,
            hue: Some(0),
            width: 1,
            fills: false,
            is_soft: false,
            offers: false,
            holds: None,
            down: None,
            erases: false,
            gone: HashSet::new(),
            sent: Vec::new(),
            steps: 0,
            sheet: Rc::new(RefCell::new(Sheet::new(1.0, gpui::rgb(0)))),
            laid: Vec::new(),
            lays: None,
            colours: None,
        }
    }
}

impl Pens {
    pub fn is_out(&self) -> bool {
        self.out
    }

    pub fn is_down(&self) -> bool {
        self.down.is_some() || self.erases
    }

    pub fn stop(&mut self) {
        (self.out, self.offers, self.down, self.erases, self.steps) = (false, false, None, false, 0);
    }

    // On another page.
    pub fn begin(&mut self) {
        self.gone.clear();
        self.sent.clear();
        self.laid.clear();
        self.lays = None;
        let mut fresh = Sheet::new(1.0, gpui::rgb(0));
        fresh.instead_of(&mut self.sheet.borrow_mut());
        *self.sheet.borrow_mut() = fresh;
    }

    // What the eraser took may come back, and has to be seen then.
    pub fn steps_back(&mut self, again: bool) {
        self.steps = if again { self.steps + usize::from(self.out) } else { self.steps.saturating_sub(1) };
        self.gone.clear();
        self.sent.clear();
    }

    fn pen(&self) -> Pen {
        match self.tool {
            Tool::Pen => Pen::Pen,
            Tool::Brush => Pen::Brush { soft: 0.75, flow: 0.35 },
            Tool::Marker => Pen::Marker,
            Tool::Line => Pen::Line,
            Tool::Box => Pen::Box { is_filled: self.fills },
            Tool::Oval => Pen::Oval { is_filled: self.fills },
            Tool::Fill => Pen::Fill { within: ALIKE, across: 0.0, down: 0.0 },
            Tool::Eraser => Pen::Eraser { soft: 0.3, flow: 1.0 },
        }
    }

    fn wide(&self) -> f32 {
        let thin = [2.0, 3.6, 6.5][self.width.min(2)];
        match self.tool {
            Tool::Brush | Tool::Marker => thin * 4.5,
            Tool::Eraser => thin * 6.0,
            _ => thin,
        }
    }

    fn stroke(&self, colours: &Colours) -> Stroke {
        let is_light = colours.top.r + colours.top.g + colours.top.b > 1.5;
        let cover = if self.tool == Tool::Marker { if is_light { 0.42 } else { 0.34 } } else { 1.0 };
        let colour = self.hue.filter(|_| self.tool != Tool::Eraser).map(|hue| colour_of(hues(colours)[hue.min(HUES - 1)]));
        Stroke { pen: self.pen(), colour, cover, width: self.wide(), on: None, points: Vec::new() }
    }
}

// As Bombers keeps them, so a line that comes back is the same one.
fn rounded(points: &[f32]) -> Vec<f32> {
    let round = |nth: usize, at: f32| if nth % 3 == 2 { (at * 100.0).round() / 100.0 } else { (at * 10.0).round() / 10.0 };
    points.iter().enumerate().map(|(nth, at)| round(nth, *at)).collect()
}

// From its first corner to the one under the mouse, for what isn't drawn by hand. Held straight, a line lies flat or upright, and a box and
// an oval are as wide as they are high.
fn stretched(tool: Tool, from: (f32, f32), to: (f32, f32), is_straight: bool) -> Vec<f32> {
    let (mut x, mut y) = (to.0 - from.0, to.1 - from.1);
    if is_straight {
        if tool == Tool::Line {
            if x.abs() > y.abs() * 2.4 { y = 0.0 } else if y.abs() > x.abs() * 2.4 { x = 0.0 } else { y = x.abs() * y.signum() }
        } else {
            let side = x.abs().max(y.abs());
            (x, y) = (side * x.signum(), side * y.signum());
        }
    }
    vec![from.0, from.1, 1.0, from.0 + x, from.1 + y, 1.0]
}

impl Notebook {
    pub fn start_drawing(&mut self, cx: &mut Context<Self>) {
        self.stop_typing(cx);
        self.keep(cx);
        self.put_lists_away();
        self.pens.out = self.paper.is_some();
        cx.notify();
    }

    pub fn stop_drawing(&mut self, cx: &mut Context<Self>) {
        self.pens.stop();
        cx.notify();
    }

    pub(super) fn pick_tool(&mut self, tool: Tool, cx: &mut Context<Self>) {
        // Once more fills a box, or doesn't.
        if self.pens.tool == tool && matches!(tool, Tool::Box | Tool::Oval) {
            self.pens.fills = !self.pens.fills;
        }
        (self.pens.tool, self.pens.offers) = (tool, false);
        cx.notify();
    }

    pub(super) fn hold_eraser(&mut self, cx: &mut Context<Self>) {
        self.pick_tool(Tool::Eraser, cx);
        self.pens.holds = Some(cx.spawn(async move |book, cx| {
            cx.background_executor().timer(HOLDS).await;
            let _ = book.update(cx, |book, cx| {
                (book.pens.offers, book.pens.holds) = (true, None);
                cx.notify();
            });
        }));
    }

    pub(super) fn let_eraser_go(&mut self) {
        self.pens.holds = None;
    }

    // For the self-check: the lines on the page that are kept.
    pub fn drawn(&self) -> usize {
        self.strokes().filter(|(id, _)| id.is_some()).count()
    }

    // From the window to the page.
    fn on_ground(&self, at: Point<Pixels>) -> (f32, f32) {
        let (ground, (x, y)) = (*self.ground.borrow(), at_window(at));
        (x - ground.x, y - ground.y)
    }

    // The last block that begins above it and is kept, and its corner on the page.
    fn block_at(&self, down: f32) -> Option<(String, (f32, f32))> {
        let places = self.places.borrow();
        let ground = *self.ground.borrow();
        let kept = self.paper.iter().flat_map(|paper| &paper.pieces).filter_map(|piece| Some((piece.id.clone()?, places.get(&piece.key)?)));
        let above = kept.filter(|(_, place)| place.y - ground.y <= down).last();
        above.map(|(id, place)| (id, (place.x - ground.x, place.y - ground.y)))
    }

    fn corner(&self, on: Option<&str>) -> Option<(f32, f32)> {
        let Some(id) = on else { return Some((0.0, 0.0)) };
        let key = self.paper.as_ref()?.pieces.iter().find(|piece| piece.id.as_deref() == Some(id))?.key;
        let (places, ground) = (self.places.borrow(), self.ground.borrow());
        places.get(&key).map(|place| (place.x - ground.x, place.y - ground.y))
    }

    // What is on the page, in turn, with what is on its way.
    fn strokes(&self) -> impl Iterator<Item = (Option<&str>, &Stroke)> {
        let kept = self.paper.iter().flat_map(|paper| &paper.page.strokes).filter(|kept| !self.pens.gone.contains(&kept.id));
        kept.map(|kept| (Some(kept.id.as_str()), &kept.is)).chain(self.pens.sent.iter().map(|stroke| (None, stroke)))
    }

    pub(super) fn pen_down(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        self.pens.offers = false;
        let at = self.on_ground(at);
        if self.pens.tool == Tool::Eraser && !self.pens.is_soft {
            self.pens.erases = true;
            return self.erase(at, cx);
        }
        let mut stroke = self.pens.stroke(&self.pens.colours.unwrap_or_else(sheet));
        let (on, corner) = self.block_at(at.1).map_or((None, (0.0, 0.0)), |(on, corner)| (Some(on), corner));
        (stroke.on, stroke.points) = (on, Vec::new());
        if self.pens.tool == Tool::Fill {
            return self.fill(stroke, corner, at, cx);
        }
        let from = (at.0 - corner.0, at.1 - corner.1);
        self.pens.down = Some(Down { hand: Hand::down(from, stroke.pen, Instant::now()), stroke, corner });
        self.pen_goes(None, false, cx);
    }

    // It fills what is inside a line, and goes along with the block of that.
    fn fill(&mut self, mut stroke: Stroke, corner: (f32, f32), at: (f32, f32), cx: &mut Context<Self>) {
        let ground = *self.ground.borrow();
        let around = self.strokes().filter_map(|(_, line)| {
            let corner = self.corner(line.on.as_deref())?;
            let across = || line.points.chunks_exact(3).map(|point| point[0] + corner.0);
            let down = || line.points.chunks_exact(3).map(|point| point[1] + corner.1);
            let (left, right) = (across().fold(f32::MAX, f32::min), across().fold(f32::MIN, f32::max));
            let (top, bottom) = (down().fold(f32::MAX, f32::min), down().fold(f32::MIN, f32::max));
            let is_inside = (left..=right).contains(&at.0) && (top..=bottom).contains(&at.1);
            // Nothing left of a corner or above it can be filled from there.
            is_inside.then(|| (line.on.clone(), corner, left >= corner.0 && top >= corner.1))
        });
        let (on, corner) = match around.last() {
            Some((on, corner, true)) => (on, corner),
            Some(_) => (None, (0.0, 0.0)),
            None => (stroke.on.take(), corner),
        };
        // Left of the words there is only the page itself.
        let (on, corner) = if at.0 < corner.0 { (None, (0.0, 0.0)) } else { (on, corner) };
        stroke.on = on;
        stroke.pen = Pen::Fill { within: ALIKE, across: (ground.w - corner.0).round(), down: (ground.h - corner.1).round() };
        stroke.points = rounded(&[at.0 - corner.0, at.1 - corner.1, 1.0]);
        self.send(stroke, cx);
    }

    // `to` is in the window. Without it the line begins.
    pub(super) fn pen_goes(&mut self, to: Option<Point<Pixels>>, is_straight: bool, cx: &mut Context<Self>) {
        let to = to.map(|to| self.on_ground(to));
        if self.pens.erases {
            if let Some(to) = to {
                self.erase(to, cx);
            }
            return;
        }
        let tool = self.pens.tool;
        let Some(down) = &mut self.pens.down else { return };
        if let Some(to) = to {
            let to = (to.0 - down.corner.0, to.1 - down.corner.1);
            if matches!(tool, Tool::Line | Tool::Box | Tool::Oval) {
                let from = (down.hand.points()[0], down.hand.points()[1]);
                down.stroke.points = stretched(tool, from, to, is_straight);
            } else if !down.hand.go(to, Instant::now()) {
                return;
            }
        }
        if !matches!(tool, Tool::Line | Tool::Box | Tool::Oval) {
            down.stroke.points = down.hand.points().to_vec();
        }
        if !down.stroke.points.is_empty() {
            self.pens.sheet.borrow_mut().draw(&down.stroke, down.corner);
        }
        cx.notify();
    }

    pub(super) fn pen_up(&mut self, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.pens.erases) {
            let there: Vec<String> = self.paper.iter().flat_map(|paper| &paper.page.strokes).map(|kept| kept.id.clone()).filter(|id| self.pens.gone.contains(id)).collect();
            if let (Some(paper), false) = (&self.paper, there.is_empty()) {
                self.pens.steps += 1;
                cx.emit(Tells::Write(vec![Write::Note(Note::Undraw { page: paper.id.clone(), strokes: there })], Then::Nothing));
            }
            return cx.notify();
        }
        let Some(down) = self.pens.down.take() else { return };
        self.pens.sheet.borrow_mut().let_go();
        let mut stroke = down.stroke;
        if !matches!(self.pens.tool, Tool::Line | Tool::Box | Tool::Oval) {
            stroke.points = down.hand.up();
        }
        stroke.points = rounded(&stroke.points);
        if !stroke.points.is_empty() {
            self.send(stroke, cx);
        }
    }

    fn send(&mut self, stroke: Stroke, cx: &mut Context<Self>) {
        let Some(paper) = &self.paper else { return };
        self.pens.steps += 1;
        self.pens.sent.push(stroke.clone());
        cx.emit(Tells::Write(vec![Write::Note(Note::Draw { page: paper.id.clone(), strokes: vec![stroke] })], Then::Nothing));
        cx.notify();
    }

    fn erase(&mut self, at: (f32, f32), cx: &mut Context<Self>) {
        let found: Vec<String> = self
            .strokes()
            .filter(|(_, stroke)| !matches!(stroke.pen, Pen::Eraser { .. }))
            .filter_map(|(id, stroke)| Some((id?, stroke, self.corner(stroke.on.as_deref())?)))
            .filter(|(_, stroke, corner)| is_at(stroke, *corner, at, REACH))
            .map(|(id, ..)| id.to_owned())
            .collect();
        if !found.is_empty() {
            self.pens.gone.extend(found);
            cx.notify();
        }
    }

    pub(super) fn undo_drawing(&mut self, cx: &mut Context<Self>) {
        if self.pens.steps > 0 {
            self.take_back(false, cx);
        }
    }

    // Before each frame: the sheet has what is on the page, where its blocks are now.
    pub(super) fn keep_ink(&mut self, scale: f32, cx: &mut Context<Self>) {
        self.pens.colours = Some(sheet());
        let text = sheet().ink;
        // Said back by now.
        let (kept, sent) = (self.paper.as_ref().map(|paper| &paper.page.strokes), &mut self.pens.sent);
        if let Some(kept) = kept {
            sent.retain(|sent| !kept.iter().rev().take(40).any(|kept| kept.is == *sent));
        }
        // Without the ones whose block isn't drawn yet, or is gone.
        let wanted = self.strokes().filter_map(|(_, stroke)| {
            let (x, y) = self.corner(stroke.on.as_deref())?;
            Some((stroke, (x.round() as i32, y.round() as i32)))
        });
        let wanted: Vec<(&Stroke, (i32, i32))> = wanted.collect();
        let is_for = self.pens.sheet.borrow().is_for(scale, text);
        if is_for && wanted.iter().copied().eq(self.pens.laid.iter().map(|(stroke, corner)| (stroke, *corner))) {
            return;
        }
        let wanted: Vec<(Stroke, (i32, i32))> = wanted.into_iter().map(|(stroke, corner)| (stroke.clone(), corner)).collect();
        // More of the same only goes on top.
        if is_for && self.pens.lays.is_none() && wanted.starts_with(&self.pens.laid) {
            let mut sheet = self.pens.sheet.borrow_mut();
            for (stroke, (x, y)) in &wanted[self.pens.laid.len()..] {
                sheet.lay(stroke, (*x as f32, *y as f32));
            }
            drop(sheet);
            self.pens.laid = wanted;
            return;
        }
        if self.pens.is_down() && !self.pens.erases {
            return;
        }
        self.pens.laid.clone_from(&wanted);
        // The old one is seen until the new one is there.
        self.pens.lays = Some(cx.spawn(async move |book, cx| {
            let drawn = cx.background_spawn(async move {
                let mut fresh = Sheet::new(scale, text);
                wanted.iter().for_each(|(stroke, (x, y))| fresh.lay(stroke, (*x as f32, *y as f32)));
                fresh
            });
            let mut fresh = drawn.await;
            let _ = book.update(cx, |book, cx| {
                fresh.instead_of(&mut book.pens.sheet.borrow_mut());
                *book.pens.sheet.borrow_mut() = fresh;
                book.pens.lays = None;
                cx.notify();
            });
        }));
    }

    // A press on the page, while there is a pen.
    pub(super) fn takes_pen(&self) -> bool {
        self.pens.out && self.types == Types::Nothing
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn held_straight_it_is_straight() {
        let ends = |tool, to| stretched(tool, (10.0, 10.0), to, true)[3..5].to_vec();
        assert_eq!(ends(Tool::Line, (60.0, 14.0)), [60.0, 10.0]);
        assert_eq!(ends(Tool::Line, (12.0, -40.0)), [10.0, -40.0]);
        assert_eq!(ends(Tool::Line, (50.0, 40.0)), [50.0, 50.0]);
        assert_eq!(ends(Tool::Box, (30.0, 0.0)), [30.0, -10.0]);
        assert_eq!(rounded(&[1.04, 2.06, 0.333, 3.0]), [1.0, 2.1, 0.33, 3.0]);
    }
}
