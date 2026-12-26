// The parts in the window's bar, and the small panel each of them opens under it. The key in its corner makes it the whole part: the
// panel itself grows into a pane.

use std::cell::RefCell;
use std::collections::HashMap;

use bombers_shared::see::{See, Seen};
use gpui::KeyDownEvent;

use super::*;
use crate::kit::{measured, sign_key};
use crate::region::region;
use crate::screens::{calendar, clock, habits, money, moods, weather};

const WIDE: f32 = 340.0;
// From the bar down to it, and how far from the window's edge it stays.
const HANGS: f32 = 4.0;
const NOTICE: f32 = 290.0;
const COMES: Duration = Duration::from_millis(260);
// How far it still is under the bar when it begins to come.
const DROPS: f32 = 14.0;
// A narrower window has no room for them beside the other keys.
const ROOM_FOR_ALL: f32 = 900.0;
const ROOM_FOR_SOME: f32 = 680.0;

pub(super) struct Flap {
    pub out: Fade,
    // The last one too, while it goes.
    of: Option<Screen>,
    // Where each part is in the bar, and the panel, in the window.
    spots: Rc<RefCell<HashMap<Option<Screen>, Rect>>>,
}

impl Flap {
    pub fn new() -> Flap {
        Flap { out: Fade::still(false, COMES), of: None, spots: Rc::default() }
    }

    pub fn is_of(&self) -> Option<Screen> {
        self.of.filter(|_| self.out.on)
    }

    fn mark(&self, of: Option<Screen>) -> impl IntoElement + use<> {
        let spots = self.spots.clone();
        measured(move |at| _ = spots.borrow_mut().insert(of, at))
    }
}

// The rest of the parts open as a pane right away.
fn has_flap(screen: Screen) -> bool {
    matches!(screen, Screen::Habits | Screen::Moods | Screen::Calendar | Screen::Clock | Screen::Money | Screen::Weather)
}

impl Desk {
    fn chips(&self) -> Vec<Screen> {
        if self.stage != Stage::Bombers || self.is_at_games() || self.space.0 < ROOM_FOR_SOME {
            return Vec::new();
        }
        let all = [Screen::Habits, Screen::Money, Screen::Moods, Screen::Weather, Screen::Calendar, Screen::Clock, Screen::Music];
        let few = [Screen::Calendar, Screen::Clock];
        let shown = if self.space.0 < ROOM_FOR_ALL { &few[..] } else { &all[..] };
        shown.iter().copied().filter(|screen| self.shows_screen(*screen)).collect()
    }

    // What the bar says of them has to be known.
    pub(super) fn flaps_see(&self, cx: &App) -> Vec<See> {
        let mut sees = Vec::new();
        for screen in self.chips() {
            match screen {
                Screen::Moods => sees.extend(self.moods_see(false)),
                Screen::Weather => sees.push(See::Weather),
                Screen::Money => sees.extend(self.money_see(false, cx)),
                _ => {}
            }
        }
        match self.flap.of.filter(|_| self.flap.out.now() > 0.0) {
            Some(Screen::Habits) => sees.extend(self.habits_see(false)),
            Some(Screen::Moods) => sees.extend(self.moods_see(false)),
            Some(Screen::Calendar) => sees.extend(self.calendar_see(false, cx)),
            _ => {}
        }
        sees
    }

    pub fn show_flap(&mut self, of: Option<Screen>, cx: &mut Context<Self>) {
        if let Some(of) = of {
            self.put_panels_away(cx);
            self.flap.of = Some(of);
            // What was typed or open in the whole part stays there.
            if of == Screen::Moods && self.moods.types == super::moods::Types::Name {
                self.moods.types = super::moods::Types::Nothing;
            }
        }
        self.flap.out.go(of.is_some());
        cx.notify();
    }

    fn press_chip(&mut self, screen: Screen, cx: &mut Context<Self>) {
        if !has_flap(screen) {
            self.show_flap(None, cx);
            let from = self.flap.spots.borrow().get(&Some(screen)).copied().map(in_area);
            return self.show_part(screen, from, cx);
        }
        self.show_flap(Some(screen).filter(|_| self.flap.is_of() != Some(screen)), cx);
    }

