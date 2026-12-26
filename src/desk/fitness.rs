// Food and workouts: what is eaten and planned for each meal, and the routine of the day set by set. Bombers keeps all of it. Here is
// what is pressed, typed and shown; how it looks is in screens/fitness.rs.

use bombers_shared::parts::{Amounts, Eaten, Exercise, Food, FoodGoal, FoodKind, Heavy, Kept, Lifted, Meal, Piece, Planned, Unit, Weekday, Weight, Workouts, Write};
use bombers_shared::see::{See, Seen};
use gpui::{FocusHandle, KeyDownEvent};
use jiff::Zoned;
use jiff::civil::Date;

use super::money::big_first;
use super::moods::{same, today};
use super::*;
use crate::days;
use crate::field::Field;
use crate::kit::{Follows, number};
use crate::region::region;

const FIELDS: usize = 12;
const LONGEST: usize = 80;
const MOST_FOUND: usize = 5;
// How far back the user's weight and the heaviest sets go.
pub const TWELVE_WEEKS: i64 = 84;
pub const MEALS: [(Meal, &str); 4] = [(Meal::Breakfast, "Breakfast"), (Meal::Lunch, "Lunch"), (Meal::Dinner, "Dinner"), (Meal::Snack, "Snack")];
pub const WEEKDAYS: [Weekday; 7] =
    [Weekday::Monday, Weekday::Tuesday, Weekday::Wednesday, Weekday::Thursday, Weekday::Friday, Weekday::Saturday, Weekday::Sunday];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Food,
    Workouts,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Types {
    // The line that takes what was eaten, or a set.
    Add,
    Name,
    // What one serving is.
    Serving,
    Servings,
    Calories,
    Protein,
    Carbs,
    Fat,
    Routine,
    Sets,
    Reps,
    Weight,
}

const AMOUNTS: [Types; 4] = [Types::Calories, Types::Protein, Types::Carbs, Types::Fat];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    Eaten,
    Planned,
    Kind,
    Goal,
    Exercise,
    Set,
    Weight,
}

