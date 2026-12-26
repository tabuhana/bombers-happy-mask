// The small pictures of the widgets that have one (see `scene.rs`), each kept until what it shows is another. Those that move are drawn
// eight times a second while somebody sees them, and stand still where Windows is set to show less movement.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::prelude::*;
use gpui::{Bounds, Context, Corners, Pixels, RenderImage, Task, Window, canvas, point, px, size};
use image::imageops::FilterType;

use super::Desk;
use crate::calm;
use crate::look::ease;
use crate::scene::{self, Calm, Grid, Hues, Scene, Shows, record::Label};

const EACH: Duration = Duration::from_millis(125);
// Then the time begins again: a dot's place can't be told from a number that is too large.
const LONGEST: f64 = 65_536.0;
const EACH_SECOND: Duration = Duration::from_secs(1);
// The moment it stands still at.
const STILL: f32 = 30.0;
// One nobody drew for so many frames goes.
const KEPT_FOR: u64 = 240;
// How far words stay from what is drawn, in dots.
const APART: i32 = 2;

// Where the words lie in this frame, and whether that is at the top. They are told before anything is painted.
pub type Rests = Rc<RefCell<Vec<(Bounds<Pixels>, bool)>>>;

struct Kept {
    shows: Shows,
    hues: Hues,
    grid: Grid,
    rests: Vec<Calm>,
    has_label: bool,
    scene: Scene,
    // At which moment, how big a dot, and how big all of it.
    drawn: Option<((f32, u32, u32, u32), Arc<RenderImage>)>,
    used: u64,
}

// The cover of a song, as many dots across.
type Cover = (String, u32);

// The hour the mouse is on in the big Weather. 0 is now.
#[derive(Default)]
pub(super) struct PulledHour {
    nth: usize,
    // What the number was before, and since when it rolls.
    was: Option<(String, Instant)>,
}

const ROLLS: Duration = Duration::from_millis(240);

impl PulledHour {
    pub(super) fn is_moving(&self) -> bool {
        self.was.as_ref().is_some_and(|(_, since)| since.elapsed() < ROLLS)
    }
}

pub struct Scenes {
    kept: Rc<RefCell<HashMap<u32, Kept>>>,
    // One that can't be read stays none.
    covers: HashMap<Cover, Option<Label>>,
    wanted: RefCell<Vec<Cover>>,
    from: Instant,
    frame: u64,
    pub scale: f32,
    pub(super) hour: PulledHour,
    ticks: Option<(Duration, Task<()>)>,
}

impl Scenes {
    pub(super) fn new() -> Scenes {
        Scenes { kept: Rc::default(), covers: HashMap::new(), wanted: RefCell::default(), from: Instant::now(), frame: 0, scale: 1.0, hour: PulledHour::default(), ticks: None }
    }

    fn begin(&mut self, window: &mut Window) {
        self.scale = window.scale_factor();
        self.frame += 1;
        let frame = self.frame;
        self.kept.borrow_mut().retain(|_, kept| {
            let stays = frame - kept.used < KEPT_FOR;
            if let Some((_, old)) = kept.drawn.take_if(|_| !stays) {
                let _ = window.drop_image(old);
            }
            stays
        });
    }

    // How soon it is another picture, by what was drawn last.
    fn each(&self) -> Option<Duration> {
        let kept = self.kept.borrow();
        let mut shown = kept.values().filter(|kept| kept.used + 1 >= self.frame);
        if !calm::is_on() {
            return shown.any(|kept| kept.scene.moves).then_some(EACH);
        }
        // How far a song is goes on.
        shown.any(|kept| kept.shows.is_playing()).then_some(EACH_SECOND)
    }

    pub fn cover(&self, file: &str, across: u32) -> Option<Label> {
        let cover = (file.to_owned(), across);
        match self.covers.get(&cover) {
            Some(label) => label.clone(),
            None => {
                self.wanted.borrow_mut().push(cover);
                None
            }
        }
    }

