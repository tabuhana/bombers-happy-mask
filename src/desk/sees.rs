// What is on the screen of all that Bombers knows. It is told whenever that changes, and only looks at what somebody sees.

use std::collections::BTreeSet;

use bombers_shared::Ask;
use bombers_shared::see::{Monitor, See, Seen, Sky, Town as Place, Weather};
use gpui::KeyDownEvent;

use super::*;
use crate::field::Field;

const LONGEST: usize = 60;
// Every letter isn't sent out on its own.
const RESTS: Duration = Duration::from_millis(350);
// In km/h: from here on it can be seen, and there it blows as hard as it can.
const WIND: (f64, f64) = (12.0, 55.0);

// The last seconds of this PC, for the graphs. More than the widest one shows.
const SECONDS: usize = 200;
// Nobody looked for a while, so it begins again.
const MISSED: Duration = Duration::from_secs(4);

// One second of it. What is used is from 0 to 1, and what went through is in bytes.
pub struct Watched {
    at: Instant,
    pub processor: f32,
    pub memory: f32,
    pub graphics: f32,
    pub down: u64,
    pub up: u64,
}

impl Watched {
    fn of(monitor: &Monitor) -> Watched {
        let memory = monitor.memory;
        Watched {
            at: Instant::now(),
            processor: monitor.processor.used / 100.0,
            memory: if memory.all == 0 { 0.0 } else { (memory.used as f64 / memory.all as f64) as f32 },
            graphics: monitor.graphics.first().map_or(0.0, |card| card.used / 100.0),
            down: monitor.down,
            up: monitor.up,
        }
    }
}

// The search for the town that the weather is for.
pub struct Towns {
    out: bool,
    pub search: Entity<Field>,
    typed: String,
    // What was looked for last, once the typing rested.
    asked: String,
    rests: Option<Task<()>>,
    pub nth: usize,
    // Picked, with no forecast for it yet.
    waits: Option<String>,
}

impl Towns {
    pub(super) fn new(cx: &mut Context<Desk>) -> Towns {
        let search = cx.new(|cx| Field::new(LONGEST, cx));
        cx.observe(&search, |desk, search, cx| {
            let typed = search.read(cx).text().trim().to_owned();
            if desk.towns.typed != typed {
                desk.towns.typed.clone_from(&typed);
                desk.towns.rests = Some(cx.spawn(async move |desk, cx| {
                    cx.background_executor().timer(RESTS).await;
                    _ = desk.update(cx, |desk, cx| {
                        (desk.towns.asked, desk.towns.nth) = (typed, 0);
                        cx.notify();
                    });
                }));
            }
            cx.notify();
        })
        .detach();
        Towns { out: false, search, typed: String::new(), asked: String::new(), rests: None, nth: 0, waits: None }
    }

    fn see(&self) -> Option<See> {
        (self.out && !self.asked.is_empty()).then(|| See::Towns { words: self.asked.clone() })
    }
}

// What comes down, and how much of it from 0 to 1.
fn falling(sky: Sky) -> (Falls, f32) {
    match sky {
        Sky::Clear | Sky::Partly | Sky::Cloudy | Sky::Fog => (Falls::Clear, 1.0),
        Sky::Drizzle => (Falls::Rain, 0.45),
        Sky::Rain => (Falls::Rain, 0.8),
        Sky::Storm => (Falls::Rain, 1.0),
        Sky::Snow => (Falls::Snow, 1.0),
    }
}

fn blowing(wind: f64) -> f32 {
    ((wind - WIND.0) / (WIND.1 - WIND.0)).clamp(0.0, 1.0) as f32
}