impl What {
    // What is typed for it, in turn.
    pub fn fields(self) -> &'static [Types] {
        match self {
            What::Eaten => &[Types::Name, Types::Servings, Types::Calories, Types::Protein, Types::Carbs, Types::Fat],
            What::Planned => &[Types::Name],
            What::Kind => &[Types::Name, Types::Serving, Types::Calories, Types::Protein, Types::Carbs, Types::Fat],
            What::Goal => &AMOUNTS,
            What::Exercise => &[Types::Name, Types::Routine, Types::Sets, Types::Reps, Types::Weight],
            What::Set => &[Types::Reps, Types::Weight],
            What::Weight => &[Types::Weight],
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Form {
    pub what: What,
    pub id: Option<String>,
    pub day: Date,
    pub meal: Meal,
    pub on: Option<Weekday>,
    // The exercise a set is of.
    pub of: String,
    // How much there was of it. More servings of the same are more of everything.
    was: Option<(f64, Amounts)>,
    // How heavy it was, as it was typed then.
    heavy: Option<Heavy>,
    pub asks: bool,
}

// What the line can become.
#[derive(Clone, Debug, PartialEq)]
pub enum Offer {
    Kept { food: FoodKind, servings: f64 },
    // Only this once.
    Once { name: String, calories: f64 },
    // One to fill in.
    New(String),
    Plan(String),
}

pub struct FitnessPage {
    // Its three columns. A narrow one is all in the middle one.
    pub follows: [Follows; 3],
    pub side: Side,
    // Nothing is today, also after midnight.
    day: Option<Date>,
    // For the line. Nothing is the one it is time for.
    meal: Option<Meal>,
    pub plans: bool,
    fields: [Entity<Field>; FIELDS],
    pub types: Option<Types>,
    pub form: Option<Form>,
    pub nth: usize,
    // The day before stays until the next one is there.
    last: (Option<Food>, Option<Workouts>),
}

pub fn weekday(day: Date) -> Weekday {
    WEEKDAYS[day.weekday().to_monday_zero_offset() as usize]
}

fn see_food(day: Date) -> See {
    See::Food { from: days::after(day, -6), to: day }
}

fn see_workouts(day: Date) -> See {
    let week = days::week_of(day);
    See::Workouts { from: days::after(week, -TWELVE_WEEKS), to: days::after(week, 6) }
}

fn meal_at(now: jiff::civil::Time) -> Meal {
    match (now.hour(), now.minute()) {
        (4..=9, _) | (10, 0..=29) => Meal::Breakfast,
        (10..=13, _) | (14, 0..=29) => Meal::Lunch,
        (17..=21, _) => Meal::Dinner,
        _ => Meal::Snack,
    }
}

pub fn times(amounts: Amounts, much: f64) -> Amounts {
    Amounts { calories: amounts.calories * much, protein: amounts.protein * much, carbs: amounts.carbs * much, fat: amounts.fat * much }
}

pub fn added_up<'a>(all: impl IntoIterator<Item = &'a Amounts>) -> Amounts {
    all.into_iter().fold(Amounts::default(), |sum, one| Amounts {
        calories: sum.calories + one.calories,
        protein: sum.protein + one.protein,
        carbs: sum.carbs + one.carbs,
        fat: sum.fat + one.fat,
    })
}

fn read(said: &str) -> Option<f64> {
    let is: f64 = said.trim().replace(',', ".").parse().ok()?;
    (is.is_finite() && (0.0..1_000_000.0).contains(&is)).then_some(is)
}

// `40g`, `40 g` or `1.5`: how much, and of what.
fn much(word: &str) -> Option<(f64, String)> {
    let digits = word.find(|letter: char| !letter.is_ascii_digit() && !matches!(letter, '.' | ',')).unwrap_or(word.len());
    let unit = word[digits..].trim().to_lowercase();
    Some((read(&word[..digits])?, unit))
}

const UNITS: [&str; 7] = ["g", "ml", "kg", "l", "oz", "kcal", "cal"];

// A line apart: what it names, and how much of it when that is said before or after it.
fn apart(line: &str) -> (String, Option<(f64, String)>) {
    let mut words: Vec<&str> = line.split_whitespace().filter(|word| !matches!(*word, "x" | "×")).collect();
    let mut unit = String::new();
    if words.len() > 2 && words.last().is_some_and(|word| UNITS.contains(&word.to_lowercase().as_str())) {
        unit = words.pop().unwrap_or_default().to_lowercase();
    }
    let is_much = |word: &str| much(word).filter(|(_, of)| of.is_empty() || UNITS.contains(&of.as_str()));
    let is_said = |(size, of): (f64, String)| (size, if of.is_empty() { unit.clone() } else { of });
    if words.len() > 1 {
        if let Some(size) = words.last().and_then(|word| is_much(word)) {
            words.pop();
            return (words.join(" "), Some(is_said(size)));
        }
        if let Some(size) = is_much(words[0]) {
            words.remove(0);
            // `2 eggs`, and `40 g oats`.
            if words.len() > 1 && size.1.is_empty() && UNITS.contains(&words[0].to_lowercase().as_str()) {
                let unit = words.remove(0).to_lowercase();
                return (words.join(" "), Some((size.0, unit)));
            }
            return (words.join(" "), Some(is_said(size)));
        }
    }
    (words.join(" "), None)
}

// How many servings that is: 60 g of what comes in 40 g is one and a half.
fn servings_of(food: &FoodKind, size: Option<&(f64, String)>) -> Option<f64> {
    let Some((size, unit)) = size else { return Some(1.0) };
    if unit.is_empty() {
        return Some(*size).filter(|size| *size > 0.0);
    }
    if unit.ends_with("cal") {
        return (food.amounts.calories > 0.0).then(|| size / food.amounts.calories);
    }
    let (one, of) = much(&food.serving.replace(' ', ""))?;
    let size = match (unit.as_str(), of.as_str()) {
        (unit, of) if unit == of => *size,
        ("kg", "g") | ("l", "ml") => size * 1000.0,
        _ => return None,
    };
    (one > 0.0 && size > 0.0).then(|| size / one)
}

// Those that begin with it first, then those with a word that does.
fn found<'a>(words: &str, foods: impl Iterator<Item = &'a FoodKind>) -> Vec<&'a FoodKind> {
    let words = words.to_lowercase();
    let rank = |food: &FoodKind| {
        let name = food.name.to_lowercase();
        match () {
            () if words.is_empty() => None,
            () if name == words || same(&name, &words) => Some(0),
            () if name.starts_with(&words) => Some(1),
            () if name.split_whitespace().any(|part| part.starts_with(&words)) => Some(2),
            () if name.contains(&words) => Some(3),
            // `eggs` finds the egg.
            () if name.len() > 2 && words.trim_end_matches('s') == name => Some(4),
            () => None,
        }
    };
    let mut all: Vec<_> = foods.filter_map(|food| Some((rank(food)?, food))).collect();
    all.sort_by_key(|(rank, _)| *rank);
    all.into_iter().map(|(_, food)| food).take(MOST_FOUND).collect()
}

fn offers(line: &str, plans: bool, foods: &[Kept<FoodKind>]) -> Vec<Offer> {
    let line = line.trim();
    if line.is_empty() {
        return Vec::new();
    }
    if plans {
        return vec![Offer::Plan(big_first(line))];
    }
    let (name, size) = apart(line);
    let all = || foods.iter().map(|food| &food.is);
    // `7 up` can also be all of a name.
    let whole = found(line, all());
    let kept: Vec<Offer> = if whole.is_empty() {
        found(&name, all()).into_iter().filter_map(|food| Some(Offer::Kept { servings: servings_of(food, size.as_ref())?, food: food.clone() })).collect()
    } else {
        whole.into_iter().map(|food| Offer::Kept { food: food.clone(), servings: 1.0 }).collect()
    };
    let is_known = all().any(|food| same(&food.name, &name));
    let name = big_first(&name);
    let once = size.filter(|(size, unit)| !is_known && (unit.ends_with("cal") || (unit.is_empty() && *size >= 20.0))).map(|(calories, _)| Offer::Once { name: name.clone(), calories });
    kept.into_iter().chain(once).chain((!is_known && !name.is_empty()).then_some(Offer::New(name))).collect()
}

// What a line says that was lifted.
#[derive(Clone, Debug, PartialEq)]
pub enum Said {
    Sets { name: String, sets: u32, reps: u32, weight: Option<Heavy> },
    Weight(Heavy),
}