    // The pane that has it already, or else a new one that comes from there.
    pub fn show_part(&mut self, screen: Screen, from: Option<Rect>, cx: &mut Context<Self>) {
        let there = self.panes.iter().find(|pane| pane.closed.is_none() && pane.screen == Some(screen)).map(|pane| pane.id);
        match there {
            None => self.open(screen, from, cx),
            Some(id) => {
                if self.expanded.is_some_and(|expanded| expanded != id) {
                    self.expand(id, cx);
                }
                self.use_pane(id, cx);
                self.look_at(View::Panes);
            }
        }
        cx.notify();
    }

    pub fn grow_flap(&mut self, cx: &mut Context<Self>) {
        let Some(screen) = self.flap.is_of() else { return };
        let from = self.flap.spots.borrow().get(&None).copied().map(in_area);
        // It goes on as the pane, so it isn't seen leaving too.
        self.flap.out = Fade::still(false, COMES);
        self.show_part(screen, from, cx);
    }

    // The keys that are only for the panel. All others go on.
    pub(super) fn press_in_flap(&mut self, press: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        let is_bare = press.keystroke.modifiers == gpui::Modifiers::default();
        if self.flap.is_of().is_none() || press.keystroke.key != "enter" || !is_bare {
            return false;
        }
        let is_typing = self.parts_want(cx).is_some();
        if !is_typing {
            self.grow_flap(cx);
        }
        !is_typing
    }

    // ---- drawing ----

    fn chip_says(&self, screen: Screen) -> Div {
        let ink = colours().ink;
        let chip = row().gap(em(0.38));
        match screen {
            Screen::Habits => chip.child(icon("flame", 1.0, ink)),
            Screen::Money => chip.child(icon("wallet", 1.0, ink)).children(money::chip_says(self).map(|left| strong(left, 0.93))),
            Screen::Moods => chip.child(self.jars.marble(moods::last_marble(self), 1.1, false)),
            Screen::Weather => match self.forecast() {
                Some(now) => chip.child(icon(weather::sign_now(now), 1.05, ink)).child(strong(format!("{}°", region().degrees(now.now.degrees)), 0.93)),
                None => chip.child(icon(Screen::Weather.icon(), 1.05, ink)),
            },
            Screen::Calendar => chip.child(words(day(), 0.93)),
            Screen::Clock => chip.child(strong(time_is(), 0.93)),
            _ => chip.child(icon(screen.icon(), 1.05, ink)),
        }
    }

    pub(super) fn draw_chips(&self, cx: &mut Context<Self>) -> Div {
        let shown = self.flap.is_of();
        let chips = self.chips().into_iter().map(|screen| {
            key(screen.id())
                .relative()
                .flex_none()
                .px(em(0.6))
                .when(shown == Some(screen), |chip| chip.bg(colours().on))
                .child(self.flap.mark(Some(screen)))
                .child(self.chip_says(screen))
                .on_click(cx.listener(move |desk, _, _, cx| desk.press_chip(screen, cx)))
        });
        let chips: Vec<_> = chips.collect();
        // The time is there whatever else is, only then it opens nothing.
        let has_time = self.chips().contains(&Screen::Clock);
        row().flex_none().gap(em(0.1)).children(chips).when(!has_time, |bar| bar.child(strong(time_is(), 0.93).px(em(0.6)).whitespace_nowrap()))
    }

    // Under the middle of what opened it. Money's and Weather's end where that does.
    fn flap_left(&self, of: Screen, chip: Rect) -> f32 {
        let left = if matches!(of, Screen::Money | Screen::Weather) { chip.x + chip.w - WIDE } else { chip.x + chip.w / 2.0 - WIDE / 2.0 };
        left.clamp(INSET, (self.space.0 - INSET - WIDE).max(INSET))
    }

