// How a time, a date and a temperature are written: as Windows has it, or as the user picked it. Bombers says which (see settings.rs).

use std::sync::RwLock;

use bombers_shared::Chosen;
use bombers_shared::parts::{Heavy, Unit};
use jiff::civil::{Date, Time, Weekday};

use crate::days::{MONTHS, NAMES, WEEKDAYS};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Dates {
    DayFirst,
    MonthFirst,
    YearFirst,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Region {
    pub is_twelve: bool,
    pub week: Weekday,
    pub dates: Dates,
    pub is_fahrenheit: bool,
    pub is_miles: bool,
    pub weight: Unit,
}

const PLAIN: Region = Region { is_twelve: false, week: Weekday::Monday, dates: Dates::DayFirst, is_fahrenheit: false, is_miles: false, weight: Unit::Kg };

static NOW: RwLock<Region> = RwLock::new(PLAIN);

impl Region {
    pub fn of(chosen: &Chosen) -> Region {
        let is = |id: &str, word: &str| chosen.is(id) == Some(word);
        Region {
            is_twelve: is("hours", "12"),
            week: match chosen.is("week") {
                Some("sunday") => Weekday::Sunday,
                Some("saturday") => Weekday::Saturday,
                _ => Weekday::Monday,
            },
            dates: match chosen.is("dates") {
                Some("month-first") => Dates::MonthFirst,
                Some("year-first") => Dates::YearFirst,
                _ => Dates::DayFirst,
            },
            is_fahrenheit: is("degrees", "fahrenheit"),
            is_miles: is("distance", "miles"),
            weight: chosen.is("weight").and_then(Unit::read).unwrap_or(Unit::Kg),
        }
    }

    pub fn time(&self, time: Time) -> String {
        if !self.is_twelve {
            return format!("{}:{:02}", time.hour(), time.minute());
        }
        format!("{}:{:02} {}", twelve(time), time.minute(), half(time))
    }

    // The first loses its AM or PM when both have the same.
    pub fn times(&self, from: Time, to: Time) -> String {
        if self.is_twelve && half(from) == half(to) {
            return format!("{}:{:02} – {}", twelve(from), from.minute(), self.time(to));
        }
        format!("{} – {}", self.time(from), self.time(to))
    }

    // For the side of a day.
    pub fn hour(&self, hour: i8) -> String {
        match Time::new(hour % 24, 0, 0, 0) {
            Ok(time) if self.is_twelve => format!("{} {}", twelve(time), half(time)),
            _ => format!("{hour}:00"),
        }
    }

    // Where there is hardly any room: `7pm`, `10:30am`.
    pub fn time_short(&self, time: Time) -> String {
        if !self.is_twelve {
            return self.time(time);
        }
        let minutes = if time.minute() == 0 { String::new() } else { format!(":{:02}", time.minute()) };
        format!("{}{minutes}{}", twelve(time), half(time).to_lowercase())
    }

    pub fn day_and_month(&self, day: Date, is_short: bool) -> String {
        let month = MONTHS[day.month() as usize - 1];
        let month = if is_short { &month[..3] } else { month };
        match self.dates {
            Dates::DayFirst => format!("{} {month}", day.day()),
            Dates::MonthFirst | Dates::YearFirst => format!("{month} {}", day.day()),
        }
    }

    // With its weekday.
    pub fn day(&self, day: Date, is_short: bool) -> String {
        let nth = day.weekday().to_monday_zero_offset() as usize;
        let name = if is_short { NAMES[nth] } else { WEEKDAYS[nth] };
        let comma = if self.dates == Dates::DayFirst { "" } else { "," };
        format!("{name}{comma} {}", self.day_and_month(day, is_short))
    }

    // From one day to another: `21 – 27 December`, or with both months where they differ.
    pub fn days(&self, from: Date, to: Date) -> String {
        if (from.year(), from.month()) != (to.year(), to.month()) {
            return format!("{} – {}", self.day_and_month(from, true), self.day_and_month(to, true));
        }
        let month = MONTHS[from.month() as usize - 1];
        match self.dates {
            Dates::DayFirst => format!("{} – {} {month}", from.day(), to.day()),
            Dates::MonthFirst | Dates::YearFirst => format!("{month} {} – {}", from.day(), to.day()),
        }
    }

    pub fn degrees(&self, celsius: f64) -> i32 {
        if self.is_fahrenheit { (celsius * 9.0 / 5.0 + 32.0).round() as i32 } else { celsius.round() as i32 }
    }

    // How heavy it is, in what the user has.
    pub fn heavy(&self, heavy: Heavy) -> f64 {
        heavy.shown_in(self.weight).much
    }

    // How fast the wind is, from km/h.
    pub fn speed(&self, kilometres: f64) -> String {
        if self.is_miles { format!("{:.0} mph", kilometres / 1.609_344) } else { format!("{kilometres:.0} km/h") }
    }
}

// `14:30`, `14.30`, `1430`, `9`, `2pm` or `2:30 PM`, however the user has it.
pub fn read_time(said: &str) -> Option<Time> {
    let said = said.trim().to_lowercase().replace(['.', ' '], ":");
    let (digits, half) = match said.find(['a', 'p']) {
        Some(at) => (&said[..at], Some(said[at..].starts_with('p'))),
        None => (&said[..], None),
    };
    let digits = digits.trim_end_matches(':');
    let (hour, minute) = match digits.split_once(':') {
        Some((hour, minute)) => (hour, minute),
        None if digits.len() > 2 && digits.is_ascii() => digits.split_at(digits.len() - 2),
        None => (digits, "0"),
    };
    let (hour, minute): (i8, i8) = (hour.parse().ok()?, minute.parse().ok()?);
    let hour = match half {
        Some(_) if !(1..=12).contains(&hour) => return None,
        Some(is_after_noon) => hour % 12 + if is_after_noon { 12 } else { 0 },
        // Midnight, at the end of a day.
        None if hour == 24 => 0,
        None => hour,
    };
    Time::new(hour, minute, 0, 0).ok()
}

fn twelve(time: Time) -> i8 {
    if time.hour() % 12 == 0 { 12 } else { time.hour() % 12 }
}

fn half(time: Time) -> &'static str {
    if time.hour() < 12 { "AM" } else { "PM" }
}

