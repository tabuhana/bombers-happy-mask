// The clock: Focus, timers, reminders and the time in other places. Bombers keeps all of it and rings. Here is what is pressed, typed
// and shown; how it looks is in screens/clock.rs.

use bombers_shared::Do;
use bombers_shared::parts::{Clock, Every, Focus, Kept, Meant, Notice, Piece, Place, Reminder, Runs, Timer, Timing, Write};
use bombers_shared::see::{See, Seen};
use gpui::{FocusHandle, KeyDownEvent};
use jiff::civil::{Date, DateTime, Time, time};
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan, Zoned};

use super::calendar::comes_on;
use super::*;
use crate::days;
use crate::field::Field;
use crate::region::{read_time, region};

const LONGEST: [usize; 5] = [200, 200, 20, 12, 60];
// What Bombers takes when a line doesn't say a time.
const MORNING: Time = time(9, 0, 0, 0);
// Focus has a long break after so many.
pub const TILL_LONG: u32 = 4;
// How many that ended are still known, to be begun again.
const KNOWN: usize = 40;
pub const MOST_FOUND: usize = 6;
// What only says something goes by itself, and over a game all of it does.
const NOTICE_STAYS: Duration = Duration::from_secs(12);
pub const NOTICE_MOVES: Duration = Duration::from_millis(280);
const LATER: u64 = 10 * 60;

pub const FOCUS_LONG: &str = "focus-length";
pub const BREAK_LONG: &str = "break-length";
pub const LONG_BREAK: &str = "long-break-length";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Types {
    // The line that takes a timer or a reminder.
    Add,
    Name,
    Long,
    Time,
    Where,
}

