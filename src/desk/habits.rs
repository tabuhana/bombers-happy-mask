// Habits: what is done each day, and the year of it. Bombers keeps them and judges the days. Here is what is pressed, typed and
// shown; how it looks is in screens/habits.rs.

use std::cell::RefCell;
use std::collections::HashMap;

use bombers_shared::Colour;
use bombers_shared::parts::{Aim, Habit, HabitDays, Habits, Kept, Piece, Steps, Write};
use bombers_shared::see::{See, Seen};
use gpui::{FocusHandle, KeyDownEvent};
use jiff::civil::{Date, date};

use super::moods::today;
use super::*;
use crate::days;
use crate::field::Field;
use crate::kit::number;

const LONGEST: [usize; 6] = [60, 9, 30, 9, 9, 4];
const PRESSED: Duration = Duration::from_millis(90);
const ROLLS: Duration = Duration::from_millis(160);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Types {
    Name,
    Amount,
    Unit,
    To,
    By,
    Every,
}

// One that is being made, or changed.
#[derive(Clone, Debug, PartialEq)]
pub struct Making {
    pub id: Option<String>,
    pub colour: Option<Colour>,
    pub is_counted: bool,
    pub is_most: bool,
    // Little by little to another amount.
    pub grows: bool,
    // Whether it should really go.
    pub asks: bool,
}

pub struct HabitPage {
    pub year: Option<i16>,
    // How many weeks the year is slid back, where there isn't room for all of it.
    pub slid: f32,
    pub make: Option<Making>,
    fields: [Entity<Field>; 6],
    pub types: Option<Types>,
    // The square under the mouse: of which habit, none for all of them.
    pub on: Option<(Option<String>, Date)>,
    // What was said and isn't back yet, so a quick second press counts on from there.
    said: HashMap<String, (Option<f64>, u32)>,
    pressed: Option<(String, bool, Instant)>,
    rolled: Option<(String, bool, Instant)>,
    // Since the year that is shown came.
    pub came: Instant,
    // Where the squares of each were drawn, in which pane.
    pub spots: Rc<RefCell<HashMap<(u32, Option<String>), Rect>>>,
}

// The year before is there too, for the last weeks of it.
fn around(year: i16) -> See {
    See::Habits { from: date(year - 1, 1, 1), to: date(year, 12, 31) }
}

pub fn is_counted(habit: &HabitDays, day: Date) -> bool {
    habit.habit.is.unit.is_some() || aim_on(habit, day).is_some_and(|aim| aim.is.is_most || aim.is.amount != 1.0 || aim.is.steps.is_some())
}

pub fn aim_on(habit: &HabitDays, day: Date) -> Option<&Kept<Aim>> {
    habit.aims.iter().rev().find(|aim| aim.is.from <= day)
}

// How much there should be on that day, as Bombers judges it.
pub fn amount_on(aim: &Aim, day: Date) -> f64 {
    let Some(steps) = &aim.steps else { return aim.amount };
    let far = (days::between(aim.from, day).max(0) / i64::from(steps.every.max(1))) as f64 * steps.by;
    if steps.to < aim.amount { (aim.amount - far).max(steps.to) } else { (aim.amount + far).min(steps.to) }
}

// `8 glasses`, `at most 2 cups`, `31 reps, up to 40`.
pub fn aim_is(habit: &HabitDays, day: Date) -> Option<String> {
    let aim = &aim_on(habit, day)?.is;
    let unit = habit.habit.is.unit.as_ref().map(|unit| format!(" {unit}")).unwrap_or_default();
    let amount = amount_on(aim, day);
    let most = if aim.is_most { "at most " } else { "" };
    let way = aim.steps.as_ref().filter(|steps| steps.to != amount).map(|steps| {
        let way = if steps.to < amount { "down to" } else { "up to" };
        format!(", {way} {}", number(steps.to))
    });
    Some(format!("{most}{}{unit}{}", number(amount), way.unwrap_or_default()))
}

