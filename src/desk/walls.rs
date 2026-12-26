// The wallpaper picker: a card for every wallpaper that comes with Bombers and every one the user added. The one in the middle is tried on behind the
// cards. Return keeps it, Escape puts the old one back.

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{Bounds, KeyDownEvent, Pixels, RenderImage};

use super::cards::{Round, Shown, leaning, leaning_border, leaning_picture};
use super::*;
use crate::board::Source;
use crate::drops::Given;
use crate::theme::blend;

const TRIED_AFTER: Duration = Duration::from_millis(130);
// Less than over the theme picker, since what is behind it is what is chosen here.
const VEIL: f32 = 0.35;

#[derive(Default)]
pub(super) struct Walls {
    pub(super) round: Round,
    all: Vec<Source>,
    pictures: Rc<HashMap<Source, Arc<RenderImage>>>,
    tries: Option<Task<()>>,
    reads: Option<Task<()>>,
}

impl Walls {
    fn middle(&self) -> Option<&Source> {
        self.all.get(self.round.which(self.round.nth))
    }
}

impl Desk {
    pub(super) fn show_walls(&mut self, on: bool, cx: &mut Context<Self>) {
        if on == self.walls.round.out.on {
            return;
        }
        if on {
            self.put_panels_away(cx);
            let is = self.home.wallpaper().clone();
            self.list_walls(&is, cx);
        } else {
            (self.walls.tries, self.walls.reads) = (None, None);
            self.wear_wall(self.home.wallpaper().clone(), cx);
        }
        self.walls.round.out.go(on);
        cx.notify();
    }

    fn list_walls(&mut self, middle: &Source, cx: &mut Context<Self>) {
        let all = self.all_walls();
        let nth = all.iter().position(|source| source == middle).unwrap_or(0);
        self.walls.round.many = all.len();
        self.walls.round.begin_at(nth);
        self.walls.all = all;
        self.read_walls(cx);
        cx.notify();
    }

    // The user's own go off the list and come back, with the one that is on then in the middle.
    fn take_wall_off(&mut self, cx: &mut Context<Self>) {
        if let Some(own) = self.walls.middle().cloned().filter(|source| matches!(source, Source::File(_))) {
            self.walls.tries = None;
            let nth = self.walls.all.iter().position(|known| *known == own).unwrap_or(0);
            self.drop_own_wall(&own, cx);
            let all = self.all_walls();
            let next = all[nth.min(all.len() - 1)].clone();
            self.list_walls(&next, cx);
            self.wear_wall(next, cx);
        }
    }

    fn undo_in_walls(&mut self, forward: bool, cx: &mut Context<Self>) {
        if self.step_back(forward, cx) {
            let is = self.home.wallpaper().clone();
            self.list_walls(&is, cx);
            self.wear_wall(is, cx);
        }
    }

    // The cards' pictures, those by the middle first. They stay read for the next time.
    fn read_walls(&mut self, cx: &mut Context<Self>) {
        let round = &self.walls.round;
        let mut wanted: Vec<(i32, Source)> = Vec::new();
        for (nth, source) in self.walls.all.iter().enumerate().filter(|(_, source)| !self.walls.pictures.contains_key(source)) {
            wanted.push(((round.nearest(nth) - round.nth).abs(), source.clone()));
        }
        wanted.sort_by_key(|(far, _)| *far);
        let studio = self.home.studio().clone();
        self.walls.reads = Some(cx.spawn(async move |desk, cx| {
            for (_, source) in wanted {
                let (studio, of) = (studio.clone(), source.clone());
                let read = cx.background_spawn(async move { studio.wall_card(&of) }).await;
                let goes_on = desk.update(cx, |desk, cx| {
                    match read {
                        Ok(picture) => drop(Rc::make_mut(&mut desk.walls.pictures).insert(source, picture)),
                        Err(error) => eprintln!("a wallpaper can't be read: {error:#}"),
                    }
                    cx.notify();
                });
                if goes_on.is_err() {
                    return;
                }
            }
        }));
    }

    fn turn_walls(&mut self, nth: i32, cx: &mut Context<Self>) {
        cx.notify();
        if !self.walls.round.turn_to(nth) {
            return;
        }
        self.walls.tries = Some(cx.spawn(async move |desk, cx| {
            cx.background_executor().timer(TRIED_AFTER).await;
            let _ = desk.update(cx, |desk, cx| {
                if let Some(source) = desk.walls.middle().cloned() {
                    desk.wear_wall(source, cx);
                }
            });
        }));
    }

    fn keep_wall(&mut self, cx: &mut Context<Self>) {
        if let Some(source) = self.walls.middle().cloned().filter(|source| source != self.home.wallpaper()) {
            self.choose_wall(source, cx);
        }
        // What is chosen now is what it leaves on.
        self.show_walls(false, cx);
    }

    // A picture from a folder, which is the wallpaper at once.
    pub(super) fn drop_wall(&mut self, given: Vec<Given>, cx: &mut Context<Self>) {
        self.show_walls(false, cx);
        self.take_wall(given, cx);
    }

    pub(super) fn press_in_walls(&mut self, press: &KeyDownEvent, cx: &mut Context<Self>) {
        cx.stop_propagation();
        if let Some(what) = self.brain.does(&press.keystroke).cloned() {
            if !press.is_held {
                self.show_walls(false, cx);
                if what != Do::new("wallpaper") {
                    self.press_for(what, cx);
                }
            }
            return;
        }
        let nth = self.walls.round.nth;
        match press.keystroke.key.as_str() {
            "escape" => self.show_walls(false, cx),
            "enter" if press.is_held => {}
            "enter" => self.keep_wall(cx),
            "left" | "up" => self.turn_walls(nth - 1, cx),
            "right" | "down" => self.turn_walls(nth + 1, cx),
            "delete" | "backspace" if !press.is_held => self.take_wall_off(cx),
            "z" | "y" if press.keystroke.modifiers.control => self.undo_in_walls(press.keystroke.modifiers.shift || press.keystroke.key == "y", cx),
            _ => {}
        }
    }

