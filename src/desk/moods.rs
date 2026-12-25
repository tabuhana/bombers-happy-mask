// Moods: what the user felt, a marble each. Bombers keeps them. Here is what is picked, typed and shown; how it looks is in
// screens/moods.rs.

use std::collections::{BTreeMap, HashMap, HashSet};

use bombers_shared::Colour;
use bombers_shared::parts::{Feel, Felt, Kept, Mood, Moods, Piece, Write};
use bombers_shared::see::{See, Seen};
use gpui::{FocusHandle, KeyDownEvent};
use jiff::civil::{Date, Time, date};

use super::*;
use crate::days;
use crate::field::Field;
use crate::jar::{APART, FALLS};

const LONGEST: usize = 8000;
const LONGEST_NAME: usize = 40;
// More new ones than this came from somewhere else, and only lie there.
const MOST_FALL: usize = 12;
// What a mood that is gone from the user's own had last isn't known any more.
pub const GONE: u32 = 0x9AA7AE;

pub const COLOURS: [u32; 12] = [0xF6C445, 0xFF8A3D, 0xE24B4B, 0xEC6A9C, 0xC065B0, 0x9B7BC7, 0x5C79C7, 0x6EC6E6, 0x4CA9A0, 0x5B9E5B, 0xA9A2C9, 0x9AA7AE];
pub const FACES: [&str; 18] = ["🙂", "😊", "😌", "🥰", "🤩", "😎", "🥹", "😴", "😐", "😢", "😰", "😠", "😵", "🌤️", "🌱", "✨", "🌈", "🔥"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Today,
    Year,
    Journal,
    Mine,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Types {
    Nothing,
    Words,
    Name,
}

// One of the user's own moods that is being changed, or made.
#[derive(Clone, Debug, PartialEq)]
pub struct Edit {
    pub id: Option<String>,
    pub is: Mood,
    // Whether it should really go.
    pub asks: bool,
}

pub struct MoodPage {
    pub view: View,
    // Nothing is today, also after midnight.
    day: Option<Date>,
    pub year: Option<i16>,
    // The first of it.
    pub month: Option<Date>,
    pub open: Option<Date>,
    pub picked: Vec<String>,
    pub words: Entity<Field>,
    pub name: Entity<Field>,
    pub types: Types,
    // What was said before, and is said anew.
    pub changes: Option<Kept<Felt>>,
    pub edit: Option<Edit>,
    // How many marbles each time had, by its id, for the years that were looked at.
    known: BTreeMap<i16, HashMap<String, usize>>,
    falls: Option<(HashSet<(String, usize)>, Instant)>,
}

pub fn today() -> Date {
    jiff::Zoned::now().date()
}

// To the minute.
pub fn time_now() -> Time {
    let now = jiff::Zoned::now().time();
    Time::constant(now.hour(), now.minute(), 0, 0)
}

pub fn same(one: &str, other: &str) -> bool {
    one.to_lowercase() == other.to_lowercase()
}

pub fn mood<'a>(all: &'a Moods, name: &str) -> Option<&'a Kept<Mood>> {
    all.moods.iter().find(|mood| same(&mood.is.name, name))
}

pub fn colour_of(all: &Moods, name: &str) -> u32 {
    mood(all, name).map_or(GONE, |mood| mood.is.colour.0)
}

// The most felt first.
pub fn most(all: &Moods, many: usize) -> Vec<&Kept<Mood>> {
    all.most.iter().filter_map(|(id, _)| all.moods.iter().find(|mood| mood.id == *id)).take(many).collect()
}

// Of a stretch of days, in the order they were felt.
pub fn felt(all: &Moods, from: Date, to: Date) -> Vec<&Kept<Felt>> {
    let mut felt: Vec<_> = all.felt.iter().filter(|felt| (from..=to).contains(&felt.is.day)).collect();
    felt.sort_by_key(|felt| (felt.is.day, felt.is.time));
    felt
}

fn whole_year(year: i16) -> See {
    See::Moods { from: date(year, 1, 1), to: date(year, 12, 31) }
}