pub fn region() -> Region {
    *NOW.read().unwrap_or_else(std::sync::PoisonError::into_inner)
}

// Whether that changed anything.
pub fn follow(new: Region) -> bool {
    let mut now = NOW.write().unwrap_or_else(std::sync::PoisonError::into_inner);
    let changes = *now != new;
    *now = new;
    changes
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::{date, time};

    #[test]
    fn times_and_dates_are_as_they_are_said_there() {
        let day = date(2026, 12, 25);
        let at = |hour, minute| time(hour, minute, 0, 0);
        assert_eq!((PLAIN.time(at(9, 5)), PLAIN.times(at(12, 0), at(20, 0)), PLAIN.hour(9)), ("9:05".into(), "12:00 – 20:00".into(), "9:00".into()));
        assert_eq!((PLAIN.day(day, false), PLAIN.days(date(2026, 12, 21), date(2026, 12, 27))), ("Friday 25 December".into(), "21 – 27 December".into()));
        let there = Region { is_twelve: true, dates: Dates::MonthFirst, is_fahrenheit: true, is_miles: true, week: Weekday::Sunday, weight: Unit::Lb };
        assert_eq!((there.time(at(0, 0)), there.times(at(12, 0), at(20, 0)), there.times(at(9, 0), at(13, 0))), ("12:00 AM".into(), "12:00 – 8:00 PM".into(), "9:00 AM – 1:00 PM".into()));
        assert_eq!((there.hour(24), there.time_short(at(19, 0)), there.time_short(at(10, 30))), ("12 AM".into(), "7pm".into(), "10:30am".into()));
        assert_eq!((there.day(day, false), there.day_and_month(day, true)), ("Friday, December 25".into(), "Dec 25".into()));
        assert_eq!((there.degrees(-3.0), there.speed(16.1)), (27, "10 mph".into()));
        assert_eq!(there.days(date(2026, 12, 28), date(2027, 1, 3)), "Dec 28 – Jan 3");
    }

    #[test]
    fn windows_counts_until_something_is_picked() {
        let chosen = r#"{"values":{"hours":"windows","degrees":"celsius","week":"windows"},"themes":{},"keys":{},"windows":{"hours":"12","week":"sunday","degrees":"fahrenheit"},"troubles":[]}"#;
        let region = Region::of(&serde_json::from_str(chosen).unwrap());
        assert_eq!((region.is_twelve, region.week, region.is_fahrenheit, region.dates), (true, Weekday::Sunday, false, Dates::DayFirst));
    }

    #[test]
    fn a_time_is_read_however_it_is_typed() {
        let is = |said: &str| read_time(said).map(|time| (time.hour(), time.minute()));
        assert_eq!([is("14:30"), is("14.30"), is("1430"), is("2:30 PM"), is("2.30pm")], [Some((14, 30)); 5]);
        assert_eq!((is("9"), is("9am"), is("12am"), is("12 pm"), is("24:00"), is("930")), (Some((9, 0)), Some((9, 0)), Some((0, 0)), Some((12, 0)), Some((0, 0)), Some((9, 30))));
        assert_eq!((is(""), is("noon"), is("25:00"), is("13pm"), is("9:75")), (None, None, None, None, None));
    }
}