// What the line will be.
#[derive(Clone, Debug, PartialEq)]
pub enum Will {
    Timer { name: String, seconds: u64 },
    Reminder(Reminder),
    // It doesn't say when.
    Asks { name: String, day: Option<Date>, every: Option<Every> },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pick {
    pub name: String,
    pub day: Date,
    pub time: Time,
}

// The box that asks when, or how long.
#[derive(Clone, Debug, PartialEq)]
pub struct Asking {
    // One that is there already, and is changed.
    pub id: Option<String>,
    pub name: String,
    pub is_timer: bool,
    pub picks: Vec<Pick>,
    // None with a day and a time of its own.
    pub nth: Option<usize>,
    pub day: Date,
    pub every: Option<Every>,
    // The month that is picked from, while it is open.
    pub month: Option<Date>,
    pub minutes: Option<u64>,
}

// Something that rang, until it is put away.
#[derive(Clone, Debug)]
pub struct Rang {
    pub nth: u64,
    pub is: Rings,
    pub name: String,
    pub at: Timestamp,
    pub came: Instant,
    // Put away.
    pub left: Option<Instant>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Rings {
    // So many seconds long.
    Timer(u64),
    Reminder,
    Focus,
    // Not the clock's: what was found on this PC and brought over.
    Came,
}

pub const MINUTES: [u64; 4] = [5, 10, 15, 30];

pub struct ClockPage {
    fields: [Entity<Field>; 5],
    pub types: Option<Types>,
    heard: Option<(String, Vec<Meant>)>,
    adds: bool,
    pub ask: Option<Asking>,
    // Which of the lengths is being changed.
    pub length: Option<&'static str>,
    // The place that was pressed.
    pub place: Option<String>,
    pub nth: usize,
    pub rang: Vec<Rang>,
    count: u64,
    known: Vec<Timer>,
    // Whether what runs is on the screen, and whether all of the clock is.
    pub(super) is_shown: bool,
    pub(super) is_open: bool,
    tick: Option<Task<()>>,
}

// ---- how long and when ----

pub fn left(runs: Runs, now: Timestamp) -> u64 {
    match runs {
        Runs::Left(seconds) => seconds,
        Runs::Until(end) => end.duration_since(now).as_secs_f64().ceil().max(0.0) as u64,
    }
}

// `7:05`, or `1:10:48`.
pub fn seconds(all: u64) -> String {
    let (hours, minutes, seconds) = (all / 3600, all / 60 % 60, all % 60);
    if hours > 0 { format!("{hours}:{minutes:02}:{seconds:02}") } else { format!("{minutes}:{seconds:02}") }
}

pub fn time_of(at: Timestamp) -> String {
    region().time(at.to_zoned(TimeZone::system()).time())
}

pub fn ends_at(runs: Runs) -> Option<String> {
    match runs {
        Runs::Until(end) => Some(time_of(end)),
        Runs::Left(_) => None,
    }
}

// When it is next, from now on.
pub fn next_of(reminder: &Reminder, now: DateTime) -> Option<Date> {
    let is_over = reminder.time <= now.time();
    let from = reminder.day.max(if is_over { days::after(now.date(), 1) } else { now.date() });
    if reminder.every.is_none() {
        return (reminder.day >= from).then_some(reminder.day);
    }
    // A year on, and a leap day besides.
    (0..=366).map(|on| days::after(from, on)).find(|day| comes_on(reminder.every, reminder.day, *day))
}

// The next ones first, each with its day.
pub fn to_come(all: &Clock) -> Vec<(Date, &Kept<Reminder>)> {
    let now = Zoned::now().datetime();
    let mut coming: Vec<_> = all.reminders.iter().filter_map(|one| Some((next_of(&one.is, now)?, one))).collect();
    coming.sort_by_key(|(day, one)| (*day, one.is.time));
    coming
}

fn unit(word: &str) -> Option<u64> {
    match word {
        "s" | "sec" | "secs" | "second" | "seconds" => Some(1),
        "m" | "min" | "mins" | "minute" | "minutes" => Some(60),
        "h" | "hr" | "hrs" | "hour" | "hours" => Some(3600),
        _ => None,
    }
}

// `10min`, `1h30` or `1h30m`.
fn length_in(word: &str) -> Option<u64> {
    let (mut all, mut number, mut letters) = (0.0, String::new(), String::new());
    let mut last = 0;
    for letter in word.chars().chain([' ']) {
        if letter.is_ascii_digit() || matches!(letter, '.' | ',') || letter == ' ' {
            if !letters.is_empty() {
                last = unit(&letters)?;
                all += number.parse::<f64>().ok()? * last as f64;
                (number, letters) = (String::new(), String::new());
            }
            number.push(if letter == ',' { '.' } else { letter });
        } else {
            letters.push(letter);
        }
    }
    // What comes after an hour is minutes.
    let rest = number.trim();
    if !rest.is_empty() {
        all += rest.parse::<f64>().ok().filter(|_| last == 3600)? * 60.0;
    }
    (last > 0 && all >= 1.0).then_some(all as u64)
}

const SAYS_TIMER: [&str; 5] = ["set a timer for", "timer for", "set a timer", "a timer", "timer"];

// How long it is, and what is left of the line for its name.
pub fn timer_in(line: &str) -> Option<(String, u64)> {
    let lower = line.trim().to_lowercase();
    let start = SAYS_TIMER.iter().find(|start| lower.strip_prefix(**start).is_some_and(|rest| rest.is_empty() || rest.starts_with(' ')));
    let line = start.map_or(line.trim(), |start| line.trim().get(start.len()..).unwrap_or_default());
    let words: Vec<&str> = line.split_whitespace().collect();
    let lower: Vec<String> = words.iter().map(|word| word.to_lowercase()).collect();
    let (mut all, mut name, mut at) = (0, Vec::new(), 0);
    while at < words.len() {
        let next = lower.get(at + 1).map(String::as_str).unwrap_or_default();
        let number = lower[at].replace(',', ".").parse::<f64>().ok().filter(|number| *number > 0.0);
        let half = lower[at] == "half" && next == "an" && lower.get(at + 2).is_some_and(|word| word == "hour");
        if half {
            (all, at) = (all + 1800, at + 3);
        } else if let Some(seconds) = length_in(&lower[at]) {
            (all, at) = (all + seconds, at + 1);
        } else if let (Some(number), Some(unit)) = (number, unit(next)) {
            (all, at) = (all + (number * unit as f64) as u64, at + 2);
        } else {
            name.push(words[at]);
            at += 1;
        }
    }
    // A bare number is minutes when it says it is a timer.
    if all == 0 && start.is_some() {
        let nth = name.iter().position(|word| word.parse::<u64>().is_ok_and(|minutes| minutes > 0))?;
        all = name.remove(nth).parse::<u64>().ok()? * 60;
    }
    let is_small = |word: &&str| matches!(word.to_lowercase().as_str(), "for" | "in" | "and" | "to");
    while name.first().is_some_and(is_small) {
        name.remove(0);
    }
    while name.last().is_some_and(is_small) {
        name.pop();
    }
    let name = name.join(" ");
    let mut letters = name.chars();
    let name = letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default();
    (all > 0).then_some((name, all))
}

fn without_remind(line: &str) -> (&str, bool) {
    let line = line.trim();
    for start in ["remind me to ", "remind me of ", "remind me ", "reminder ", "remind "] {
        if line.get(..start.len()).is_some_and(|head| head.eq_ignore_ascii_case(start)) {
            return (line[start.len()..].trim(), true);
        }
    }
    (line, false)
}

// Whether a time was said, or is only what Bombers takes without one.
fn says_time(line: &str) -> bool {
    let words: Vec<String> = line.split_whitespace().map(|word| word.trim_end_matches(',').to_lowercase()).collect();
    words.iter().enumerate().any(|(nth, word)| {
        let is_marked = word.contains(':') || word.ends_with("am") || word.ends_with("pm") || (nth > 0 && words[nth - 1] == "at");
        is_marked && read_time(word.split(['-', '–']).next().unwrap_or_default()).is_some()
    })
}

fn asked(line: &str) -> String {
    format!("remind me to {}", without_remind(line).0)
}

// What the line is, going by how Bombers read it.
fn will(line: &str, all: &[Meant], now: DateTime) -> Option<Will> {
    let (said, is_reminder) = without_remind(line);
    let read = all.iter().find_map(|meant| match &meant.writes[..] {
        [Write::New(Piece::Reminder(reminder))] => Some(reminder),
        _ => None,
    });
    let has_time = says_time(said);
    // Every word of it is the name, so it says nothing of when.
    let has_when = has_time || read.is_none_or(|read| read.name.split_whitespace().count() < said.split_whitespace().count());
    if let Some((name, seconds)) = timer_in(said).filter(|_| !has_when || read.is_none()) {
        if !is_reminder {
            return Some(Will::Timer { name, seconds });
        }
        let at = now.checked_add(((seconds.div_ceil(60) * 60) as i64).seconds()).ok()?;
        let at = at.date().at(at.hour(), at.minute(), 0, 0);
        return Some(Will::Reminder(Reminder { name, day: at.date(), time: at.time(), every: None }));
    }
    let read = read?;
    if has_time || read.time != MORNING {
        return Some(Will::Reminder(read.clone()));
    }
    let has_day = has_when && !matches!(read.every, Some(Every::Day | Every::Weekday));
    Some(Will::Asks { name: read.name.clone(), day: has_day.then_some(read.day), every: read.every })
}

// The usual times, but none that has been.
fn usual(day: Option<Date>, now: DateTime) -> Vec<Pick> {
    let pick = |name: &str, day: Date, time: Time| Pick { name: name.into(), day, time };
    let (today, at) = (now.date(), |hour: i8| time(hour, 0, 0, 0));
    if let Some(day) = day.filter(|day| *day > today) {
        return vec![pick("Morning", day, at(9)), pick("Noon", day, at(12)), pick("Afternoon", day, at(16)), pick("Evening", day, at(18))];
    }
    let hour = now.checked_add(1.hour()).unwrap_or(now);
    let tomorrow = days::after(today, 1);
    let mut all = vec![pick("In an hour", hour.date(), time(hour.hour(), hour.minute(), 0, 0))];
    let later = [("This afternoon", 16), ("This evening", 18)].into_iter().filter(|(_, hour)| *hour > now.hour() + 1);
    all.extend(later.map(|(name, hour)| pick(name, today, at(hour))));
    all.extend([pick("Tomorrow", tomorrow, at(9)), pick("Tomorrow evening", tomorrow, at(18)), pick("In a week", days::after(today, 7), at(9))]);
    all.truncate(4);
    all
}

// ---- other places ----

// Big towns that have the time of another one.
const OTHERS: &[(&str, &str)] = &[
    ("Abu Dhabi", "Asia/Dubai"), ("Atlanta", "America/New_York"), ("Austin", "America/Chicago"), ("Bangalore", "Asia/Kolkata"),
    ("Barcelona", "Europe/Madrid"), ("Beijing", "Asia/Shanghai"), ("Birmingham", "Europe/London"), ("Boston", "America/New_York"),
    ("Calgary", "America/Edmonton"), ("Canberra", "Australia/Sydney"), ("Cape Town", "Africa/Johannesburg"), ("Cardiff", "Europe/London"),
    ("Chennai", "Asia/Kolkata"), ("Cologne", "Europe/Berlin"), ("Dallas", "America/Chicago"), ("Delhi", "Asia/Kolkata"),
    ("Edinburgh", "Europe/London"), ("Florence", "Europe/Rome"), ("Frankfurt", "Europe/Berlin"), ("Geneva", "Europe/Zurich"),
    ("Glasgow", "Europe/London"), ("Hamburg", "Europe/Berlin"), ("Hanoi", "Asia/Bangkok"), ("Hawaii", "Pacific/Honolulu"),
    ("Houston", "America/Chicago"), ("Kraków", "Europe/Warsaw"), ("Kyiv", "Europe/Kyiv"), ("Kyoto", "Asia/Tokyo"), ("Las Vegas", "America/Los_Angeles"),
    ("Liverpool", "Europe/London"), ("Lyon", "Europe/Paris"), ("Manchester", "Europe/London"), ("Marseille", "Europe/Paris"),
    ("Miami", "America/New_York"), ("Milan", "Europe/Rome"), ("Montreal", "America/Toronto"), ("Mumbai", "Asia/Kolkata"),
    ("Munich", "Europe/Berlin"), ("Naples", "Europe/Rome"), ("Osaka", "Asia/Tokyo"), ("Ottawa", "America/Toronto"), ("Philadelphia", "America/New_York"),
    ("Porto", "Europe/Lisbon"), ("Rio de Janeiro", "America/Sao_Paulo"), ("Rotterdam", "Europe/Amsterdam"), ("San Diego", "America/Los_Angeles"),
    ("San Francisco", "America/Los_Angeles"), ("Seattle", "America/Los_Angeles"), ("Seville", "Europe/Madrid"), ("Shenzhen", "Asia/Shanghai"),
    ("The Hague", "Europe/Amsterdam"), ("Venice", "Europe/Rome"), ("Washington", "America/New_York"), ("Wellington", "Pacific/Auckland"),
];
const PARTS: [&str; 10] = ["Africa", "America", "Antarctica", "Arctic", "Asia", "Atlantic", "Australia", "Europe", "Indian", "Pacific"];

// The towns there are, by the zone each has.
pub fn found(words: &str) -> Vec<(String, String)> {
    let words = words.trim().to_lowercase();
    if words.is_empty() {
        return Vec::new();
    }
    let zones = jiff::tz::db().available().map(|zone| zone.to_string()).filter(|zone| zone.split_once('/').is_some_and(|(part, _)| PARTS.contains(&part)));
    let zones = zones.map(|zone| (zone.rsplit('/').next().unwrap_or_default().replace('_', " "), zone));
    let others = OTHERS.iter().map(|(name, zone)| ((*name).to_owned(), (*zone).to_owned()));
    let mut all: Vec<_> = zones.chain(others).filter(|(name, _)| name.to_lowercase().contains(&words)).collect();
    all.sort_by_key(|(name, _)| (!name.to_lowercase().starts_with(&words), name.len(), name.clone()));
    all.dedup_by(|one, other| one.0 == other.0);
    all.truncate(MOST_FOUND);
    all
}

pub struct There {
    pub time: Time,
    pub off: String,
}

pub fn there(place: &Place, now: &Zoned) -> Option<There> {
    let zone = TimeZone::get(&place.zone).ok()?;
    let there = now.with_time_zone(zone);
    let off = (there.offset().seconds() - now.offset().seconds()) / 60;
    let sign = if off < 0 { "−" } else { "+" };
    let (hours, minutes) = (off.abs() / 60, off.abs() % 60);
    let mut said = match (hours, minutes) {
        (0, 0) => "Same as here".into(),
        (hours, 0) => format!("{sign}{hours}h"),
        _ => format!("{sign}{hours}:{minutes:02}h"),
    };
    match days::between(now.date(), there.date()) {
        1 => said.push_str(", tomorrow"),
        -1 => said.push_str(", yesterday"),
        _ => {}
    }
    Some(There { time: there.time(), off: said })
}

impl ClockPage {
    pub(super) fn new(cx: &mut Context<Desk>) -> ClockPage {
        let fields = LONGEST.map(|longest| cx.new(|cx| Field::new(longest, cx)));
        for field in &fields {
            cx.observe(field, |_, _, cx| cx.notify()).detach();
        }
        ClockPage {
            fields,
            types: None,
            heard: None,
            adds: false,
            ask: None,
            length: None,
            place: None,
            nth: 0,
            rang: Vec::new(),
            count: 0,
            known: Vec::new(),
            is_shown: false,
            is_open: false,
            tick: None,
        }
    }

