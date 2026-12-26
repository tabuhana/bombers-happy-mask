// The widgets' other look, as it was drawn: all of the widget is one small picture in big dots (see `scene.rs`), in which what is shown is
// what moves, and the words lie in calm parts of it. They show the same as the plain ones do.

use bombers_shared::parts::{Runs, Timing};
use bombers_shared::see::{Day, Hour, Sky};
use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, FontWeight, Rgba, SharedString, Stateful, canvas, div, px, relative};
use jiff::civil::Time;
use jiff::{Timestamp, Zoned};

use super::weather::{HINT, Shown, credit, name_of, warm};
use super::{Screen, calendar, clock, fitness, habits, listens};
use crate::area::{Face, Letters};
use crate::board::{Size, Widget};
use crate::days;
use crate::desk::Desk;
use crate::desk::calendar::{Types, is_on_now};
use crate::desk::clock::{Rang, ends_at, left, seconds, time_of};
use crate::desk::moods::today;
use crate::desk::player::by_whom;
use crate::desk::scenes::Rests;
use crate::tree::Rect;
use crate::kit::{SMALL, hue, hue_of};
use crate::look::*;
use crate::region::region;
use crate::scene::balloon::{self, Flight};
use crate::scene::bay;
use crate::scene::garden::{self, Plant, Today};
use crate::scene::record::{self, Song};
use crate::scene::table::{self, BAND, COINS_FROM, HEAD, MARGIN, On, STEP};
use crate::scene::{Grid, Hues, Inks, Moon, READS, Shows, Sun};
use crate::theme::{blend, contrast};
use crate::writing::{Kind, Written};

// A dot is so big on a widget as it was drawn.
const DOT: f32 = 2.0;
// Weather has more to tell, so its dots are finer.
const FINER: f32 = 1.0;
// When there is no forecast to say when the sun rises and sets.
const DAY: (f32, f32) = (6.5, 18.5);

type Words = Vec<AnyElement>;

// A face, and what its words need to know of it.
struct Sheet {
    size: Size,
    grid: Grid,
    // How much bigger the letters are than on a widget as it was drawn. They don't grow as much as it does.
    k: f32,
    // How many letters wide it is.
    wide: f32,
    hues: Hues,
    rests: Rests,
}

pub fn face(desk: &Desk, id: u32, widget: Widget, at: Rect, cx: &mut Context<Desk>) -> AnyElement {
    let rim = (frame_rim() + border()) * 2.0;
    let (w, h) = (at.w - rim, at.h - rim);
    let (grows, screens) = (at.w / widget.size.is().0, desk.scenes.scale);
    let is = if widget.screen == Screen::Weather { FINER } else { DOT };
    let dot = (is * grows * screens).round().max(1.0) as u32;
    let real = |is: f32| (is * screens).round().max(1.0) as u32;
    let k = grows.clamp(0.8, 1.25);
    let on = Sheet {
        size: widget.size,
        grid: Grid::covering(real(w), real(h), dot, widget.size),
        k,
        wide: w / f32::from(em(k)),
        hues: Hues::of(&sheet(), worn().scenery),
        rests: Rests::default(),
    };
    let mut label = None;
    let drawn = match widget.screen {
        Screen::Clock => on.clock(desk, cx),
        Screen::Habits => on.habits(desk, cx),
        Screen::Music => {
            label = desk.music().and_then(|music| music.now.as_ref()?.cover.as_ref()).and_then(|file| desk.scenes.cover(file, record::label_of(on.grid)));
            on.music(desk, cx)
        }
        Screen::Calendar => on.calendar(desk, cx),
        Screen::Money => on.money(desk, cx),
        Screen::Fitness => on.food(desk, cx),
        Screen::Notebook => on.note(desk, id, cx),
        Screen::Weather => on.weather(desk, cx),
        Screen::Moods | Screen::Terminal | Screen::Monitor => None,
    };
    let face = div().relative().size_full().overflow_hidden();
    let Some((shows, words)) = drawn else { return face.into_any_element() };
    let picture = desk.scenes.picture(id, shows, on.hues, widget.size, dot, paper_corners(0.0), on.rests, label);
    face.child(picture).children(words).into_any_element()
}

fn hour_of(time: Time) -> f32 {
    f32::from(time.hour()) + f32::from(time.minute()) / 60.0
}

fn hour_now() -> f32 {
    hour_of(Zoned::now().time())
}

// The hours of the big Weather, one after the other.
const HOURS: usize = 24;
// Near sunrise and sunset it says when.
const NEARLY: f32 = 0.7;

// How full it is at that phase. A day on which it doesn't rise or set has it up until midnight, or from there.
fn moon_of(day: &Day, is_south: bool) -> Option<Moon> {
    let moon = &day.moon;
    if moon.rise.is_none() && moon.set.is_none() {
        return None;
    }
    let full = (1.0 - (moon.phase * std::f64::consts::TAU).cos()) / 2.0;
    Some(Moon { full: full as f32, lit_left: (moon.phase > 0.5) != is_south, rise: moon.rise.map_or(0.0, hour_of), set: moon.set.map_or(23.99, hour_of) })
}