impl HabitPage {
    pub(super) fn new(cx: &mut Context<Desk>) -> HabitPage {
        let fields = LONGEST.map(|longest| cx.new(|cx| Field::new(longest, cx)));
        for field in &fields {
            cx.observe(field, |_, _, cx| cx.notify()).detach();
        }
        HabitPage {
            year: None,
            slid: 0.0,
            make: None,
            fields,
            types: None,
            on: None,
            said: HashMap::new(),
            pressed: None,
            rolled: None,
            came: Instant::now(),
            spots: Rc::default(),
        }
    }

    pub fn field(&self, of: Types) -> &Entity<Field> {
        &self.fields[of as usize]
    }

    pub fn shown_year(&self) -> i16 {
        self.year.unwrap_or_else(|| today().year())
    }

    fn typed(&self, of: Types, cx: &App) -> String {
        self.field(of).read(cx).text().trim().to_owned()
    }

    fn typed_number(&self, of: Types, cx: &App) -> Option<f64> {
        self.typed(of, cx).replace(',', ".").parse().ok().filter(|is: &f64| is.is_finite() && *is >= 0.0)
    }

    // How small a pressed key is.
    pub fn pressed(&self, habit: &str, is_more: bool) -> f32 {
        let is = self.pressed.as_ref().is_some_and(|(id, more, since)| id == habit && *more == is_more && since.elapsed() < PRESSED);
        if is { 0.94 } else { 1.0 }
    }

    // How far a count still has to roll, from below when it went up.
    pub fn rolls(&self, habit: &str) -> f32 {
        let Some((_, is_more, since)) = self.rolled.as_ref().filter(|(id, ..)| id == habit) else { return 0.0 };
        let left = 1.0 - ease(share(*since, ROLLS));
        if *is_more { left } else { -left }
    }

    pub(super) fn is_moving(&self) -> bool {
        self.pressed.as_ref().is_some_and(|(.., since)| since.elapsed() < PRESSED)
            || self.rolled.as_ref().is_some_and(|(.., since)| since.elapsed() < ROLLS)
            || self.came.elapsed() < COMES
    }
}

pub const COMES: Duration = Duration::from_millis(520);

impl Desk {
    pub(super) fn habits_see(&self, is_whole: bool) -> Vec<See> {
        let now = today().year();
        let mut years = vec![now];
        if is_whole {
            // The ones beside it too, so they are there at once.
            let shown = self.habits.shown_year();
            years.extend([shown, shown - 1, (shown + 1).min(now)]);
            years.sort_unstable();
            years.dedup();
        }
        years.into_iter().map(around).collect()
    }

    pub fn habits_of(&self, year: i16) -> Option<&Habits> {
        match self.brain.seen(&around(year))? {
            Seen::Habits(habits) => Some(habits),
            _ => None,
        }
    }

    // What was done of it today, also when that isn't back yet.
    pub fn done_today(&self, habit: &HabitDays) -> Option<f64> {
        let now = today();
        match self.habits.said.get(&habit.habit.id) {
            Some((count, _)) => *count,
            None => habit.days.iter().rev().find(|day| day.day == now).map(|day| day.count),
        }
    }

    pub fn is_met_today(&self, habit: &HabitDays) -> bool {
        let now = today();
        let Some(count) = self.done_today(habit) else { return false };
        aim_on(habit, now).map_or(count > 0.0, |aim| {
            let amount = amount_on(&aim.is, now);
            if aim.is.is_most { count <= amount } else { count >= amount }
        })
    }

    // ---- what is pressed ----