    pub fn field(&self, of: Types) -> &Entity<Field> {
        &self.fields[of as usize]
    }

    pub fn typed(&self, of: Types, cx: &App) -> String {
        self.field(of).read(cx).text().trim().to_owned()
    }

    fn start_on(&self, of: Types, said: &str, cx: &mut App) {
        self.field(of).update(cx, |field, _| field.start_on(said));
    }

    pub fn will(&self, cx: &App) -> Option<Will> {
        let line = self.typed(Types::Add, cx);
        let (heard, all) = self.heard.as_ref()?;
        (!line.is_empty() && *heard == asked(&line)).then(|| will(&line, all, Zoned::now().datetime())).flatten()
    }

    // The timers that ended and are still in the clock, the last one first.
    pub fn rung(&self) -> impl Iterator<Item = &Rang> {
        self.rang.iter().rev().filter(|rang| matches!(rang.is, Rings::Timer(_)))
    }

    pub(super) fn is_moving(&self) -> bool {
        self.rang.iter().any(|rang| rang.came.elapsed() < NOTICE_MOVES || rang.left.is_some_and(|left| left.elapsed() < NOTICE_MOVES))
    }
}

// What the dial shows. Without Focus on, it is the whole length there would be.
pub struct Dial {
    pub is_on: bool,
    pub is_break: bool,
    pub runs: bool,
    pub left: u64,
    pub long: u64,
    pub done: u32,
    pub ends: Option<String>,
}

impl Dial {
    fn of(focus: Option<&Focus>, length: u64) -> Dial {
        match focus {
            None => Dial { is_on: false, is_break: false, runs: false, left: length, long: length, done: 0, ends: None },
            Some(focus) => Dial {
                is_on: true,
                is_break: focus.is_break,
                runs: matches!(focus.runs, Runs::Until(_)),
                left: left(focus.runs, Timestamp::now()),
                long: focus.long.max(1),
                done: focus.done,
                ends: ends_at(focus.runs),
            },
        }
    }