impl MoodPage {
    pub(super) fn new(cx: &mut Context<Desk>) -> MoodPage {
        let words = cx.new(|cx| Field::many(LONGEST, cx));
        let name = cx.new(|cx| Field::new(LONGEST_NAME, cx));
        for field in [&words, &name] {
            cx.observe(field, |_, _, cx| cx.notify()).detach();
        }
        MoodPage {
            view: View::Today,
            day: None,
            year: None,
            month: None,
            open: None,
            picked: Vec::new(),
            words,
            name,
            types: Types::Nothing,
            changes: None,
            edit: None,
            known: BTreeMap::new(),
            falls: None,
        }
    }

    // The day that is said something about.
    pub fn day(&self) -> Date {
        self.changes.as_ref().map(|felt| felt.is.day).or(self.day).unwrap_or_else(today)
    }

    pub fn shown_year(&self) -> i16 {
        self.year.unwrap_or_else(|| today().year())
    }

    pub fn shown_month(&self) -> Date {
        days::first_of(self.month.unwrap_or_else(today))
    }

    // How long ago that marble was dropped, in milliseconds.
    pub fn falls(&self, felt: &str, nth: usize) -> Option<f32> {
        let (all, since) = self.falls.as_ref()?;
        let is_new = |nth: usize| all.contains(&(felt.to_owned(), nth));
        let before = (0..nth).filter(|nth| is_new(*nth)).count();
        is_new(nth).then(|| since.elapsed().as_secs_f32() * 1000.0 - before as f32 * APART)
    }

    pub(super) fn is_moving(&self) -> bool {
        self.falls.as_ref().is_some_and(|(all, since)| since.elapsed().as_secs_f32() * 1000.0 < FALLS + all.len() as f32 * APART)
    }
}

impl Desk {
    pub(super) fn moods_see(&self, is_whole: bool) -> Vec<See> {
        let page = &self.moods;
        let mut years = vec![today().year()];
        if is_whole {
            let shown = match page.view {
                View::Today => page.day().year(),
                View::Year => page.shown_year(),
                View::Journal => page.shown_month().year(),
                View::Mine => years[0],
            };
            // The ones beside it too, so they are there at once.
            years.extend([shown, shown - 1, (shown + 1).min(years[0])]);
            years.sort_unstable();
            years.dedup();
        }
        years.into_iter().map(whole_year).collect()
    }

    pub fn moods_of(&self, year: i16) -> Option<&Moods> {
        match self.brain.seen(&whole_year(year))? {
            Seen::Moods(moods) => Some(moods),
            _ => None,
        }
    }

    pub(super) fn hear_moods(&mut self, see: &See) {
        let (See::Moods { from, .. }, Some(Seen::Moods(all))) = (see, self.brain.seen(see)) else { return };
        let now: HashMap<String, usize> = all.felt.iter().map(|felt| (felt.id.clone(), felt.is.moods.len())).collect();
        let page = &mut self.moods;
        if let Some(before) = page.known.get(&from.year()) {
            let new = now.iter().flat_map(|(id, many)| (before.get(id).copied().unwrap_or(0)..*many).map(|nth| (id.clone(), nth)));
            let new: HashSet<_> = new.collect();
            if (1..=MOST_FALL).contains(&new.len()) {
                page.falls = Some((new, Instant::now()));
            }
        }
        page.known.insert(from.year(), now);
    }

    // ---- what is pressed ----

    pub fn look_at_moods(&mut self, view: View, cx: &mut Context<Self>) {
        self.keep_mood_name(cx);
        self.moods.view = view;
        self.moods.types = Types::Nothing;
        cx.notify();
    }

    // A day, a month or a year on or back. Never past today.
    pub fn step_moods(&mut self, by: i64, cx: &mut Context<Self>) {
        let page = &mut self.moods;
        match page.view {
            View::Today if page.changes.is_some() => {}
            View::Today => {
                let to = days::after(page.day(), by);
                page.day = (to < today()).then_some(to);
            }
            View::Year => {
                let to = page.shown_year() + by as i16;
                page.year = (to < today().year()).then_some(to);
            }
            View::Journal => {
                let to = days::months_after(page.shown_month(), by);
                (page.month, page.open) = ((to < days::first_of(today())).then_some(to), None);
            }
            View::Mine => {}
        }
        cx.notify();
    }

    pub fn can_step_moods(&self) -> bool {
        let page = &self.moods;
        match page.view {
            View::Today => page.day() < today(),
            View::Year => page.shown_year() < today().year(),
            View::Journal => page.shown_month() < days::first_of(today()),
            View::Mine => false,
        }
    }

