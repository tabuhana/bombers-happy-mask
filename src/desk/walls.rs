// The wallpaper picker: a card for every wallpaper and every picture of the user's. The one in the middle is tried on behind the
// cards. Return keeps it, Escape puts the old one back.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

use gpui::{Bounds, KeyDownEvent, Pixels, RenderImage};

use super::cards::{Round, Shown, leaning, leaning_border, leaning_picture};
use super::*;
use crate::board::Source;
use crate::drops::Given;
use crate::studio::WALLPAPERS;
use crate::theme::blend;

const TRIED_AFTER: Duration = Duration::from_millis(130);
// Less than over the theme picker, since what is behind it is what is chosen here.
const VEIL: f32 = 0.35;

#[derive(Default)]
pub(super) struct Walls {
    pub(super) round: Round,
    all: Vec<Source>,
    pictures: Rc<HashMap<Source, Arc<RenderImage>>>,
    // Pictures of the user's that can't be one: cut out, or no longer to be read.
    unfit: HashSet<Source>,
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
            let mut all: Vec<Source> = WALLPAPERS.iter().map(|name| Source::art(name)).collect();
            all.extend(self.home.studio().own().into_iter().filter(|own| !self.walls.unfit.contains(own)));
            if !all.contains(&is) {
                all.push(is.clone());
            }
            let nth = all.iter().position(|source| *source == is).unwrap_or(0);
            self.walls.round.many = all.len();
            self.walls.round.begin_at(nth);
            self.walls.all = all;
            self.read_walls(cx);
        } else {
            (self.walls.tries, self.walls.reads) = (None, None);
            self.wear_wall(self.home.wallpaper().clone(), cx);
        }
        self.walls.round.out.go(on);
        cx.notify();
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
                        Ok(Some(picture)) => drop(Rc::make_mut(&mut desk.walls.pictures).insert(source, picture)),
                        Ok(None) => desk.leave_out(source),
                        Err(error) => {
                            eprintln!("a picture can't be read: {error:#}");
                            desk.leave_out(source);
                        }
                    }
                    cx.notify();
                });
                if goes_on.is_err() {
                    return;
                }
            }
        }));
    }

    // The others close the gap, and the one in the middle stays there.
    fn leave_out(&mut self, source: Source) {
        let walls = &mut self.walls;
        let Some(gone) = walls.all.iter().position(|known| *known == source).filter(|_| source != *self.home.wallpaper()) else { return };
        let middle = walls.round.which(walls.round.nth);
        walls.all.remove(gone);
        walls.unfit.insert(source);
        walls.round.many = walls.all.len();
        walls.round.begin_at(if gone < middle { middle - 1 } else { middle.min(walls.all.len() - 1) });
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
                let name = name.strip_prefix("wall-").unwrap_or(name);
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
                    .child(strong("Your picture", 0.9))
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
