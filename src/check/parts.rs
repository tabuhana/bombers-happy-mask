// `--check-parts` writes in a notebook of its own and looks at it in every built-in part, and `--check-shown` shows the weather, the
// music and this PC from made-up numbers, so it needs no internet and makes no sound.

use bombers_shared::Song;
use bombers_shared::Colour;
use bombers_shared::parts::{Aim, Event, Every, Feel, Felt, Habit, Mood, NOTEBOOK, Note, Notice, Order as At, Piece, Reminder, Spot, Todo, Write};
use bombers_shared::see::{
    Day, Disk, Graphics, Hour, Monitor, Moon, Music, Now, Outline, OutlineOf, Processor, Program, Repeat, Room, See, Seen, Sky, Songs, Stations, Town, Track, Weather, WeatherMap,
};
use jiff::Timestamp;
use jiff::civil::{Date, time};
use jiff::tz::TimeZone;

use super::*;
use crate::days;
use crate::book::Notebook;
use crate::book::pens::Tool;
use crate::desk::calendar::{Types, View};
use crate::desk::moods::{self, today};
use crate::kit::HUES;

pub(super) const HABITS: [&str; 4] = ["Read a few pages", "Water", "Go outside", "Sweets"];

pub(super) fn new(is: Piece) -> Write {
    Write::New(is)
}

fn event(name: &str, day: Date, times: Option<(i8, i8)>) -> Event {
    let (time_of, until) = times.map(|(from, to)| (time(from, 0, 0, 0), time(to, 30, 0, 0))).unzip();
    Event { name: name.into(), day, time: time_of, until, last_day: None, place: None, colour: None, every: None, ends: None, skips: Vec::new() }
}

// Something on most days, always the same.
pub(super) fn notebook() -> Vec<Vec<Write>> {
    let now = today();
    let events = [
        Event { place: Some("Room 4".into()), ..event("Design review", now, Some((9, 10))) },
        Event { every: Some(Every::Week), ..event("Swim", days::after(now, -14), Some((18, 19))) },
        event("Lunch with the others", now, Some((12, 13))),
        event("Call about the roof", now, Some((12, 12))),
        Event { last_day: Some(days::after(now, 5)), ..event("Away by the sea", days::after(now, 2), None) },
        Event { every: Some(Every::Year), ..event("A birthday", days::after(now, 9), None) },
        event("Late train", days::after(now, 1), Some((23, 1))),
        event("Dentist", days::after(now, 20), Some((8, 8))),
        event("Concert", days::after(now, -3), Some((20, 22))),
    ];
    let todos = [("Buy paper", Some(now)), ("Water the plants", Some(days::after(now, -1))), ("Book the hotel", Some(days::after(now, 2))), ("Sort the photos", None)];
    let mut first: Vec<Write> = events.map(|event| new(Piece::Event(event))).into();
    first.extend(todos.map(|(name, by)| new(Piece::Todo(Todo { name: name.into(), list: None, by, done: None }))));
    first.push(new(Piece::Reminder(Reminder { name: "Take the bread out".into(), day: now, time: time(16, 30, 0, 0), every: None })));
    let habit = |name: &str, nth: usize, unit: Option<&str>| {
        new(Piece::Habit(Habit { name: name.into(), colour: Some(Colour(HUES[nth])), unit: unit.map(Into::into) }))
    };
    let habits = vec![habit(HABITS[0], 0, None), habit(HABITS[1], 4, Some("glasses")), habit(HABITS[2], 3, None), habit(HABITS[3], 1, Some("sweets"))];
    vec![first, habits]
}

pub(super) fn page(name: &str) -> Write {
    Write::Note(Note::NewPage { at: Spot { page: None, order: At::Last }, name: name.into() })
}