    fn press_wall(&mut self, at: (f32, f32), cx: &mut Context<Self>) {
        match self.walls.round.hit(self.space, at) {
            Some(nth) if nth == self.walls.round.nth => self.keep_wall(cx),
            Some(nth) => self.turn_walls(nth, cx),
            None => self.show_walls(false, cx),
        }
    }

    fn wall_name(&self) -> String {
        match self.walls.middle() {
            Some(Source::Art(name)) => {
                let name = name.strip_prefix("wall-").unwrap_or(name).replace('-', " ");
                name.chars().take(1).flat_map(char::to_uppercase).chain(name.chars().skip(1)).collect()
            }
            Some(own) => self.home.name_of(own).unwrap_or_else(|| "Your picture".into()),
            None => String::new(),
        }
    }

    pub(super) fn draw_walls(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let out = self.walls.round.out.now();
        if out == 0.0 {
            return None;
        }
        let shown = self.walls.round.shown(self.space);
        let middle = shown.last()?.at;
        let (all, pictures, many) = (self.walls.all.clone(), self.walls.pictures.clone(), self.walls.all.len() as i32);
        let (line, round) = (border().max(2.0), if f32::from(corners(0.0)) > 0.0 { 9.0 } else { 0.0 });
        let (ground, accent) = (blend(colours().plate, colours().ink, 0.12), colours().accent);
        let edge = Rgba { a: 1.0, ..blend(colours().plate, colours().ink, 0.3) };
        let paints = move |bounds: Bounds<Pixels>, window: &mut Window| {
            for Shown { nth, away, at } in &shown {
                let near = (1.0 - away.abs()).max(0.0);
                let round = round * mix(0.6, 1.0, near);
                match pictures.get(&all[nth.rem_euclid(many) as usize]) {
                    Some(picture) => leaning_picture(window, bounds.origin, *at, picture, round),
                    None => leaning(window, bounds.origin, *at, (-at.w / 2.0, -at.h / 2.0, at.w / 2.0, at.h / 2.0), round, Rgba { a: 1.0, ..ground }),
                }
                leaning_border(window, bounds.origin, *at, round, line * mix(1.0, 1.6, near), blend(edge, accent, near));
            }
        };
        let under = row()
            .absolute()
            .left_0()
            .right_0()
            .top(px(middle.y + middle.h + 24.0))
            .justify_center()
            .gap(em(0.6))
            .child(panel().relative().px(px(16.0)).py(px(8.0)).text_color(colours().ink).child(strong(self.wall_name(), 1.2).relative()))
            .children(matches!(self.walls.middle(), Some(Source::File(_))).then(|| {
                panel()
                    .id("drop-wallpaper")
                    .relative()
                    .px(px(11.0))
                    .py(px(9.0))
                    .hover(|key| key.bg(colours().hover))
                    .child(icon("trash", 1.0, colours().ink))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(|desk, _, _, cx| desk.take_wall_off(cx)))
            }))
            .child(
                panel()
                    .id("add-wallpaper")
                    .relative()
                    .flex()
                    .items_center()
                    .gap(em(0.4))
                    .px(px(14.0))
                    .py(px(8.0))
                    .text_color(colours().ink)
                    .hover(|key| key.bg(colours().hover))
                    .child(icon("plus", 1.0, colours().ink))
                    .child(strong("Add", 0.9))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(|desk, _, _, cx| {
                        desk.show_walls(false, cx);
                        desk.choose_wall_file(cx);
                    })),
            );
        let walls = div()
            .id("wallpapers")
            .absolute()
            .inset_0()
            .opacity(out)
            .bg(Rgba { a: VEIL, ..colours().plate })
            .when(self.walls.round.out.on, |walls| {
                walls
                    .occlude()
                    .on_scroll(cx.listener(|desk, wheel, _, cx| {
                        let nth = desk.walls.round.wheel(wheel);
                        desk.turn_walls(nth, cx);
                    }))
                    .on_mouse_down(MouseButton::Left, cx.listener(|desk, press: &MouseDownEvent, _, cx| desk.press_wall(inside(press.position), cx)))
            })
            .child(canvas(|_, _, _| (), move |bounds, _, window, _| paints(bounds, window)).absolute().size_full())
            .child(under);
        Some(walls.into_any_element())
    }

    // ---- for the self-check ----

    pub fn walls_are_out(&self) -> bool {
        self.walls.round.out.on && !self.walls.round.is_moving() && self.walls.all.iter().all(|source| self.walls.pictures.contains_key(source))
    }

    pub fn walls_are_away(&self) -> bool {
        !self.walls.round.out.on && !self.walls.round.out.is_moving()
    }

    // The name of the one in the middle, whether it is on behind the cards, and how many there are.
    pub fn picked_wall(&self) -> (String, bool, usize) {
        (self.wall_name(), self.walls.middle().is_some_and(|source| self.home.wears(source)), self.walls.all.len())
    }

    // Whether the one that was chosen last is on.
    pub fn wears_its_own(&self) -> bool {
        self.home.wears(self.home.wallpaper())
    }

    pub fn wall_spot(&self, further: i32) -> Option<(f32, f32)> {
        self.walls.round.spot(self.space, further)
    }
}
