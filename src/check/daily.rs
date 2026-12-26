// The clock, the bank book, and food and workouts: part of `--check-parts`, in the same notebook of its own.

use bombers_shared::parts::{
    Account, Amounts, Bill, Budget, Eaten, Exercise, FoodGoal, FoodKind, Goal, Heavy, Lifted, Meal, Paid, Place, Planned, Timing, Unit, Weekday, Weight,
};

use super::parts::new;
use super::*;
use crate::days;
use crate::desk::clock::Types as ClockTypes;
use crate::desk::fitness::{self, Side};
use crate::desk::money::Types as MoneyTypes;
use crate::desk::moods::today;
use crate::kit::HUES;
use bombers_shared::Colour;
use bombers_shared::parts::{Every, Piece, Reminder, Write};
use jiff::civil::time;

const BUDGETS: [(&str, i64, Option<usize>); 6] =
    [("Groceries", 45_000, Some(3)), ("Eating out", 12_000, Some(1)), ("Transport", 15_000, Some(4)), ("Gifts", 25_000, Some(5)), ("Fun", 12_000, Some(2)), ("Home", 10_000, None)];

pub(super) fn bank_book() -> Vec<Write> {
    let now = today();
    let text = |text: &str| Some(text.to_owned());
    let account = |name: &str, began| new(Piece::Account(Account { name: name.into(), began }));
    let paid = |back: i64, note: &str, account: &str, amount, what_for: Option<&str>, to: Option<&str>| {
        let day = days::after(now, -back);
        new(Piece::Paid(Paid { day, account: account.into(), amount, what_for: what_for.map(Into::into), note: text(note).filter(|note| !note.is_empty()), to: to.map(Into::into) }))
    };
    let bill = |name: &str, amount, account: &str, ahead, every| {
        new(Piece::Bill(Bill { name: name.into(), amount, account: account.into(), what_for: None, next: days::after(now, ahead), every }))
    };
    let goal = |name: &str, amount, saved| new(Piece::Goal(Goal { name: name.into(), amount, saved }));
    let mut all = vec![account("Current account", 120_000), account("Savings", 340_000), account("Credit card", 0), account("Cash", 4_000)];
    all.extend(BUDGETS.map(|(name, a_month, hue)| new(Piece::Budget(Budget { what_for: name.into(), a_month, colour: hue.map(|nth| Colour(HUES[nth])) }))));
    all.extend([
        paid(0, "from Gran", "Cash", 5_000, None, None),
        paid(1, "pub with Jo", "Credit card", -13_820, Some("Eating out"), None),
        paid(1, "cranberry sauce and bits", "Current account", -1_865, Some("Groceries"), None),
        paid(1, "petrol", "Current account", -4_820, Some("Transport"), None),
        paid(2, "flowers for Gran", "Cash", -1_200, Some("Gifts"), None),
        paid(2, "", "Current account", -20_000, None, Some("Savings")),
        paid(3, "a big food shop", "Current account", -9_630, Some("Groceries"), None),
        paid(4, "wages", "Current account", 185_000, None, None),
        paid(40, "a long train", "Current account", -7_700, Some("Transport"), None),
        bill("Rent", -85_000, "Current account", 7, Every::Month),
        bill("Phone", -1_800, "Current account", 0, Every::Month),
        bill("Streaming", -1_099, "Credit card", 13, Every::Month),
        bill("Wages", 185_000, "Current account", 27, Every::Month),
        goal("A trip to the lakes", 60_000, 48_000),
        goal("New laptop", 120_000, 31_000),
        goal("Rainy day", 200_000, 200_000),
    ]);
    all
}

fn amounts(calories: f64, protein: f64, carbs: f64, fat: f64) -> Amounts {
    Amounts { calories, protein, carbs, fat }
}