const LINES: [&str; 8] = [
    "# What is packed",
    "The big bag goes in the car, and the small one stays with us.",
    "- [x] Towels",
    "- [ ] The blue tent #sea",
    "- Bread, **cheese** and apples",
    "> It is colder there than it looks.",
    "| What | Who |\n| --- | --- |\n| Tent | us |\n| Stove | them |",
    "More of it is in [[Places]].",
];

impl Check<'_> {
    pub(super) async fn write(&mut self, all: Vec<Write>) -> anyhow::Result<Vec<String>> {
        let (tell, mut heard) = unbounded();
        self.ask(|desk, cx| desk.write_then(all, move |_, ids, _| drop(tell.unbounded_send(ids)), cx))?;
        let ids = heard.next().await.flatten().context("it couldn't be written")?;
        Ok(ids.into_iter().flatten().collect())
    }

    pub(super) async fn types(&mut self, words: &str) -> anyhow::Result<()> {
        for letter in words.chars() {
            let key = Keystroke { modifiers: gpui::Modifiers::default(), key: letter.to_lowercase().to_string(), key_char: Some(letter.to_string()) };
            self.cx.update(|window, cx| window.dispatch_keystroke(key, cx))?;
        }
        self.wait(300).await;
        Ok(())
    }

    pub(super) async fn just(&mut self, screen: Screen) -> anyhow::Result<()> {
        for (pane, ..) in self.ask(|desk, _| desk.panes())? {
            self.ask(|desk, cx| desk.close(pane, cx))?;
        }
        self.wait(400).await;
        self.ask(|desk, cx| desk.show_part(screen, None, cx))?;
        self.wait(900).await;
        Ok(())
    }

    pub(super) async fn parts(&mut self) -> anyhow::Result<()> {
        std::fs::create_dir_all(shots())?;
        self.wait(900).await;
        play::take_keyboard();
        let now = today();
        for screen in [Screen::Calendar, Screen::Habits, Screen::Moods, Screen::Notebook] {
            self.just(screen).await?;
            self.picture(&format!("e0-empty-{}", screen.id()))?;
        }
        self.daily_empty().await?;

        let mut ids = Vec::new();
        for all in notebook() {
            ids = self.write(all).await?;
        }
        self.tell("the habits are written", ids.len() == HABITS.len());
        let aims = [(1, 8.0, false), (3, 2.0, true)];
        let aims = aims.map(|(nth, amount, is_most)| new(Piece::Aim(Aim { habit: ids[nth].clone(), from: days::after(now, -200), amount, is_most, steps: None })));
        self.write(aims.into()).await?;
        let mut ticks = Vec::new();
        for back in 0..200_i64 {
            for (nth, habit) in ids.iter().enumerate() {
                let much = (back * 7 + nth as i64 * 5 + back / 9) % 10;
                let count = match nth {
                    1 => Some((much + 2) as f64),
                    3 => Some((much % 4) as f64),
                    _ => (much > 2).then_some(1.0),
                };
                if count.is_some() && (back > 0 || nth != 0) {
                    ticks.push(Write::Tick { habit: habit.clone(), day: days::after(now, -back), count });
                }
            }
        }
        self.write(ticks).await?;
        self.just(Screen::Habits).await?;
        self.until("the habits show what was done", 6000, |desk| desk.habits_of(now.year()).is_some_and(|all| all.habits.len() == HABITS.len())).await?;
        self.wait(900).await;
        self.picture("e1-habits")?;
        let read = |desk: &Desk| {
            let all = desk.habits_of(now.year())?;
            let first = all.habits.iter().find(|habit| habit.habit.is.name == HABITS[0])?;
            Some((desk.is_met_today(first), first.clone()))
        };
        let (was, first) = self.ask(|desk, _| read(desk))?.context("the first habit isn't there")?;
        self.ask(|desk, cx| desk.tick_habit(&first, cx))?;
        self.until("ticked, it is done today", 3000, |desk| !was && read(desk).is_some_and(|(is_done, _)| is_done)).await?;
        self.ask(|desk, cx| desk.make_habit(None, cx))?;
        self.wait(200).await;
        self.types("Stretch").await?;
        self.picture("e2-a-new-habit")?;
        self.keys("enter")?;
        self.until("one is made by typing its name", 3000, |desk| desk.habits_of(now.year()).is_some_and(|all| all.habits.iter().any(|habit| habit.habit.is.name == "Stretch"))).await?;

        // The moods.
        self.just(Screen::Moods).await?;
        let mine = self.ask(|desk, _| desk.moods_of(now.year()).map(|all| all.moods.iter().map(|mood| mood.is.name.clone()).collect::<Vec<_>>()))?.unwrap_or_default();
        self.tell(&format!("there are moods to begin with ({})", mine.len()), !mine.is_empty());
        let mine = if mine.is_empty() {
            self.write(vec![new(Piece::Mood(Mood { name: "Calm".into(), colour: Colour(HUES[3]), face: "🙂".into(), feel: Feel::Good }))]).await?;
            vec!["Calm".to_owned()]
        } else {
            mine
        };
        let felt = (1..120_i64).filter(|back| back % 5 != 3).map(|back| {
            let many = 1 + (back % 3) as usize;
            let moods = (0..many).map(|nth| mine[(back as usize * 3 + nth * 2) % mine.len()].clone()).collect();
            let note = (back % 4 == 0).then(|| "A long walk by the river, and soup after it.".to_owned());
            new(Piece::Felt(Felt { day: days::after(now, -back), time: Some(time((9 + back % 12) as i8, 20, 0, 0)), moods, note }))
        });
        self.write(felt.collect()).await?;
        self.wait(600).await;
        let count = |desk: &Desk| desk.moods_of(now.year()).map_or(0, |all| all.felt.len());
        let before = self.ask(|desk, _| count(desk))?;
        self.ask(|desk, cx| {
            desk.pick_mood(&mine[0], cx);
            desk.drop_in(cx);
        })?;
        self.wait(260).await;
        self.picture("e3-a-marble-falls")?;
        self.until("a mood goes in the jar", 3000, |desk| count(desk) == before + 1).await?;
        self.wait(1500).await;
        for (view, name) in [(moods::View::Today, "e4-moods"), (moods::View::Year, "e5-moods-year"), (moods::View::Journal, "e6-journal"), (moods::View::Mine, "e7-own-moods")] {
            self.ask(|desk, cx| desk.look_at_moods(view, cx))?;
            self.wait(700).await;
            self.picture(name)?;
        }
        self.ask(|desk, cx| desk.look_at_moods(moods::View::Today, cx))?;

        // The calendar.
        self.just(Screen::Calendar).await?;
        for (view, name) in [(View::Month, "e8-month"), (View::Week, "e9-week"), (View::Day, "f0-day"), (View::Year, "f1-year")] {
            self.ask(|desk, cx| desk.look_at_days(view, cx))?;
            self.wait(700).await;
            self.picture(name)?;
        }
        self.ask(|desk, cx| desk.look_at_days(View::Month, cx))?;
        self.ask(|desk, cx| desk.type_in_calendar(Types::Add, cx))?;
        self.wait(100).await;
        self.types("Piano tomorrow at 15:00").await?;
        let is_piano = |desk: &Desk| desk.calendar_of(days::after(now, 1).year()).is_some_and(|all| all.events.iter().any(|event| event.is.name == "Piano" && event.is.time == Some(time(15, 0, 0, 0))));
        self.wait(400).await;
        let will = self.ask(|desk, cx| desk.calendar.will(cx).is_some())?;
        self.tell("what is typed shows what it will be", will);
        self.picture("f2-the-line")?;
        self.keys("enter")?;
        self.until("and enter puts it there", 3000, is_piano).await?;
        self.keys("escape")?;
        self.wait(200).await;
        self.keys("ctrl-z")?;
        self.until("ctrl-z takes it back", 3000, |desk| !is_piano(desk)).await?;
        self.keys("ctrl-y")?;
        self.until("ctrl-y brings it again", 3000, is_piano).await?;
        self.ask(|desk, cx| desk.new_on(now, Some((14 * 60, 15 * 60)), cx))?;
        self.wait(700).await;
        self.picture("f3-a-new-event")?;
        self.types("Tea").await?;
        self.keys("enter")?;
        self.until("an event is made beside its day", 3000, |desk| desk.calendar_of(now.year()).is_some_and(|all| all.events.iter().any(|event| event.is.name == "Tea"))).await?;

        // The notebook.
        let pages = self.write(vec![page("Places"), page("By the sea")]).await?;
        let blocks = LINES.map(|text| Write::Note(Note::Block { at: Spot { page: Some(pages[1].clone()), order: At::Last }, text: text.into() }));
        self.write(blocks.into()).await?;
        // One page in another is a line there.
        self.write(vec![Write::Note(Note::NewPage { at: Spot { page: Some(pages[1].clone()), order: At::Last }, name: "What to cook".into() })]).await?;
        self.just(Screen::Notebook).await?;
        let sea = pages[1].clone();
        self.ask(|desk, cx| desk.open_page(&sea, false, None, cx))?;
        self.wait(1200).await;
        self.picture("f4-a-page")?;
        self.typing_and_drawing(&sea).await?;

        // Four beside each other are small.
        for screen in [Screen::Moods, Screen::Calendar, Screen::Habits] {
            self.ask(|desk, cx| desk.open(screen, None, cx))?;
            self.wait(560).await;
        }
        self.wait(700).await;
        self.picture("f5-four")?;
        self.just(Screen::Calendar).await?;
        self.ask(|desk, cx| desk.open(Screen::Habits, None, cx))?;
        self.wait(1200).await;
        self.picture("f6-two")?;

        self.daily().await?;

        // From the top bar.
        for (pane, ..) in self.ask(|desk, _| desk.panes())? {
            self.ask(|desk, cx| desk.close(pane, cx))?;
        }
        self.wait(700).await;
        self.picture("f7-home")?;
        for screen in [Screen::Habits, Screen::Money, Screen::Moods, Screen::Calendar, Screen::Clock] {
            let chip = self.ask(|desk, _| desk.chip_spot(screen))?.with_context(|| format!("{} isn't in the bar", screen.name()))?;
            self.click(chip).await;
            self.now(&format!("{} in the bar opens its panel", screen.name()), |desk| desk.flap_is() == Some(screen) && desk.panes().is_empty())?;
            self.wait(900).await;
            self.picture(&format!("f8-{}", screen.id()))?;
        }
        self.keys("escape")?;
        self.until("escape puts it away", 1000, |desk| desk.flap_is().is_none() && desk.is_at_home()).await?;
        let chip = self.ask(|desk, _| desk.chip_spot(Screen::Calendar))?.context("the calendar isn't in the bar")?;
        self.click(chip).await;
        self.keys("enter")?;
        self.wait(140).await;
        self.picture("f9-it-grows")?;
        self.until("enter makes it the whole part", 1500, |desk| desk.flap_is().is_none() && desk.panes().iter().map(|(_, screen, _)| *screen).eq([Some(Screen::Calendar)])).await?;
        self.wait(700).await;
        self.picture("g0-grown")?;
        // With a reminder still to come Bombers would stay after the window has gone.
        self.elsewhere("quit").await.map(drop)
    }

    // With the mouse and the keys, as anybody would.
    async fn typing_and_drawing(&mut self, page: &str) -> anyhow::Result<()> {
        type Reads<T> = fn(&Notebook) -> T;
        fn read<T>(desk: &Desk, cx: &gpui::App, what: Reads<T>) -> Option<T> {
            desk.book_in_use().map(|book| what(book.read(cx)))
        }
        fn says(desk: &Desk, cx: &gpui::App, nth: usize) -> String {
            desk.book_in_use().and_then(|book| book.read(cx).block(nth)).unwrap_or_default().0
        }
        self.keys("alt-k")?;
        self.until("with a page open and nothing typed, Bombers' keys work", 1500, Desk::keys_are_out).await?;
        self.keys("escape")?;
        self.until("and escape too", 1500, Desk::keys_are_away).await?;
        let place = self.ask(|desk, cx| desk.book_in_use().and_then(|book| book.read(cx).block(1)))?.context("the page has no second line")?.1;
        self.click((place.x + 60.0, place.y + place.h / 2.0)).await;
        self.keys("end")?;
        self.types(" Soup first.").await?;
        let first = self.ask(|desk, cx| says(desk, cx, 1))?;
        self.tell(&format!("pressed, a line can be typed in: {first}"), first == format!("{} Soup first.", LINES[1]));
        self.keys("enter")?;
        self.types("- [ ] Matches").await?;
        self.picture("g1-typing")?;
        let made = self.ask(|desk, cx| says(desk, cx, 2))?;
        self.tell(&format!("enter makes a new one, and what is typed makes it a task: {made}"), made == "- [ ] Matches");
        self.keys("escape")?;
        self.wait(900).await;
        let is_kept = self.ask(|desk, cx| read(desk, cx, Notebook::is_kept))?;
        self.tell("and it is kept", is_kept == Some(true));

        // Drawing.
        let drawn = |desk: &Desk, cx: &gpui::App| read(desk, cx, Notebook::drawn).unwrap_or_default();
        let tool = |desk: &Desk, tool: Tool, cx: &mut gpui::App| {
            if let Some(book) = desk.book_in_use().cloned() {
                book.update(cx, |book, cx| {
                    if !book.pens.is_out() {
                        book.start_drawing(cx);
                    }
                    book.pens.tool = tool;
                    cx.notify();
                });
            }
        };
        let (left, top) = (place.x, place.y);
        let lines = [
            (Tool::Pen, (left + 20.0, top + 60.0), (left + 220.0, top + 110.0)),
            (Tool::Box, (left + 260.0, top + 60.0), (left + 420.0, top + 150.0)),
            (Tool::Marker, (left + 20.0, top + 170.0), (left + 300.0, top + 170.0)),
        ];
        for (nth, (is, from, to)) in lines.into_iter().enumerate() {
            self.ask(|desk, cx| tool(desk, is, cx))?;
            self.wait(120).await;
            self.drag(from, to).await;
            self.release(to).await;
            let many = self.ask(|desk, cx| drawn(desk, cx))?;
            self.tell(&format!("drawn with the mouse, {is:?} is kept"), many == nth + 1);
        }
        self.picture("g2-drawn")?;
        self.ask(|desk, cx| tool(desk, Tool::Eraser, cx))?;
        self.wait(120).await;
        let (_, from, to) = lines[0];
        let middle = ((from.0 + to.0) / 2.0, (from.1 + to.1) / 2.0);
        self.drag((middle.0, middle.1 - 30.0), (middle.0, middle.1 + 30.0)).await;
        self.release((middle.0, middle.1 + 30.0)).await;
        let many = self.ask(|desk, cx| drawn(desk, cx))?;
        self.tell("the eraser takes the line it goes over, and no other", many == 2);
        self.picture("g3-rubbed-out")?;
        self.keys("ctrl-z")?;
        self.wait(600).await;
        let many = self.ask(|desk, cx| drawn(desk, cx))?;
        self.tell("ctrl-z brings it back", many == 3);
        self.keys("ctrl-y")?;
        self.wait(600).await;
        let many = self.ask(|desk, cx| drawn(desk, cx))?;
        self.tell("ctrl-y takes it again", many == 2);
        self.keys("escape")?;
        self.wait(200).await;
        let is_out = self.ask(|desk, cx| read(desk, cx, |book| book.pens.is_out()))?;
        self.tell("escape puts the pens away", is_out == Some(false));
        self.just(Screen::Notebook).await?;
        self.ask(|desk, cx| desk.open_page(page, false, None, cx))?;
        self.wait(1200).await;
        let (many, made) = self.ask(|desk, cx| (drawn(desk, cx), says(desk, cx, 2)))?;
        self.tell("opened again, all of it is still there", many == 2 && made == "- [ ] Matches");
        self.picture("g4-opened-again")?;
        self.ask(|desk, cx| tool(desk, Tool::Pen, cx))?;
        self.wait(300).await;
        self.picture("g5-pens-in-a-wide-one")?;
        self.keys("escape")
    }

    pub(super) async fn shown(&mut self) -> anyhow::Result<()> {
        std::fs::create_dir_all(shots())?;
        self.wait(900).await;
        self.until("the weather is there", 4000, Desk::has_forecast).await?;
        self.picture("s0-home")?;
        // As it is told on the first start.
        let came = "Came over from the old Bombers: notes (12), days written down (9), moods (7), sets (5), people (3), to-dos (3), routines (2), timer lengths (2), \
            workouts (1), habits (1), events (1), drawings (1). Your notes as they were are in before-old-bombers.db, beside them. Delete it once all is well";
        let notice = Notice { section: NOTEBOOK.into(), text: came.into(), at: Timestamp::now() };
        self.ask(|desk, cx| desk.hear_notice(notice, cx))?;
        self.wait(13_000).await;
        self.now("what came over from the old Bombers stays until it is put away", |desk| desk.notices().len() == 1)?;
        self.picture("s0-came-over")?;
        self.ask(|desk, cx| desk.notices().first().map(|one| one.nth).into_iter().for_each(|nth| desk.done_with(nth, cx)))?;
        self.until("and then it goes", 2000, |desk| desk.notices().is_empty()).await?;
        for screen in [Screen::Weather, Screen::Music, Screen::Monitor] {
            self.just(screen).await?;
            self.wait(2200).await;
            self.picture(&format!("s1-{}", screen.id()))?;
        }
        self.weather().await?;
        for screen in [Screen::Weather, Screen::Music] {
            self.ask(|desk, cx| desk.open(screen, None, cx))?;
            self.wait(900).await;
        }
        self.picture("s2-beside-each-other")?;
        self.records().await
    }
}

