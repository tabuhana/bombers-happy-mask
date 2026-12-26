// The calendar: what is on, what is to do, and the line that reads what is typed. Bombers keeps all of it. Here is what is pressed,
// typed and shown; how it looks is in screens/calendar.rs.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use bombers_shared::Colour;
use bombers_shared::parts::{Calendar, Event, Every, Kept, Meant, OnDay, Piece, Reminder, Todo, Write};
use bombers_shared::see::{See, Seen};
use gpui::{FocusHandle, KeyDownEvent};
use jiff::civil::{Date, Time, date};

use super::moods::{time_now, today};
use super::*;
use crate::days;
use crate::field::Field;
use crate::region::{read_time, region};

const LONGEST: [usize; 7] = [200, 200, 12, 12, 120, 200, 60];
pub const DAY: u32 = 24 * 60;
// What is pulled out over the hours goes by quarters.
const QUARTER: u32 = 15;
const HOUR: u32 = 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Day,
    Week,
    Month,
    Year,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Types {
    // The line that reads anything.
    Add,
    Name,
    From,
    Until,
    Place,
    Todo,
    List,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Event,
    Todo,
    Reminder,
}

// Which day is picked from the small month.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Picks {
    Day,
    LastDay,
    Ends,
    By,
}

// An event that is open, or made. What is typed is in the fields until it is kept.
#[derive(Clone, Debug, PartialEq)]
pub struct Edit {
    pub id: Option<String>,
    // The day of it that was pressed. One that repeats has others.
    pub on: Date,
    pub is: Event,
    pub asks: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EditTodo {
    pub id: Option<String>,
    pub is: Todo,
}

// Pulled out over the hours of a day, in minutes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pull {
    pub day: Date,
    began: u32,
    at: u32,
}