fn sun(desk: &Desk) -> Sun {
    let Some(day) = desk.forecast().and_then(|weather| weather.days.first()) else { return Sun { both: Some(DAY), is_up: true } };
    Sun { both: day.sunrise.zip(day.sunset).map(|(rise, set)| (hour_of(rise), hour_of(set))), is_up: desk.forecast().is_some_and(|weather| weather.now.is_day) }
}

fn part(dots: i32, of: i32) -> gpui::DefiniteLength {
    relative(dots as f32 / of as f32)
}

impl Sheet {
    // Nothing that moves comes here.
    fn calm(&self, is_top: bool) -> impl IntoElement + use<> {
        let rests = self.rests.clone();
        canvas(move |at, _, _| rests.borrow_mut().push((at, is_top)), |_, _, _, _| ()).absolute().inset_0()
    }

    fn is_big(&self) -> bool {
        self.size == Size::Big
    }

    fn is_wide(&self) -> bool {
        self.size == Size::Wide
    }

    fn e(&self, n: f32) -> gpui::Pixels {
        em(n * self.k)
    }

    fn say(&self, text: impl Into<SharedString>, size: f32, ink: Rgba) -> Div {
        strong(text, size * self.k).line_height(relative(1.25)).text_color(ink).whitespace_nowrap()
    }

    // One that is cut short where there is no more room.
    fn fits(&self, text: impl Into<SharedString>, size: f32, ink: Rgba) -> Div {
        self.say(text, size, ink).min_w_0().truncate()
    }

    fn number(&self, text: impl Into<SharedString>, half: Option<&'static str>, ink: Rgba) -> Div {
        let text: SharedString = text.into();
        let most: f32 = if self.is_big() { 3.6 } else { 2.75 };
        let room = (if self.is_wide() { 0.6 } else { 1.0 }) * self.wide - 1.6;
        let long = text.chars().count() as f32 * 0.58 + half.map_or(0.0, |_| 0.7);
        let size = most.min(room / long);
        div()
            .flex()
            .items_baseline()
            .gap(self.e(0.12))
            .text_color(ink)
            .child(big(text, size * self.k).line_height(relative(1.0)).whitespace_nowrap())
            .children(half.map(|half| self.say(half, size * 0.42, ink)))
    }

    // In the theme's lightest and darkest, so it is seen on any picture.
    fn key(&self, id: impl Into<gpui::ElementId>, sign: Option<&'static str>, name: Option<&'static str>) -> Stateful<Div> {
        let (on, ink) = (self.hues.pale, self.hues.dark);
        row()
            .id(id)
            .justify_center()
            .flex_none()
            .h(self.e(1.6))
            .gap(self.e(0.3))
            .rounded(small_corners(SMALL))
            .bg(on)
            .cursor_pointer()
            .hover(|key| key.bg(blend(on, ink, 0.16)))
            .children(sign.map(|sign| icon(sign, if name.is_some() { 0.72 } else { 0.86 } * self.k, ink)))
            .when_some(name, |key, name| key.px(self.e(0.62)).child(self.say(name, 0.86, ink)))
            .when(name.is_none(), |key| key.w(self.e(1.75)))
    }

    // What stands at the top left, in a column.
    fn at_top(&self, what: Div) -> AnyElement {
        let what = what.relative().flex().flex_col().items_start().min_w_0().child(self.calm(true));
        div().absolute().left(self.e(0.8)).right(self.e(0.8)).top(self.e(0.62)).flex().items_start().child(what).into_any_element()
    }

    fn at_foot(&self, keys: Div) -> Div {
        div().absolute().bottom(self.e(0.7)).left(self.e(0.8)).child(keys.relative().flex().gap(self.e(0.35)).child(self.calm(false)))
    }

    // ---- a timer is a balloon ----