impl Check<'_> {
    async fn weather(&mut self) -> anyhow::Result<()> {
        self.just(Screen::Weather).await?;
        self.until("the rain is there", 4000, |desk| desk.rain.has_hours()).await?;
        self.keys("right right right")?;
        let at = self.ask(|desk, _| desk.rain.at())?;
        self.tell("an arrow goes on by an hour", (2.9..=4.1).contains(&at));
        self.keys("space")?;
        self.wait(900).await;
        let (plays, on) = self.ask(|desk, _| (desk.rain.is_playing(), desk.rain.at()))?;
        self.tell("space plays the day", plays && on > at + 0.5);
        self.keys("space")?;
        self.now("and stops it", |desk| !desk.rain.is_playing())?;
        let line = self.ask(|desk, _| desk.rain.spot.get())?;
        let on_line = |along: f32| (line.x + line.w * along, line.y + line.h * 0.3);
        self.click(on_line(0.3)).await;
        self.drag(on_line(0.3), on_line(0.75)).await;
        self.release(on_line(0.75)).await;
        self.now("the mouse pulls it to any hour", |desk| (desk.rain.along() - 0.75).abs() < 0.02)?;
        self.picture("s3-later-rain")?;
        self.ask(|desk, cx| desk.find_town(cx))?;
        self.wait(200).await;
        self.types("Winder").await?;
        self.until("towns are found as they are typed", 3000, |desk| desk.found_towns().is_some_and(|towns| towns.is_ok_and(|towns| towns.len() == 2))).await?;
        self.wait(300).await;
        self.picture("s4-finding-a-town")?;
        self.keys("escape")?;
        self.now("escape puts them away", |desk| !desk.is_choosing_town())?;
        let chip = self.ask(|desk, _| desk.chip_spot(Screen::Weather))?.context("the weather isn't in the bar")?;
        self.click(chip).await;
        self.wait(700).await;
        self.now("the weather in the bar opens its panel", |desk| desk.flap_is() == Some(Screen::Weather))?;
        self.picture("s5-panel")?;
        self.keys("escape")?;
        self.wait(500).await;
        Ok(())
    }
}