pub(super) fn food() -> Vec<Write> {
    let now = today();
    let kinds = [
        ("Porridge oats", "40 g", amounts(150.0, 5.0, 27.0, 3.0)),
        ("Greek yoghurt", "150 g", amounts(146.0, 14.0, 6.0, 7.5)),
        ("Chicken breast", "100 g", amounts(165.0, 31.0, 0.0, 3.6)),
        ("Banana", "medium", amounts(105.0, 1.3, 27.0, 0.4)),
        ("Coffee with milk", "mug", amounts(30.0, 1.5, 2.5, 1.2)),
    ];
    let mut all: Vec<Write> = kinds.iter().map(|(name, serving, amounts)| new(Piece::FoodKind(FoodKind { name: (*name).into(), serving: (*serving).into(), amounts: *amounts }))).collect();
    all.push(new(Piece::FoodGoal(FoodGoal { amounts: amounts(2300.0, 140.0, 260.0, 80.0) })));
    let eaten = |back: i64, meal, nth: usize, servings: f64| {
        let (name, _, amounts) = kinds[nth];
        new(Piece::Eaten(Eaten { day: days::after(now, -back), meal, food: name.into(), servings, amounts: fitness::times(amounts, servings) }))
    };
    all.extend([eaten(0, Meal::Breakfast, 0, 1.5), eaten(0, Meal::Breakfast, 3, 1.0), eaten(0, Meal::Breakfast, 4, 2.0), eaten(0, Meal::Snack, 1, 1.0)]);
    for (back, calories) in [2640.0, 1980.0, 2290.0, 2050.0, 2410.0, 2180.0].into_iter().enumerate() {
        let day = days::after(now, -(back as i64) - 1);
        all.push(new(Piece::Eaten(Eaten { day, meal: Meal::Dinner, food: "All of it".into(), servings: 1.0, amounts: amounts(calories, 120.0, 240.0, 70.0) })));
    }
    let planned = |meal, what: &str| new(Piece::Planned(Planned { day: now, meal, what: what.into() }));
    all.extend([planned(Meal::Lunch, "Soup at the market"), planned(Meal::Dinner, "Chicken breast")]);
    all
}

fn kilos(much: f64) -> Heavy {
    Heavy { much, unit: Unit::Kg }
}

fn workouts() -> Vec<Write> {
    let now = today();
    let on = |ahead: i64| Some(fitness::weekday(days::after(now, ahead)));
    let one = |name: &str, routine: &str, on: Option<Weekday>, sets, reps, reps_to, weight: Option<f64>| {
        new(Piece::Exercise(Exercise { name: name.into(), routine: Some(routine.into()).filter(|name: &String| !name.is_empty()), on, sets, reps, reps_to, weight: weight.map(kilos) }))
    };
    let mut all = vec![
        one("Squat", "Legs", on(0), 3, 5, None, Some(80.0)),
        one("Romanian deadlift", "Legs", on(0), 3, 8, Some(10), Some(60.0)),
        one("Lunges", "Legs", on(0), 3, 10, None, Some(16.0)),
        one("Calf raises", "Legs", on(0), 4, 12, Some(15), None),
        one("Bench press", "Push", on(2), 3, 5, None, Some(70.0)),
        one("Overhead press", "Push", on(2), 3, 5, None, Some(42.5)),
        one("Row", "Pull", on(5), 3, 8, None, Some(55.0)),
        one("Push-ups", "", None, 3, 20, None, None),
    ];
    let lifted = |back: i64, name: &str, reps, weight| new(Piece::Lifted(Lifted { day: days::after(now, -back), name: name.into(), reps, weight: Some(kilos(weight)) }));
    all.extend([lifted(0, "Squat", 5, 80.0), lifted(0, "Squat", 5, 80.0), lifted(5, "Bench press", 5, 70.0), lifted(5, "Overhead press", 5, 42.5), lifted(2, "Row", 8, 55.0)]);
    all.extend((1..10_i64).map(|week| lifted(week * 7, "Squat", 5, 80.0 - (week as f64 * 0.8).round() * 2.5)));
    all.extend((0..12_i64).map(|week| new(Piece::Weight(Weight { day: days::after(now, -week * 7), weight: kilos(78.4 + week as f64 * 0.15 + f64::from(week as u8 % 3) * 0.2) }))));
    all
}

fn times() -> Vec<Write> {
    let now = today();
    let place = |name: &str, zone: &str| new(Piece::Place(Place { name: name.into(), zone: zone.into() }));
    let reminder = |name: &str, ahead, (hour, minute), every| new(Piece::Reminder(Reminder { name: name.into(), day: days::after(now, ahead), time: time(hour, minute, 0, 0), every }));
    vec![
        place("Tokyo", "Asia/Tokyo"),
        place("New York", "America/New_York"),
        place("Sydney", "Australia/Sydney"),
        reminder("Put the bins out", 1, (19, 0), Some(Every::Week)),
        reminder("Ring the dentist", 1, (9, 30), None),
        reminder("Water the fern", 3, (8, 0), None),
    ]
}