// `squat 5 80kg`, `squat 3x5 80`, `squat 82.5kg`, `squat`, or `weight 78.4`. What isn't said is as it was planned.
fn said(line: &str, plan: &[Kept<Exercise>], known: &[&str], unit: Unit) -> Option<Said> {
    // A number, and what it is in when that is said right behind it.
    let bare = |word: &str| -> Option<(f64, Option<Unit>)> {
        let word = word.trim_start_matches('@').to_lowercase();
        let end = word.find(char::is_alphabetic).unwrap_or(word.len());
        let unit = if end < word.len() { Some(Unit::read(&word[end..])?) } else { None };
        Some((read(&word[..end])?, unit))
    };
    let two = |word: &str| -> Option<(u32, u32)> {
        let (sets, reps) = word.split_once(['x', 'X', '×'])?;
        Some((sets.parse().ok()?, reps.parse().ok()?)).filter(|(sets, reps)| (1..=20).contains(sets) && (1..=1000).contains(reps))
    };
    let words: Vec<&str> = line.split_whitespace().collect();
    let at = words.iter().position(|word| two(word).is_some() || bare(word).is_some()).unwrap_or(words.len());
    let (name, rest) = (words[..at].join(" "), &words[at..]);
    if matches!(name.to_lowercase().as_str(), "" | "weight" | "my weight" | "i weigh") {
        let (much, said) = rest.first().and_then(|word| bare(word))?;
        let is_all = rest[1..].iter().all(|word| Unit::read(word).is_some());
        let unit = said.or_else(|| rest.get(1).and_then(|word| Unit::read(word))).unwrap_or(unit);
        return (is_all && much > 0.0).then_some(Said::Weight(Heavy { much, unit }));
    }
    let (mut sets, mut reps, mut weight) = (1, None, None);
    for (nth, word) in rest.iter().enumerate() {
        if Unit::read(word).is_some() || matches!(*word, "x" | "×") {
            continue;
        }
        if let Some((many, each)) = two(word) {
            (sets, reps) = (many, Some(each));
            continue;
        }
        let (number, said) = bare(word)?;
        let said = said.or_else(|| rest.get(nth + 1).and_then(|next| Unit::read(next)));
        let is_weight = said.is_some() || reps.is_some();
        if is_weight && weight.is_none() {
            weight = Some(Heavy { much: number, unit: said.unwrap_or(unit) });
        } else if reps.is_none() && number.fract() == 0.0 && (1.0..=1000.0).contains(&number) {
            reps = Some(number as u32);
        } else {
            return None;
        }
    }
    let begins = |other: &str| other.to_lowercase().starts_with(&name.to_lowercase());
    let planned = plan.iter().find(|one| same(&one.is.name, &name)).or_else(|| plan.iter().find(|one| begins(&one.is.name)));
    let known = known.iter().find(|one| same(one, &name)).or_else(|| known.iter().find(|one| begins(one)));
    let full = planned.map(|one| one.is.name.clone()).or_else(|| known.map(|one| (*one).to_owned())).unwrap_or_else(|| big_first(&name));
    let reps = reps.or(planned.map(|one| one.is.reps))?;
    let weight = weight.or(planned.and_then(|one| one.is.weight)).filter(|weight| weight.much > 0.0);
    Some(Said::Sets { name: full, sets, reps, weight })
}

// As it is in a box to type in.
fn typed_weight(heavy: Option<Heavy>) -> String {
    heavy.map(|heavy| number(region().heavy(heavy))).unwrap_or_default()
}

// `5`, `8-10` or `8–10`.
fn read_reps(said: &str) -> Option<(u32, Option<u32>)> {
    let mut parts = said.split(['-', '–']).map(|part| part.trim().parse::<u32>().ok().filter(|reps| (1..=1000).contains(reps)));
    let from = parts.next()??;
    match (parts.next(), parts.next()) {
        (None, _) => Some((from, None)),
        (Some(to), None) => Some((from, to.filter(|to| *to > from))).filter(|_| to.is_some_and(|to| to >= from)),
        _ => None,
    }
}

pub fn reps_said(one: &Exercise) -> String {
    one.reps_to.map_or_else(|| one.reps.to_string(), |to| format!("{}–{to}", one.reps))
}

// A day of the plan, with how much of it was done.
pub struct DayOfPlan {
    pub name: String,
    pub exercises: usize,
    pub sets: u32,
    pub done: u32,
}

pub fn sets_of<'a>(all: &'a Workouts, day: Date, name: &'a str) -> impl Iterator<Item = &'a Kept<Lifted>> {
    all.lifted.iter().filter(move |one| one.is.day == day && same(&one.is.name, name))
}

pub fn on_day(all: &Workouts, day: Date) -> Option<DayOfPlan> {
    let of: Vec<&Exercise> = all.plan.iter().map(|one| &one.is).filter(|one| one.on == Some(weekday(day))).collect();
    let first = of.first()?;
    let mut names: Vec<&str> = Vec::new();
    for routine in of.iter().filter_map(|one| one.routine.as_deref()) {
        if !names.iter().any(|name| same(name, routine)) {
            names.push(routine);
        }
    }
    let name = if names.is_empty() { first.name.clone() } else { names.join(" and ") };
    let done = of.iter().map(|one| (sets_of(all, day, &one.name).count() as u32).min(one.sets)).sum();
    Some(DayOfPlan { name, exercises: of.len(), sets: of.iter().map(|one| one.sets).sum(), done })
}