// ---- what `--check-shown` shows ----

fn track(name: &str, artist: &str, length: Option<f64>) -> Track {
    let song = Song { title: name.into(), by: artist.into() };
    Track { from: format!("https://music.bombers.example/{}", name.replace(' ', "-")), song, album: None, cover: None, length }
}

fn weather(town: &Town) -> Weather {
    let zoned = jiff::Zoned::now();
    let skies = [Sky::Rain, Sky::Rain, Sky::Drizzle, Sky::Cloudy, Sky::Partly, Sky::Clear, Sky::Clear, Sky::Storm, Sky::Snow, Sky::Fog];
    let hours = (0..48_i64).filter_map(|nth| {
        let at = zoned.checked_add(jiff::Span::new().hours(nth)).ok()?;
        let hour = at.hour();
        let warmth = 9.0 + 5.0 * ((f64::from(hour) - 9.0) / 24.0 * std::f64::consts::TAU).sin();
        let sky = skies[(nth / 4) as usize % skies.len()];
        let wet = if matches!(sky, Sky::Rain | Sky::Drizzle | Sky::Storm) { 80.0 - (nth % 4) as f64 * 9.0 } else { 5.0 };
        Some(Hour { day: at.date(), time: at.time().with().minute(0).second(0).subsec_nanosecond(0).build().ok()?, sky, is_day: (7..20).contains(&hour), degrees: warmth, wet, rain: wet / 60.0, wind: 23.0, wind_from: 240.0 })
    });
    let days = (0..10_i64).map(|nth| Day {
        day: days::after(today(), nth),
        sky: skies[nth as usize],
        high: 13.0 + (nth * 3 % 7) as f64,
        low: 4.0 + (nth * 5 % 6) as f64,
        wet: [90.0, 80.0, 60.0, 20.0, 10.0, 0.0, 0.0, 70.0, 60.0, 10.0][nth as usize],
        wind: 12.0 + nth as f64 * 2.0,
        sunrise: Some(time(7, 48, 0, 0)),
        sunset: Some(time(16, 21, 0, 0)),
        moon: Moon { phase: (0.52 + nth as f64 / 29.5) % 1.0, rise: Some(time(16, 40, 0, 0)), set: Some(time(8, 5, 0, 0)) },
    });
    Weather {
        place: town.name.clone(),
        zone: TimeZone::system().iana_name().unwrap_or("UTC").into(),
        at: Timestamp::now(),
        now: Now { sky: Sky::Rain, is_day: true, degrees: 11.4, feels: 8.9, humidity: 81.0, wind: 23.0, wind_from: 240.0 },
        today: hours.clone().take(24).collect(),
        hours: hours.collect(),
        days: days.collect(),
    }
}