    pub fn show_mood_day(&mut self, day: Date, cx: &mut Context<Self>) {
        if day <= today() && self.moods.changes.is_none() {
            self.moods.day = Some(day).filter(|day| *day != today());
        }
        cx.notify();
    }

    pub fn show_mood_month(&mut self, month: Date, cx: &mut Context<Self>) {
        (self.moods.month, self.moods.open) = (Some(month), None);
        self.look_at_moods(View::Journal, cx);
    }

    pub fn open_mood_day(&mut self, day: Option<Date>, cx: &mut Context<Self>) {
        self.moods.open = day;
        cx.notify();
    }

    pub fn pick_mood(&mut self, name: &str, cx: &mut Context<Self>) {
        let picked = &mut self.moods.picked;
        match picked.iter().position(|picked| same(picked, name)) {
            Some(nth) => drop(picked.remove(nth)),
            None => picked.push(name.into()),
        }
        cx.notify();
    }

    pub fn type_mood(&mut self, types: Types, cx: &mut Context<Self>) {
        if self.moods.types == Types::Name && types != Types::Name {
            self.keep_mood_name(cx);
        }
        self.moods.types = types;
        cx.notify();
    }

    pub fn drop_in(&mut self, cx: &mut Context<Self>) {
        if self.moods.picked.is_empty() {
            return;
        }
        let day = self.moods.day();
        let note = Some(self.moods.words.read(cx).text().trim().to_owned()).filter(|note| !note.is_empty());
        let moods = self.moods.picked.clone();
        let time = (day == today()).then(time_now);
        let write = match &self.moods.changes {
            Some(was) => Write::Change { id: was.id.clone(), to: Piece::Felt(Felt { moods, note, ..was.is.clone() }) },
            None => Write::New(Piece::Felt(Felt { day, time, moods, note })),
        };
        if self.write(vec![write]) {
            self.stop_changing_felt(cx);
        }
        cx.notify();
    }

    // From Home, with one press.
    pub fn drop_one(&mut self, name: &str, cx: &mut Context<Self>) {
        self.write(vec![Write::New(Piece::Felt(Felt { day: today(), time: Some(time_now()), moods: vec![name.into()], note: None }))]);
        cx.notify();
    }

    pub fn change_felt(&mut self, was: Kept<Felt>, cx: &mut Context<Self>) {
        self.moods.words.update(cx, |words, _| words.start_on(was.is.note.as_deref().unwrap_or_default()));
        self.moods.picked.clone_from(&was.is.moods);
        self.moods.changes = Some(was);
        self.look_at_moods(View::Today, cx);
    }

    pub fn remove_felt(&mut self, cx: &mut Context<Self>) {
        if let Some(was) = &self.moods.changes
            && self.write(vec![Write::Remove { id: was.id.clone() }])
        {
            self.stop_changing_felt(cx);
        }
    }

    // Back to where the words were read, when it was one from before.
    fn stop_changing_felt(&mut self, cx: &mut Context<Self>) {
        self.moods.picked.clear();
        self.moods.types = Types::Nothing;
        self.moods.words.update(cx, |words, _| words.start_on(""));
        if self.moods.changes.take().is_some() {
            self.moods.view = View::Journal;
        }
        cx.notify();
    }

    // ---- the user's own moods ----

    // Nothing for a new one.
    pub fn edit_mood(&mut self, mood: Option<&Kept<Mood>>, cx: &mut Context<Self>) {
        self.keep_mood_name(cx);
        let new = || Mood { name: String::new(), colour: Colour(COLOURS[self.moods.known.len() * 5 % COLOURS.len()]), face: FACES[0].into(), feel: Feel::Good };
        let edit = Edit { id: mood.map(|mood| mood.id.clone()), is: mood.map_or_else(new, |mood| mood.is.clone()), asks: false };
        self.moods.name.update(cx, |name, _| name.start_on(&edit.is.name));
        self.moods.types = if edit.id.is_none() { Types::Name } else { Types::Nothing };
        self.moods.edit = Some(edit);
        cx.notify();
    }

    // Kept as it is changed. A new one waits for its name.
    pub fn say_mood(&mut self, says: impl FnOnce(&mut Mood), cx: &mut Context<Self>) {
        if let Some(edit) = &mut self.moods.edit {
            let was = edit.is.clone();
            says(&mut edit.is);
            if let (Some(id), true) = (edit.id.clone(), was != edit.is) {
                let to = Piece::Mood(edit.is.clone());
                self.write(vec![Write::Change { id, to }]);
            }
        }
        cx.notify();
    }

