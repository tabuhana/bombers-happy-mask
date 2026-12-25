// How loud everything is, each thing that sounds, and which speakers. A mark in the bar brings a panel out of the right side.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use bombers_shared::{Level, Press, SoundKind};
use gpui::{ScrollEvent, SharedString};

use super::*;

const PANEL: f32 = 310.0;
const AIR: f32 = 16.0;
const SLIDES: Duration = Duration::from_millis(340);
// The number beside the mark, while the wheel turns over it.
const NUMBER: f32 = 28.0;
const NUMBER_FADES: Duration = Duration::from_millis(200);
const NUMBER_STAYS: Duration = Duration::from_millis(1100);
const NOTCH: f32 = 5.0;
// What Windows scrolls for a notch of the wheel.
const NOTCH_SCROLLS: f32 = 3.0;

const EVERYTHING: &str = "Everything";
const USUAL: &str = "usual";

// What can be pressed, and of what. Nothing in particular is everything.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Spot {
    Mark,
    Track,
    Mute,
    Speakers,
}

pub(super) struct Volume {
    pub(super) out: Fade,
    number: Fade,
    puts_number_away: Option<Task<()>>,
    // What the wheel has turned that isn't a whole step yet.
    turned: f32,
    spots: Rc<RefCell<HashMap<(Spot, Option<String>), Rect>>>,
}

impl Default for Volume {
    fn default() -> Volume {
        Volume {
            out: Fade::still(false, SLIDES),
            number: Fade::still(false, NUMBER_FADES),
            puts_number_away: None,
            turned: 0.0,
            spots: Rc::default(),
        }
    }
}

impl Volume {
    pub(super) fn is_moving(&self) -> bool {
        self.out.is_moving() || self.number.is_moving()
    }

    fn mark(&self, spot: Spot, of: Option<&str>) -> impl IntoElement + use<> {
        let (spots, key) = (self.spots.clone(), (spot, of.map(str::to_owned)));
        canvas(
            move |bounds, _, _| {
                let ((x, y), size) = (inside(bounds.origin), bounds.size);
                spots.borrow_mut().insert(key, Rect { x, y, w: size.width.into(), h: size.height.into() });
            },
            |_, _, _, _| (),
        )
        .absolute()
        .inset_0()
    }

    fn at(&self, spot: Spot, of: Option<&str>) -> Option<Rect> {
        self.spots.borrow().get(&(spot, of.map(str::to_owned))).copied()
    }
}

fn knob(of: Option<&str>) -> f32 {
    if of.is_none() { 16.0 } else { 15.0 }
}

impl Desk {
    // As it was last chosen, also while the brain hasn't answered yet.
    pub(super) fn volume_of(&self, one: Option<&str>) -> f32 {
        if let Some(waits) = self.brain.waits("volume", one).and_then(|to| to.parse().ok()) {
            return waits;
        }
        let state = &self.brain.state;
        let is = match one {
            None => state.chosen.number("volume"),
            Some(id) => state.mixer.level(id).map(|level| level.volume),
        };
        is.unwrap_or(100.0) as f32
    }

    fn is_muted(&self, one: Option<&str>) -> bool {
        if let Some(waits) = self.brain.waits("mute", one) {
            return waits == "on";
        }
        let state = &self.brain.state;
        match one {
            None => state.chosen.word("mute") == Some("on"),
            Some(id) => state.mixer.level(id).is_some_and(|level| level.is_muted),
        }
    }

    fn choose_for(&mut self, id: &str, to: &str, one: Option<&str>, cx: &mut Context<Self>) {
        let what = Do::new(id).with(to);
        self.choose_it(if let Some(one) = one { what.for_app(one) } else { what }, cx);
    }

    fn mute(&mut self, one: Option<&str>, on: bool, cx: &mut Context<Self>) {
        self.choose_for("mute", if on { "on" } else { "off" }, one, cx);
    }

    // Turned up, it can be heard again.
    pub(super) fn turn_volume(&mut self, one: Option<&str>, to: f32, cx: &mut Context<Self>) {
        let to = to.clamp(0.0, 100.0).round();
        if to > 0.0 && self.is_muted(one) {
            self.mute(one, false, cx);
        }
        if self.volume_of(one) != to {
            self.choose_for("volume", &to.to_string(), one, cx);
        }
    }

    pub(super) fn drag_volume(&mut self, one: Option<&str>, x: f32, cx: &mut Context<Self>) {
        if let Some(track) = self.volume.at(Spot::Track, one) {
            let knob = knob(one);
            self.turn_volume(one, (x - track.x - knob / 2.0) / (track.w - knob) * 100.0, cx);
        }
    }

    fn wheel_volume(&mut self, wheel: &ScrollEvent, cx: &mut Context<Self>) {
        let line = 20.0;
        self.volume.turned += f32::from(wheel.delta.pixel_delta(px(line)).y) / (line * NOTCH_SCROLLS) * NOTCH;
        let whole = self.volume.turned.trunc();
        self.volume.turned -= whole;
        if whole != 0.0 {
            self.turn_volume(None, self.volume_of(None) + whole, cx);
        }
        self.volume.number.go(true);
        self.volume.puts_number_away = Some(cx.spawn(async move |desk, cx| {
            cx.background_executor().timer(NUMBER_STAYS).await;
            let _ = desk.update(cx, |desk, cx| {
                desk.volume.number.go(false);
                cx.notify();
            });
        }));
        cx.notify();
    }

