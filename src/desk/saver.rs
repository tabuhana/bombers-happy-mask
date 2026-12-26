// The screensaver, and the launch screen with the same art. The art's letters come together, wave a while and fall apart, another
// way every time, over all of the window. A key or a press leaves it.

use std::rc::Rc;
use std::time::SystemTime;

use bombers_shared::State;
use gpui::{Bounds, Pixels, fill, size};

use super::*;
use crate::art::{self, Act, Art, Comes, Goes, Seen};
use crate::drops::Given;
use crate::terminal::Stamps;
use crate::theme::{Worn, blend, faint};

const FADES: Duration = Duration::from_millis(700);
const LAUNCH_FADES: Duration = Duration::from_millis(380);
// Home in 3D takes a moment longer to be there than the rest. The word doesn't wait for it any longer than this.
const WAITS_FOR_TOWN: Duration = Duration::from_millis(1500);
// How much of the window the art may take, and how big a letter gets.
const FILLS: (f32, f32) = (0.66, 0.56);
const LARGEST_LETTER: f32 = 18.0;
const DUST: u32 = 70;
const LARGEST_PICTURE: u32 = 600;

pub(super) struct Saver {
    pub(super) out: Fade,
    // The word while Bombers opens. It is over Home and in nobody's way.
    is_launch: bool,
    art: Rc<Art>,
    act: Act,
    began: Instant,
}

// Any two are different enough.
fn seed() -> u32 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(1, |since| since.subsec_nanos() ^ since.as_secs() as u32)
}

pub(super) fn read_art() -> Rc<Art> {
    let folder = crate::brain::home().inspect_err(|error| eprintln!("no folder to read art from: {error:#}")).ok();
    Rc::new(Art::of(folder.as_ref().map(|home| home.folder.as_path())))
}

// How big each letter is, in the screen's own dots.
fn letter(art: &Art, room: (f32, f32), scale: f32) -> (i32, i32) {
    let wide = (room.0 * FILLS.0 / art.size.0).min(room.1 * FILLS.1 / art.size.1 / 2.0).min(LARGEST_LETTER);
    let wide = (wide * scale).floor().max(1.0) as i32;
    (wide, wide * 2)
}

fn colour_of(seen: &Seen, worn: &Worn) -> Rgba {
    let lines = &worn.lines;
    let round = [worn.colours.accent, lines.magenta, lines.blue, lines.cyan];
    let at = seen.hue.rem_euclid(1.0) * round.len() as f32;
    let nth = at as usize % round.len();
    let colour = blend(round[nth], round[(nth + 1) % round.len()], at.fract());
    let hot = blend(lines.yellow, lines.red, 1.0 - seen.shows);
    faint(blend(colour, hot, seen.heat), seen.shows)
}

fn draw(art: &Art, act: Option<Act>, at: f32, worn: &Worn, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
    draw_ground(act.map(|_| at), worn, bounds, window);
    draw_letters(art, act, at, worn, bounds, window, cx);
}

// The ground, and the dust that drifts over it.
pub(super) fn draw_ground(dust: Option<f32>, worn: &Worn, bounds: Bounds<Pixels>, window: &mut Window) {
    let room = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    window.paint_quad(fill(bounds, Rgba { a: 1.0, ..worn.colours.plate }));
    if let Some(at) = dust {
        for nth in 0..DUST {
            let mote = art::mote(nth, at);
            let spot = bounds.origin + point(px(mote.at.0 * room.0), px(mote.at.1 * room.1));
            window.paint_quad(fill(Bounds::new(spot, size(px(mote.size), px(mote.size))), faint(worn.colours.ink_soft, mote.shows)));
        }
    }
}