    fn clock(&self, desk: &Desk, cx: &mut Context<Desk>) -> Option<(Shows, Words)> {
        let all = desk.clock_seen()?;
        let mut flies: Vec<Flies> = desk.clock.rung().map(Flies::rang).collect();
        let focus = desk.dial_now();
        if focus.is_on {
            let gone = 1.0 - focus.left as f32 / focus.long as f32;
            flies.push(Flies {
                name: if focus.is_break { "Break" } else { "Focus" }.into(),
                is: seconds(focus.left),
                line: focus.ends.as_ref().map(|ends| format!("Ends {ends}")),
                flight: if focus.runs { Flight::Comes(gone) } else { Flight::Hangs(gone) },
                pauses: Some(if focus.runs { Timing::PauseFocus } else { Timing::Focus }),
                stops: Stops::Timer(Timing::StopFocus),
            });
        }
        let now = Timestamp::now();
        let mut timers: Vec<_> = all.timers.iter().collect();
        timers.sort_by_key(|timer| (matches!(timer.runs, Runs::Left(_)), left(timer.runs, now)));
        flies.extend(timers.into_iter().map(|timer| {
            let (is_left, id) = (left(timer.runs, now), timer.id.clone());
            let gone = 1.0 - is_left as f32 / timer.long.max(1) as f32;
            let runs = matches!(timer.runs, Runs::Until(_));
            Flies {
                name: clock::name_of(timer),
                is: seconds(is_left),
                line: ends_at(timer.runs).map(|ends| format!("Ends {ends}")),
                flight: if runs { Flight::Comes(gone) } else { Flight::Hangs(gone) },
                pauses: Some(if runs { Timing::Pause { id: id.clone() } } else { Timing::Resume { id: id.clone() } }),
                stops: Stops::Timer(Timing::Stop { id }),
            }
        }));
        flies.truncate(if self.is_wide() { 3 } else { 1 });
        let flights = if flies.is_empty() { vec![Flight::Tied] } else { flies.iter().map(|one| one.flight).collect() };
        let spec = balloon::Spec { hour: hour_now(), sun: sun(desk), flights };
        let (_, Inks { ink, soft }) = balloon::look(&spec, self.hues);
        let first = flies.first();
        let head = match first {
            None => {
                let (time, half) = clock::time_apart();
                div().child(self.say(Zoned::now().strftime("%A").to_string(), 0.93, ink)).child(self.number(time, half, ink).mt(self.e(0.08)))
            }
            Some(first) => {
                // Why it stands still is said on all of them. When it ends only where there is room.
                let stands = !matches!(first.flight, Flight::Comes(_));
                let line = if matches!(first.flight, Flight::Hangs(_)) { Some("Paused".to_owned()) } else { first.line.clone().filter(|_| stands || self.size != Size::Small) };
                div()
                    .child(self.fits(first.name.clone(), 0.93, ink).max_w(self.e(self.wide - 1.6)))
                    .child(self.number(first.is.clone(), None, ink).mt(self.e(0.08)))
                    .children(line.map(|line| self.say(line, 0.8, soft).mt(self.e(0.2))))
            }
        };
        let keys = div().flex().gap(self.e(0.35)).mt(self.e(0.7));
        let keys = match first {
            _ if !self.is_big() => None,
            None => Some(keys.child(self.key("focus", Some("play"), Some("Focus")).on_click(listens(cx, |desk, cx| desk.time_it(Timing::Focus, cx))))),
            Some(first) => {
                let runs = matches!(first.flight, Flight::Comes(_));
                let pauses = first.pauses.clone().map(|to| {
                    let key = self.key("pause", Some(if runs { "pause" } else { "play" }), Some(if runs { "Pause" } else { "Go on" }));
                    key.on_click(listens(cx, move |desk, cx| desk.time_it(to.clone(), cx)))
                });
                let stops = first.stops.clone();
                let stop = self.key("stop", None, Some(if matches!(stops, Stops::Rang(_)) { "Put away" } else { "Stop" }));
                Some(keys.children(pauses).child(stop.on_click(listens(cx, move |desk, cx| match &stops {
                    Stops::Rang(nth) => desk.done_with(*nth, cx),
                    Stops::Timer(to) => desk.time_it(to.clone(), cx),
                }))))
            }
        };
        let mut words = vec![self.at_top(head.children(keys))];
        // The others have their words beside them.
        let field = balloon::Field::new(self.grid);
        for (nth, one) in flies.iter().enumerate().skip(1) {
            let there = field.at(&spec.flights, nth);
            words.push(
                div()
                    .absolute()
                    .left(part(there.x + field.r + 3, self.grid.w))
                    .top(part(there.y - field.r + 1, self.grid.h))
                    .max_w(self.e(5.0))
                    .child(self.calm(false))
                    .child(self.fits(one.name.clone(), 0.78, ink).line_height(relative(1.15)))
                    .child(self.say(one.is.clone(), 0.78, soft).line_height(relative(1.15)))
                    .into_any_element(),
            );
        }
        Some((Shows::Balloons(spec), words))
    }

    // ---- the town on the bay ----

