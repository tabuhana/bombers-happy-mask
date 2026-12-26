// The rain around the town, hour by hour, and what time it is there. The rest of the weather is only shown (see sees.rs).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use bombers_shared::see::{Hour, See, Seen, Weather, WeatherMap};
use gpui::KeyDownEvent;
use jiff::civil::DateTime;
use jiff::{Timestamp, ToSpan};

use super::*;
use crate::rain::Rain;
use crate::region::region;

// The whole day goes by in that.
const DAY_TAKES: f32 = 16.0;
const HOUR: i64 = 3600;

pub struct RainPage {
    pub map: Option<Rc<RefCell<Rain>>>,
    hours: Vec<Timestamp>,
    // How many hours from the first one. Until somebody moves it, it is now.
    at: Option<f32>,
    // Since when it goes by itself, and from where.
    plays: Option<(Instant, f32)>,
    // Where the line is, in the window.
    pub spot: Rc<Cell<Rect>>,
}

impl RainPage {
    pub fn new() -> RainPage {
        RainPage { map: None, hours: Vec::new(), at: None, plays: None, spot: Rc::default() }
    }

    fn last(&self) -> f32 {
        self.hours.len().saturating_sub(1) as f32
    }

    pub fn is_playing(&self) -> bool {
        self.plays.is_some()
    }

    pub fn at(&self) -> f32 {
        let at = match (self.plays, self.at) {
            (Some((since, from)), _) => from + since.elapsed().as_secs_f32() / DAY_TAKES * self.last(),
            (None, Some(at)) => at,
            (None, None) => self.hours.first().map_or(0.0, |first| (Timestamp::now().as_second() - first.as_second()) as f32 / HOUR as f32),
        };
        at.clamp(0.0, self.last())
    }

    // From 0 to 1.
    pub fn along(&self) -> f32 {
        self.at() / self.last().max(1.0)
    }

    pub fn has_hours(&self) -> bool {
        self.hours.len() > 1
    }

    // At the town, so many hours from the first one.
    pub fn time(&self, at: f32, weather: &Weather) -> String {
        let Some(first) = self.hours.first() else { return String::new() };
        // Nothing is known of less than an hour.
        let at = first.checked_add((at.round() as i64).hours()).unwrap_or(*first);
        region().time(weather.clock(at).time())
    }

    // Every six hours, and how far along each of them is.
    pub fn marks(&self, weather: &Weather) -> Vec<(f32, String)> {
        let last = self.last();
        [6.0, 12.0, 18.0].into_iter().filter(|at| *at < last).map(|at| (at / last, self.time(at, weather))).collect()
    }

    fn hear(&mut self, map: &WeatherMap) {
        if self.map.as_ref().is_some_and(|rain| rain.borrow().is_of(map)) {
            return;
        }
        if self.hours != map.hours {
            (self.at, self.plays) = (None, None);
        }
        self.hours.clone_from(&map.hours);
        self.map = Some(Rc::new(RefCell::new(Rain::new(map.clone()))));
    }
}

// Without those that are over, when it is an older forecast.
pub fn hours_to_come(weather: &Weather, now: DateTime) -> impl Iterator<Item = &Hour> {
    weather.hours.iter().filter(move |hour| hour.day.to_datetime(hour.time).checked_add(1.hour()).is_ok_and(|end| end > now))
}

impl Desk {
    pub(super) fn weather_sees(&self, is_whole: bool) -> Vec<See> {
        if is_whole { vec![See::WeatherMap] } else { Vec::new() }
    }

    pub(super) fn hear_rain(&mut self, see: &See) {
        if let (See::WeatherMap, Some(Seen::WeatherMap(map))) = (see, self.brain.seen(see)) {
            self.rain.hear(map);
        }
    }

    // Why there is no rain on the map.
    pub fn no_rain(&self) -> Option<&str> {
        match self.brain.seen(&See::WeatherMap)? {
            Seen::Trouble(why) => Some(why),
            _ => None,
        }
    }

    // What the town lies in, once it is known.
    pub fn town_within(&self) -> Option<String> {
        let name = &self.forecast()?.place;
        let within = self.rain.map.as_ref()?.borrow().town().filter(|town| town.name == *name)?.within.clone();
        Some(within).filter(|within| !within.is_empty())
    }

    // The moon stands on its head there. Nobody knows before the map was seen.
    pub fn is_in_the_south(&self) -> bool {
        let town = self.rain.map.as_ref().and_then(|map| map.borrow().town().cloned());
        town.is_some_and(|town| town.north < 0.0 && self.forecast().is_some_and(|weather| weather.place == town.name))
    }