// Without an act they are all there, for as long as it takes.
pub(super) fn draw_letters(art: &Art, act: Option<Act>, at: f32, worn: &Worn, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
    let scale = window.scale_factor();
    let room = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    let cell = letter(art, room, scale);
    let (wide, high) = (cell.0 as f32 / scale, cell.1 as f32 / scale);
    let dots = |n: f32| (n * scale).round() / scale;
    let middle = (dots(f32::from(bounds.origin.x) + room.0 / 2.0), dots(f32::from(bounds.origin.y) + room.1 / 2.0));
    let stamps = Stamps::new(cell, window);
    let mut put = |seen: Seen| {
        if seen.shows > 0.0 {
            let spot = point(px(middle.0 + seen.at.0 * wide), px(middle.1 + seen.at.1 * high));
            stamps.paint(seen.sign, spot, colour_of(&seen, worn), window, cx);
        }
    };
    match act {
        Some(act) => act.look(art, at, (room.0 / 2.0 / wide, room.1 / 2.0 / high)).for_each(&mut put),
        None => art.waits(at).for_each(&mut put),
    }
}

// ---- while Bombers opens ----

// The first thing in the window, until there is a Home to show.
pub struct Launch {
    worn: Worn,
    pub art: Rc<Art>,
    pub began: Instant,
}

impl Launch {
    // What the brain said last time is enough to know its colours.
    pub fn new(state: &State) -> Launch {
        Launch { worn: dress::worn_by(state), art: read_art(), began: Instant::now() }
    }
}

impl Render for Launch {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        wear(self.worn);
        window.request_animation_frame();
        let (art, at, worn) = (self.art.clone(), self.began.elapsed().as_secs_f32(), self.worn);
        let round = f32::from(around(INSET + RIM));
        div()
            .size_full()
            .relative()
            .child(canvas(|_, _, _| (), move |bounds, _, window, cx| draw(&art, None, at, &worn, bounds, window, cx)).absolute().size_full())
            .child(div().absolute().inset_0().rounded(px(round)).border_1().border_color(edge(false)))
            .child(div().absolute().inset_0().bg(window_shape(round)))
    }
}

impl Saver {
    pub(super) fn after(launch: (Rc<Art>, Instant)) -> Saver {
        let (art, began) = launch;
        Saver { out: Fade::still(true, LAUNCH_FADES), is_launch: true, art, act: Act::after(None, seed()), began }
    }

    // It hides everything, so nothing else has to be drawn.
    pub(super) fn hides_all(&self) -> bool {
        self.out.on && !self.out.is_moving()
    }

    pub(super) fn is_moving(&self) -> bool {
        self.out.on || self.out.is_moving()
    }

    pub(super) fn has_window(&self) -> bool {
        self.out.on && !self.is_launch
    }
}

impl Desk {
    pub(super) fn show_saver(&mut self, on: bool, cx: &mut Context<Self>) {
        if on && !self.saver.has_window() {
            self.put_panels_away(cx);
            self.saver = Saver { out: Fade::still(false, FADES), is_launch: false, art: read_art(), act: Act::after(None, seed()), began: Instant::now() };
        }
        self.saver.out.go(on);
        cx.notify();
    }

    // Before each frame: the word goes once there is something to see, and an act that is over makes room for the next.
    pub(super) fn keep_saver(&mut self) {
        let is_there = !self.in_3d() || self.town.shows.on || self.view != View::Home;
        let saver = &mut self.saver;
        if saver.is_launch {
            if is_there || self.opened.elapsed() > WAITS_FOR_TOWN {
                saver.out.go(false);
                if std::mem::take(&mut self.home.ready.icons_went) {
                    self.say("The icons by themselves left Home. Alt+Space has all of them");
                }
            }
        } else if saver.out.on && Act::is_over(saver.began.elapsed().as_secs_f32()) {
            (saver.act, saver.began) = (Act::after(Some(saver.act), seed()), Instant::now());
        }
    }

    // Nothing was done on this PC for that long. It never comes over a game, nor while something is held.
    pub(super) fn saver_by_itself(&mut self, idle: Duration, cx: &mut Context<Self>) {
        let after = self.brain.state.chosen.word("screensaver-after").and_then(|minutes| minutes.parse::<u64>().ok());
        let is_time = after.is_some_and(|minutes| idle >= Duration::from_secs(minutes * 60));
        if is_time && self.stage == Stage::Bombers && self.hand.is_none() && !self.saver.out.on {
            self.show_saver(true, cx);
        }
    }