    fn weather(&self, desk: &Desk, cx: &mut Context<Desk>) -> Option<(Shows, Words)> {
        let Some(weather) = desk.forecast() else {
            let quiet = bay::Spec { hour: 12.0, sun: Sun { both: Some(DAY), is_up: true }, moon: None, sky: Sky::Clear, wind: 0.0, wind_from: 0.0, rain: 0.0, is_quiet: true };
            let (_, bay::Words { top, .. }) = bay::look(&quiet, self.hues, self.is_big());
            let says = match (desk.waits_for_town(), desk.no_forecast()) {
                (Some(name), None) => div().child(self.fits(name.to_owned(), 0.93, top.ink)),
                (_, Some(_)) => div().child(self.key("find a town", Some("search"), Some(HINT)).on_click(listens(cx, Desk::find_town))),
                _ => return None,
            };
            return Some((Shows::Bay(quiet), vec![self.at_top(says)]));
        };
        let shown = Shown::of(weather);
        let hours = &shown.hours[..shown.hours.len().min(HOURS)];
        let pulled = Some(desk.pulled_hour()).filter(|nth| self.is_big() && (1..hours.len()).contains(nth));
        let now = &weather.now;
        let first = hours.first();
        let rain = |hour: &Hour| hour.rain as f32;
        let (time, sky, degrees, is_day, wind, from, wet, date) = match pulled {
            Some(nth) => {
                let hour = hours[nth];
                (hour.time, hour.sky, hour.degrees, hour.is_day, hour.wind, hour.wind_from, rain(hour), hour.day)
            }
            None => (shown.now.time(), now.sky, now.degrees, now.is_day, now.wind, now.wind_from, first.map_or(0.0, |hour| rain(hour)), shown.now.date()),
        };
        let day = weather.days.iter().find(|day| day.day == date).or(shown.days.first().copied());
        let light = day.and_then(|day| day.sunrise.zip(day.sunset));
        let spec = bay::Spec {
            hour: hour_of(time),
            sun: Sun { both: light.map(|(rise, set)| (hour_of(rise), hour_of(set))), is_up: is_day },
            moon: day.and_then(|day| moon_of(day, desk.is_in_the_south())),
            sky,
            wind: wind as f32,
            wind_from: from as f32,
            rain: wet,
            is_quiet: false,
        };
        let (_, says) = bay::look(&spec, self.hues, self.is_big());
        let Inks { ink, soft } = says.top;
        let is_near = |light: Time| (hour_of(light) - spec.hour).abs() < NEARLY && !crate::scene::is_wet(sky);
        let line = match (pulled, light) {
            (Some(_), _) => format!("{} · {}", region().hour(time.hour()), name_of(sky)),
            (_, Some((rise, _))) if is_near(rise) => format!("Sunrise {}", region().time(rise)),
            (_, Some((_, set))) if is_near(set) => format!("Sunset {}", region().time(set)),
            _ => name_of(sky).to_owned(),
        };
        let who = column()
            .relative()
            .min_w_0()
            .child(self.calm(true))
            .child(self.fits(weather.place.clone(), 0.93, ink))
            .child(self.fits(line, 0.8, soft))
            .children(shown.high_and_low().filter(|_| self.is_wide()).map(|both| self.say(both, 0.8, soft)));
        let is = warm(degrees);
        let size = if self.is_big() { 3.6 } else { 2.75 } * self.k;
        let number = |text: String| big(text, size).line_height(relative(1.0)).text_color(ink).whitespace_nowrap();
        // The one before rolls away upwards and the new one comes after it.
        let rolls = desk.rolls_from().filter(|_| self.is_big());
        let along = rolls.map_or(1.0, |(_, along)| along);
        let number = div()
            .relative()
            .flex_none()
            .overflow_hidden()
            .child(self.calm(true))
            .child(number(is.clone()).relative().top(em(size * 1.05 * (1.0 - along))))
            .children(rolls.map(|(was, along)| number(was.to_owned()).absolute().right_0().top(em(size * -1.05 * along))));
        let head = div().absolute().left(self.e(0.8)).right(self.e(0.8)).top(self.e(0.62)).flex().items_start().justify_between().gap(self.e(0.6)).child(who).child(number);
        let made = credit("who made it", 0.62 * self.k, says.foot.soft).relative().line_height(relative(1.25)).child(self.calm(false));
        let made = div().absolute().left(self.e(0.8)).bottom(self.e(0.3)).flex().child(made);
        let mut words = vec![head.into_any_element(), made.into_any_element()];
        if self.is_big() {
            words.push(self.hours(hours, pulled.unwrap_or(0), is, says, cx));
        }
        Some((Shows::Bay(spec), words))
    }

    // How warm each of them is. The whole picture goes to the one under the mouse, and back to now when it leaves.
    fn hours(&self, hours: &[&Hour], on: usize, is: String, says: bay::Words, cx: &mut Context<Desk>) -> AnyElement {
        let ends = |pick: fn(f64, f64) -> f64, from: f64| hours.iter().map(|hour| hour.degrees).fold(from, pick);
        let (low, high) = (ends(f64::min, f64::INFINITY) - 1.0, ends(f64::max, f64::NEG_INFINITY));
        let Inks { ink, soft } = says.foot;
        let bars = hours.iter().enumerate().map(|(nth, hour)| {
            let share = 0.16 + 0.84 * ((hour.degrees - low) / (high - low).max(1.0)) as f32;
            let name = match nth {
                0 => Some("Now".to_owned()),
                _ if nth % 6 == 0 => Some(region().hour(hour.time.hour())),
                _ => None,
            };
            let is_on = nth == on;
            let sign = match hour.sky {
                Sky::Drizzle | Sky::Rain | Sky::Storm => "drop",
                Sky::Snow => "snow",
                Sky::Cloudy | Sky::Fog => "cloud",
                Sky::Clear | Sky::Partly => if hour.is_day { "sun" } else { "moon" },
            };
            let is = is.clone();
            div()
                .id(("hour", nth))
                .relative()
                .flex_1()
                .h_full()
                .on_hover(cx.listener(move |desk, is_there: &bool, _, cx| {
                    if *is_there {
                        desk.pull_to_hour(nth, is.clone(), cx);
                    }
                }))
                .child(div().absolute().left(self.e(0.07)).right(self.e(0.07)).bottom(self.e(1.3)).h(self.e(1.75 * share)).rounded_t(self.e(0.1)).bg(if is_on { ink } else { says.bar }))
                .when(is_on, |hour| hour.child(div().absolute().left_0().right_0().bottom(self.e(3.15)).flex().justify_center().child(icon(sign, 1.05 * self.k, ink))))
                .children(name.map(|name| div().absolute().left_0().bottom_0().child(self.say(name, 0.7, if is_on { ink } else { soft }))))
        });
        div()
            .id("hours")
            .absolute()
            .left(self.e(0.8))
            .right(self.e(0.8))
            .bottom(self.e(1.3))
            .h(self.e(4.3))
            .flex()
            .child(self.calm(false))
            .children(bars.collect::<Vec<_>>())
            .on_hover(cx.listener(move |desk, is_there: &bool, _, cx| {
                if !is_there {
                    desk.pull_to_hour(0, is.clone(), cx);
                }
            }))
            .into_any_element()
    }