impl FitnessPage {
    pub(super) fn new(cx: &mut Context<Desk>) -> FitnessPage {
        let fields = std::array::from_fn(|_| cx.new(|cx| Field::new(LONGEST, cx)));
        for field in &fields {
            cx.observe(field, |_, _, cx| cx.notify()).detach();
        }
        FitnessPage { side: Side::Food, day: None, meal: None, plans: false, fields, types: None, form: None, follows: Default::default(), nth: 0, last: (None, None) }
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

    pub fn shown_day(&self) -> Date {
        self.day.unwrap_or_else(today)
    }

    pub fn meal(&self) -> Meal {
        self.meal.unwrap_or_else(|| meal_at(Zoned::now().time()))
    }

    // Nothing is eaten on a day that is still to come.
    pub fn is_planning(&self) -> bool {
        self.plans || self.shown_day() > today()
    }
}

impl Desk {
    pub(super) fn fitness_see(&self, is_whole: bool) -> Vec<See> {
        let mut sees = vec![see_food(today()), see_workouts(today())];
        if is_whole {
            let shown = self.fitness.shown_day();
            sees.extend([see_food(shown), see_workouts(shown)]);
        }
        sees
    }

    pub fn food_on(&self, day: Date) -> Option<&Food> {
        match self.brain.seen(&see_food(day))? {
            Seen::Food(food) => Some(food),
            _ => None,
        }
    }

    pub fn workouts_on(&self, day: Date) -> Option<&Workouts> {
        match self.brain.seen(&see_workouts(day))? {
            Seen::Workouts(all) => Some(all),
            _ => None,
        }
    }

    pub fn food_shown(&self) -> Option<&Food> {
        self.food_on(self.fitness.shown_day()).or(self.fitness.last.0.as_ref())
    }

    pub fn workouts_shown(&self) -> Option<&Workouts> {
        self.workouts_on(self.fitness.shown_day()).or(self.fitness.last.1.as_ref())
    }

    pub fn show_fitness(&mut self, side: Side, cx: &mut Context<Self>) {
        self.fitness.side = side;
        if !self.is_part_in_use(Screen::Fitness) {
            self.show_part(Screen::Fitness, None, cx);
        }
        cx.notify();
    }

    pub fn turn_fitness(&mut self, side: Side, cx: &mut Context<Self>) {
        if self.fitness.side != side {
            self.fitness.side = side;
            self.clear_fitness_line(cx);
            self.close_fitness_form(cx);
        }
        cx.notify();
    }

    pub fn show_day_of_fitness(&mut self, day: Date, cx: &mut Context<Self>) {
        self.fitness.last = (self.food_shown().cloned(), self.workouts_shown().cloned());
        self.fitness.day = (day != today()).then_some(day);
        self.close_fitness_form(cx);
    }

    // ---- the line ----

    pub fn type_in_fitness(&mut self, types: Types, cx: &mut Context<Self>) {
        self.fitness.types = Some(types);
        if types == Types::Add {
            self.fitness.form = None;
        }
        cx.notify();
    }

    pub fn add_to_meal(&mut self, meal: Meal, cx: &mut Context<Self>) {
        self.fitness.meal = Some(meal);
        self.type_in_fitness(Types::Add, cx);
    }

    pub fn plan_or_eat(&mut self, plans: bool, cx: &mut Context<Self>) {
        (self.fitness.plans, self.fitness.nth) = (plans, 0);
        cx.notify();
    }

    pub fn offers(&self, cx: &App) -> Vec<Offer> {
        let Some(food) = self.food_shown() else { return Vec::new() };
        offers(&self.fitness.typed(Types::Add, cx), self.fitness.is_planning(), &food.kinds)
    }

    pub fn take_offer(&mut self, offer: Offer, cx: &mut Context<Self>) {
        let (day, meal) = (self.fitness.shown_day(), self.fitness.meal());
        let eaten = |food: String, servings: f64, amounts: Amounts| Piece::Eaten(Eaten { day, meal, food, servings, amounts });
        let piece = match offer {
            Offer::Kept { food, servings } => eaten(food.name, servings, times(food.amounts, servings)),
            Offer::Once { name, calories } => eaten(name, 1.0, Amounts { calories, ..Amounts::default() }),
            Offer::Plan(what) => Piece::Planned(Planned { day, meal, what }),
            Offer::New(name) => {
                self.clear_fitness_line(cx);
                self.new_fitness_form(What::Kind, cx);
                self.fitness.start_on(Types::Name, &name, cx);
                self.fitness.types = Some(Types::Serving);
                return cx.notify();
            }
        };
        if self.write(vec![Write::New(piece)]) {
            self.clear_fitness_line(cx);
        }
        cx.notify();
    }

    // One serving of a food that is kept.
    pub fn eat(&mut self, food: &FoodKind, cx: &mut Context<Self>) {
        let offer = if self.fitness.is_planning() { Offer::Plan(food.name.clone()) } else { Offer::Kept { food: food.clone(), servings: 1.0 } };
        self.take_offer(offer, cx);
    }