    pub(super) fn draw_saver(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let out = self.saver.out.now();
        if out == 0.0 {
            return None;
        }
        let Saver { is_launch, ref art, act, began, .. } = self.saver;
        let (art, at, worn) = (art.clone(), began.elapsed().as_secs_f32(), worn());
        let act = (!is_launch).then_some(act);
        let song = self.saver.has_window().then(|| self.draw_song_below()).flatten();
        let saver = div()
            .id("screensaver")
            .absolute()
            .inset_0()
            .opacity(out)
            .when(self.saver.has_window(), |saver| saver.occlude().on_any_mouse_down(cx.listener(|desk, _, _, cx| desk.show_saver(false, cx))))
            .child(canvas(|_, _, _| (), move |bounds, _, window, cx| draw(&art, act, at, &worn, bounds, window, cx)).absolute().size_full())
            .children(song);
        Some(saver.into_any_element())
    }

    // What plays, below the art.
    fn draw_song_below(&self) -> Option<Div> {
        let music = self.music().filter(|music| music.is_playing)?;
        let track = music.now.as_ref()?;
        let song = column()
            .min_w_0()
            .child(one_line(strong(track.song.title.clone(), 1.05)))
            .children(player::by_whom(track).map(|by| one_line(words(by, 0.92).text_color(colours().ink_soft))));
        let line = row().max_w(px(460.0)).gap(px(14.0)).text_color(colours().ink).child(self.draw_cover(track, 48.0)).child(song);
        Some(row().absolute().left_0().right_0().bottom(px(46.0)).justify_center().child(line))
    }

    // ---- art of the user's own ----

    // Dropped on it, a text file is the art as it is, and a picture is made into letters. What was there stays beside it.
    pub(super) fn take_art(&mut self, given: Vec<Given>, cx: &mut Context<Self>) {
        let Some(given) = given.into_iter().next() else { return };
        let studio = self.home.ready.studio.clone();
        cx.spawn(async move |desk, cx| {
            let made = cx.background_spawn(async move {
                let bytes = match given {
                    Given::Path(path) => std::fs::read(path)?,
                    Given::Bytes { bytes, .. } => bytes,
                };
                let text = match studio.picture_of(&bytes, LARGEST_PICTURE) {
                    Ok(picture) => art::of_picture(picture.dimensions(), |x, y| picture.get_pixel(x, y).0),
                    Err(_) => String::from_utf8(bytes)?,
                };
                anyhow::ensure!(!Art::read(&text).letters.is_empty(), "there is nothing in it");
                art::keep(&crate::brain::home()?.folder, &text)
            });
            let made = made.await;
            let _ = desk.update(cx, |desk, cx| {
                match made {
                    Ok(()) => {
                        let act = Act { comes: Comes::Print, ..Act::after(None, seed()) };
                        (desk.saver.art, desk.saver.act, desk.saver.began) = (read_art(), act, Instant::now());
                    }
                    Err(error) => {
                        eprintln!("no art was made of it: {error:#}");
                        desk.say("That can’t be made into art");
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    // ---- for the self-check ----

    pub fn saver_is_out(&self) -> bool {
        self.saver.has_window() && !self.saver.out.is_moving()
    }

    pub fn saver_is_away(&self) -> bool {
        !self.saver.out.on && !self.saver.out.is_moving()
    }

    // An act of its choice, that far along.
    pub fn show_act(&mut self, comes: Comes, goes: Goes, at: f32) {
        self.saver.act = Act { comes, goes, seed: 11 };
        self.saver.began = Instant::now().checked_sub(Duration::from_secs_f32(at)).unwrap_or_else(Instant::now);
    }

    pub fn act(&self) -> (Act, usize) {
        (self.saver.act, self.saver.art.letters.len())
    }

    pub fn is_opening(&self) -> bool {
        self.saver.is_launch && self.saver.out.now() > 0.0
    }

    pub fn sit_idle(&mut self, minutes: u64, cx: &mut Context<Self>) {
        self.saver_by_itself(Duration::from_secs(minutes * 60), cx);
    }

    pub fn drop_art(&mut self, path: std::path::PathBuf, cx: &mut Context<Self>) {
        self.take_art(vec![Given::Path(path)], cx);
    }
}