    pub(super) fn draw_flap(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let out = self.flap.out.now();
        let of = self.flap.of.filter(|of| out > 0.0 && self.shows_screen(*of))?;
        let chip = self.flap.spots.borrow().get(&Some(of)).copied().map(in_area)?;
        let left = self.flap_left(of, chip);
        let top = mix(BAR_AIR, 0.0, self.outside.now()) + BAR + HANGS - RIM;
        let unit = f32::from(em(1.0));
        let air = 0.95 * unit;
        let grow = |cx: &mut Context<Self>| sign_key("grow", "expand", 1.9, 0.9, false).on_click(cx.listener(|desk, _, _, cx| desk.grow_flap(cx)));
        let head = |says: &'static str, more: Option<String>, cx: &mut Context<Self>| {
            row()
                .flex_none()
                .w_full()
                .gap(em(0.6))
                .mb(em(0.6))
                .child(strong(says, 1.3).font_family(display()))
                .children(more.map(|more| strong(more, 0.94).text_color(sheet().soft)))
                .child(div().flex_1())
                .child(grow(cx))
        };
        let inner = match of {
            Screen::Habits => column().w_full().child(head("Today", habits::small_sum(self), cx)).child(habits::small(WIDE - 2.0 * air, self, cx)),
            Screen::Moods => column().w_full().child(head("How are you?", None, cx)).child(moods::small(self, cx)),
            Screen::Money => div().relative().w_full().child(money::small(self, cx)).child(div().absolute().top_0().right_0().child(grow(cx))),
            Screen::Weather => div().relative().w_full().child(weather::small(self, cx)).child(div().absolute().top_0().right_0().child(grow(cx))),
            Screen::Clock => div().relative().w_full().child(clock::small(self, cx)).child(div().absolute().top_0().right_0().child(grow(cx))),
            _ => div().relative().w_full().child(calendar::small(self, cx)).child(div().absolute().top_0().right_0().child(grow(cx))),
        };
        let panel = panel()
            .id("the panel")
            .absolute()
            .left(px(left))
            .top(px(top - DROPS * (1.0 - out)))
            .w(px(WIDE))
            .max_h(px(self.space.1 - top - INSET))
            .opacity(out)
            .occlude()
            .shadow(shadow())
            .text_color(sheet().ink)
            .on_mouse_down_out(cx.listener(|desk, press: &MouseDownEvent, _, cx| {
                // A press on a part in the bar does what it does itself.
                let (x, y) = (f32::from(press.position.x), f32::from(press.position.y));
                let on_chip = desk.flap.spots.borrow().iter().any(|(of, at)| of.is_some() && at.has(x, y));
                if desk.flap.out.on && !on_chip {
                    desk.show_flap(None, cx);
                }
            }))
            .child(self.flap.mark(None))
            .child(div().id("in it").w_full().max_h(px(self.space.1 - top - INSET)).overflow_y_scroll().p(px(air)).child(inner));
        // A press beside it only puts it away.
        let beside = div().id("beside the panel").absolute().inset_0().when(self.flap.out.on, |beside| beside.occlude());
        Some(div().absolute().inset_0().child(beside).child(panel).into_any_element())
    }

    // Under the bar at the right, and beside the panel when that is there.
    pub(super) fn draw_notices(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let cards = clock::notices(NOTICE, self, cx)?;
        let panel = self.flap.spots.borrow().get(&self.flap.of).copied().filter(|_| self.flap.of.is_some()).map(in_area);
        let beside = panel.map_or(0.0, |chip| {
            let left = self.flap.of.map_or(INSET, |of| self.flap_left(of, chip));
            self.space.0 - INSET - left + INSET
        });
        let top = if self.stage == Stage::Bombers { mix(BAR_AIR, 0.0, self.outside.now()) + BAR + HANGS - RIM } else { INSET };
        Some(div().absolute().top(px(top)).right(px(INSET + beside * self.flap.out.now())).child(cards).into_any_element())
    }

    // ---- for the self-check ----

    pub fn flap_is(&self) -> Option<Screen> {
        self.flap.is_of()
    }

    pub fn chip_spot(&self, screen: Screen) -> Option<(f32, f32)> {
        let at = self.flap.spots.borrow().get(&Some(screen)).copied()?;
        Some((at.x + at.w / 2.0, at.y + at.h / 2.0))
    }

    pub fn has_forecast(&self) -> bool {
        matches!(self.brain.seen(&See::Weather), Some(Seen::Weather(_)))
    }
}

// Counted from the inner area, as the panes are.
fn in_area(at: Rect) -> Rect {
    Rect { x: at.x - RIM, y: at.y - RIM, ..at }
}