    // ---- a habit is a plant ----

    fn habits(&self, desk: &Desk, cx: &mut Context<Desk>) -> Option<(Shows, Words)> {
        let all = desk.habits_of(today().year())?;
        let shown: Vec<_> = all.habits.iter().take(if self.size == Size::Small { 3 } else { 5 }).collect();
        let plants = shown.iter().map(|habit| Plant {
            colour: habits::hue_is(habit),
            kept: habit.kept,
            run: habit.streak,
            today: match desk.done_today(habit) {
                _ if desk.is_met_today(habit) => Today::Met,
                Some(done) if done > 0.0 => Today::Partly,
                _ => Today::Nothing,
            },
        });
        let spec = garden::Spec { hour: hour_now(), sun: sun(desk), plants: plants.collect() };
        let (_, garden::Words { top, earth }) = garden::look(&spec, self.hues);
        let done = if shown.is_empty() { "None yet".to_owned() } else { format!("{} of {} today", habits::met(all, desk), all.habits.len()) };
        let head = self.at_top(div().child(self.say("Habits", 0.93, top.ink)).child(self.say(done, 0.8, top.soft)));
        if shown.is_empty() {
            let key = self.key("new habit", Some("plus"), Some("New habit")).on_click(listens(cx, Desk::open_habits_to_make));
            return Some((Shows::Garden(spec), vec![head, self.at_foot(div().child(key)).bottom(self.e(0.35)).into_any_element()]));
        }
        let (name, run) = if self.is_big() { (0.82, 0.74) } else { (0.74, 0.68) };
        let names = shown.iter().map(|habit| {
            let days = if habit.streak == 1 { "1 day".to_owned() } else { format!("{} days", habit.streak) };
            let line = |text: Div| div().w_full().flex().justify_center().child(text.line_height(relative(1.2)));
            column().flex_1().min_w_0().px(px(1.0)).child(line(self.fits(habit.habit.is.name.clone(), name, earth.ink))).child(line(self.say(days, run, earth.soft)))
        });
        let beds = div().absolute().left_0().right_0().bottom(self.e(0.3)).flex().child(self.calm(false)).children(names.collect::<Vec<_>>());
        Some((Shows::Garden(spec), vec![head, beds.into_any_element()]))
    }

    // ---- the record that is on ----

    fn music(&self, desk: &Desk, cx: &mut Context<Desk>) -> Option<(Shows, Words)> {
        let music = desk.music()?;
        let track = music.now.as_ref();
        let (at, length) = (desk.position(music), track.and_then(|track| track.length).filter(|length| *length > 0.0 && !music.is_live));
        // The arm moves by a dot at a time, so its place needn't be known better than that.
        let gone = length.map(|length| ((at / length).clamp(0.0, 1.0) * 200.0).round() as f32 / 200.0);
        let spec = record::Spec { song: track.map(|_| Song { gone, plays: music.is_playing && !music.is_loading }) };
        let (_, Inks { ink, soft }) = record::look(self.hues);
        let (x0, _, _, y1) = record::player(self.grid);
        let words = div().absolute().left(self.e(0.8)).flex().flex_col().text_color(ink).child(self.calm(true));
        let words = if self.is_big() { words.right(self.e(0.8)).top(part(y1 + 5, self.grid.h)) } else { words.top(self.e(0.62)).right(part(self.grid.w - x0 + 3, self.grid.w)) };
        let words = match track {
            None => words.child(self.say("Music", 0.93, ink)).child(self.say("Nothing playing", 0.8, soft)),
            Some(track) => {
                let far = match length {
                    Some(length) => format!("{} of {}", seconds(at as u64), seconds(length as u64)),
                    None => if music.is_live { "Live" } else { "" }.to_owned(),
                };
                let is_paused = !music.is_playing && !music.is_loading;
                words
                    .child(self.say(track.song.title.clone(), 0.93, ink).whitespace_normal().line_clamp(2))
                    .children(by_whom(track).map(|by| self.fits(by, 0.8, soft)))
                    .when(!far.is_empty(), |words| words.child(self.say(far, 0.8, soft)))
                    .when(is_paused, |words| words.child(self.say("Paused", 0.8, soft)))
            }
        };
        let press = |id: &'static str, sign: &'static str, cx: &mut Context<Desk>| self.key(id, Some(sign), None).on_click(listens(cx, move |desk, cx| desk.press_music(id, cx)));
        let keys = match track {
            Some(_) => div().child(press("previous", "previous", cx)).child(press("play-pause", if music.is_playing { "pause" } else { "play" }, cx)).child(press("next", "next", cx)),
            None if music.next.is_some() => div().child(self.key("play-pause", Some("play"), Some("Play")).on_click(listens(cx, |desk, cx| desk.press_music("play-pause", cx)))),
            // There is nothing to play yet. The player it opens has all the stations.
            None => div().child(self.key("find music", Some("search"), Some("Find")).on_click(listens(cx, |desk, cx| desk.open(Screen::Music, None, cx)))),
        };
        let keys = self.at_foot(keys);
        let keys = if self.is_big() { div().absolute().right_0().bottom_0().w_full().h_full().flex().justify_end().items_end().child(keys.relative().left_auto().bottom_auto().mr(self.e(0.8)).mb(self.e(0.7))) } else { keys };
        Some((Shows::Record(spec), vec![words.into_any_element(), keys.into_any_element()]))
    }