    pub fn share(&self) -> f32 {
        if self.is_on { self.left as f32 / self.long as f32 } else { 0.0 }
    }

    // How many dots are full. After the fourth stretch all are, until its long break is over.
    pub fn dots(&self) -> u32 {
        let now = self.done % TILL_LONG;
        if now == 0 && self.done > 0 && self.is_break { TILL_LONG } else { now }
    }

    // It waits to be begun, and wasn't paused.
    pub fn waits(&self) -> bool {
        !self.runs && self.left == self.long
    }
}

impl Desk {
    pub fn clock_seen(&self) -> Option<&Clock> {
        match self.brain.seen(&See::Clock)? {
            Seen::Clock(clock) => Some(clock),
            _ => None,
        }
    }

    pub fn length(&self, id: &str) -> f64 {
        let first = match id {
            BREAK_LONG => 5.0,
            LONG_BREAK => 15.0,
            _ => 25.0,
        };
        self.brain.state.chosen.number(id).unwrap_or(first)
    }

    pub fn dial_now(&self) -> Dial {
        Dial::of(self.clock_seen().and_then(|clock| clock.focus.as_ref()), (self.length(FOCUS_LONG) * 60.0) as u64)
    }

    pub fn has_bell(&self) -> bool {
        self.brain.state.chosen.word("bell") != Some("off")
    }

    // Always known, also for what rings while nobody looks.
    pub(super) fn clock_see(&self, is_whole: bool, cx: &App) -> Vec<See> {
        let line = self.clock.typed(Types::Add, cx);
        let reads = is_whole && !line.is_empty() && !without_remind(&line).0.is_empty();
        [Some(See::Clock), reads.then(|| See::Meant { line: asked(&line) })].into_iter().flatten().collect()
    }

    pub(super) fn hear_clock(&mut self, see: &See, cx: &mut Context<Self>) {
        match (see, self.brain.seen(see)) {
            (See::Clock, Some(Seen::Clock(clock))) => {
                let known = &mut self.clock.known;
                known.retain(|old| clock.timers.iter().all(|new| new.id != old.id));
                known.extend(clock.timers.iter().cloned());
                let over = known.len().saturating_sub(KNOWN);
                known.drain(..over);
            }
            (See::Meant { line }, Some(Seen::Meant(all))) if *line == asked(&self.clock.typed(Types::Add, cx)) => {
                self.clock.heard = Some((line.clone(), all.clone()));
                if std::mem::take(&mut self.clock.adds) {
                    self.add_to_clock(cx);
                }
            }
            _ => {}
        }
    }