    fn say_done(&mut self, habit: &str, count: Option<f64>, cx: &mut Context<Self>) {
        let id = habit.to_owned();
        let nth = self.habits.said.get(&id).map_or(0, |(_, nth)| nth + 1);
        self.habits.said.insert(id.clone(), (count, nth));
        let write = Write::Tick { habit: id.clone(), day: today(), count };
        self.write_then(
            vec![write],
            move |desk, _, cx| {
                // By now it is among what is seen, unless another press came after it.
                if desk.habits.said.get(&id).is_some_and(|(_, last)| *last == nth) {
                    desk.habits.said.remove(&id);
                }
                cx.notify();
            },
            cx,
        );
        cx.notify();
    }

    pub fn tick_habit(&mut self, habit: &HabitDays, cx: &mut Context<Self>) {
        let is_done = self.done_today(habit).is_some_and(|count| count > 0.0);
        self.say_done(&habit.habit.id, (!is_done).then_some(1.0), cx);
    }

    // One more, or one less. Of something to do less of, none at all can be said too.
    pub fn count_habit(&mut self, habit: &HabitDays, is_more: bool, cx: &mut Context<Self>) {
        let id = &habit.habit.id;
        let is_most = aim_on(habit, today()).is_some_and(|aim| aim.is.is_most);
        let now = self.done_today(habit);
        let to = match now {
            _ if is_more => Some(now.unwrap_or(0.0) + 1.0),
            Some(count) if count > 1.0 => Some(count - 1.0),
            Some(count) if count > 0.0 => is_most.then_some(0.0),
            Some(_) => None,
            None => is_most.then_some(0.0),
        };
        self.habits.pressed = Some((id.clone(), is_more, Instant::now()));
        if to != now {
            self.habits.rolled = Some((id.clone(), is_more, Instant::now()));
            self.say_done(&id.clone(), to, cx);
        }
        cx.notify();
    }

    pub fn step_habits(&mut self, by: i16, cx: &mut Context<Self>) {
        let (to, now) = (self.habits.shown_year() + by, today().year());
        if to <= now {
            (self.habits.year, self.habits.came, self.habits.on, self.habits.slid) = ((to < now).then_some(to), Instant::now(), None, 0.0);
        }
        cx.notify();
    }

    pub fn slide_habits(&mut self, weeks: f32, most: f32, cx: &mut Context<Self>) {
        self.habits.slid = (self.habits.slid + weeks).clamp(0.0, most);
        cx.notify();
    }

    pub fn point_at_habit(&mut self, on: Option<(Option<String>, Date)>, cx: &mut Context<Self>) {
        if self.habits.on != on {
            self.habits.on = on;
            cx.notify();
        }
    }

    // ---- making one ----

    pub fn make_habit(&mut self, habit: Option<&HabitDays>, cx: &mut Context<Self>) {
        let now = today();
        let aim = habit.and_then(|habit| aim_on(habit, now)).map(|aim| &aim.is);
        let steps = aim.and_then(|aim| aim.steps.as_ref());
        let make = Making {
            id: habit.map(|habit| habit.habit.id.clone()),
            colour: habit.and_then(|habit| habit.habit.is.colour),
            is_counted: habit.is_some_and(|habit| is_counted(habit, now)),
            is_most: aim.is_some_and(|aim| aim.is_most),
            grows: steps.is_some(),
            asks: false,
        };
        let said = [
            habit.map(|habit| habit.habit.is.name.clone()).unwrap_or_default(),
            aim.map(|aim| number(amount_on(aim, now))).unwrap_or_default(),
            habit.and_then(|habit| habit.habit.is.unit.clone()).unwrap_or_default(),
            steps.map(|steps| number(steps.to)).unwrap_or_default(),
            steps.map_or_else(|| "1".into(), |steps| number(steps.by)),
            steps.map_or_else(|| "7".into(), |steps| steps.every.to_string()),
        ];
        for (field, said) in self.habits.fields.iter().zip(said) {
            field.update(cx, |field, _| field.start_on(&said));
        }
        self.habits.types = make.id.is_none().then_some(Types::Name);
        self.habits.make = Some(make);
        cx.notify();
    }