    // What was planned is eaten. What there is in it is known when the food is kept.
    pub fn eat_planned(&mut self, one: &Kept<Planned>, cx: &mut Context<Self>) {
        let (is, id) = (one.is.clone(), one.id.clone());
        let first = self.food_shown().and_then(|food| offers(&is.what, false, &food.kinds).into_iter().next());
        let (food, servings, amounts) = match first {
            Some(Offer::Kept { food, servings }) if same(&apart(&is.what).0, &food.name) || same(&is.what, &food.name) => (food.name, servings, times(food.amounts, servings)),
            _ => (is.what, 1.0, Amounts::default()),
        };
        self.write(vec![Write::New(Piece::Eaten(Eaten { day: is.day, meal: is.meal, food, servings, amounts })), Write::Remove { id }]);
        cx.notify();
    }

    pub fn said_set(&self, cx: &App) -> Option<Said> {
        let all = self.workouts_shown()?;
        let on = weekday(self.fitness.shown_day());
        // Today's are meant before those of another day.
        let mut plan = all.plan.clone();
        plan.sort_by_key(|one| one.is.on != Some(on));
        let known: Vec<&str> = all.best.iter().map(|one| one.name.as_str()).collect();
        said(&self.fitness.typed(Types::Add, cx), &plan, &known, region().weight)
    }

    pub fn add_fitness(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        if self.fitness.typed(Types::Add, cx).is_empty() {
            return;
        }
        if self.fitness.side == Side::Food {
            let mut offers = self.offers(cx);
            if !offers.is_empty() {
                let nth = self.fitness.nth.min(offers.len() - 1);
                self.take_offer(offers.swap_remove(nth), cx);
            }
            return;
        }
        let day = self.fitness.shown_day();
        if day > today() {
            return self.say("That day is still to come");
        }
        let writes = match self.said_set(cx) {
            None => return self.say("It needs how many, such as squat 5 80kg"),
            Some(Said::Weight(weight)) => vec![self.weighs(day, weight)],
            Some(Said::Sets { name, sets, reps, weight }) => vec![Write::New(Piece::Lifted(Lifted { day, name, reps, weight })); sets as usize],
        };
        if self.write(writes) {
            self.clear_fitness_line(cx);
        }
    }

    // One for each day.
    fn weighs(&self, day: Date, weight: Heavy) -> Write {
        let to = Piece::Weight(Weight { day, weight });
        match self.workouts_shown().and_then(|all| all.weights.iter().find(|one| one.is.day == day)) {
            Some(one) => Write::Change { id: one.id.clone(), to },
            None => Write::New(to),
        }
    }

    // The next set of it, just as it was planned.
    pub fn lift(&mut self, one: &Exercise, cx: &mut Context<Self>) {
        let day = self.fitness.shown_day();
        if day > today() {
            self.say("That day is still to come");
        } else {
            self.write(vec![Write::New(Piece::Lifted(Lifted { day, name: one.name.clone(), reps: one.reps, weight: one.weight }))]);
        }
        cx.notify();
    }

    fn clear_fitness_line(&mut self, cx: &mut Context<Self>) {
        self.fitness.start_on(Types::Add, "", cx);
        (self.fitness.meal, self.fitness.plans, self.fitness.nth) = (None, false, 0);
    }

    // ---- making and changing ----

    fn fitness_form(&mut self, what: What, id: Option<String>, said: &[(Types, String)], cx: &mut Context<Self>) -> &mut Form {
        for of in what.fields() {
            let said = said.iter().find(|(one, _)| one == of).map(|(_, said)| said.as_str());
            self.fitness.start_on(*of, said.unwrap_or_default(), cx);
        }
        let has_keys = id.is_none() || matches!(what, What::Set | What::Goal | What::Weight);
        self.fitness.types = has_keys.then(|| what.fields()[0]);
        let day = self.fitness.shown_day();
        let form = Form { what, id, day, meal: self.fitness.meal(), on: Some(weekday(day)), of: String::new(), was: None, heavy: None, asks: false };
        cx.notify();
        self.fitness.follows.iter().for_each(Follows::opened);
        self.fitness.form.insert(form)
    }

    pub fn new_fitness_form(&mut self, what: What, cx: &mut Context<Self>) {
        self.fitness_form(what, None, &[], cx);
    }

    pub fn open_goal_of_food(&mut self, cx: &mut Context<Self>) {
        self.show_fitness(Side::Food, cx);
        let goal = self.food_shown().and_then(|food| food.goal.clone());
        let said = goal.as_ref().map(|goal| amounts_said(&goal.is.amounts)).unwrap_or_default();
        self.fitness_form(What::Goal, goal.map(|goal| goal.id), &said, cx);
    }

    pub fn open_kind(&mut self, one: &Kept<FoodKind>, cx: &mut Context<Self>) {
        let mut said = amounts_said(&one.is.amounts);
        said.extend([(Types::Name, one.is.name.clone()), (Types::Serving, one.is.serving.clone())]);
        self.fitness_form(What::Kind, Some(one.id.clone()), &said, cx);
    }

