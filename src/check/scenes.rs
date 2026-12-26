// The widgets that are a small living scene: each of them in its sizes, with nothing in it and with a made-up day, in a few themes.

use bombers_shared::parts::{Aim, Note, Order as At, Piece, Spot, Timing, Write};

use bombers_shared::see::Sky;

use super::daily::{bank_book, food};
use super::parts::{HABITS, new, notebook, page};
use super::*;
use crate::board::{Face, Size, Widget};
use crate::days;
use crate::desk::moods::today;
use crate::scene::garden::{Plant, Today};
use crate::scene::{Calm, Grid, Hues, Inks, Moon, READS, Scene, Shows, Sun, balloon, bay, garden, paint, record};
use crate::theme::{Made, contrast};

const ALL: [Screen; 8] = [Screen::Weather, Screen::Clock, Screen::Habits, Screen::Music, Screen::Calendar, Screen::Money, Screen::Fitness, Screen::Notebook];
const LINES: [&str; 5] = ["- [x] Turn the compost", "- [ ] Fix the water butt tap", "- [ ] Ask about the **cold frame**", "- Order twine", "Seeds are on the list."];
const THEMES: [&str; 7] = ["happy-mask", "catppuccin-latte", "gruvbox", "tokyo-night", "harbour", "porch", "sea-wall"];

fn scene(screen: Screen, size: Size) -> Widget {
    Widget { face: Face::Scene, ..Widget::new(screen, size) }
}

// As many as there is room for, line by line.
fn laid(size: Size) -> Vec<(Widget, (f32, f32))> {
    let ((w, h), air) = (size.is(), 16.0);
    let across = ((1200.0 - air) / (w + air)).floor() as usize;
    let all = ALL.into_iter().filter(|screen| screen.sizes(Face::Scene).contains(&size)).enumerate();
    all.map(|(nth, screen)| (scene(screen, size), (air + (w + air) * (nth % across) as f32 + w / 2.0, 70.0 + (h + air) * (nth / across) as f32 + h / 2.0))).collect()
}

const SKIES: [Sky; 8] = [Sky::Clear, Sky::Partly, Sky::Cloudy, Sky::Fog, Sky::Drizzle, Sky::Rain, Sky::Snow, Sky::Storm];
// Night, dawn, day, and dusk, on a day in winter.
const TIMES: [f32; 6] = [2.0, 7.9, 9.0, 12.5, 16.1, 21.0];
const LIGHT: Sun = Sun { both: Some((8.0, 16.2)), is_up: true };

fn bay_at(sky: Sky, hour: f32) -> bay::Spec {
    let moon = Moon { full: 0.93, lit_left: true, rise: 17.5, set: 9.0 };
    bay::Spec { hour, sun: LIGHT, moon: Some(moon), sky, wind: 19.0, wind_from: 225.0, rain: 0.4, is_quiet: false }
}

// Where the words of one lie, about, in dots that are so many of a widget's own.
fn words_at(size: Size, dot: f32) -> (Grid, Vec<Calm>) {
    let (w, h) = size.is();
    let grid = Grid::covering(w as u32 - 8, h as u32 - 8, dot as u32, size);
    let calm = |x0: f32, y0: f32, x1: f32, y1: f32, is_top: bool| Calm { x0: (x0 / dot) as i32 - 2, x1: (x1 / dot) as i32 + 2, y0: (y0 / dot) as i32 - 2, y1: (y1 / dot) as i32 + 2, is_top };
    let (right, high) = (w - 19.0, h - 8.0);
    let lines = if size == Size::Wide { 46.0 } else { 32.0 };
    let foot = if size == Size::Big { calm(11.0, high - 78.0, right, high - 18.0, false) } else { calm(11.0, high - 15.0, 142.0, high - 4.0, false) };
    (grid, vec![calm(11.0, 9.0, 82.0, 9.0 + lines, true), calm(right - 54.0, 9.0, right, if size == Size::Big { 60.0 } else { 48.0 }, true), foot])
}