    // What runs is drawn again each time its second is over, for as long as somebody sees it.
    pub(super) fn keep_clock(&mut self, cx: &mut Context<Self>) {
        self.clock.rang.retain(|rang| rang.left.is_none_or(|left| left.elapsed() < NOTICE_MOVES));
        if self.stage == Stage::Bombers {
            for rang in &mut self.clock.rang {
                if rang.is == Rings::Focus && rang.left.is_none() && rang.came.elapsed() >= NOTICE_STAYS {
                    rang.left = Some(Instant::now());
                }
            }
        }
        if !self.clock.is_shown || self.clock.tick.is_some() {
            return;
        }
        let Some(clock) = self.clock_seen() else { return };
        let now = Timestamp::now();
        let runs = clock.timers.iter().map(|timer| timer.runs).chain(clock.focus.iter().map(|focus| focus.runs));
        let next = runs.filter_map(|runs| match runs {
            Runs::Until(end) if end > now => Some(end.duration_since(now).as_millis().rem_euclid(1000) as u64),
            _ => None,
        });
        let Some(next) = next.min() else { return };
        self.clock.tick = Some(cx.spawn(async move |desk, cx| {
            cx.background_executor().timer(Duration::from_millis(next + 4)).await;
            _ = desk.update(cx, |desk, cx| {
                desk.clock.tick = None;
                cx.notify();
            });
        }));
    }

    pub fn show_clock(&mut self, cx: &mut Context<Self>) {
        if !self.is_part_in_use(Screen::Clock) {
            self.show_flap(None, cx);
            self.show_part(Screen::Clock, None, cx);
        }
    }

    // ---- what rang ----

    pub fn hear_notice(&mut self, notice: Notice, cx: &mut Context<Self>) {
        cx.notify();
        let of = |timer: &&Timer| timer.runs == Runs::Until(notice.at) && (timer.name.is_empty() || notice.text.starts_with(&timer.name));
        let (is, name) = match self.clock.known.iter().find(of) {
            _ if notice.section != bombers_shared::parts::CLOCK => (Rings::Came, notice.text),
            Some(timer) => (Rings::Timer(timer.long), if timer.name.is_empty() { "Timer".into() } else { timer.name.clone() }),
            None if ["Time for a break", "Time for a long break", "The break is over"].contains(&notice.text.as_str()) => (Rings::Focus, notice.text),
            None => (Rings::Reminder, notice.text),
        };
        self.clock.count += 1;
        let rang = Rang { nth: self.clock.count, is, name, at: notice.at, came: Instant::now(), left: None };
        // Only what Focus says last still counts.
        if is == Rings::Focus {
            self.clock.rang.retain(|rang| rang.is != Rings::Focus);
        }
        self.clock.rang.push(rang);
        let over = self.clock.rang.len().saturating_sub(KNOWN);
        self.clock.rang.drain(..over);
    }

    // Those in the corner now, the last one first. Over a game they go by themselves.
    pub fn notices(&self) -> Vec<&Rang> {
        let shows = |rang: &&Rang| match self.stage {
            // There it is among the timers.
            Stage::Bombers => !(self.clock.is_open && matches!(rang.is, Rings::Timer(_))),
            _ => rang.came.elapsed() < NOTICE_STAYS,
        };
        self.clock.rang.iter().rev().filter(|rang| rang.left.is_none_or(|left| left.elapsed() < NOTICE_MOVES)).filter(shows).take(3).collect()
    }

    pub fn can_press_notices(&self) -> bool {
        self.stage == Stage::Bombers
    }

    pub fn done_with(&mut self, nth: u64, cx: &mut Context<Self>) {
        for rang in self.clock.rang.iter_mut().filter(|rang| rang.nth == nth) {
            if rang.is != Rings::Came {
                rang.is = Rings::Reminder;
            }
            rang.left.get_or_insert_with(Instant::now);
        }
        cx.notify();
    }

    pub fn again(&mut self, nth: u64, cx: &mut Context<Self>) {
        let Some(rang) = self.clock.rang.iter().find(|rang| rang.nth == nth) else { return };
        let (name, seconds) = match rang.is {
            Rings::Timer(long) => (rang.name.clone(), long),
            _ => (rang.name.clone(), LATER),
        };
        if self.time(Timing::Timer { name, seconds }) {
            self.done_with(nth, cx);
        }
        cx.notify();
    }

    // ---- focus and timers ----

    pub fn time_it(&mut self, to: Timing, cx: &mut Context<Self>) {
        self.time(to);
        cx.notify();
    }

    fn focus_or_pause(&mut self, cx: &mut Context<Self>) {
        let runs = self.dial_now().runs;
        self.time_it(if runs { Timing::PauseFocus } else { Timing::Focus }, cx);
    }

    pub fn change_length(&mut self, id: &'static str, cx: &mut Context<Self>) {
        self.clock.length = if self.clock.length == Some(id) { None } else { Some(id) };
        cx.notify();
    }

    // By five minutes, or by one where it is short.
    pub fn step_length(&mut self, id: &'static str, is_more: bool, cx: &mut Context<Self>) {
        let now = self.length(id);
        let most = if id == FOCUS_LONG { 180.0 } else if id == BREAK_LONG { 60.0 } else { 120.0 };
        let to = stepped(now, is_more, id == BREAK_LONG).clamp(1.0, most);
        if to != now {
            self.choose_it(Do::new(id).with(&to.to_string()), cx);
        }
    }