    pub fn open_eaten(&mut self, one: &Kept<Eaten>, cx: &mut Context<Self>) {
        let is = &one.is;
        let mut said = amounts_said(&is.amounts);
        said.extend([(Types::Name, is.food.clone()), (Types::Servings, number(is.servings))]);
        let form = self.fitness_form(What::Eaten, Some(one.id.clone()), &said, cx);
        (form.meal, form.day, form.was) = (is.meal, is.day, Some((is.servings, is.amounts)));
    }

    pub fn open_planned(&mut self, one: &Kept<Planned>, cx: &mut Context<Self>) {
        let form = self.fitness_form(What::Planned, Some(one.id.clone()), &[(Types::Name, one.is.what.clone())], cx);
        (form.meal, form.day) = (one.is.meal, one.is.day);
    }

    pub fn open_exercise(&mut self, one: &Kept<Exercise>, cx: &mut Context<Self>) {
        let is = &one.is;
        let said = [
            (Types::Name, is.name.clone()),
            (Types::Routine, is.routine.clone().unwrap_or_default()),
            (Types::Sets, is.sets.to_string()),
            (Types::Reps, reps_said(is)),
            (Types::Weight, typed_weight(is.weight)),
        ];
        let form = self.fitness_form(What::Exercise, Some(one.id.clone()), &said, cx);
        (form.on, form.heavy) = (is.on, is.weight);
    }

    // Another one of the routine that is there already.
    pub fn new_exercise(&mut self, on: Option<Weekday>, routine: Option<String>, cx: &mut Context<Self>) {
        self.fitness_form(What::Exercise, None, &[(Types::Routine, routine.unwrap_or_default()), (Types::Sets, "3".into())], cx).on = on;
    }

    pub fn open_set(&mut self, one: &Kept<Lifted>, cx: &mut Context<Self>) {
        let said = [(Types::Reps, one.is.reps.to_string()), (Types::Weight, typed_weight(one.is.weight))];
        let form = self.fitness_form(What::Set, Some(one.id.clone()), &said, cx);
        (form.day, form.of, form.heavy) = (one.is.day, one.is.name.clone(), one.is.weight);
    }

    pub fn open_weight(&mut self, cx: &mut Context<Self>) {
        let day = self.fitness.shown_day().min(today());
        let one = self.workouts_shown().and_then(|all| all.weights.iter().find(|one| one.is.day == day)).cloned();
        let heavy = one.as_ref().map(|one| one.is.weight);
        let form = self.fitness_form(What::Weight, one.map(|one| one.id), &[(Types::Weight, typed_weight(heavy))], cx);
        (form.day, form.heavy) = (day, heavy);
    }

    pub fn say_fitness(&mut self, says: impl FnOnce(&mut Form), cx: &mut Context<Self>) {
        if let Some(form) = &mut self.fitness.form {
            says(form);
        }
        cx.notify();
    }

    pub fn close_fitness_form(&mut self, cx: &mut Context<Self>) {
        (self.fitness.form, self.fitness.types) = (None, None);
        cx.notify();
    }

    // All that was typed for it, once there is enough.
    pub fn fitness_made(&self, cx: &App) -> Option<Piece> {
        let page = &self.fitness;
        let form = page.form.as_ref()?;
        let text = |of: Types| page.typed(of, cx);
        // Nothing typed is none of it, and what isn't a number is wrong.
        let size = |of: Types| if text(of).is_empty() { Some(0.0) } else { read(&text(of)) };
        let amounts = || Some(Amounts { calories: size(Types::Calories)?, protein: size(Types::Protein)?, carbs: size(Types::Carbs)?, fat: size(Types::Fat)? });
        let name = || Some(text(Types::Name)).filter(|name| !name.is_empty());
        // One that wasn't touched stays in what it was typed in.
        let weight = || {
            let typed = text(Types::Weight);
            if typed.is_empty() {
                return Some(None);
            }
            let new = || Heavy::read(&typed, region().weight).map(|heavy| Some(heavy).filter(|heavy| heavy.much > 0.0));
            if form.heavy.is_some() && typed == typed_weight(form.heavy) { Some(form.heavy) } else { new() }
        };
        Some(match form.what {
            What::Kind => {
                let serving = Some(text(Types::Serving)).filter(|serving| !serving.is_empty()).unwrap_or_else(|| "1".into());
                Piece::FoodKind(FoodKind { name: name()?, serving, amounts: amounts()? })
            }
            What::Eaten => {
                let servings = if text(Types::Servings).is_empty() { 1.0 } else { size(Types::Servings).filter(|servings| *servings > 0.0)? };
                let typed = amounts()?;
                let amounts = match form.was {
                    Some((was, had)) if was > 0.0 && same_amounts(&typed, &had) => times(had, servings / was),
                    _ => typed,
                };
                Piece::Eaten(Eaten { day: form.day, meal: form.meal, food: name()?, servings, amounts })
            }
            What::Planned => Piece::Planned(Planned { day: form.day, meal: form.meal, what: name()? }),
            What::Goal => Piece::FoodGoal(FoodGoal { amounts: amounts().filter(|amounts| amounts.calories > 0.0)? }),
            What::Exercise => {
                let (reps, reps_to) = read_reps(&text(Types::Reps))?;
                let sets = text(Types::Sets).parse().ok().filter(|sets| (1..=20).contains(sets))?;
                let routine = Some(text(Types::Routine)).filter(|routine| !routine.is_empty());
                Piece::Exercise(Exercise { name: name()?, routine, on: form.on, sets, reps, reps_to, weight: weight()? })
            }
            What::Set => Piece::Lifted(Lifted { day: form.day, name: form.of.clone(), reps: read_reps(&text(Types::Reps))?.0, weight: weight()? }),
            What::Weight => Piece::Weight(Weight { day: form.day, weight: weight()?? }),
        })
    }