    // ---- on the table ----

    fn calendar(&self, desk: &Desk, cx: &mut Context<Desk>) -> Option<(Shows, Words)> {
        let (now, grid) = (today(), self.grid);
        let all = desk.calendar_of(now.year())?;
        let events = calendar::next(all, if self.size == Size::Small { 1 } else { 5 });
        let year = f32::from(now.days_in_year());
        let left = 1.0 - f32::from(now.day_of_year()) / year;
        let on = On::Calendar { left, events: events.iter().map(|event| calendar::event_hue(&event.is)).collect() };
        let (_, table::Words { desk: Inks { ink, soft }, band, paper }) = table::look(self.hues);
        let lies = table::block(grid);
        let beside = table::thickness(left) + 6;
        let page = |top: i32| div().absolute().left(part(lies.x0 + 3, grid.w)).right(part(grid.w - lies.x1 + 1, grid.w)).top(part(top, grid.h));
        let month = page(lies.y0 + 2).h(part(BAND - 2, grid.h)).flex().items_center().child(self.fits(days::month_name(now), 0.86, band.ink));
        let number = big(now.day().to_string(), if self.is_big() { 3.0 } else { 2.75 } * self.k).line_height(relative(1.0));
        let weekday = Zoned::now().strftime("%A").to_string();
        let day = page(lies.y0 + BAND + 4).flex().items_baseline().gap(self.e(0.35)).text_color(paper.ink).child(number).child(self.fits(weekday, 0.9, paper.soft));
        let mut words = vec![month.into_any_element(), day.into_any_element()];
        let until = |event: &bombers_shared::parts::Event| event.until.map(|until| format!("until {}", region().time(until)));
        if self.size == Size::Small {
            let next = match events.first() {
                None => "Nothing coming up".to_owned(),
                Some(event) if is_on_now(event) => [Some(event.is.name.clone()), until(&event.is)].into_iter().flatten().collect::<Vec<_>>().join(", "),
                Some(event) => event.is.time.map_or_else(|| event.is.name.clone(), |time| format!("{} {}", region().time(time), event.is.name)),
            };
            let next = div().absolute().left(part(lies.x0 + 3, grid.w)).right(part(grid.w - lies.x1 + 1, grid.w)).bottom(part(grid.h - lies.y1 + 3, grid.h)).child(self.fits(next, 0.8, paper.soft));
            words.push(next.into_any_element());
            return Some((Shows::Table(on), words));
        }
        let rows = events.iter().map(|event| {
            let is_now = is_on_now(event);
            let when = if is_now { "Now".to_owned() } else { event.is.time.map_or_else(|| "All day".to_owned(), |time| region().time(time)) };
            row()
                .w_full()
                .gap(self.e(0.42))
                .child(div().flex_none().size(self.e(0.46)).rounded(self.e(0.1)).bg(calendar::event_hue(&event.is)))
                .child(self.say(when, 0.84, soft).flex_none().w(self.e(if region().is_twelve { 3.9 } else { 2.9 })))
                .child(self.fits(event.is.name.clone(), 0.84, ink))
                .children(until(&event.is).filter(|_| is_now).map(|until| self.say(until, 0.77, soft).flex_none()))
        });
        let rows: Vec<_> = rows.collect();
        let is_free = rows.is_empty();
        let list = column().absolute().right(self.e(0.7)).gap(self.e(0.27));
        let list = if self.is_wide() { list.left(part(lies.x1 + beside, grid.w)).top(self.e(0.62)) } else { list.left(self.e(0.8)).top(part(lies.y1 + beside, grid.h)) };
        let add = self.key("new event", Some("plus"), Some("New event")).on_click(listens(cx, |desk, cx| {
            desk.show_calendar(cx);
            desk.type_in_calendar(Types::Add, cx);
        }));
        // The key lies at the foot, as all of them do.
        if is_free {
            words.push(list.child(self.say("Nothing coming up", 0.84, ink)).into_any_element());
            let from = if self.is_wide() { part(lies.x1 + beside, grid.w) } else { self.e(0.8).into() };
            words.push(div().absolute().left(from).bottom(self.e(0.7)).child(add).into_any_element());
        } else {
            words.push(list.children(rows).into_any_element());
        }
        Some((Shows::Table(on), words))
    }