impl Pull {
    // Only pressed, it is an hour.
    pub fn times(&self) -> (u32, u32) {
        let (from, to) = (self.began.min(self.at), self.began.max(self.at));
        if self.began == self.at {
            let from = from.min(DAY - HOUR);
            return (from, from + HOUR);
        }
        (from / QUARTER * QUARTER, to.div_ceil(QUARTER) * QUARTER)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Spot {
    Hours,
    Year,
    Month(i8),
}

pub struct DatePage {
    pub view: View,
    // Nothing is today, also after midnight.
    at: Option<Date>,
    fields: [Entity<Field>; 7],
    pub types: Option<Types>,
    // What the line is to be, when the user picked it.
    kind: Option<Kind>,
    // What it could be, with the line it was for. The last one stays until the next is there.
    heard: Option<(String, Vec<Meant>)>,
    adds: bool,
    pub edit: Option<Edit>,
    pub todo: Option<EditTodo>,
    pub picks: Option<Picks>,
    // The month that is picked from.
    pub picks_in: Date,
    pub on: Option<Date>,
    pub pull: Option<Pull>,
    pub hours: ScrollHandle,
    // Whether the hours still have to go to where the day is.
    pub goes_to_now: Cell<bool>,
    pub spots: Rc<RefCell<HashMap<(u32, Spot), Rect>>>,
}

// With the days of the years beside it that are in its weeks.
fn around(year: i16) -> See {
    See::Calendar { from: days::after(date(year, 1, 1), -7), to: days::after(date(year, 12, 31), 14) }
}

pub fn at_minute(minute: u32) -> Time {
    let minute = minute % DAY;
    Time::constant((minute / 60) as i8, (minute % 60) as i8, 0, 0)
}

// From when to when it is on its day, in minutes. Nothing for one of a whole day.
pub fn lasts(event: &Event) -> Option<(u32, u32)> {
    let from = days::minutes(event.time?);
    let until = match event.until.map(days::minutes) {
        // It goes on after midnight.
        Some(until) if until <= from => DAY,
        Some(until) => until,
        None => (from + HOUR).min(DAY),
    };
    Some((from, until))
}

pub fn is_on_now(event: &OnDay<Event>) -> bool {
    let now = days::minutes(time_now());
    event.day == today() && lasts(&event.is).is_some_and(|(from, until)| (from..until).contains(&now))
}

pub fn of_day(all: &Calendar, day: Date) -> impl Iterator<Item = &OnDay<Event>> {
    all.events.iter().filter(move |event| event.day == day)
}

// The late ones first, then by their days. Those without one come last, and what was done after all of them.
pub fn to_do(all: &Calendar) -> Vec<&Kept<Todo>> {
    let now = today();
    let mut todos: Vec<_> = all.todos.iter().filter(|todo| todo.is.done.is_none_or(|done| done == now)).collect();
    todos.sort_by_key(|todo| (todo.is.done.is_some(), todo.is.by.is_none(), todo.is.by));
    todos
}

impl DatePage {
    pub(super) fn new(cx: &mut Context<Desk>) -> DatePage {
        let fields = LONGEST.map(|longest| cx.new(|cx| Field::new(longest, cx)));
        for field in &fields {
            cx.observe(field, |_, _, cx| cx.notify()).detach();
        }
        DatePage {
            view: View::Month,
            at: None,
            fields,
            types: None,
            kind: None,
            heard: None,
            adds: false,
            edit: None,
            todo: None,
            picks: None,
            picks_in: today(),
            on: None,
            pull: None,
            hours: ScrollHandle::new(),
            goes_to_now: Cell::new(true),
            spots: Rc::default(),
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

    pub fn at(&self) -> Date {
        self.at.unwrap_or_else(today)
    }

    // What the line would add: all it could be, and which of them it is now.
    pub fn will(&self, cx: &App) -> Option<(Vec<Kind>, Kind, Piece)> {
        if self.typed(Types::Add, cx).is_empty() {
            return None;
        }
        let (_, all) = self.heard.as_ref()?;
        let one = |kind: Kind| {
            all.iter().find_map(|meant| match &meant.writes[..] {
                [Write::New(piece @ Piece::Event(_))] if kind == Kind::Event => Some(piece.clone()),
                [Write::New(piece @ Piece::Todo(_))] if kind == Kind::Todo => Some(piece.clone()),
                [Write::New(piece @ Piece::Reminder(_))] if kind == Kind::Reminder => Some(piece.clone()),
                _ => None,
            })
        };
        let (event, todo, reminder) = (one(Kind::Event), one(Kind::Todo), one(Kind::Reminder));
        // Without a day it can still be put on today.
        let event_too = || match &todo {
            Some(Piece::Todo(todo)) => Some(Piece::Event(new_event(todo.name.clone(), todo.by.unwrap_or_else(today)))),
            _ => None,
        };
        let first = match () {
            () if reminder.is_some() => Kind::Reminder,
            () if event.is_some() => Kind::Event,
            () => Kind::Todo,
        };
        let event = event.or_else(event_too);
        let all = [(Kind::Event, event), (Kind::Todo, todo), (Kind::Reminder, reminder)];
        let there: Vec<Kind> = all.iter().filter(|(_, piece)| piece.is_some()).map(|(kind, _)| *kind).collect();
        let kind = self.kind.filter(|kind| there.contains(kind)).unwrap_or(first);
        let piece = all.into_iter().find(|(one, _)| *one == kind).and_then(|(_, piece)| piece)?;
        Some((there, kind, piece))
    }
}

fn new_event(name: String, day: Date) -> Event {
    Event { name, day, time: None, until: None, last_day: None, place: None, colour: None, every: None, ends: None, skips: Vec::new() }
}

impl Desk {
    pub(super) fn calendar_see(&self, is_whole: bool, cx: &App) -> Vec<See> {
        let mut years = vec![today().year()];
        let mut sees = Vec::new();
        if is_whole {
            let shown = self.calendar.at().year();
            years.extend([shown - 1, shown, shown + 1]);
            years.sort_unstable();
            years.dedup();
            let line = self.calendar.typed(Types::Add, cx);
            if !line.is_empty() {
                sees.push(See::Meant { line });
            }
        }
        sees.extend(years.into_iter().map(around));
        sees
    }

    pub fn calendar_of(&self, year: i16) -> Option<&Calendar> {
        match self.brain.seen(&around(year))? {
            Seen::Calendar(calendar) => Some(calendar),
            _ => None,
        }
    }

    pub(super) fn hear_calendar(&mut self, see: &See, cx: &mut Context<Self>) {
        let (See::Meant { line }, Some(Seen::Meant(all))) = (see, self.brain.seen(see)) else { return };
        // The clock and the book have a line of their own.
        if *line != self.calendar.typed(Types::Add, cx) {
            return;
        }
        self.calendar.heard = Some((line.clone(), all.clone()));
        if std::mem::take(&mut self.calendar.adds) {
            self.add_line(cx);
        }
    }

    // From Home and from the top bar, where there is no room to change anything.
    pub fn show_calendar(&mut self, cx: &mut Context<Self>) {
        if !self.is_part_in_use(Screen::Calendar) {
            self.show_flap(None, cx);
            self.show_part(Screen::Calendar, None, cx);
        }
    }

    // ---- where in time ----

    pub fn look_at_days(&mut self, view: View, cx: &mut Context<Self>) {
        let page = &mut self.calendar;
        (page.view, page.on, page.pull) = (view, None, None);
        page.goes_to_now.set(matches!(view, View::Day | View::Week));
        cx.notify();
    }

    pub fn step_days(&mut self, by: i64, cx: &mut Context<Self>) {
        let page = &mut self.calendar;
        let at = page.at();
        let to = match page.view {
            View::Day => days::after(at, by),
            View::Week => days::after(at, by * 7),
            View::Month => days::months_after(days::first_of(at), by),
            View::Year => days::months_after(days::first_of(at), by * 12),
        };
        let now = today();
        // Where today is, it is today that is looked at.
        let has_today = match page.view {
            View::Day => to == now,
            View::Week => days::week_of(to) == days::week_of(now),
            View::Month => days::first_of(to) == days::first_of(now),
            View::Year => to.year() == now.year(),
        };
        (page.at, page.on) = ((!has_today).then_some(to), None);
        if page.edit.take().is_some() {
            (page.types, page.picks) = (None, None);
        }
        cx.notify();
    }

    pub fn go_to_today(&mut self, cx: &mut Context<Self>) {
        self.calendar.at = None;
        self.calendar.goes_to_now.set(true);
        cx.notify();
    }

    pub fn shows_today(&self) -> bool {
        self.calendar.at.is_none()
    }

    pub fn open_day(&mut self, day: Date, cx: &mut Context<Self>) {
        self.calendar.at = Some(day).filter(|day| *day != today());
        self.look_at_days(View::Day, cx);
    }

    pub fn point_at_day(&mut self, on: Option<Date>, cx: &mut Context<Self>) {
        if self.calendar.on != on {
            self.calendar.on = on;
            cx.notify();
        }
    }

    // ---- the line that reads anything ----

    pub fn type_in_calendar(&mut self, types: Types, cx: &mut Context<Self>) {
        (self.calendar.types, self.calendar.picks) = (Some(types), None);
        cx.notify();
    }

    pub fn say_kind(&mut self, kind: Kind, cx: &mut Context<Self>) {
        self.calendar.kind = Some(kind);
        cx.notify();
    }

    pub fn add_line(&mut self, cx: &mut Context<Self>) {
        let line = self.calendar.typed(Types::Add, cx);
        if line.is_empty() {
            return;
        }
        // It was typed faster than it was read.
        if self.calendar.heard.as_ref().is_none_or(|(heard, _)| *heard != line) {
            self.calendar.adds = true;
            return;
        }
        if let Some((_, _, piece)) = self.calendar.will(cx)
            && self.write(vec![Write::New(piece)])
        {
            self.clear_line(cx);
        }
        cx.notify();
    }

    fn clear_line(&mut self, cx: &mut Context<Self>) {
        self.calendar.start_on(Types::Add, "", cx);
        (self.calendar.kind, self.calendar.heard, self.calendar.adds) = (None, None, false);
    }

    // The same with all there is to say of it.
    pub fn change_line(&mut self, cx: &mut Context<Self>) {
        let Some((_, _, piece)) = self.calendar.will(cx) else { return };
        self.clear_line(cx);
        match piece {
            Piece::Event(event) => self.edit_event(None, event.day, event, cx),
            Piece::Todo(todo) => self.edit_todo(None, todo, cx),
            Piece::Reminder(Reminder { name, day, time, every }) => {
                self.edit_event(None, day, Event { time: Some(time), every, ..new_event(name, day) }, cx);
            }
            _ => {}
        }
    }

    // ---- an event ----

    pub fn edit_event(&mut self, id: Option<String>, on: Date, is: Event, cx: &mut Context<Self>) {
        let said = |time: Option<Time>| time.map(|time| region().time(time)).unwrap_or_default();
        let page = &self.calendar;
        page.start_on(Types::Name, &is.name, cx);
        page.start_on(Types::From, &said(is.time), cx);
        page.start_on(Types::Until, &said(is.until), cx);
        page.start_on(Types::Place, is.place.as_deref().unwrap_or_default(), cx);
        let types = id.is_none().then_some(Types::Name);
        self.calendar.todo = None;
        self.calendar.edit = Some(Edit { id, on, is, asks: false });
        self.open_day(on, cx);
        (self.calendar.types, self.calendar.picks) = (types, None);
    }

    pub fn open_event(&mut self, event: &OnDay<Event>, cx: &mut Context<Self>) {
        self.edit_event(Some(event.id.clone()), event.day, event.is.clone(), cx);
    }

    pub fn new_on(&mut self, day: Date, times: Option<(u32, u32)>, cx: &mut Context<Self>) {
        let (time, until) = (times.map(|(from, _)| at_minute(from)), times.map(|(_, to)| at_minute(to)));
        self.edit_event(None, day, Event { time, until, ..new_event(String::new(), day) }, cx);
    }

    pub fn say_event(&mut self, says: impl FnOnce(&mut Event), cx: &mut Context<Self>) {
        if let Some(edit) = &mut self.calendar.edit {
            says(&mut edit.is);
        }
        cx.notify();
    }

    // As it is typed by now, or why it can't be kept.
    pub fn event_made(&self, cx: &App) -> Result<Event, &'static str> {
        let (page, no_time) = (&self.calendar, "That isn’t a time");
        let edit = page.edit.as_ref().ok_or("")?;
        let time = |of: Types| match page.typed(of, cx) {
            said if said.is_empty() => Ok(None),
            said => read_time(&said).map(Some).ok_or(no_time),
        };
        let name = page.typed(Types::Name, cx);
        if name.is_empty() {
            return Err("");
        }
        let time_from = time(Types::From)?;
        let until = time(Types::Until)?.filter(|until| time_from.is_some_and(|from| from != *until));
        let place = Some(page.typed(Types::Place, cx)).filter(|place| !place.is_empty());
        Ok(Event { name, time: time_from, until, place, ..edit.is.clone() })
    }

    pub fn keep_event(&mut self, cx: &mut Context<Self>) {
        let event = match self.event_made(cx) {
            Ok(event) => event,
            Err(why) => {
                if !why.is_empty() {
                    self.say(why);
                }
                return cx.notify();
            }
        };
        let to = Piece::Event(event);
        let write = match self.calendar.edit.as_ref().and_then(|edit| edit.id.clone()) {
            Some(id) => Write::Change { id, to },
            None => Write::New(to),
        };
        if self.write(vec![write]) {
            self.close_edit(cx);
        }
        cx.notify();
    }

    // Asked in its own place first. Of one that repeats, only the day that was pressed can go.
    pub fn remove_event(&mut self, how: Option<bool>, cx: &mut Context<Self>) {
        cx.notify();
        let Some(edit) = &mut self.calendar.edit else { return };
        let Some(id) = edit.id.clone() else { return self.close_edit(cx) };
        let write = match how {
            None if edit.is.every.is_some() || edit.asks => {
                edit.asks = !edit.asks;
                return;
            }
            Some(true) => {
                let mut is = edit.is.clone();
                is.skips.push(began(&is, edit.on));
                Write::Change { id, to: Piece::Event(is) }
            }
            // One undo brings it back.
            _ => Write::Remove { id },
        };
        if self.write(vec![write]) {
            self.close_edit(cx);
        }
    }

    pub fn close_edit(&mut self, cx: &mut Context<Self>) {
        let page = &mut self.calendar;
        (page.edit, page.todo, page.types, page.picks) = (None, None, None, None);
        cx.notify();
    }

    // ---- to do ----

    pub fn edit_todo(&mut self, id: Option<String>, is: Todo, cx: &mut Context<Self>) {
        self.calendar.start_on(Types::Todo, &is.name, cx);
        self.calendar.start_on(Types::List, is.list.as_deref().unwrap_or_default(), cx);
        (self.calendar.edit, self.calendar.types, self.calendar.picks) = (None, Some(Types::Todo), None);
        self.calendar.todo = Some(EditTodo { id, is });
        cx.notify();
    }

    pub fn keep_todo(&mut self, cx: &mut Context<Self>) {
        let page = &self.calendar;
        let name = page.typed(Types::Todo, cx);
        let Some(edit) = page.todo.as_ref().filter(|_| !name.is_empty()) else { return };
        let list = Some(page.typed(Types::List, cx)).filter(|list| !list.is_empty());
        let to = Piece::Todo(Todo { name, list, ..edit.is.clone() });
        let write = match edit.id.clone() {
            Some(id) => Write::Change { id, to },
            None => Write::New(to),
        };
        if self.write(vec![write]) {
            self.close_edit(cx);
        }
    }

    pub fn remove_todo(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.calendar.todo.as_ref().and_then(|todo| todo.id.clone())
            && self.write(vec![Write::Remove { id }])
        {
            self.close_edit(cx);
        }
    }

    pub fn tick_todo(&mut self, todo: &Kept<Todo>, cx: &mut Context<Self>) {
        let done = if todo.is.done.is_some() { None } else { Some(today()) };
        self.write(vec![Write::Change { id: todo.id.clone(), to: Piece::Todo(Todo { done, ..todo.is.clone() }) }]);
        cx.notify();
    }

    // ---- picking a day ----

    pub fn pick_from(&mut self, picks: Picks, cx: &mut Context<Self>) {
        let page = &mut self.calendar;
        if page.picks == Some(picks) {
            page.picks = None;
        } else {
            let edit = page.edit.as_ref();
            let now = match picks {
                Picks::Day => edit.map(|edit| edit.on),
                Picks::LastDay => edit.and_then(|edit| edit.is.last_day),
                Picks::Ends => edit.and_then(|edit| edit.is.ends),
                Picks::By => page.todo.as_ref().and_then(|todo| todo.is.by),
            };
            let day = now.or_else(|| edit.map(|edit| edit.on)).unwrap_or_else(today);
            (page.picks, page.picks_in, page.types) = (Some(picks), days::first_of(day), None);
        }
        cx.notify();
    }

    pub fn step_picks(&mut self, by: i64, cx: &mut Context<Self>) {
        self.calendar.picks_in = days::months_after(self.calendar.picks_in, by);
        cx.notify();
    }

    // None for a last day or an end is that there is none.
    pub fn pick_day(&mut self, picks: Picks, day: Option<Date>, cx: &mut Context<Self>) {
        let page = &mut self.calendar;
        page.picks = None;
        match (picks, day) {
            (Picks::By, day) => {
                if let Some(todo) = &mut page.todo {
                    todo.is.by = day;
                }
            }
            (Picks::Day, Some(day)) => {
                if let Some(edit) = &mut page.edit {
                    moves(&mut edit.is, days::between(edit.on, day));
                    edit.on = day;
                    page.at = Some(day).filter(|day| *day != today());
                }
            }
            (Picks::Day, None) => {}
            (Picks::LastDay, day) => {
                if let Some(edit) = &mut page.edit {
                    // One that repeats lasts as many days each time.
                    let first = began(&edit.is, edit.on);
                    edit.is.last_day = day.filter(|day| *day > first).map(|day| days::after(edit.is.day, days::between(first, day)));
                }
            }
            (Picks::Ends, day) => {
                if let Some(edit) = &mut page.edit {
                    edit.is.ends = day.map(|day| day.max(edit.is.day));
                }
            }
        }
        cx.notify();
    }

    pub fn say_every(&mut self, every: Option<Every>, cx: &mut Context<Self>) {
        self.say_event(
            |event| {
                event.every = every;
                if every.is_none() {
                    (event.ends, event.skips) = (None, Vec::new());
                }
            },
            cx,
        );
    }

    pub fn say_colour(&mut self, colour: Colour, cx: &mut Context<Self>) {
        self.say_event(|event| event.colour = Some(colour), cx);
    }

    // ---- pulling one out over the hours ----

    pub fn begin_pull(&mut self, day: Date, minute: u32, cx: &mut Context<Self>) {
        let minute = minute.min(DAY - 1) / (2 * QUARTER) * (2 * QUARTER);
        self.calendar.pull = Some(Pull { day, began: minute, at: minute });
        cx.notify();
    }

    pub fn pull_to(&mut self, minute: u32, cx: &mut Context<Self>) {
        if let Some(pull) = &mut self.calendar.pull {
            pull.at = minute.min(DAY);
            cx.notify();
        }
    }

    pub fn end_pull(&mut self, cx: &mut Context<Self>) {
        if let Some(pull) = self.calendar.pull.take() {
            let was = self.calendar.hours.offset();
            self.new_on(pull.day, Some(pull.times()), cx);
            // The hours stay where they are.
            self.calendar.goes_to_now.set(false);
            self.calendar.hours.set_offset(was);
        }
    }

    // ---- keys ----

    pub(super) fn press_in_calendar(&mut self, press: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        let (key, keys) = (press.keystroke.key.as_str(), press.keystroke.modifiers);
        if keys.control || keys.alt || keys.platform {
            return false;
        }
        let next = |all: &[Types], now: Types| {
            let nth = all.iter().position(|one| *one == now).unwrap_or(0);
            all[(nth + if keys.shift { all.len() - 1 } else { 1 }) % all.len()]
        };
        match (self.calendar.types, key) {
            (Some(Types::Add), "enter") => self.add_line(cx),
            (Some(Types::Todo | Types::List), "enter") => self.keep_todo(cx),
            (Some(_), "enter") => self.keep_event(cx),
            (Some(Types::Add), "tab") => {
                if let Some((all, now, _)) = self.calendar.will(cx) {
                    let nth = all.iter().position(|kind| *kind == now).unwrap_or(0);
                    self.calendar.kind = Some(all[(nth + 1) % all.len()]);
                }
            }
            (Some(now @ (Types::Todo | Types::List)), "tab") => self.calendar.types = Some(next(&[Types::Todo, Types::List], now)),
            (Some(now), "tab") => self.calendar.types = Some(next(&[Types::Name, Types::From, Types::Until, Types::Place], now)),
            (None, "left") => self.step_days(-1, cx),
            (None, "right") => self.step_days(1, cx),
            _ => return false,
        }
        cx.notify();
        true
    }

    pub(super) fn calendar_wants(&self, cx: &App) -> Option<FocusHandle> {
        self.calendar.types.map(|types| self.calendar.field(types).read(cx).focus.clone())
    }

    pub(super) fn let_go_in_calendar(&mut self, cx: &mut Context<Self>) -> bool {
        cx.notify();
        if self.calendar.pull.take().is_some() || self.calendar.picks.take().is_some() {
            return true;
        }
        if let Some(edit) = self.calendar.edit.as_mut().filter(|edit| edit.asks) {
            edit.asks = false;
        } else if self.calendar.edit.is_some() || self.calendar.todo.is_some() {
            self.close_edit(cx);
        } else if self.calendar.types.is_some() {
            if self.calendar.typed(Types::Add, cx).is_empty() {
                self.calendar.types = None;
            } else {
                self.clear_line(cx);
            }
        } else {
            return false;
        }
        true
    }
}

// So many days on or back, with all it says of days.
fn moves(event: &mut Event, by: i64) {
    event.day = days::after(event.day, by);
    event.last_day = event.last_day.map(|last| days::after(last, by));
    event.skips.iter_mut().for_each(|skip| *skip = days::after(*skip, by));
}

// The first day of the time it is on that day: one of several days can be pressed on any of them.
pub fn began(event: &Event, on: Date) -> Date {
    let long = event.last_day.map_or(0, |last| days::between(event.day, last).max(0));
    (0..=long).map(|back| days::after(on, -back)).find(|day| comes_on(event.every, event.day, *day)).unwrap_or(on)
}

// Whether something is on that day, by the first day it was on.
pub fn comes_on(every: Option<Every>, first: Date, day: Date) -> bool {
    match every {
        None => day == first,
        Some(Every::Day) => true,
        Some(Every::Weekday) => !days::is_weekend(day),
        Some(Every::Week) => days::between(first, day) % 7 == 0,
        Some(Every::TwoWeeks) => days::between(first, day) % 14 == 0,
        // The last day of a shorter month stands for one it doesn't have.
        Some(Every::Month) => day.day() == first.day().min(day.days_in_month()),
        Some(Every::Year) => day.month() == first.month() && day.day() == first.day().min(day.days_in_month()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(day: Date) -> Event {
        new_event("One".into(), day)
    }

    #[test]
    fn what_goes_on_after_midnight_lasts_until_then() {
        let time = |hour| Some(Time::constant(hour, 0, 0, 0));
        let of = |from, until| lasts(&Event { time: from, until, ..event(date(2026, 12, 31)) });
        assert_eq!((of(time(20), time(1)), of(time(9), time(10)), of(time(9), None), of(None, None)), (Some((1200, DAY)), Some((540, 600)), Some((540, 600)), None));
        assert_eq!(at_minute(DAY), Time::midnight());
    }

    #[test]
    fn what_is_pulled_out_goes_by_quarters() {
        let pull = |began, at| Pull { day: date(2026, 1, 1), began, at }.times();
        assert_eq!((pull(600, 600), pull(600, 671), pull(600, 541), pull(1410, 1410)), ((600, 660), (600, 675), (540, 600), (1380, 1440)));
    }

    #[test]
    fn a_long_one_knows_which_day_it_began() {
        let long = Event { last_day: Some(date(2026, 12, 31)), ..event(date(2026, 12, 28)) };
        assert_eq!(began(&long, date(2026, 12, 30)), date(2026, 12, 28));
        let yearly = Event { every: Some(Every::Year), ..long.clone() };
        assert_eq!(began(&yearly, date(2028, 12, 31)), date(2028, 12, 28));
        let mut moved = Event { skips: vec![date(2027, 12, 28)], ..yearly };
        moves(&mut moved, 3);
        assert_eq!((moved.day, moved.last_day, moved.skips[0]), (date(2026, 12, 31), Some(date(2027, 1, 3)), date(2027, 12, 31)));
    }
}