// What of a scene's words can't be read, on any dot under them and at several moments, a flash of lightning among them.
fn faint(scene: &Scene, words: &[(Calm, Inks)]) -> Option<f32> {
    let mut worst = f32::INFINITY;
    for time in [0.0, 3.0, 9.0, 17.0, 26.0, 38.0, 51.0, 52.0, 55.0] {
        let (dots, tones) = scene.at(time);
        for (rest, Inks { ink, soft }) in words {
            let mut seen = [false; 64];
            for y in rest.y0..=rest.y1 {
                for x in rest.x0..=rest.x1 {
                    if let Some(tone) = dots.get(x, y) {
                        seen[tone as usize] = true;
                    }
                }
            }
            for (tone, _) in seen.iter().enumerate().filter(|(_, seen)| **seen) {
                worst = worst.min(contrast(*ink, tones[tone])).min(contrast(*soft, tones[tone]));
            }
        }
    }
    (worst < READS).then_some(worst)
}

fn all_faint(hues: Hues) -> Vec<String> {
    let mut all = Vec::new();
    for size in Size::ALL {
        let mut look_at = |what: String, scene: Scene, words: &[(Calm, Inks)]| {
            if let Some(is) = faint(&scene, words) {
                all.push(format!("{what} {}: {is:.2}", size.name()));
            }
        };
        let (grid, rests) = words_at(size, 1.0);
        for sky in SKIES {
            for hour in TIMES {
                let spec = bay_at(sky, hour);
                let (_, says) = bay::look(&spec, hues, size == Size::Big);
                let words = [(rests[0], says.top), (rests[1], says.top), (rests[2], says.foot)];
                look_at(format!("{sky:?} at {hour}"), Shows::Bay(spec).scene(hues, grid, &rests, None), &words);
            }
        }
        let (grid, rests) = words_at(size, 2.0);
        for hour in TIMES {
            let spec = balloon::Spec { hour, sun: LIGHT, flights: vec![balloon::Flight::Comes(0.4)] };
            let (_, top) = balloon::look(&spec, hues);
            look_at(format!("the balloon at {hour}"), Shows::Balloons(spec).scene(hues, grid, &rests[..1], None), &[(rests[0], top)]);
            let plant = |today| Plant { colour: hues.red, kept: 120, run: 9, today };
            let spec = garden::Spec { hour, sun: LIGHT, plants: vec![plant(Today::Met), plant(Today::Nothing)] };
            let (_, says) = garden::look(&spec, hues);
            look_at(format!("the garden at {hour}"), Shows::Garden(spec).scene(hues, grid, &rests[..1], None), &[(rests[0], says.top)]);
        }
        let (_, inks) = record::look(hues);
        if size != Size::Big {
            let spec = record::Spec { song: Some(record::Song { gone: Some(0.4), plays: true }) };
            look_at("the record".into(), Shows::Record(spec).scene(hues, grid, &rests[..1], None), &[(rests[0], inks)]);
        }
    }
    all
}

// Every sky at every hour beside each other, twice as large as on a screen.
fn sheet_of_skies(hues: Hues, size: Size, time: f32, file: &Path) -> anyhow::Result<()> {
    let (grid, rests) = words_at(size, 1.0);
    let (w, h) = (grid.w as u32 * 2, grid.h as u32 * 2);
    let mut sheet = image::RgbaImage::new((w + 6) * TIMES.len() as u32, (h + 6) * SKIES.len() as u32);
    for (row, sky) in SKIES.into_iter().enumerate() {
        for (column, hour) in TIMES.into_iter().enumerate() {
            let scene = Shows::Bay(bay_at(sky, hour)).scene(hues, grid, &rests, None);
            let (dots, tones) = scene.at(time);
            let mut one = paint(&dots, tones, 2, (w, h));
            one.pixels_mut().for_each(|dot| dot.0.swap(0, 2));
            image::imageops::replace(&mut sheet, &one, i64::from(w + 6) * column as i64, i64::from(h + 6) * row as i64);
        }
    }
    image::DynamicImage::from(sheet).to_rgb8().save(file)?;
    Ok(())
}