    // From Home, where there is no room for it.
    pub fn open_habits_to_make(&mut self, cx: &mut Context<Self>) {
        self.show_part(Screen::Habits, None, cx);
        self.make_habit(None, cx);
    }

    pub fn say_habit(&mut self, says: impl FnOnce(&mut Making), cx: &mut Context<Self>) {
        if let Some(make) = &mut self.habits.make {
            says(make);
        }
        cx.notify();
    }

    pub fn type_habit(&mut self, types: Types, cx: &mut Context<Self>) {
        self.habits.types = Some(types);
        cx.notify();
    }

    pub fn stop_making_habit(&mut self, cx: &mut Context<Self>) {
        (self.habits.make, self.habits.types) = (None, None);
        cx.notify();
    }

    // All that was typed for it, once there is enough.
    pub fn habit_made(&self, cx: &App) -> Option<(Habit, Option<Aim>)> {
        let page = &self.habits;
        let make = page.make.as_ref()?;
        let name = Some(page.typed(Types::Name, cx)).filter(|name| !name.is_empty())?;
        if !make.is_counted {
            return Some((Habit { name, colour: make.colour, unit: None }, None));
        }
        let steps = || {
            Some(Steps {
                to: page.typed_number(Types::To, cx)?,
                by: page.typed_number(Types::By, cx).filter(|by| *by > 0.0)?,
                every: page.typed(Types::Every, cx).parse().ok().filter(|every| *every > 0)?,
            })
        };
        let steps = if make.grows { Some(steps()?) } else { None };
        let amount = page.typed_number(Types::Amount, cx).filter(|amount| make.is_most || *amount > 0.0)?;
        let unit = Some(page.typed(Types::Unit, cx)).filter(|unit| !unit.is_empty());
        let aim = Aim { habit: make.id.clone().unwrap_or_else(|| "#0".into()), from: today(), amount, is_most: make.is_most, steps };
        Some((Habit { name, colour: make.colour, unit }, Some(aim)))
    }

    pub fn keep_habit(&mut self, cx: &mut Context<Self>) {
        let Some((habit, aim)) = self.habit_made(cx) else { return };
        let now = today();
        let known = self.habits_of(now.year()).map(|all| &all.habits[..]).unwrap_or_default();
        let id = self.habits.make.as_ref().and_then(|make| make.id.clone());
        if known.iter().any(|other| Some(&other.habit.id) != id.as_ref() && moods::same(&other.habit.is.name, &habit.name)) {
            return self.say("There is one with that name already");
        }
        let writes = match &id {
            None => [Some(Write::New(Piece::Habit(habit))), aim.map(|aim| Write::New(Piece::Aim(aim)))].into_iter().flatten().collect(),
            Some(id) => {
                let Some(was) = known.iter().find(|known| known.habit.id == *id) else { return self.stop_making_habit(cx) };
                let old = aim_on(was, now);
                // One that is ticked from now on has nothing left to count up to.
                let aim = aim.or_else(|| old.map(|_| Aim { habit: id.clone(), from: now, amount: 1.0, is_most: false, steps: None }));
                let is_same = |old: &Aim, new: &Aim| (amount_on(old, now), old.is_most, &old.steps) == (new.amount, new.is_most, &new.steps);
                let mut writes = Vec::new();
                if was.habit.is != habit {
                    writes.push(Write::Change { id: id.clone(), to: Piece::Habit(habit) });
                }
                // The days before are still judged by what was aimed at then.
                match (old, aim) {
                    (Some(old), Some(aim)) if is_same(&old.is, &aim) => {}
                    (Some(old), Some(aim)) if old.is.from == now => writes.push(Write::Change { id: old.id.clone(), to: Piece::Aim(aim) }),
                    (_, Some(aim)) => writes.push(Write::New(Piece::Aim(aim))),
                    (_, None) => {}
                }
                writes
            }
        };
        if writes.is_empty() || self.write(writes) {
            self.stop_making_habit(cx);
        }
        cx.notify();
    }