    pub(super) fn show_volume(&mut self, on: bool, cx: &mut Context<Self>) {
        self.volume.out.go(on);
        cx.notify();
    }

    // Inside the window's rim.
    fn volume_at(&self) -> Rect {
        let (w, h) = self.space;
        Rect { x: w - INSET - PANEL, y: UNDER_BAR + INSET, w: PANEL, h: h - UNDER_BAR - INSET * 2.0 }
    }

    // Between the bar and the panel the mouse isn't off them yet.
    pub(super) fn volume_has(&self, (x, y): (f32, f32)) -> bool {
        self.volume.out.on && self.volume_at().grown(INSET, INSET).has(x, y)
    }

    // ---- drawing ----

    fn sign_of(&self, one: Option<&str>) -> &'static str {
        match self.volume_of(one) {
            _ if self.is_muted(one) => "sound-off",
            0.0 => "sound-off",
            low if low < 50.0 => "sound-low",
            _ => "sound",
        }
    }

    pub(super) fn volume_key(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let number = self.volume.number.now();
        key("sound")
            .relative()
            .w(px(PLACE + NUMBER * number))
            .when(self.volume.out.on, |key| key.bg(colours().on))
            .child(self.volume.mark(Spot::Mark, None))
            .child(icon(self.sign_of(None), 1.2, colours().ink))
            .when(number > 0.0, |key| {
                let says = strong(self.volume_of(None).to_string(), 0.86).text_right();
                key.child(div().w(px(NUMBER * number)).overflow_hidden().opacity(number).child(says))
            })
            .on_click(cx.listener(|desk, _, _, cx| desk.show_volume(!desk.volume.out.on, cx)))
            .on_scroll(cx.listener(|desk, wheel, _, cx| desk.wheel_volume(wheel, cx)))
    }

    pub(super) fn draw_volume(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let out = self.volume.out.now();
        if out == 0.0 {
            return None;
        }
        let at = self.volume_at();
        let at = Rect { x: at.x + (PANEL + INSET + 40.0) * (1.0 - out), ..at };
        let line = || div().h(px(1.0)).flex_none().bg(edge(false));
        let sounds = &self.brain.state.mixer.sounds;
        let speakers = self.speakers(cx);
        let rows = column()
            .id("volume")
            .size_full()
            .overflow_y_scroll()
            .p(px(AIR))
            .gap(px(AIR + 2.0))
            .child(self.volume_row(0, None, cx))
            .when(!sounds.is_empty(), |rows| {
                rows.child(line()).children(sounds.iter().enumerate().map(|(nth, level)| self.volume_row(nth + 1, Some(level), cx)))
            })
            .when(!speakers.is_empty(), |rows| rows.child(line()).child(column().flex_none().gap(px(6.0)).children(speakers)));
        let panel = at_rect(panel(), at)
            .occlude()
            .shadow(shadow())
            .text_color(colours().ink)
            // A press on the mark puts it away itself.
            .on_mouse_down_out(cx.listener(|desk, press: &MouseDownEvent, _, cx| {
                let (x, y) = inside(press.position);
                if !desk.volume.at(Spot::Mark, None).is_some_and(|mark| mark.has(x, y)) {
                    desk.show_volume(false, cx);
                }
            }))
            .child(rows);
        // A press beside it only puts it away.
        let beside = div().id("beside the volume").absolute().inset_0().when(self.volume.out.on, |beside| beside.occlude());
        Some(div().absolute().inset_0().child(beside).child(panel).into_any_element())
    }

    fn volume_row(&self, nth: usize, level: Option<&Level>, cx: &mut Context<Self>) -> Div {
        let one = level.map(|level| level.sound.id.as_str());
        let (volume, is_muted) = (self.volume_of(one), self.is_muted(one));
        let (ink, soft) = (if is_muted { colours().ink_soft } else { colours().ink }, colours().ink_soft);
        let name = level.map_or(EVERYTHING.into(), |level| SharedString::from(level.sound.name.clone()));
        let sign = level.map(|level| match level.sound.kind {
            SoundKind::Game => "pad",
            SoundKind::Town => "cube",
            SoundKind::Music => "music",
            SoundKind::Call | SoundKind::App => "sound",
        });
        let (mutes, takes) = (one.map(str::to_owned), one.map(str::to_owned));
        let thick = if one.is_none() { 8.0 } else { 5.0 };
        let (knob, long) = (knob(one), PANEL - (AIR + border()) * 2.0);
        let high = knob + 4.0;
        let along = (long - knob) * volume / 100.0;
        let bar = |w: f32| at_rect(div(), Rect { x: 0.0, y: (high - thick) / 2.0, w, h: thick }).rounded_full();
        // What is on, with the keys that whoever plays it takes.
        let song = level.map(|level| &level.sound).filter(|sound| self.brain.state.lock.shows_sound(sound)).and_then(|sound| {
            let song = sound.song.as_ref()?;
            let says = if song.by.is_empty() { song.title.clone() } else { format!("{}, {}", song.title, song.by) };
            let press = |id: &'static str, sign: &'static str| {
                row()
                    .id((id, nth))
                    .justify_center()
                    .size(px(26.0))
                    .flex_none()
                    .rounded(corners(border() + 5.0))
                    .cursor_pointer()
                    .hover(|key| key.bg(colours().hover))
                    .child(icon(sign, 1.1, colours().ink))
                    .on_click(cx.listener(move |desk, _, _, cx| desk.press_music(id, cx)))
            };
            // These are for whatever plays now, so only that one has them.
            let is_now = self.brain.state.mixer.now.as_deref() == Some(sound.id.as_str());
            let plays = if sound.is_playing { "pause" } else { "play" };
            let keys = is_now.then(|| {
                let has_next = sound.can.contains(&Press::Next);
                [Some(press("play-pause", plays)), has_next.then(|| press("next", "next"))].into_iter().flatten()
            });
            Some(row().gap(px(4.0)).child(one_line(words(says, 0.88)).flex_1()).children(keys.into_iter().flatten()))
        });
        column()
            .flex_none()
            .gap(px(4.0))
            .child(
                row()
                    .gap(px(10.0))
                    .children(sign.map(|sign| icon(sign, 1.28, ink)))
                    .child(one_line(strong(name, if one.is_none() { 1.06 } else { 0.94 })).flex_1().text_color(ink))
                    .child(words(volume.to_string(), 0.94).text_color(soft))
                    .child(
                        row()
                            .id(("mute", nth))
                            .relative()
                            .justify_center()
                            .size(px(26.0))
                            .flex_none()
                            .rounded(corners(border() + 5.0))
                            .hover(|key| key.bg(colours().hover))
                            .child(self.volume.mark(Spot::Mute, one))
                            .child(icon(self.sign_of(one), 1.28, ink))
                            .on_click(cx.listener(move |desk, _, _, cx| desk.mute(mutes.as_deref(), !is_muted, cx))),
                    ),
            )
            .children(song)
            .child(
                div()
                    .id(("volume of", nth))
                    .relative()
                    .w_full()
                    .h(px(high))
                    .cursor_pointer()
                    .child(self.volume.mark(Spot::Track, one))
                    .child(bar(long).bg(colours().on))
                    .child(bar(along + knob / 2.0).bg(if is_muted { soft } else { colours().accent }))
                    .child(at_rect(div(), Rect { x: along, y: 2.0, w: knob, h: knob }).rounded_full().bg(rgb(WHITE)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |desk, press: &MouseDownEvent, _, cx| {
                            desk.drag_volume(takes.as_deref(), inside(press.position).0, cx);
                            desk.hand = Some(Hand::Volume(takes.clone()));
                        }),
                    ),
            )
    }

    // Those that are there now. One that was chosen and is gone plays on the usual ones until it is back.
    fn speakers(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let state = &self.brain.state;
        let Some(there) = state.list.iter().find(|thing| thing.id == "speakers").map(|thing| thing.choices()) else { return Vec::new() };
        let wanted = self.brain.waits("speakers", None).or(state.chosen.word("speakers")).unwrap_or(USUAL);
        let chosen = there.iter().find(|one| one.id == wanted).map_or(USUAL, |one| one.id.as_str());
        let one = |(nth, one): (usize, &bombers_shared::Choice)| {
            let id = one.id.clone();
            row()
                .id(("speakers", nth))
                .relative()
                .h(px(42.0))
                .px(px(11.0))
                .gap(px(11.0))
                .rounded(corners(2.0))
                .border(px(2.0))
                .border_color(if one.id == chosen { colours().accent } else { rgba(0) })
                .bg(colours().well)
                .hover(|tile| tile.bg(colours().on))
                .child(self.volume.mark(Spot::Speakers, Some(&one.id)))
                .child(icon("speakers", 1.2, colours().ink))
                .child(one_line(strong(one.name.clone(), 0.92)).flex_1())
                .on_click(cx.listener(move |desk, _, _, cx| desk.choose_for("speakers", &id, None, cx)))
                .into_any_element()
        };
        there.iter().enumerate().map(one).collect()
    }

    // ---- for the self-check ----

    pub fn volume_is_out(&self) -> bool {
        self.volume.out.now() == 1.0
    }

    pub fn volume_is_away(&self) -> bool {
        self.volume.out.now() == 0.0
    }

    // Where in the window to press it, that far along.
    pub fn sound_spot(&self, spot: Spot, of: Option<&str>, along: f32) -> Option<(f32, f32)> {
        let at = self.volume.at(spot, of)?;
        let knob = if spot == Spot::Track { knob(of) } else { 0.0 };
        Some((at.x + RIM + knob / 2.0 + (at.w - knob) * along, at.y + RIM + at.h / 2.0))
    }
}