    pub fn keep_fitness(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        let Some(form) = &self.fitness.form else { return };
        let (what, id) = (form.what, form.id.clone());
        let Some(to) = self.fitness_made(cx) else {
            return self.say(match what {
                What::Goal => "It needs how many calories a day",
                What::Exercise => "It needs a name, and how many sets and reps",
                What::Set => "It needs how many reps",
                What::Weight => "It needs a number",
                _ => "It needs a name, and the rest in numbers",
            });
        };
        let write = match id {
            Some(id) => Write::Change { id, to },
            None => Write::New(to),
        };
        if self.write(vec![write]) {
            self.close_fitness_form(cx);
        }
    }

    // A food or an exercise is asked for in its own place first. One undo brings it back.
    pub fn remove_fitness(&mut self, is_sure: bool, cx: &mut Context<Self>) {
        cx.notify();
        let Some(form) = &mut self.fitness.form else { return };
        if !is_sure && matches!(form.what, What::Kind | What::Exercise | What::Goal) {
            form.asks = !form.asks;
        } else if let Some(id) = form.id.clone()
            && self.write(vec![Write::Remove { id }])
        {
            self.close_fitness_form(cx);
        }
    }

    // ---- keys ----

    pub(super) fn press_in_fitness(&mut self, press: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        let (key, keys) = (press.keystroke.key.as_str(), press.keystroke.modifiers);
        if keys.control || keys.alt || keys.platform {
            return false;
        }
        match (self.fitness.types, key) {
            (Some(Types::Add), "enter") => self.add_fitness(cx),
            (Some(Types::Add), "down") => self.fitness.nth = (self.fitness.nth + 1).min(self.offers(cx).len().saturating_sub(1)),
            (Some(Types::Add), "up") => self.fitness.nth = self.fitness.nth.saturating_sub(1),
            (_, "enter") if self.fitness.form.is_some() => self.keep_fitness(cx),
            (Some(now), "tab") if self.fitness.form.is_some() => {
                let all = self.fitness.form.as_ref().map_or(&AMOUNTS[..], |form| form.what.fields());
                let nth = all.iter().position(|one| *one == now).unwrap_or(0);
                self.fitness.types = Some(all[(nth + if keys.shift { all.len() - 1 } else { 1 }) % all.len()]);
            }
            (None, "left" | "right") => {
                let by = if key == "left" { -1 } else { 1 };
                self.show_day_of_fitness(days::after(self.fitness.shown_day(), by), cx);
            }
            (None, "tab") => {
                let side = if self.fitness.side == Side::Food { Side::Workouts } else { Side::Food };
                self.turn_fitness(side, cx);
            }
            _ => {
                // Other letters are others' offers.
                if self.fitness.types == Some(Types::Add) {
                    self.fitness.nth = 0;
                }
                return false;
            }
        }
        cx.notify();
        true
    }

    pub(super) fn fitness_wants(&self, cx: &App) -> Option<FocusHandle> {
        self.fitness.types.map(|types| self.fitness.field(types).read(cx).focus.clone())
    }