impl Check<'_> {
    // In every theme, without a window.
    fn words_can_be_read(&mut self) -> anyhow::Result<()> {
        let themes = self.ask(|desk, _| desk.themes().to_vec())?;
        let began = Instant::now();
        let hues: Vec<_> = themes.iter().map(|theme| (theme.id.clone(), Hues::of(&theme.palette.sheet(Made::Solid), theme.palette.scenery))).collect();
        let faint: Vec<_> = hues.iter().flat_map(|(id, hues)| all_faint(*hues).into_iter().map(move |what| format!("{id}: {what}"))).collect();
        faint.iter().take(30).for_each(|what| eprintln!("[check] too faint: {what}"));
        self.tell(&format!("every word on a scene can be read in {} themes ({} can't, {} s)", themes.len(), faint.len(), began.elapsed().as_secs()), faint.is_empty() && themes.len() > 1);
        for (id, hues) in hues.iter().filter(|(id, _)| THEMES.contains(&id.as_str())) {
            sheet_of_skies(*hues, Size::Small, 0.0, &shots().join(format!("j7-skies-{id}.png")))?;
        }
        if let Some((_, hues)) = hues.iter().find(|(id, _)| id == THEMES[0]) {
            sheet_of_skies(*hues, Size::Wide, 30.0, &shots().join("j7-skies-wide.png"))?;
            sheet_of_skies(*hues, Size::Big, 30.0, &shots().join("j7-skies-big.png"))?;
        }
        Ok(())
    }

    // The weather there is, in its three sizes, and the hours of the big one.
    async fn bays(&mut self) -> anyhow::Result<()> {
        let all = [(Size::Small, (120.0, 160.0)), (Size::Wide, (440.0, 160.0)), (Size::Big, (820.0, 210.0))];
        self.lay(all.map(|(size, at)| (scene(Screen::Weather, size), at)).into()).await?;
        self.picture("j6-bay")?;
        let hour = |nth: f32| Desk::in_window((820.0 - 130.0 + 4.0 + 11.2 + (nth + 0.5) * 229.6 / 24.0, 210.0 + 120.0 - 40.0));
        self.point(hour(9.0)).await;
        self.until("the big one goes to the hour under the mouse", 2000, |desk| desk.pulled_hour() == 9).await?;
        self.wait(100).await;
        self.picture("j6-bay-rolls")?;
        self.wait(500).await;
        self.picture("j6-bay-later")?;
        self.point(Desk::in_window((400.0, 500.0))).await;
        self.until("and back to now", 2000, |desk| desk.pulled_hour() == 0).await?;
        Ok(())
    }

    async fn lay(&mut self, all: Vec<(Widget, (f32, f32))>) -> anyhow::Result<()> {
        let many = all.len();
        self.ask(|desk, cx| desk.lay_widgets(all, cx))?;
        self.wait(700).await;
        self.now(&format!("{many} scenes are drawn"), |desk| desk.scenes_are().0 == many)
    }

    // The record that is on. What plays is made up, in `--check-shown`.
    pub(super) async fn records(&mut self) -> anyhow::Result<()> {
        play::take_keyboard();
        self.just(Screen::Music).await?;
        self.press("alt-w").await?;
        self.until("Home", 2000, Desk::is_at_home).await?;
        let all = [(Size::Small, (120.0, 160.0)), (Size::Wide, (440.0, 160.0)), (Size::Big, (820.0, 210.0))];
        self.lay(all.map(|(size, at)| (scene(Screen::Music, size), at)).into()).await?;
        self.wait(900).await;
        self.picture("j5-records")?;
        self.bays().await
    }

    pub(super) async fn scenes(&mut self) -> anyhow::Result<()> {
        std::fs::create_dir_all(shots())?;
        self.wait(900).await;
        self.words_can_be_read()?;
        play::take_keyboard();
        for size in Size::ALL {
            self.lay(laid(size)).await?;
            self.picture(&format!("j0-empty-{}", size.name().to_lowercase()))?;
        }

        let now = today();
        let mut ids = Vec::new();
        for all in notebook() {
            ids = self.write(all).await?;
        }
        let aims = [(1, 8.0, false), (3, 2.0, true)];
        self.write(aims.map(|(nth, amount, is_most)| new(Piece::Aim(Aim { habit: ids[nth].clone(), from: days::after(now, -200), amount, is_most, steps: None }))).into()).await?;
        let ticks = (0..200_i64).flat_map(|back| {
            ids.iter().enumerate().filter(move |(nth, _)| (back + *nth as i64 * 3) % (5 + *nth as i64 * 4) != 3).map(move |(nth, habit)| {
                let count = match nth {
                    1 if back == 0 => 3.0,
                    1 => 8.0,
                    _ => 1.0,
                };
                Write::Tick { habit: habit.clone(), day: days::after(now, -back), count: Some(count) }
            })
        });
        self.write(ticks.collect()).await?;
        self.write(bank_book()).await?;
        self.write(food()).await?;
        let pages = self.write(vec![page("Garden plan, spring")]).await?;
        self.write(LINES.map(|text| Write::Note(Note::Block { at: Spot { page: Some(pages[0].clone()), order: At::Last }, text: text.into() })).into()).await?;
        for (name, long) in [("Bread", 4800), ("Laundry", 2700), ("Eggs", 420)] {
            self.ask(|desk, cx| desk.time_it(Timing::Timer { name: name.into(), seconds: long }, cx))?;
        }
        self.until("everything is written", 6000, |desk| desk.habits_of(now.year()).is_some_and(|all| all.habits.len() == HABITS.len()) && desk.clock_seen().is_some_and(|clock| clock.timers.len() == 3)).await?;

        for theme in THEMES {
            self.ask(|desk, cx| desk.choose_theme(None, Some(theme), cx))?;
            self.wait(900).await;
            for size in Size::ALL {
                self.lay(laid(size)).await?;
                self.picture(&format!("j1-{theme}-{}", size.name().to_lowercase()))?;
            }
        }
        self.ask(|desk, cx| desk.choose_theme(None, Some(THEMES[0]), cx))?;

        // Until it wears that.
        self.wait(1500).await;
        // They live as long as somebody sees them.
        let last = |desk: &Desk| desk.scenes_are().2.last().copied().unwrap_or_default();
        let (from, _) = (self.ask(|desk, _| last(desk))?, self.ask(|desk, _| desk.frames())?);
        self.wait(2000).await;
        let (to, drawn) = (self.ask(|desk, _| last(desk))?, self.ask(|desk, _| desk.frames().0)?);
        let moves = self.ask(|desk, _| desk.what_moves())?;
        self.tell(&format!("they go on by eight pictures a second ({} in 2 s, and the window drew {} times {moves:?})", to - from, drawn), (13.0..=18.0).contains(&(to - from)) && drawn < 40);
        self.ask(|desk, cx| desk.open(Screen::Monitor, None, cx))?;
        self.wait(900).await;
        let from = self.ask(|desk, _| last(desk))?;
        self.wait(1000).await;
        self.now("under a pane they stand still", |desk| last(desk) == from)?;
        self.press("alt-w").await?;
        self.until("Home again", 2000, Desk::is_at_home).await?;
        crate::calm::say(Some(true));
        self.wait(700).await;
        let from = self.ask(|desk, _| last(desk))?;
        self.wait(1000).await;
        self.now("with Windows showing less movement they stand still too", |desk| last(desk) == from)?;
        crate::calm::say(None);

        // What is pressed on one is that, and not the widget.
        self.lay(vec![(scene(Screen::Clock, Size::Big), (300.0, 300.0)), (scene(Screen::Notebook, Size::Big), (700.0, 300.0))]).await?;
        let spot = |x: f32, y: f32| Desk::in_window((x, y));
        let runs = |desk: &Desk| desk.clock_seen().is_some_and(|clock| clock.timers.iter().all(|timer| matches!(timer.runs, bombers_shared::parts::Runs::Until(_))));
        self.click(spot(300.0 - 130.0 + 46.0, 300.0 - 120.0 + 117.0)).await;
        self.until("Pause pauses the timer", 2000, |desk| !runs(desk) && desk.is_at_home()).await?;
        self.picture("j2-paused")?;
        self.click(spot(700.0 - 130.0 + 44.0, 300.0 - 120.0 + 76.0)).await;
        self.wait(500).await;
        self.now("a box on the note is ticked", |desk| desk.is_at_home() && desk.note_on_home().is_some_and(|lines| lines.iter().filter(|line| line.starts_with("- [x]")).count() == 2))?;
        self.picture("j3-ticked")?;
        self.click(spot(300.0 + 60.0, 300.0 + 60.0)).await;
        self.until("anywhere else it opens the part", 2000, |desk| desk.panes().iter().any(|(_, screen, _)| *screen == Some(Screen::Clock))).await?;
        self.press("alt-w").await?;
        self.until("and Home again", 2000, Desk::is_at_home).await?;

        // On the shelf, live, with the plain ones over them.
        self.ask(|desk, cx| desk.arrange_home(true, cx))?;
        self.ask(|desk, cx| desk.show_shelf(0, cx))?;
        self.wait(500).await;
        for screen in ALL {
            self.ask(|desk, cx| desk.show_sizes_of(screen, cx))?;
            self.wait(900).await;
            self.picture(&format!("j4-{}", screen.id()))?;
        }
        self.elsewhere("quit").await.map(drop)
    }
}