impl Desk {
    // Before each frame.
    pub(super) fn keep_seen(&mut self, cx: &gpui::App) {
        let is_hidden = self.stage == Stage::Game || self.is_all_hidden();
        let mut screens = BTreeSet::new();
        match self.view {
            _ if is_hidden => {}
            View::Home if !self.in_3d() => {
                screens.extend(self.home.widgets());
                if self.shelf_has_widgets() {
                    screens.extend(Screen::ALL.into_iter().filter(|screen| screen.has_widget()));
                }
            }
            View::Home => {}
            View::Panes => screens.extend(self.panes.iter().filter(|pane| pane.closed.is_none()).filter_map(|pane| pane.screen)),
        }
        if self.view != View::Panes || !screens.contains(&Screen::Weather) {
            self.towns.out = false;
        }
        let is_live = self.view == View::Home && self.in_3d() && self.town.stands.weather.is_none() && !is_hidden;
        let mut sees = Vec::new();
        if screens.contains(&Screen::Weather) || is_live || self.flat_wants_weather() {
            sees.push(See::Weather);
        }
        if screens.contains(&Screen::Monitor) {
            sees.push(See::Monitor);
        }
        if screens.contains(&Screen::Music) && self.view == View::Panes {
            sees.extend(self.player.see());
        } else if screens.contains(&Screen::Music) || (self.dock.is_there() && !is_hidden) || self.saver.has_window() {
            // The small ones only say what is on, and so does the line in the screensaver.
            sees.push(See::Music);
        }
        if !sees.contains(&See::Songs) {
            self.player.is_typing = false;
        }
        sees.extend(self.towns.see());
        if !is_hidden && !(self.view == View::Home && self.in_3d()) {
            sees.extend(self.books_see(self.view == View::Home, cx));
        }
        if !is_hidden {
            sees.extend(self.parts_see(&screens, cx));
        }
        // Always, or a timer that rings while nobody looks isn't known.
        sees.push(See::Clock);
        self.clock.is_open = self.view == View::Panes && screens.contains(&Screen::Clock);
        self.clock.is_shown = !is_hidden && (screens.contains(&Screen::Clock) || self.flap_is() == Some(Screen::Clock));
        // The apps menu finds pages by their names.
        if self.apps.out.on && self.shows_screen(Screen::Notebook) {
            sees.push(See::Pages);
        }
        // The same can be on the screen twice.
        sees.sort();
        sees.dedup();
        self.brain.see(sees);
    }

    // ---- the weather ----

    pub fn forecast(&self) -> Option<&Weather> {
        match self.brain.seen(&See::Weather)? {
            Seen::Weather(weather) => Some(weather),
            _ => None,
        }
    }

    // Why there is none.
    pub fn no_forecast(&self) -> Option<&str> {
        match self.brain.seen(&See::Weather)? {
            Seen::Trouble(why) => Some(why),
            Seen::Locked => Some("The weather is locked"),
            _ => None,
        }
    }

    pub fn waits_for_town(&self) -> Option<&str> {
        self.towns.waits.as_deref()
    }

    // What falls over the town, how much of it, and how hard it blows. Without a forecast it stays clear.
    pub fn over_town(&self) -> (Falls, f32, f32) {
        let stands = &self.town.stands;
        let blows = if stands.wind { 1.0 } else { 0.0 };
        match (stands.weather, self.forecast()) {
            (Some(falls), _) => (falls, 1.0, blows),
            (None, Some(weather)) => {
                let (falls, much) = falling(weather.now.sky);
                (falls, much, blowing(weather.now.wind).max(blows))
            }
            (None, None) => (Falls::Clear, 1.0, blows),
        }
    }

    // What the forecast says falls right now, how much of it, and how hard it blows.
    pub(super) fn falls_now(&self) -> (Falls, f32, f32) {
        self.forecast().map_or((Falls::Clear, 0.0, 0.0), |weather| {
            let (falls, much) = falling(weather.now.sky);
            (falls, much, blowing(weather.now.wind))
        })
    }

    // How grey the sky is when nothing falls from it.
    pub(super) fn cloudy_now(&self) -> f32 {
        match self.forecast().map(|weather| weather.now.sky) {
            Some(Sky::Fog) => 0.26,
            Some(Sky::Cloudy) => 0.16,
            _ => 0.0,
        }
    }