    // Fills whatever it is put in. `dot` is how many of the screen's own dots one of the picture's is.
    pub fn picture(&self, id: u32, shows: Shows, hues: Hues, of: crate::board::Size, dot: u32, round: Pixels, rests: Rests, label: Option<Label>) -> impl IntoElement + use<> {
        let (all, frame) = (self.kept.clone(), self.frame);
        let time = if calm::is_on() { STILL } else { (self.from.elapsed().as_secs_f64() * 8.0 % LONGEST).floor() as f32 };
        let paint = move |at: Bounds<Pixels>, window: &mut Window| {
            let scale = window.scale_factor();
            let real = |is: Pixels| (f32::from(is) * scale).round();
            let (left, top) = (real(at.origin.x), real(at.origin.y));
            let (w, h) = ((real(at.origin.x + at.size.width) - left) as u32, (real(at.origin.y + at.size.height) - top) as u32);
            if w < dot * 8 || h < dot * 8 {
                return;
            }
            let grid = Grid::covering(w, h, dot, of);
            let dots = |is: Pixels, from: f32| (f32::from(is) * scale - from) / dot as f32;
            let told = rests.take();
            let calms = told.iter().map(|(words, is_top)| Calm {
                x0: dots(words.left(), left).floor() as i32 - APART,
                x1: dots(words.right(), left).ceil() as i32 - 1 + APART,
                y0: dots(words.top(), top).floor() as i32 - APART,
                y1: dots(words.bottom(), top).ceil() as i32 - 1 + APART,
                is_top: *is_top,
            });
            let calms: Vec<Calm> = calms.collect();
            let mut all = all.borrow_mut();
            let is_same = |kept: &Kept| (&kept.shows, kept.hues, kept.grid, &kept.rests, kept.has_label) == (&shows, hues, grid, &calms, label.is_some());
            if !all.get(&id).is_some_and(is_same) {
                let scene = shows.scene(hues, grid, &calms, label.clone());
                if scene.moves {
                    // Somebody has to begin counting.
                    window.on_next_frame(|window, _| window.refresh());
                }
                let old = all.remove(&id).and_then(|kept| kept.drawn);
                if let Some((_, old)) = old {
                    let _ = window.drop_image(old);
                }
                all.insert(id, Kept { shows: shows.clone(), hues, grid, rests: calms, has_label: label.is_some(), scene, drawn: None, used: frame });
            }
            let Some(kept) = all.get_mut(&id) else { return };
            kept.used = frame;
            let is = (if kept.scene.moves { time } else { STILL }, dot, w, h);
            if kept.drawn.as_ref().is_none_or(|(was, _)| *was != is) {
                let (dots, tones) = kept.scene.at(is.0);
                let new = Arc::new(RenderImage::new(vec![image::Frame::new(scene::paint(&dots, tones, dot, (w, h)))]));
                if let Some((_, old)) = kept.drawn.replace((is, new)) {
                    let _ = window.drop_image(old);
                }
            }
            if let Some((_, picture)) = &kept.drawn {
                let there = Bounds::new(point(px(left / scale), px(top / scale)), size(px(w as f32 / scale), px(h as f32 / scale)));
                if let Err(error) = window.paint_image(there, there, Corners::all(round), picture.clone(), 0, false) {
                    eprintln!("a widget's picture can't be drawn: {error}");
                }
            }
        };
        canvas(|_, _, _| (), move |at, _, window, _| paint(at, window)).absolute().inset_0()
    }
}

fn read(file: &str, across: u32) -> anyhow::Result<image::RgbaImage> {
    let picture = image::ImageReader::open(file)?.with_guessed_format()?.decode()?;
    Ok(picture.resize_to_fill(across, across, FilterType::Triangle).into_rgba8())
}

impl Desk {
    pub fn pulled_hour(&self) -> usize {
        self.scenes.hour.nth
    }

    // The number that rolls away, and how far it is.
    pub fn rolls_from(&self) -> Option<(&str, f32)> {
        let (was, since) = self.scenes.hour.was.as_ref()?;
        let along = since.elapsed().as_secs_f32() / ROLLS.as_secs_f32();
        (along < 1.0 && !calm::is_on()).then(|| (was.as_str(), ease(along)))
    }

    pub fn pull_to_hour(&mut self, nth: usize, was: String, cx: &mut Context<Self>) {
        if self.scenes.hour.nth != nth {
            self.scenes.hour = PulledHour { nth, was: Some((was, Instant::now())) };
            cx.notify();
        }
    }

    // Before each frame.
    pub(super) fn keep_scenes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.scenes.begin(window);
        for (file, across) in self.scenes.wanted.take() {
            self.scenes.covers.insert((file.clone(), across), None);
            cx.spawn(async move |desk, cx| {
                let from = file.clone();
                let label = cx.background_spawn(async move { read(&from, across) }).await;
                let _ = desk.update(cx, |desk, cx| {
                    match label {
                        Ok(label) => drop(desk.scenes.covers.insert((file, across), Some(Arc::new(label)))),
                        Err(error) => eprintln!("a cover can't be read for its label: {error:#}"),
                    }
                    cx.notify();
                });
            })
            .detach();
        }
        let each = self.scenes.each().filter(|_| self.flat_is_seen());
        if each == self.scenes.ticks.as_ref().map(|(each, _)| *each) {
            return;
        }
        self.scenes.ticks = each.map(|each| {
            let task = cx.spawn(async move |desk, cx| {
                loop {
                    cx.background_executor().timer(each).await;
                    if desk.update(cx, |_, cx| cx.notify()).is_err() {
                        return;
                    }
                }
            });
            (each, task)
        });
    }

    // ---- for the self-check ----

    // How many are drawn, how many of those move, and at which moment each was drawn last.
    pub fn scenes_are(&self) -> (usize, usize, Vec<f32>) {
        let kept = self.scenes.kept.borrow();
        let shown: Vec<&Kept> = kept.values().filter(|kept| kept.used == self.scenes.frame).collect();
        let mut times: Vec<f32> = shown.iter().filter_map(|kept| kept.drawn.as_ref()).map(|((time, ..), _)| *time).collect();
        times.sort_by(f32::total_cmp);
        (shown.len(), shown.iter().filter(|kept| kept.scene.moves).count(), times)
    }
}