fn map(town: &Town) -> WeatherMap {
    let across = 24;
    let hours: Vec<Timestamp> = (0..24_i64).filter_map(|nth| Timestamp::from_second(Timestamp::now().as_second() / 3600 * 3600 + nth * 3600).ok()).collect();
    let rain = (0..hours.len()).map(|hour| {
        let middle = (4.0 + hour as f32 * 0.8, 10.0 + (hour as f32 * 0.4).sin() * 4.0);
        (0..across * across)
            .map(|nth| {
                let far = ((nth % across) as f32 - middle.0).hypot((nth / across) as f32 - middle.1);
                6.0 * (-(far / 3.2).powi(2)).exp()
            })
            .collect()
    });
    let shore = Outline { of: OutlineOf::Shore, points: (0..=20).map(|nth| (nth as f32 / 20.0, 0.7 + (nth as f32 * 0.6).sin() * 0.08)).collect() };
    let border = Outline { of: OutlineOf::Border, points: vec![(0.6, 0.0), (0.55, 0.2), (0.62, 0.45), (0.58, 0.68)] };
    let (north, south, west, east) = (town.north + 4.0, town.north - 4.0, town.east - 6.0, town.east + 6.0);
    WeatherMap { town: town.clone(), at: Timestamp::now(), across, north, south, west, east, hours, rain: rain.collect(), lines: vec![shore, border], no_lines: None }
}