    fn money(&self, desk: &Desk, cx: &mut Context<Desk>) -> Option<(Shows, Words)> {
        let (money, coin) = (desk.money_now()?, desk.coin());
        let shown: Vec<_> = money.budgets.iter().take(6).collect();
        let is_left = |one: &bombers_shared::parts::Spent| one.budget.is.a_month - one.spent;
        let stacks = shown.iter().map(|one| (hue(one.budget.is.colour, &one.budget.is.what_for), is_left(one) as f32 / one.budget.is.a_month.max(1) as f32));
        let on = On::Coins(stacks.collect());
        let (look, table::Words { desk: Inks { ink, soft }, .. }) = table::look(self.hues);
        let ground = look[crate::scene::WALL];
        let Some(left) = money.left.filter(|_| !shown.is_empty()) else {
            let head = self.at_top(div().child(self.say("Money", 0.93, ink)).child(self.say("No budgets yet", 0.8, soft)));
            let key = self.key("new budget", Some("plus"), Some("New budget")).on_click(listens(cx, Desk::open_money_to_make));
            return Some((Shows::Table(on), vec![head, self.at_foot(div().child(key)).into_any_element()]));
        };
        // Past a budget it is red, where that can be read here. The minus says it too.
        let over = if contrast(self.hues.red, ground) >= READS { self.hues.red } else { ink };
        let whole: i64 = money.budgets.iter().map(|one| one.budget.is.a_month).sum();
        let head = div()
            .child(self.say(format!("Left in {}", days::month_name(today())), 0.93, ink))
            .child(self.number(coin.whole(left), None, if left < 0 { over } else { ink }).mt(self.e(0.08)))
            .child(self.say(format!("of {}", coin.whole(whole)), 0.8, soft).mt(self.e(0.2)));
        let mut words = vec![self.at_top(head)];
        if self.is_wide() {
            let names = shown.iter().map(|one| {
                let left = is_left(one);
                let line = |text: Div| div().w_full().flex().justify_center().child(text.line_height(relative(1.2)));
                column()
                    .flex_1()
                    .min_w_0()
                    .px(px(1.0))
                    .child(line(self.fits(one.budget.is.what_for.clone(), 0.7, ink)))
                    .child(line(self.say(coin.whole(left), 0.66, if left < 0 { over } else { soft })))
            });
            let beds = div().absolute().left(part(COINS_FROM, self.grid.w)).right(part(4, self.grid.w)).bottom(self.e(0.4)).flex().children(names.collect::<Vec<_>>());
            words.push(beds.into_any_element());
        }
        Some((Shows::Table(on), words))
    }

    fn food(&self, desk: &Desk, cx: &mut Context<Desk>) -> Option<(Shows, Words)> {
        let food = desk.food_on(today())?;
        let (now, goal) = (fitness::eaten_on(food, today()), fitness::goal_of(food));
        let three = fitness::three(&now);
        let energy = [three[0].1 * 4.0, three[1].1 * 4.0, three[2].1 * 9.0];
        let sum: f64 = energy.iter().sum();
        let parts = if sum > 0.0 { three.iter().zip(energy).map(|((.., hue), is)| (*hue, (is / sum) as f32)).collect() } else { vec![(self.hues.orange, 1.0)] };
        // Without an aim all of it is what there is.
        let share = goal.map_or(if now.calories > 0.0 { 1.0 } else { 0.0 }, |goal| (now.calories / goal.calories) as f32);
        let on = On::Plate { share, parts };
        let (_, table::Words { desk: Inks { ink, soft }, .. }) = table::look(self.hues);
        let line = goal.map_or_else(|| "kcal today".to_owned(), |goal| format!("of {} kcal", fitness::whole(goal.calories)));
        let key = if now.calories <= 0.0 {
            Some(self.key("add food", Some("plus"), Some("Add food")).on_click(listens(cx, |desk, cx| {
                desk.show_fitness(crate::desk::fitness::Side::Food, cx);
                desk.type_in_fitness(crate::desk::fitness::Types::Add, cx);
            })))
        } else if goal.is_none() {
            Some(self.key("set a goal", Some("target"), Some("Set a goal")).on_click(listens(cx, Desk::open_goal_of_food)))
        } else {
            None
        };
        let head = div()
            .child(self.say("Food", 0.93, ink))
            .child(self.number(fitness::whole(now.calories), None, ink).mt(self.e(0.08)))
            .child(self.say(line, 0.8, soft).mt(self.e(0.2)))
            .children(key.map(|key| key.mt(self.e(0.7))));
        let mut words = vec![self.at_top(head)];
        if self.is_wide() {
            let aims = goal.map(|goal| fitness::three(&goal));
            let rows = three.iter().enumerate().map(|(nth, (name, is, hue))| {
                let of = aims.map(|aims| aims[nth].1).filter(|of| *of > 0.0);
                let says = of.map_or_else(|| format!("{} g", fitness::whole(*is)), |of| format!("{} of {} g", fitness::whole(*is), fitness::whole(of)));
                div()
                    .flex()
                    .items_start()
                    .gap(self.e(0.4))
                    .child(div().flex_none().mt(self.e(0.28)).size(self.e(0.46)).rounded(self.e(0.1)).bg(*hue))
                    .child(column().child(self.say(*name, 0.84, ink)).child(self.say(says, 0.77, soft)))
            });
            let (cx, _, r) = table::plate(self.grid);
            let from = part(cx + r + 14, self.grid.w);
            words.push(div().absolute().left(from).right_0().top_0().bottom_0().flex().flex_col().justify_center().gap(self.e(0.4)).children(rows.collect::<Vec<_>>()).into_any_element());
        }
        Some((Shows::Table(on), words))
    }