    // Asked in its own place first.
    pub fn remove_habit(&mut self, is_sure: bool, cx: &mut Context<Self>) {
        cx.notify();
        let Some(make) = &mut self.habits.make else { return };
        if !is_sure {
            make.asks = !make.asks;
        } else if let Some(id) = make.id.clone()
            && self.write(vec![Write::Remove { id }])
        {
            self.stop_making_habit(cx);
        }
    }

    // ---- keys ----

    pub(super) fn press_in_habits(&mut self, press: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        let (key, keys) = (press.keystroke.key.as_str(), press.keystroke.modifiers);
        if keys.control || keys.alt || keys.platform {
            return false;
        }
        match (self.habits.types, key) {
            (Some(_), "enter") => self.keep_habit(cx),
            (Some(types), "tab") => {
                let make = self.habits.make.as_ref();
                let all: &[Types] = match make {
                    Some(Making { is_counted: true, grows: true, .. }) => &[Types::Name, Types::Amount, Types::Unit, Types::To, Types::By, Types::Every],
                    Some(Making { is_counted: true, .. }) => &[Types::Name, Types::Amount, Types::Unit],
                    _ => &[Types::Name],
                };
                let nth = all.iter().position(|one| *one == types).unwrap_or(0);
                let by = if keys.shift { all.len() - 1 } else { 1 };
                self.habits.types = Some(all[(nth + by) % all.len()]);
            }
            (None, "left") => self.step_habits(-1, cx),
            (None, "right") => self.step_habits(1, cx),
            _ => return false,
        }
        cx.notify();
        true
    }

    pub(super) fn habits_want(&self, cx: &App) -> Option<FocusHandle> {
        self.habits.types.map(|types| self.habits.field(types).read(cx).focus.clone())
    }

    pub(super) fn let_go_in_habits(&mut self, cx: &mut Context<Self>) -> bool {
        match &mut self.habits.make {
            Some(make) if make.asks => make.asks = false,
            Some(_) => self.stop_making_habit(cx),
            None => return false,
        }
        cx.notify();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_aim_goes_on_little_by_little() {
        let steps = |to| Some(Steps { to, by: 1.0, every: 2 });
        let aim = |amount, to| Aim { habit: String::new(), from: date(2026, 1, 1), amount, is_most: false, steps: steps(to) };
        let on = |aim: &Aim, day| amount_on(aim, date(2026, 1, day));
        assert_eq!([on(&aim(5.0, 3.0), 1), on(&aim(5.0, 3.0), 3), on(&aim(5.0, 3.0), 30)], [5.0, 4.0, 3.0]);
        assert_eq!([on(&aim(5.0, 7.0), 2), on(&aim(5.0, 7.0), 4), on(&aim(5.0, 7.0), 30)], [5.0, 6.0, 7.0]);
    }

    #[test]
    fn an_aim_is_said_in_a_few_words() {
        let day = date(2026, 1, 3);
        let habit = |unit: &str, is_most, steps| HabitDays {
            habit: Kept { id: "1".into(), is: Habit { name: "One".into(), colour: None, unit: Some(unit.into()) } },
            aims: vec![Kept { id: "2".into(), is: Aim { habit: "1".into(), from: day, amount: 2.5, is_most, steps } }],
            days: Vec::new(),
            streak: 0,
            best_streak: 0,
            kept: 0,
        };
        assert_eq!(aim_is(&habit("cups", true, None), day).unwrap(), "at most 2.5 cups");
        assert_eq!(aim_is(&habit("reps", false, Some(Steps { to: 40.0, by: 1.0, every: 1 })), day).unwrap(), "2.5 reps, up to 40");
        assert_eq!(aim_is(&habit("reps", false, None), days::after(day, -1)), None);
    }
}