pub(super) fn made_up() -> anyhow::Result<String> {
    let town = Town { name: "Harbour Town".into(), within: "Somewhere".into(), north: 50.0, east: 4.0 };
    let gigas = |much: f64| (much * 1_073_741_824.0) as u64;
    let songs = vec![
        track("Slow Lantern", "The Paper Boats", Some(214.0)),
        track("Under the Pier", "The Paper Boats", Some(187.0)),
        track("Nine Small Hills", "Marrow & Finch", Some(251.0)),
        track("Kettle Song", "Marrow & Finch", Some(162.0)),
    ];
    let stations = vec![track("Night Harbour", "Jazz", None), track("Radio Kite", "Pop", None)];
    let music = Music { now: Some(songs[0].clone()), index: Some(0), is_playing: true, position: 63.0, at: Some(Timestamp::now()), next: Some(songs[1].clone()), repeat: Repeat::Off, speed: 1.0, bands: vec![0.0; 10], ..Music::default() };
    let monitor = Monitor {
        processor: Processor { name: "A processor".into(), used: 37.0, cores: (0..12).map(|nth| (nth * 17 % 90) as f32 + 5.0).collect(), heat: Some(58.0) },
        memory: Room { used: gigas(18.4), all: gigas(32.0) },
        graphics: vec![Graphics { name: "A graphics card".into(), used: 22.0, memory: Room { used: gigas(3.1), all: gigas(8.0) }, heat: Some(49.0) }],
        disks: vec![Disk { name: "C:".into(), room: Room { used: gigas(610.0), all: gigas(953.0) } }, Disk { name: "D:".into(), room: Room { used: gigas(402.0), all: gigas(1862.0) } }],
        down: 2_400_000,
        up: 180_000,
        on_for: 93_000,
        programs: ["Browser", "Bombers", "Editor", "Music", "Windows"].iter().enumerate().map(|(nth, name)| Program { name: (*name).into(), count: nth as u32 * 3 + 1, used: 14.0 - nth as f32 * 2.7, memory: gigas(2.4 - nth as f64 * 0.4) }).collect(),
    };
    let spectrum = (0..64).map(|nth| (0.9 - nth as f32 / 90.0) * (0.6 + 0.4 * (nth as f32 * 0.9).sin())).collect();
    let all = [
        (See::Weather, Seen::Weather(weather(&town))),
        (See::WeatherMap, Seen::WeatherMap(map(&town))),
        (See::Towns { words: "Winder".into() }, Seen::Towns(vec![town.clone(), Town { name: "Windermere".into(), within: "Cumbria, England, United Kingdom".into(), north: 54.4, east: -2.9 }])),
        (See::Music, Seen::Music(music)),
        (See::Songs, Seen::Songs(Songs { list: songs.clone() })),
        (See::Stations, Seen::Stations(Stations { found: stations.clone(), kept: stations })),
        (See::Spectrum, Seen::Spectrum(spectrum)),
        (See::Monitor, Seen::Monitor(monitor)),
    ];
    Ok(serde_json::to_string(&all.map(|(see, seen)| serde_json::json!({ "see": see, "seen": seen })))?)
}