    // Pressed anywhere else it opens the page.
    fn note(&self, desk: &Desk, id: u32, cx: &mut Context<Desk>) -> Option<(Shows, Words)> {
        let grid = self.grid;
        let (name, lines) = desk.note_says(id)?;
        let (_, table::Words { paper: Inks { ink, soft }, .. }) = table::look(self.hues);
        let on = On::Card(hue_of(&name));
        let lies = table::card(grid);
        let head = lies.y0 + HEAD;
        let across = |what: Div| what.absolute().left(part(MARGIN + lies.x0 + 3, grid.w)).right(part(grid.w - lies.x1 + 1, grid.w));
        let title = big(name, self.k).font_family(serif()).font_weight(FontWeight::BOLD).text_color(ink).min_w_0().truncate().line_height(relative(1.3));
        let mut words = vec![across(row()).top(part(lies.y0 + 2, grid.h)).h(part(HEAD - 3, grid.h)).child(title).into_any_element()];
        let Some(lines) = lines else {
            let key = self.key("first page", Some("plus"), Some("New page"));
            words.push(across(row()).top(part(head, grid.h)).bottom(part(grid.h - lies.y1, grid.h)).justify_center().child(key).into_any_element());
            return Some((Shows::Table(on), words));
        };
        // Only what is one line of words fits on a line.
        let says = lines.into_iter().filter(|(_, written)| !matches!(written.kind, Kind::Rule | Kind::Table(_) | Kind::Picture { .. }) && !written.words.trim().is_empty());
        let many = ((lies.y1 - 1 - head) / STEP).max(0) as usize;
        for (nth, (block, written)) in says.take(many).enumerate() {
            let is_done = written.kind == Kind::Task(true);
            let mine = if is_done { soft } else { ink };
            let letters = Letters { size: f32::from(self.e(0.88)), high: f32::from(self.e(1.2)), weight: FontWeight::NORMAL, face: Face::Serif, ink: mine, soft, accent: ink };
            let tick = matches!(written.kind, Kind::Task(_)).then(|| {
                let again = Written { kind: Kind::Task(!is_done), ..written.clone() }.text();
                let block = block.clone();
                row()
                    .id(("tick", nth))
                    .flex_none()
                    .justify_center()
                    .size(self.e(0.86))
                    .rounded(self.e(0.16))
                    .border(self.e(0.1))
                    .border_color(mine)
                    .cursor_pointer()
                    .when(is_done, |tick| tick.bg(ink).border_color(ink).child(icon("tick", 0.6 * self.k, self.hues.pale)))
                    .on_click(listens(cx, move |desk, _| desk.say_block(block.clone(), again.clone())))
            });
            let dot = (written.kind == Kind::Dot).then(|| div().flex_none().size(self.e(0.3)).rounded_full().bg(ink));
            let said = div().flex_1().min_w_0().overflow_hidden().h(self.e(1.2)).children(desk.say_on_note(&written.words, letters, is_done));
            let line = across(row()).top(part(head + 1 + STEP * nth as i32, grid.h)).h(part(STEP, grid.h)).gap(self.e(0.4)).pl(self.e(0.9 * written.depth as f32));
            words.push(line.children(tick).children(dot).child(said).into_any_element());
        }
        Some((Shows::Table(on), words))
    }
}

#[derive(Clone)]
enum Stops {
    Rang(u64),
    Timer(Timing),
}

// One timer, whichever kind it is.
struct Flies {
    name: String,
    is: String,
    line: Option<String>,
    flight: Flight,
    pauses: Option<Timing>,
    stops: Stops,
}

impl Flies {
    fn rang(rang: &Rang) -> Flies {
        Flies {
            name: if rang.name.is_empty() { "Timer".into() } else { rang.name.clone() },
            is: "Done".into(),
            line: Some(format!("Rang at {}", time_of(rang.at))),
            flight: Flight::Landed,
            pauses: None,
            stops: Stops::Rang(rang.nth),
        }
    }
}