impl Check<'_> {
    pub(super) async fn daily_empty(&mut self) -> anyhow::Result<()> {
        for screen in [Screen::Clock, Screen::Money, Screen::Fitness] {
            self.just(screen).await?;
            self.picture(&format!("h0-empty-{}", screen.id()))?;
        }
        self.ask(|desk, cx| desk.turn_fitness(Side::Workouts, cx))?;
        self.wait(300).await;
        self.picture("h0-empty-workouts")?;
        self.ask(|desk, cx| desk.turn_fitness(Side::Food, cx))?;
        Ok(())
    }

    pub(super) async fn daily(&mut self) -> anyhow::Result<()> {
        self.write(times()).await?;
        self.write(bank_book()).await?;
        self.write(food()).await?;
        self.write(workouts()).await?;
        self.clock().await?;
        self.money().await?;
        self.fitness().await?;
        for (screen, wide) in [(Screen::Money, Screen::Fitness), (Screen::Clock, Screen::Money)] {
            self.just(screen).await?;
            self.ask(|desk, cx| desk.open(wide, None, cx))?;
            self.wait(1100).await;
            self.picture(&format!("h9-{}-beside-{}", screen.id(), wide.id()))?;
        }
        Ok(())
    }

    async fn clock(&mut self) -> anyhow::Result<()> {
        self.just(Screen::Clock).await?;
        self.ask(|desk, cx| desk.type_in_clock(ClockTypes::Add, cx))?;
        self.wait(100).await;
        self.types("Pasta 10 min").await?;
        self.picture("h1-the-line")?;
        self.keys("enter")?;
        let timers = |desk: &Desk| desk.clock_seen().map_or(0, |all| all.timers.len());
        self.until("a timer is made by typing it", 3000, move |desk| timers(desk) == 1).await?;
        self.ask(|desk, cx| desk.time_it(Timing::Timer { name: "Laundry".into(), seconds: 2700 }, cx))?;
        self.keys("escape")?;
        self.keys("space")?;
        self.until("space starts to focus", 3000, |desk| desk.dial_now().runs).await?;
        self.wait(1500).await;
        self.picture("h2-clock")?;
        self.keys("space")?;
        self.until("and pauses it", 3000, |desk| !desk.dial_now().runs && desk.dial_now().is_on).await?;
        self.ask(|desk, cx| desk.type_in_clock(ClockTypes::Add, cx))?;
        self.wait(100).await;
        self.types("Feed the cat").await?;
        self.wait(500).await;
        self.keys("enter")?;
        self.until("without a time it asks when", 2000, |desk| desk.clock.ask.is_some()).await?;
        self.wait(200).await;
        self.picture("h3-when")?;
        self.ask(|desk, cx| desk.pick_another_day(cx))?;
        self.wait(200).await;
        self.picture("h3-another-day")?;
        self.ask(|desk, cx| desk.pick_another_day(cx))?;
        self.ask(|desk, cx| desk.keep_ask(cx))?;
        let is_there = |desk: &Desk| desk.clock_seen().is_some_and(|all| all.reminders.iter().any(|one| one.is.name == "Feed the cat"));
        self.until("and then it is there", 3000, is_there).await?;

        // One that rings, seen from another part.
        self.ask(|desk, cx| desk.time_it(Timing::Timer { name: "Tea".into(), seconds: 3 }, cx))?;
        self.just(Screen::Habits).await?;
        self.until("what rings says so over whatever is open", 6000, |desk| !desk.notices().is_empty()).await?;
        self.wait(500).await;
        self.picture("h4-it-rings")?;
        self.just(Screen::Clock).await?;
        self.picture("h5-rang")?;
        let nth = self.ask(|desk, _| desk.clock.rung().next().map(|rang| rang.nth))?;
        self.tell("in the clock it is with the timers", nth.is_some());
        self.ask(|desk, cx| desk.done_with(nth.unwrap_or_default(), cx))?;
        self.wait(600).await;
        self.now("done with, it is gone", |desk| desk.clock.rung().next().is_none())
    }

    async fn money(&mut self) -> anyhow::Result<()> {
        self.just(Screen::Money).await?;
        self.until("the budgets show what is left", 3000, |desk| desk.money_now().is_some_and(|money| money.left.is_some() && money.accounts.len() == 4)).await?;
        self.wait(300).await;
        self.picture("h6-money")?;
        self.ask(|desk, cx| desk.type_in_money(MoneyTypes::Add, cx))?;
        self.wait(100).await;
        self.types("coffee 3.50").await?;
        self.until("a payment is read as it is typed", 2000, |desk| desk.money_now().is_some()).await?;
        self.wait(500).await;
        let will = self.ask(|desk, cx| desk.payment(cx))?;
        self.tell("and it says what it will be", will.is_some_and(|paid| paid.amount == -350 && paid.note.as_deref() == Some("coffee")));
        self.picture("h6-the-line")?;
        self.keys("enter")?;
        let has = |desk: &Desk| desk.money_now().is_some_and(|money| money.paid.iter().any(|one| one.is.amount == -350));
        self.until("enter puts it in the book", 3000, has).await?;
        self.keys("escape")?;
        self.wait(200).await;
        self.keys("ctrl-z")?;
        self.until("ctrl-z takes it back", 3000, move |desk| !has(desk)).await?;
        let bill = self.ask(|desk, _| desk.money_now().and_then(|money| money.bills.iter().find(|one| one.is.name == "Phone").cloned()))?.context("the bill isn't there")?;
        self.ask(|desk, cx| desk.pay_bill(&bill.id, cx))?;
        let is_paid = |desk: &Desk| desk.money_now().is_some_and(|money| money.bills.iter().any(|one| one.is.name == "Phone" && one.is.next > today()) && money.paid.iter().any(|one| one.is.amount == -1_800));
        self.until("a bill that is paid goes in the book, and to its next day", 3000, is_paid).await?;
        self.ask(|desk, cx| desk.open_bill(&bill, cx))?;
        self.wait(900).await;
        self.picture("h7-a-bill")?;
        self.keys("escape")?;
        self.ask(|desk, cx| desk.step_money(-1, cx))?;
        self.until("the month before is there", 3000, |desk| desk.budgets_shown().iter().any(|one| one.budget.is.what_for == "Transport") && !desk.money.is_this_month()).await?;
        self.wait(400).await;
        self.picture("h7-the-month-before")?;
        self.ask(|desk, cx| desk.step_money(1, cx))
    }

    async fn fitness(&mut self) -> anyhow::Result<()> {
        self.just(Screen::Fitness).await?;
        self.until("the foods are there", 3000, |desk| desk.food_shown().is_some_and(|food| food.kinds.len() == 5)).await?;
        self.wait(300).await;
        self.picture("h8-food")?;
        self.ask(|desk, cx| desk.type_in_fitness(fitness::Types::Add, cx))?;
        self.wait(100).await;
        self.types("oats 60g").await?;
        self.picture("h8-the-line")?;
        self.keys("enter")?;
        let oats = |desk: &Desk| desk.food_on(today()).map_or(0, |food| food.eaten.iter().filter(|one| one.is.food == "Porridge oats" && one.is.servings == 1.5).count());
        self.until("60 g of what comes in 40 g is one and a half", 3000, move |desk| oats(desk) == 2).await?;
        let planned = self.ask(|desk, _| desk.food_shown().and_then(|food| food.planned.iter().find(|one| one.is.what == "Chicken breast").cloned()))?.context("nothing is planned")?;
        self.ask(|desk, cx| desk.eat_planned(&planned, cx))?;
        let is_eaten = |desk: &Desk| desk.food_on(today()).is_some_and(|food| food.planned.len() == 1 && food.eaten.iter().any(|one| one.is.food == "Chicken breast" && one.is.amounts.calories == 165.0));
        self.until("what was planned is eaten with one press", 3000, is_eaten).await?;
        self.keys("escape")?;
        self.keys("tab")?;
        self.until("tab goes to the workouts", 1500, |desk| desk.fitness.side == Side::Workouts && desk.workouts_shown().is_some()).await?;
        self.wait(500).await;
        self.picture("h8-workouts")?;
        self.ask(|desk, cx| desk.type_in_fitness(fitness::Types::Add, cx))?;
        self.wait(100).await;
        self.types("squat 5 82.5kg").await?;
        self.picture("h8-a-set")?;
        self.keys("enter")?;
        let is_best = |desk: &Desk| desk.workouts_on(today()).is_some_and(|all| all.best.iter().any(|one| one.name == "Squat" && one.weight == Some(kilos(82.5))));
        self.until("a set is added as it is typed, and is the best there was", 3000, is_best).await?;
        self.keys("escape")?;
        self.wait(200).await;
        let one = self.ask(|desk, _| desk.workouts_shown().and_then(|all| all.plan.iter().find(|one| one.is.name == "Lunges").cloned()))?.context("the plan isn't there")?;
        self.ask(|desk, cx| desk.open_exercise(&one, cx))?;
        self.wait(300).await;
        self.picture("h8-an-exercise")?;
        self.keys("escape")?;
        self.ask(|desk, cx| desk.turn_fitness(Side::Food, cx))
    }
}
