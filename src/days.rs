// Days in weeks, for whatever shows them: a month, a year of small squares, and the hours of a day.

use jiff::ToSpan;
use jiff::civil::{Date, Time, Weekday};

use crate::region::region;

pub const NAMES: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
pub const LETTERS: [&str; 7] = ["M", "T", "W", "T", "F", "S", "S"];
pub const WEEKDAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
pub const MONTHS: [&str; 12] =
    ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

pub fn month_name(date: Date) -> &'static str {
    MONTHS[date.month() as usize - 1]
}

pub fn first_of(date: Date) -> Date {
    date.first_of_month()
}

// The first day of its week, which is a Monday for some and a Sunday for others.
pub fn week_of(date: Date) -> Date {
    week_that_begins(region().week, date)
}

fn week_that_begins(on: Weekday, date: Date) -> Date {
    let gone = (date.weekday().to_monday_zero_offset() - on.to_monday_zero_offset()).rem_euclid(7);
    date.saturating_sub((gone as i64).days())
}

// Any seven names of the days, in the order of a week.
pub fn in_order<T: Copy>(names: [T; 7]) -> [T; 7] {
    let first = region().week.to_monday_zero_offset() as usize;
    std::array::from_fn(|nth| names[(nth + first) % 7])
}

pub fn after(date: Date, days: i64) -> Date {
    date.saturating_add(days.days())
}

pub fn months_after(date: Date, months: i64) -> Date {
    date.saturating_add(months.months())
}

pub fn between(from: Date, to: Date) -> i64 {
    from.until(to).map_or(0, |span| span.get_days() as i64)
}

// Always six weeks, so nothing jumps when another month comes.
pub fn month(of: Date) -> [Date; 42] {
    let first = week_of(first_of(of));
    std::array::from_fn(|nth| after(first, nth as i64))
}

// Where a week begins on a Monday, the first one is the one with the first Thursday. Elsewhere it is the one with the first day.
pub fn week_number(date: Date) -> i64 {
    number_of_week(region().week, date)
}

fn number_of_week(on: Weekday, date: Date) -> i64 {
    if on == Weekday::Monday {
        return date.iso_week_date().week().into();
    }
    let begins = week_that_begins(on, date);
    let year = after(begins, 6).year();
    between(week_that_begins(on, jiff::civil::date(year, 1, 1)), begins) / 7 + 1
}

pub fn is_weekend(date: Date) -> bool {
    matches!(date.weekday(), Weekday::Saturday | Weekday::Sunday)
}

// ---- a year of squares ----

// Weeks across, days down.
pub struct Year {
    // The day the first column begins with.
    pub begins: Date,
    pub weeks: usize,
    pub from: Date,
    pub to: Date,
}

impl Year {
    // The year up to that day, as the heat map has it.
    #[cfg(test)]
    pub fn up_to(day: Date) -> Year {
        Year::of(after(months_after(day, -12), 1), day)
    }

    pub fn of(from: Date, to: Date) -> Year {
        let begins = week_of(from);
        Year { begins, weeks: (between(begins, week_of(to)) / 7 + 1).max(1) as usize, from, to }
    }

    // The column and the line of a day, if it is in it.
    pub fn spot(&self, day: Date) -> Option<(usize, usize)> {
        let gone = between(self.begins, day);
        (day >= self.from && day <= self.to).then_some((gone as usize / 7, gone as usize % 7))
    }

    pub fn day(&self, across: usize, down: usize) -> Option<Date> {
        let day = after(self.begins, (across * 7 + down) as i64);
        (down < 7 && day >= self.from && day <= self.to).then_some(day)
    }