    pub(super) fn hear_seen(&mut self, see: &See, cx: &mut Context<Self>) {
        self.hear_book_seen(see, cx);
        self.hear_moods(see);
        self.hear_calendar(see, cx);
        self.hear_clock(see, cx);
        self.hear_money(see, cx);
        self.hear_rain(see);
        if *see == See::Weather {
            self.towns.waits = None;
        }
        if *see == See::Spectrum {
            self.hear_spectrum();
        }
        if let Some(Seen::Monitor(monitor)) = self.brain.seen(see) {
            let new = Watched::of(monitor);
            if self.watched.last().is_some_and(|last| new.at - last.at > MISSED) {
                self.watched.clear();
            }
            if self.watched.len() == SECONDS {
                self.watched.remove(0);
            }
            self.watched.push(new);
        }
    }

    // ---- this PC ----

    pub fn monitor(&self) -> Option<&Monitor> {
        match self.brain.seen(&See::Monitor)? {
            Seen::Monitor(monitor) => Some(monitor),
            _ => None,
        }
    }

    pub fn no_monitor(&self) -> Option<&str> {
        match self.brain.seen(&See::Monitor)? {
            Seen::Trouble(why) => Some(why),
            Seen::Locked => Some("The monitor is locked"),
            _ => None,
        }
    }

    // The oldest first.
    pub fn watched(&self) -> &[Watched] {
        &self.watched
    }

    // ---- the town it is for ----

    pub fn is_choosing_town(&self) -> bool {
        self.towns.out
    }

    // Whether what is typed goes there.
    pub(super) fn types_town(&self) -> bool {
        let in_use = self.panes.iter().find(|pane| Some(pane.id) == self.in_use && pane.closed.is_none());
        self.towns.out && self.is_in_panes() && self.shows_screen(Screen::Weather) && in_use.is_some_and(|pane| pane.screen == Some(Screen::Weather))
    }

    pub fn choose_town(&mut self, on: bool, cx: &mut Context<Self>) {
        self.towns.out = on;
        if on {
            (self.towns.typed, self.towns.asked, self.towns.rests, self.towns.nth) = (String::new(), String::new(), None, 0);
            self.towns.search.update(cx, |search, _| search.start_on(""));
        }
        cx.notify();
    }

    // Nothing yet while they are being looked for.
    pub fn found_towns(&self) -> Option<Result<&[Place], &str>> {
        match self.brain.seen(&self.towns.see()?)? {
            Seen::Towns(towns) => Some(Ok(towns)),
            Seen::Trouble(why) => Some(Err(why)),
            _ => None,
        }
    }

    pub fn pick_town(&mut self, nth: usize, cx: &mut Context<Self>) {
        let Some(Ok(towns)) = self.found_towns() else { return };
        let Some(town) = towns.get(nth).cloned() else { return };
        let name = town.name.clone();
        if self.brain.ask(|n| Ask::WeatherAt { n, town }) {
            // The one before says nothing about this one.
            self.brain.forget(&See::Weather);
            self.brain.forget(&See::WeatherMap);
            self.rain.map = None;
            self.towns.waits = Some(name);
            self.choose_town(false, cx);
        } else {
            self.say("Bombers isn’t on. Try again in a moment");
        }
    }

    pub(super) fn press_in_towns(&mut self, press: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        let many = self.found_towns().and_then(Result::ok).map_or(0, <[Place]>::len);
        match press.keystroke.key.as_str() {
            "enter" => self.pick_town(self.towns.nth, cx),
            "down" => self.towns.nth = (self.towns.nth + 1).min(many.saturating_sub(1)),
            "up" => self.towns.nth = self.towns.nth.saturating_sub(1),
            _ => return false,
        }
        cx.notify();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_light_wind_isnt_seen_and_a_storm_is_all_there_is() {
        assert_eq!([4.0, 12.0, 55.0, 120.0].map(blowing), [0.0, 0.0, 1.0, 1.0]);
        assert!((0.2..0.5).contains(&blowing(25.0)));
    }

    #[test]
    fn more_comes_down_in_a_storm_than_in_a_drizzle() {
        let [light, rain, storm] = [Sky::Drizzle, Sky::Rain, Sky::Storm].map(falling);
        assert!([light, rain, storm].iter().all(|(falls, _)| *falls == Falls::Rain));
        assert!(light.1 < rain.1 && rain.1 < storm.1);
        assert_eq!(falling(Sky::Cloudy).0, Falls::Clear);
    }
}