    pub fn ring_or_not(&mut self, cx: &mut Context<Self>) {
        let to = if self.has_bell() { "off" } else { "on" };
        self.choose_it(Do::new("bell").with(to), cx);
    }

    // ---- the line, and what it asks ----

    pub fn type_in_clock(&mut self, types: Types, cx: &mut Context<Self>) {
        self.clock.types = Some(types);
        (self.clock.length, self.clock.place) = (None, None);
        if types == Types::Where {
            self.clock.nth = 0;
        }
        cx.notify();
    }

    pub fn add_to_clock(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        let line = self.clock.typed(Types::Add, cx);
        if without_remind(&line).0.is_empty() {
            return;
        }
        if !self.brain.is_here {
            return self.say(super::parts::NOT_HERE);
        }
        // It was typed faster than it was read.
        if self.clock.heard.as_ref().is_none_or(|(heard, _)| *heard != asked(&line)) {
            self.clock.adds = true;
            return;
        }
        let done = match self.clock.will(cx) {
            None => return,
            Some(Will::Timer { name, seconds }) => self.time(Timing::Timer { name, seconds }),
            Some(Will::Reminder(reminder)) => self.write(vec![Write::New(Piece::Reminder(reminder))]),
            Some(Will::Asks { name, day, every }) => {
                let picks = usual(day, Zoned::now().datetime());
                let day = picks[0].day;
                self.clock.ask = Some(Asking { id: None, name, is_timer: false, picks, nth: Some(0), day, every, month: None, minutes: Some(MINUTES[1]) });
                self.clock.types = None;
                return;
            }
        };
        if done {
            self.clear_clock_line(cx);
        }
    }

    fn clear_clock_line(&mut self, cx: &mut Context<Self>) {
        self.clock.start_on(Types::Add, "", cx);
        (self.clock.heard, self.clock.adds, self.clock.ask) = (None, false, None);
    }

    pub fn open_reminder(&mut self, on: Date, one: &Kept<Reminder>, cx: &mut Context<Self>) {
        self.show_clock(cx);
        let is = &one.is;
        self.clock.start_on(Types::Name, &is.name, cx);
        self.clock.start_on(Types::Time, &region().time(is.time), cx);
        self.clock.ask = Some(Asking {
            id: Some(one.id.clone()),
            name: is.name.clone(),
            is_timer: false,
            picks: usual(None, Zoned::now().datetime()),
            nth: None,
            day: on,
            every: is.every,
            month: Some(days::first_of(on)),
            minutes: None,
        });
        self.clock.types = None;
        cx.notify();
    }

    pub fn say_ask(&mut self, says: impl FnOnce(&mut Asking), cx: &mut Context<Self>) {
        if let Some(ask) = &mut self.clock.ask {
            says(ask);
        }
        cx.notify();
    }

    pub fn ask_for_timer(&mut self, is_timer: bool, cx: &mut Context<Self>) {
        self.say_ask(|ask| ask.is_timer = is_timer, cx);
        self.clock.start_on(Types::Long, "", cx);
        self.clock.types = None;
    }

    pub fn pick_usual(&mut self, nth: usize, cx: &mut Context<Self>) {
        self.say_ask(|ask| (ask.nth, ask.month) = (Some(nth), None), cx);
        self.clock.types = None;
    }

    // Any day, with a time to type.
    pub fn pick_another_day(&mut self, cx: &mut Context<Self>) {
        let Some(ask) = &mut self.clock.ask else { return };
        if ask.month.take().is_some() {
            ask.nth = Some(0);
            return cx.notify();
        }
        let picked = ask.nth.and_then(|nth| ask.picks.get(nth));
        let (day, time) = picked.map_or((ask.day, MORNING), |pick| (pick.day, pick.time));
        (ask.nth, ask.day, ask.month) = (None, day, Some(days::first_of(day)));
        self.clock.start_on(Types::Time, &region().time(time), cx);
        cx.notify();
    }

    // What is asked, as far as it is said by now.
    pub fn asked_for(&self, cx: &App) -> Option<Will> {
        let ask = self.clock.ask.as_ref()?;
        let name = if ask.id.is_some() { self.clock.typed(Types::Name, cx) } else { ask.name.clone() };
        if ask.is_timer {
            let typed = self.clock.typed(Types::Long, cx);
            let seconds = if typed.is_empty() { ask.minutes? * 60 } else { timer_in(&format!("timer {typed}"))?.1 };
            return Some(Will::Timer { name, seconds });
        }
        let (day, time) = match ask.nth.and_then(|nth| ask.picks.get(nth)) {
            Some(pick) => (pick.day, pick.time),
            None => (ask.day, read_time(&self.clock.typed(Types::Time, cx))?),
        };
        (!name.is_empty()).then_some(Will::Reminder(Reminder { name, day, time, every: ask.every }))
    }

    pub fn keep_ask(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        let id = self.clock.ask.as_ref().and_then(|ask| ask.id.clone());
        let is_over = |reminder: &Reminder| next_of(reminder, Zoned::now().datetime()).is_none();
        let done = match (self.asked_for(cx), id) {
            (Some(Will::Timer { name, seconds }), _) => self.time(Timing::Timer { name, seconds }),
            (Some(Will::Reminder(reminder)), _) if is_over(&reminder) => return self.say("That has been already"),
            (Some(Will::Reminder(reminder)), Some(id)) => self.write(vec![Write::Change { id, to: Piece::Reminder(reminder) }]),
            (Some(Will::Reminder(reminder)), None) => self.write(vec![Write::New(Piece::Reminder(reminder))]),
            _ => return self.say("That isn’t a time"),
        };
        if done {
            self.clear_clock_line(cx);
            self.clock.types = None;
        }
    }