    pub fn say_feel(&mut self, mood: &Kept<Mood>, feel: Feel, cx: &mut Context<Self>) {
        if let Some(edit) = self.moods.edit.as_mut().filter(|edit| edit.id.as_ref() == Some(&mood.id)) {
            edit.is.feel = feel;
        }
        self.write(vec![Write::Change { id: mood.id.clone(), to: Piece::Mood(Mood { feel, ..mood.is.clone() }) }]);
        cx.notify();
    }

    fn keep_mood_name(&mut self, cx: &mut Context<Self>) {
        if self.moods.types != Types::Name {
            return;
        }
        self.moods.types = Types::Nothing;
        let name = self.moods.name.read(cx).text().trim().to_owned();
        let is_new = self.moods.edit.as_ref().is_some_and(|edit| edit.id.is_none());
        if !name.is_empty() && !is_new {
            self.say_mood(|mood| mood.name = name, cx);
        }
    }

    pub fn add_mood(&mut self, cx: &mut Context<Self>) {
        let name = self.moods.name.read(cx).text().trim().to_owned();
        let Some(edit) = self.moods.edit.as_ref().filter(|edit| edit.id.is_none() && !name.is_empty()) else { return };
        if self.moods_of(today().year()).is_some_and(|all| mood(all, &name).is_some()) {
            return self.say("There is one with that name already");
        }
        if self.write(vec![Write::New(Piece::Mood(Mood { name, ..edit.is.clone() }))]) {
            (self.moods.edit, self.moods.types) = (None, Types::Nothing);
        }
        cx.notify();
    }

    // Asked in its own place first.
    pub fn remove_mood(&mut self, is_sure: bool, cx: &mut Context<Self>) {
        cx.notify();
        let Some(edit) = &mut self.moods.edit else { return };
        if !is_sure {
            edit.asks = !edit.asks;
        } else if let Some(id) = edit.id.clone()
            && self.write(vec![Write::Remove { id }])
        {
            (self.moods.edit, self.moods.types) = (None, Types::Nothing);
        }
    }

    pub fn put_mood_away(&mut self, cx: &mut Context<Self>) {
        self.keep_mood_name(cx);
        self.moods.edit = None;
        cx.notify();
    }

    // ---- keys ----

    pub(super) fn press_in_moods(&mut self, press: &KeyDownEvent, is_small: bool, cx: &mut Context<Self>) -> bool {
        let (key, keys) = (press.keystroke.key.as_str(), press.keystroke.modifiers);
        let is_plain = keys == gpui::Modifiers::default();
        match (self.moods.types, key) {
            (Types::Words, "enter") if keys == gpui::Modifiers::control() || (is_plain && is_small) => self.drop_in(cx),
            (Types::Name, "enter") if is_plain => {
                if self.moods.edit.as_ref().is_some_and(|edit| edit.id.is_none()) {
                    self.add_mood(cx);
                } else {
                    self.keep_mood_name(cx);
                }
            }
            (Types::Nothing, "left" | "right") if is_plain && !is_small => {
                if key == "left" {
                    self.step_moods(-1, cx);
                } else if self.can_step_moods() {
                    self.step_moods(1, cx);
                }
            }
            _ => return false,
        }
        cx.notify();
        true
    }

    pub(super) fn moods_want(&self, cx: &App) -> Option<FocusHandle> {
        match self.moods.types {
            Types::Nothing => None,
            Types::Words => Some(self.moods.words.read(cx).focus.clone()),
            Types::Name => Some(self.moods.name.read(cx).focus.clone()),
        }
    }

    pub(super) fn let_go_in_moods(&mut self, cx: &mut Context<Self>) -> bool {
        cx.notify();
        let page = &mut self.moods;
        if let Some(edit) = page.edit.as_mut().filter(|edit| edit.asks) {
            edit.asks = false;
        } else if page.types == Types::Words {
            page.types = Types::Nothing;
        } else if page.edit.is_some() {
            (page.edit, page.types) = (None, Types::Nothing);
        } else if page.changes.is_some() {
            self.stop_changing_felt(cx);
        } else if page.open.is_some() {
            page.open = None;
        } else {
            return false;
        }
        true
    }
}