    // The column each month's name stands over: the first whose week begins in it. Not where two names would touch.
    pub fn months(&self) -> Vec<(usize, &'static str)> {
        let mut names: Vec<(usize, &'static str)> = Vec::new();
        for week in 0..self.weeks {
            let day = after(self.begins, week as i64 * 7).max(self.from);
            let is_new = week == 0 || after(day, -7).month() != day.month();
            if is_new {
                if names.last().is_some_and(|(last, _)| week - last < 3) {
                    names.pop();
                }
                names.push((week, &month_name(day)[..3]));
            }
        }
        // The last one needs room for its name too.
        names.retain(|(week, _)| week + 2 <= self.weeks);
        names
    }
}

// ---- the hours of a day ----

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lane {
    // Of so many beside each other, the one it is in.
    pub nth: usize,
    pub of: usize,
}

pub fn minutes(time: Time) -> u32 {
    time.hour() as u32 * 60 + time.minute() as u32
}

// Things at the same time lie beside each other. Each is from one minute to another.
pub fn lanes(all: &[(u32, u32)]) -> Vec<Lane> {
    let mut order: Vec<usize> = (0..all.len()).collect();
    order.sort_by_key(|nth| (all[*nth].0, std::cmp::Reverse(all[*nth].1)));
    let mut lanes = vec![Lane { nth: 0, of: 1 }; all.len()];
    let (mut group, mut ends): (Vec<usize>, Vec<u32>) = (Vec::new(), Vec::new());
    let close = |group: &mut Vec<usize>, ends: &mut Vec<u32>, lanes: &mut Vec<Lane>| {
        group.drain(..).for_each(|one| lanes[one].of = ends.len());
        ends.clear();
    };
    for one in order {
        let (from, to) = all[one];
        if ends.iter().all(|end| *end <= from) {
            close(&mut group, &mut ends, &mut lanes);
        }
        let free = ends.iter().position(|end| *end <= from).unwrap_or(ends.len());
        if free == ends.len() { ends.push(to) } else { ends[free] = to }
        lanes[one].nth = free;
        group.push(one);
    }
    close(&mut group, &mut ends, &mut lanes);
    lanes
}

// Things that go over several days of a week: which line each lies on, so none lies on another. Each is from one day to another,
// and both count.
pub fn lines(all: &[(Date, Date)]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..all.len()).collect();
    order.sort_by_key(|nth| (all[*nth].0, std::cmp::Reverse(all[*nth].1)));
    let mut ends: Vec<Date> = Vec::new();
    let mut lines = vec![0; all.len()];
    for one in order {
        let (from, to) = all[one];
        let line = ends.iter().position(|end| *end < from).unwrap_or(ends.len());
        if line == ends.len() { ends.push(to) } else { ends[line] = to }
        lines[one] = line;
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    #[test]
    fn a_month_begins_on_a_monday() {
        let days = month(date(2026, 12, 25));
        assert_eq!((days[0], days[1], days[41]), (date(2026, 11, 30), date(2026, 12, 1), date(2027, 1, 10)));
        assert_eq!(month(date(2027, 2, 9))[0], date(2027, 2, 1));
        assert_eq!((month_name(days[1]), is_weekend(days[5]), is_weekend(days[4])), ("December", true, false));
    }

    #[test]
    fn a_week_can_begin_on_another_day() {
        let week = |on, day| week_that_begins(on, date(2026, 12, day));
        assert_eq!((week(Weekday::Sunday, 25), week(Weekday::Sunday, 20)), (date(2026, 12, 20), date(2026, 12, 20)));
        assert_eq!((week(Weekday::Saturday, 25), week(Weekday::Monday, 20)), (date(2026, 12, 19), date(2026, 12, 14)));
    }

    #[test]
    fn a_week_has_the_number_it_has_there() {
        let week = |on, day| number_of_week(on, day);
        assert_eq!((week(Weekday::Monday, date(2026, 12, 25)), week(Weekday::Sunday, date(2026, 12, 25))), (52, 52));
        assert_eq!((week(Weekday::Monday, date(2027, 1, 1)), week(Weekday::Sunday, date(2027, 1, 1))), (53, 1));
        assert_eq!((week(Weekday::Monday, date(2027, 1, 4)), week(Weekday::Sunday, date(2027, 1, 3))), (1, 2));
    }

    #[test]
    fn a_year_has_every_day_once() {
        let year = Year::up_to(date(2026, 12, 25));
        assert_eq!((year.from, year.to), (date(2025, 12, 26), date(2026, 12, 25)));
        let days: Vec<Date> = (0..year.weeks).flat_map(|week| (0..7).filter_map(move |day| Some((week, day))).collect::<Vec<_>>()).filter_map(|(week, day)| year.day(week, day)).collect();
        assert_eq!((days.len(), days[0], days[364]), (365, year.from, year.to));
        assert!(days.iter().all(|day| year.spot(*day).and_then(|(across, down)| year.day(across, down)) == Some(*day)));
        assert_eq!(year.spot(date(2026, 12, 26)), None);
        let months = year.months();
        assert!(months.len() >= 11 && months.windows(2).all(|two| two[1].0 - two[0].0 >= 3), "{months:?}");
        // Also over a leap day.
        assert_eq!(between(date(2028, 2, 1), date(2028, 3, 1)), 29);
    }

    #[test]
    fn what_is_at_the_same_time_lies_beside_each_other() {
        let lane = |nth, of| Lane { nth, of };
        assert_eq!(lanes(&[(60, 120), (90, 150), (120, 180), (200, 260)]), [lane(0, 2), lane(1, 2), lane(0, 2), lane(0, 1)]);
        assert_eq!(lanes(&[]), []);
        let day = |day| date(2026, 12, day);
        assert_eq!(lines(&[(day(3), day(5)), (day(5), day(6)), (day(6), day(6)), (day(1), day(9))]), [1, 2, 1, 0]);
    }
}