    // One undo brings it back.
    pub fn remove_reminder(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.clock.ask.as_ref().and_then(|ask| ask.id.clone())
            && self.write(vec![Write::Remove { id }])
        {
            (self.clock.ask, self.clock.types) = (None, None);
        }
        cx.notify();
    }

    // ---- places ----

    pub fn add_place(&mut self, nth: usize, cx: &mut Context<Self>) {
        let found = found(&self.clock.typed(Types::Where, cx));
        if let Some((name, zone)) = found.into_iter().nth(nth)
            && self.write(vec![Write::New(Piece::Place(Place { name, zone }))])
        {
            self.clock.start_on(Types::Where, "", cx);
            self.clock.types = None;
        }
        cx.notify();
    }

    pub fn press_place(&mut self, id: &str, cx: &mut Context<Self>) {
        self.clock.place = if self.clock.place.as_deref() == Some(id) { None } else { Some(id.to_owned()) };
        cx.notify();
    }

    pub fn remove_place(&mut self, id: &str, cx: &mut Context<Self>) {
        self.write(vec![Write::Remove { id: id.to_owned() }]);
        self.clock.place = None;
        cx.notify();
    }

    // ---- keys ----

    pub(super) fn press_in_clock(&mut self, press: &KeyDownEvent, is_small: bool, cx: &mut Context<Self>) -> bool {
        let (key, keys) = (press.keystroke.key.as_str(), press.keystroke.modifiers);
        if keys.control || keys.alt || keys.platform {
            return false;
        }
        if !is_small && self.clock.types != Some(Types::Where) && self.clock.ask.is_some() {
            let picks = self.clock.types.is_none();
            match key {
                "enter" => self.keep_ask(cx),
                "left" | "right" if picks => self.step_ask(key == "right", cx),
                _ => return false,
            }
            return true;
        }
        match (self.clock.types.filter(|_| !is_small), key) {
            (Some(Types::Add), "enter") => self.add_to_clock(cx),
            (Some(Types::Where), "enter") => self.add_place(self.clock.nth, cx),
            (Some(Types::Where), "down") => self.clock.nth = (self.clock.nth + 1).min(MOST_FOUND - 1),
            (Some(Types::Where), "up") => self.clock.nth = self.clock.nth.saturating_sub(1),
            (None, "space") if !press.is_held => self.focus_or_pause(cx),
            _ => return false,
        }
        cx.notify();
        true
    }

    fn step_ask(&mut self, is_on: bool, cx: &mut Context<Self>) {
        let step = |nth: usize, many: usize| if is_on { (nth + 1) % many } else { (nth + many - 1) % many };
        self.say_ask(
            |ask| {
                if ask.is_timer {
                    let nth = MINUTES.iter().position(|minutes| Some(*minutes) == ask.minutes).unwrap_or(0);
                    ask.minutes = Some(MINUTES[step(nth, MINUTES.len())]);
                } else if let Some(nth) = ask.nth {
                    ask.nth = Some(step(nth, ask.picks.len()));
                } else {
                    ask.day = days::after(ask.day, if is_on { 1 } else { -1 });
                    ask.month = Some(days::first_of(ask.day));
                }
            },
            cx,
        );
    }

    pub(super) fn clock_wants(&self, cx: &App) -> Option<FocusHandle> {
        self.clock.types.map(|types| self.clock.field(types).read(cx).focus.clone())
    }