    pub(super) fn let_go_in_fitness(&mut self, cx: &mut Context<Self>) -> bool {
        cx.notify();
        if let Some(form) = &mut self.fitness.form {
            if form.asks {
                form.asks = false;
            } else {
                self.close_fitness_form(cx);
            }
            return true;
        }
        let Some(types) = self.fitness.types else { return false };
        if types == Types::Add && !self.fitness.typed(types, cx).is_empty() {
            self.clear_fitness_line(cx);
        } else {
            (self.fitness.types, self.fitness.meal, self.fitness.plans) = (None, None, false);
        }
        true
    }
}

fn amounts_said(is: &Amounts) -> Vec<(Types, String)> {
    let said = |is: f64| if is > 0.0 { number(is) } else { String::new() };
    AMOUNTS.into_iter().zip([is.calories, is.protein, is.carbs, is.fat].map(said)).collect()
}

// As they are typed: nobody types more than two digits behind the point.
fn same_amounts(one: &Amounts, other: &Amounts) -> bool {
    amounts_said(one) == amounts_said(other)
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    fn food(name: &str, serving: &str, calories: f64) -> Kept<FoodKind> {
        let amounts = Amounts { calories, ..Amounts::default() };
        Kept { id: name.into(), is: FoodKind { name: name.into(), serving: serving.into(), amounts } }
    }

    fn kept(offer: Option<Offer>) -> Option<(String, f64)> {
        match offer? {
            Offer::Kept { food, servings } => Some((food.name, servings)),
            _ => None,
        }
    }

    #[test]
    fn a_line_finds_the_food_and_how_much_of_it() {
        let foods = [food("Porridge oats", "40 g", 150.0), food("Egg", "1", 78.0), food("Milk", "200 ml", 90.0), food("Banana", "medium", 105.0)];
        let first = |line: &str| kept(offers(line, false, &foods).into_iter().next());
        assert_eq!(first("oats 1.5"), Some(("Porridge oats".into(), 1.5)));
        assert_eq!([first("oats 60g"), first("60 g oats"), first("oats 60 g"), first("oats 225 kcal")], [(); 4].map(|()| Some(("Porridge oats".into(), 1.5))));
        assert_eq!([first("2 eggs"), first("milk 1l"), first("ban")], [Some(("Egg".into(), 2.0)), Some(("Milk".into(), 5.0)), Some(("Banana".into(), 1.0))]);
        assert_eq!(first("banana 50g"), None);
        assert_eq!(offers("pizza 800", false, &foods), [Offer::Once { name: "Pizza".into(), calories: 800.0 }, Offer::New("Pizza".into())]);
        assert_eq!(offers("2 pizza", false, &foods), [Offer::New("Pizza".into())]);
        assert_eq!(offers("soup at gran's", true, &foods), [Offer::Plan("Soup at gran's".into())]);
        assert!(offers("  ", false, &foods).is_empty());
    }

    fn kilos(much: f64) -> Heavy {
        Heavy { much, unit: Unit::Kg }
    }

    fn exercise(name: &str, on: Option<Weekday>, sets: u32, reps: u32, weight: Option<f64>) -> Kept<Exercise> {
        let is = Exercise { name: name.into(), routine: Some("Legs".into()), on, sets, reps, reps_to: None, weight: weight.map(kilos) };
        Kept { id: name.into(), is }
    }

    #[test]
    fn a_set_is_read_as_it_is_said() {
        let plan = [exercise("Squat", None, 3, 5, Some(80.0)), exercise("Push-ups", None, 3, 20, None)];
        let is = |line: &str| said(line, &plan, &["Deadlift"], Unit::Kg);
        let sets = |name: &str, sets, reps, weight: Option<f64>| Some(Said::Sets { name: name.into(), sets, reps, weight: weight.map(kilos) });
        assert_eq!([is("squat 5 80kg"), is("squat 5 80"), is("squat 5 80 kg"), is("squat"), is("Squ 5 x 80")], [(); 5].map(|()| sets("Squat", 1, 5, Some(80.0))));
        assert_eq!([is("squat 3x5 82,5"), is("squat 82.5kg"), is("push-ups 25")], [sets("Squat", 3, 5, Some(82.5)), sets("Squat", 1, 5, Some(82.5)), sets("Push-ups", 1, 25, None)]);
        assert_eq!([is("dead 5 120"), is("bench press 8 70")], [sets("Deadlift", 1, 5, Some(120.0)), sets("Bench press", 1, 8, Some(70.0))]);
        assert_eq!([is("weight 78.4"), is("78.4 kg"), is("my weight 78.4kg")], [(); 3].map(|()| Some(Said::Weight(kilos(78.4)))));
        // For somebody who has pounds, a number alone is in those, and what is said stays.
        let pounds = |line: &str| said(line, &plan, &[], Unit::Lb);
        let lifted = |heavy: Heavy| Some(Said::Sets { name: "Squat".into(), sets: 1, reps: 5, weight: Some(heavy) });
        let heavy = |much: f64| Heavy { much, unit: Unit::Lb };
        assert_eq!([pounds("squat 5 135"), pounds("squat 5 135lbs"), pounds("squat 5 60kg"), pounds("squat 5")], [lifted(heavy(135.0)), lifted(heavy(135.0)), lifted(kilos(60.0)), lifted(kilos(80.0))]);
        assert_eq!([pounds("180"), pounds("weight 80 kg"), is("weight 180 lb")], [Some(Said::Weight(heavy(180.0))), Some(Said::Weight(kilos(80.0))), Some(Said::Weight(heavy(180.0)))]);
        assert_eq!([is("bench press"), is("squat 5 80 3 9"), is("")], [None, None, None]);
    }

    #[test]
    fn reps_can_be_from_one_number_to_another() {
        assert_eq!([read_reps("5"), read_reps("8-10"), read_reps("8 – 10"), read_reps("8-8")], [Some((5, None)), Some((8, Some(10))), Some((8, Some(10))), Some((8, None))]);
        assert_eq!([read_reps(""), read_reps("10-8"), read_reps("a"), read_reps("0")], [None; 4]);
    }

    #[test]
    fn a_day_of_the_plan_counts_only_what_was_planned() {
        // A Friday.
        let day = date(2026, 12, 25);
        assert_eq!(weekday(day), Weekday::Friday);
        let friday = Some(Weekday::Friday);
        let lifted = |name: &str, day| Kept { id: String::new(), is: Lifted { day, name: name.into(), reps: 5, weight: None } };
        let all = Workouts {
            plan: vec![exercise("Squat", friday, 3, 5, None), exercise("Lunges", friday, 3, 5, None), exercise("Push-ups", None, 3, 5, None)],
            lifted: vec![lifted("squat", day), lifted("Squat", day), lifted("Squat", days::after(day, -7)), lifted("Push-ups", day)],
            ..Workouts::default()
        };
        let planned = on_day(&all, day).unwrap();
        assert_eq!((planned.name.as_str(), planned.exercises, planned.sets, planned.done), ("Legs", 2, 6, 2));
        assert!(on_day(&all, days::after(day, 1)).is_none());
    }
}