    // Before each frame.
    pub(super) fn keep_rain(&mut self) {
        let is_seen = self.view == View::Panes && self.stage != Stage::Game && !self.is_all_hidden() && self.panes.iter().any(|pane| pane.closed.is_none() && pane.screen == Some(Screen::Weather));
        if self.rain.is_playing() && (!is_seen || self.rain.at() >= self.rain.last()) {
            self.rain.at = Some(self.rain.at());
            self.rain.plays = None;
        }
    }

    pub fn play_rain(&mut self, cx: &mut Context<Self>) {
        let at = self.rain.at();
        if self.rain.plays.take().is_some() {
            self.rain.at = Some(at);
        } else if self.rain.has_hours() {
            // From its end it begins again.
            let from = if at >= self.rain.last() { 0.0 } else { at };
            self.rain.plays = Some((Instant::now(), from));
        }
        cx.notify();
    }

    fn step_rain(&mut self, by: f32, cx: &mut Context<Self>) {
        let at = (self.rain.at() + by).round().clamp(0.0, self.rain.last());
        (self.rain.at, self.rain.plays) = (Some(at), None);
        cx.notify();
    }

    pub fn take_rain(&mut self, at: (f32, f32), cx: &mut Context<Self>) {
        self.hand = Some(Hand::Rain);
        self.drag_rain(at, cx);
    }

    // As the mouse is told inside the window's edge.
    pub(super) fn drag_rain(&mut self, (x, _): (f32, f32), cx: &mut Context<Self>) {
        let line = self.rain.spot.get();
        if line.w > 0.0 {
            let along = ((x + RIM - line.x) / line.w).clamp(0.0, 1.0);
            (self.rain.at, self.rain.plays) = (Some(along * self.rain.last()), None);
        }
        cx.notify();
    }

    // From the panel in the bar, or from Home, the whole of it comes for that.
    pub fn find_town(&mut self, cx: &mut Context<Self>) {
        if self.flap.is_of().is_some() {
            self.grow_flap(cx);
        } else if !self.is_part_in_use(Screen::Weather) {
            self.show_part(Screen::Weather, None, cx);
        }
        self.choose_town(true, cx);
    }

    pub(super) fn press_in_weather(&mut self, press: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        let keys = press.keystroke.modifiers;
        if self.types_town() || keys.control || keys.alt || keys.platform {
            return false;
        }
        match press.keystroke.key.as_str() {
            "space" if !press.is_held => self.play_rain(cx),
            "left" => self.step_rain(-1.0, cx),
            "right" => self.step_rain(1.0, cx),
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use bombers_shared::see::{Now, Sky};
    use jiff::civil::date;

    use super::*;

    fn weather(at: &str, first: DateTime) -> Weather {
        let hour = |nth: i64| {
            let at = first.checked_add(nth.hours()).unwrap();
            Hour { day: at.date(), time: at.time(), sky: Sky::Rain, is_day: true, degrees: 1.0, wet: 0.0, rain: 0.0, wind: 0.0, wind_from: 0.0 }
        };
        let now = Now { sky: Sky::Rain, is_day: true, degrees: 1.0, feels: 1.0, humidity: 1.0, wind: 1.0, wind_from: 1.0 };
        Weather { place: "Somewhere".into(), zone: "Asia/Tokyo".into(), at: at.parse().unwrap(), now, hours: (0..48).map(hour).collect(), today: Vec::new(), days: Vec::new() }
    }

    #[test]
    fn hours_that_are_over_are_left_out() {
        let all = weather("2026-12-25T12:41:00Z", date(2026, 12, 25).at(12, 0, 0, 0));
        assert_eq!(hours_to_come(&all, date(2026, 12, 25).at(12, 50, 0, 0)).count(), 48);
        let later = hours_to_come(&all, date(2026, 12, 25).at(15, 0, 0, 0)).next().unwrap();
        assert_eq!(later.time.hour(), 15);
    }

    #[test]
    fn the_rain_is_as_it_is_now_until_it_is_moved() {
        let now = Timestamp::now().as_second();
        let mut page = RainPage::new();
        assert_eq!((page.at(), page.along(), page.has_hours()), (0.0, 0.0, false));
        page.hours = (0..24).map(|nth| Timestamp::from_second(now - 2 * HOUR + nth * HOUR).unwrap()).collect();
        assert!((page.at() - 2.0).abs() < 0.01);
        page.at = Some(40.0);
        assert_eq!((page.at(), page.along()), (23.0, 1.0));
        // On the town's own clock.
        page.hours[0] = "2026-12-25T12:00:00Z".parse().unwrap();
        let tokyo = weather("2026-12-25T12:41:00Z", date(2026, 12, 25).at(21, 0, 0, 0));
        assert_eq!(page.marks(&tokyo), [(6.0 / 23.0, "3:00".to_owned()), (12.0 / 23.0, "9:00".to_owned()), (18.0 / 23.0, "15:00".to_owned())]);
    }
}