    // A step back at a time.
    pub(super) fn let_go_in_clock(&mut self, cx: &mut Context<Self>) -> bool {
        cx.notify();
        let page = &mut self.clock;
        if page.length.take().is_some() || page.place.take().is_some() {
            return true;
        }
        if let Some(ask) = page.ask.take() {
            page.types = ask.id.is_none().then_some(Types::Add);
            return true;
        }
        let Some(types) = page.types else { return false };
        if matches!(types, Types::Add | Types::Where) && !self.clock.typed(types, cx).is_empty() {
            self.clock.start_on(types, "", cx);
            self.clock.heard = None;
        } else {
            self.clock.types = None;
        }
        true
    }
}

fn stepped(now: f64, is_more: bool, is_short: bool) -> f64 {
    let by = if is_short || now < 5.0 || (now <= 5.0 && !is_more) { 1.0 } else { 5.0 };
    if is_more { (now / by).floor() * by + by } else { (now / by).ceil() * by - by }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    const NOW: DateTime = date(2026, 12, 25).at(9, 41, 0, 0);

    #[test]
    fn a_line_with_a_length_is_a_timer() {
        let is = |line: &str| timer_in(line).map(|(name, seconds)| format!("{name}/{seconds}"));
        assert_eq!([is("eggs 7 min"), is("7min eggs"), is("Eggs for 7 minutes")], [Some("Eggs/420".to_owned()), Some("Eggs/420".into()), Some("Eggs/420".into())]);
        assert_eq!([is("1h30"), is("1h30m"), is("1 hour 30 min"), is("1.5 hours")], [Some("/5400".to_owned()), Some("/5400".into()), Some("/5400".into()), Some("/5400".into())]);
        assert_eq!([is("timer 10"), is("timer for 90s tea"), is("half an hour nap")], [Some("/600".to_owned()), Some("Tea/90".into()), Some("Nap/1800".into())]);
        assert_eq!([is("call Grandad"), is("buy 10 eggs"), is("timer"), is("1h30x"), is("")], [None, None, None, None, None]);
    }

    fn read(name: &str, day: Date, time: Time, every: Option<Every>) -> Vec<Meant> {
        vec![Meant { says: String::new(), writes: vec![Write::New(Piece::Reminder(Reminder { name: name.into(), day, time, every }))] }]
    }

    #[test]
    fn a_line_asks_only_for_what_it_doesnt_say() {
        let (today, tomorrow) = (date(2026, 12, 25), date(2026, 12, 26));
        let whole = will("call Grandad at 4pm", &read("call Grandad", today, time(16, 0, 0, 0), None), NOW);
        assert!(matches!(whole, Some(Will::Reminder(one)) if one.time == time(16, 0, 0, 0)));
        let nine = will("remind me to call at 9", &read("call", tomorrow, MORNING, None), NOW);
        assert!(matches!(nine, Some(Will::Reminder(_))));
        let asks = |day, every, name: &str| Some(Will::Asks { name: name.into(), day, every });
        assert_eq!(will("Call Grandad", &read("Call Grandad", tomorrow, MORNING, None), NOW), asks(None, None, "Call Grandad"));
        assert_eq!(will("Bins out sunday", &read("Bins out", date(2026, 12, 27), MORNING, None), NOW), asks(Some(date(2026, 12, 27)), None, "Bins out"));
        assert_eq!(will("Vitamins every day", &read("Vitamins", tomorrow, MORNING, Some(Every::Day)), NOW), asks(None, Some(Every::Day), "Vitamins"));
        let eggs = will("eggs 7 min", &read("eggs 7 min", tomorrow, MORNING, None), NOW);
        assert_eq!(eggs, Some(Will::Timer { name: "Eggs".into(), seconds: 420 }));
        let soon = will("remind me to call in 20 min", &read("call in 20 min", tomorrow, MORNING, None), NOW);
        assert!(matches!(soon, Some(Will::Reminder(one)) if (one.name.as_str(), one.day, one.time) == ("Call", today, time(10, 1, 0, 0))));
    }

    #[test]
    fn the_usual_times_are_all_still_to_come() {
        let names = |now: DateTime, day| usual(day, now).into_iter().map(|pick| pick.name).collect::<Vec<_>>();
        assert_eq!(names(NOW, None), ["In an hour", "This afternoon", "This evening", "Tomorrow"]);
        assert_eq!(names(date(2026, 12, 25).at(23, 30, 0, 0), None), ["In an hour", "Tomorrow", "Tomorrow evening", "In a week"]);
        assert_eq!(usual(None, date(2026, 12, 25).at(23, 30, 0, 0))[0].day, date(2026, 12, 26));
        assert_eq!(names(NOW, Some(date(2026, 12, 27)))[0], "Morning");
    }

    #[test]
    fn a_reminder_that_repeats_is_for_its_next_day() {
        let one = |day, every| Reminder { name: "One".into(), day, time: time(9, 0, 0, 0), every };
        let (today, first) = (date(2026, 12, 25), date(2026, 12, 4));
        assert_eq!(next_of(&one(today, None), NOW), None);
        assert_eq!(next_of(&one(first, Some(Every::Day)), NOW), Some(date(2026, 12, 26)));
        assert_eq!(next_of(&one(first, Some(Every::Week)), NOW), Some(date(2027, 1, 1)));
        assert_eq!(next_of(&one(today, Some(Every::Year)), NOW), Some(date(2027, 12, 25)));
        assert_eq!(next_of(&one(date(2027, 2, 1), Some(Every::Month)), NOW), Some(date(2027, 2, 1)));
    }

    #[test]
    fn a_place_says_how_far_its_time_is_off() {
        let now = NOW.to_zoned(TimeZone::get("Europe/London").unwrap()).unwrap();
        let off = |zone: &str| there(&Place { name: String::new(), zone: zone.into() }, &now).map(|there| there.off);
        assert_eq!((off("Europe/Berlin"), off("Asia/Kolkata"), off("America/New_York"), off("Europe/Lisbon")), (Some("+1h".into()), Some("+5:30h".into()), Some("−5h".into()), Some("Same as here".into())));
        assert_eq!((off("Pacific/Kiritimati"), off("Nowhere/At_All")), (Some("+14h".into()), None));
        assert_eq!((found("tokyo")[0].1.as_str(), found("san f")[0].0.as_str(), found("new y")[0].1.as_str()), ("Asia/Tokyo", "San Francisco", "America/New_York"));
        assert!(found("").is_empty() && found("a").len() == MOST_FOUND);
        assert!(OTHERS.iter().all(|(_, zone)| TimeZone::get(zone).is_ok()));
    }

    #[test]
    fn a_length_goes_by_fives() {
        assert_eq!([stepped(25.0, true, false), stepped(25.0, false, false), stepped(27.0, false, false), stepped(5.0, false, false)], [30.0, 20.0, 25.0, 4.0]);
        assert_eq!((stepped(5.0, true, true), stepped(3.0, true, false)), (6.0, 4.0));
        assert_eq!((seconds(425), seconds(4248)), ("7:05".into(), "1:10:48".into()));
    }

    #[test]
    fn the_dots_are_full_through_the_long_break() {
        let of = |done, is_break| Dial::of(Some(&Focus { is_break, done, long: 300, runs: Runs::Left(192) }), 1500).dots();
        assert_eq!([of(2, false), of(3, true), of(4, true), of(4, false), of(5, false), of(0, false)], [2, 3, 4, 0, 1, 0]);
    }
}
