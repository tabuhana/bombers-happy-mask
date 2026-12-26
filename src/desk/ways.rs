// The way from Home to the games desk, and back. It is one movement: whatever is left becomes the picture on a screen, and where one
// page takes over from another, that picture fills the window and nothing moves.
//
// From the flat Home or the panes a picture is taken of them. It lies on the desk's computer, and the desk's camera goes back from there.
// From Home in 3D its own camera goes into its television, which shows the games menu, and the desk goes on from its computer.

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use gpui_renderer_d3d11::{Picture, picture_taken, window_hole, window_picture};
use image::codecs::jpeg::JpegEncoder;
use image::{ExtendedColorType, RgbImage};
use serde_json::json;

use super::*;
use crate::film;

// Something of it didn't answer. Then it fades, as it does for those who want less movement.
const LONGEST: Duration = Duration::from_secs(3);
// Home was hidden, and what is on it is made when it is seen. Nobody sees it draw these.
const DRAWN_BEFORE: u8 = 2;
// The camera goes on for about so long after one page has taken over. Any key ends that.
const GOES_ON: Duration = Duration::from_millis(600);
// Home has become small on the glass by then, and the menu comes over it.
const MENU_COMES: Duration = Duration::from_millis(420);
// How long the desk is told to stand still, which ends whatever it is doing.
const STANDS: Duration = Duration::from_millis(150);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Room {
    // The flat Home, or the panes.
    Flat,
    Town,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    In(Room),
    Out(Room),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    Waits,
    // So many more frames, and in the last the picture is taken.
    Draws(u8),
    // It is made into something a page can take.
    Makes,
    Told,
}

enum Film {
    // There is none to be seen.
    No,
    Asked,
    Came(Option<Vec<u8>>),
}

pub(super) struct Ways {
    now: Option<(Way, Step)>,
    since: Instant,
    film: Film,
    dots: Option<Picture>,
    // The picture both pages get.
    address: Option<Rc<str>>,
    makes: Option<Task<()>>,
    town_is_told: bool,
    // The picture fills the window there.
    town_is_in: bool,
    desk_is_in: bool,
    // One page has taken over, and its camera still goes.
    goes_on: Option<Instant>,
    menu_comes: Option<Instant>,
    skips: bool,
    stands_until: Option<Instant>,
    told_still: Option<bool>,
    // For the self-check: those that were gone to their end.
    gone: Vec<&'static str>,
}

impl Ways {
    pub(super) fn new() -> Ways {
        Ways {
            now: None,
            since: Instant::now(),
            film: Film::No,
            dots: None,
            address: None,
            makes: None,
            town_is_told: false,
            town_is_in: false,
            desk_is_in: false,
            goes_on: None,
            menu_comes: None,
            skips: false,
            stands_until: None,
            told_still: None,
            gone: Vec::new(),
        }
    }

    fn begin(&mut self, way: Way) {
        // One that nobody came for.
        drop(picture_taken());
        *self = Ways { now: Some((way, Step::Waits)), told_still: self.told_still, gone: std::mem::take(&mut self.gone), ..Ways::new() };
    }

    pub(super) fn is_on(&self) -> bool {
        self.now.is_some()
    }

    // What was there before Games still has the window.
    pub(super) fn is_going_in(&self) -> bool {
        matches!(self.now, Some((Way::In(_), _)))
    }

    pub(super) fn is_going_out(&self) -> bool {
        matches!(self.now, Some((Way::Out(_), _)))
    }

    // Home in 3D has to draw, and is under the desk.
    pub(super) fn needs_town(&self) -> bool {
        self.now.is_some_and(|(way, _)| way == Way::Out(Room::Town))
    }

    // Home is drawn in this frame though the desk hides it.
    pub(super) fn draws_home(&self) -> bool {
        matches!(self.now, Some((Way::Out(Room::Flat), Step::Draws(_))))
    }

    // Everything under it is in the picture.
    pub(super) fn draw(&self) -> Option<Div> {
        matches!(self.now, Some((_, Step::Draws(0)))).then(|| div().absolute().size_full().bg(window_picture()))
    }

    // Under the rim too: what isn't to be seen yet is gone again before anybody does.
    pub(super) fn draw_over_home(&self) -> Option<Div> {
        self.draws_home().then(|| div().absolute().inset_0().bg(window_hole(0.0)))
    }

    pub(super) fn is_moving(&self) -> bool {
        self.now.is_some() || self.goes_on.is_some() || self.stands_until.is_some() || self.menu_comes.is_some()
    }

    // The menu may go onto the glass, and it comes over what is there.
    pub(super) fn lets_menu_on(&self) -> bool {
        self.now.is_none() && self.menu_comes.is_none_or(|at| Instant::now() >= at)
    }

    pub(super) fn menu_fades(&mut self) -> bool {
        self.menu_comes.take().is_some()
    }

    pub(super) fn page_is_new(&mut self) {
        self.told_still = None;
    }
}

fn tell_desk(words: serde_json::Value) {
    play::order(Order::TellTable(words.to_string()));
}

fn tell_town(words: serde_json::Value) {
    play::order(Order::TellTown(words.to_string()));
}

// The window as it was, over the wallpaper that moves where that is seen through it.
fn composed(picture: Picture, film: Option<Vec<u8>>) -> anyhow::Result<String> {
    let (wide, high) = (picture.wide, picture.high);
    let under = match film {
        Some(film) => {
            let film = image::load_from_memory(&film)?;
            let film = if (film.width(), film.height()) == (wide, high) { film } else { film.resize_exact(wide, high, image::imageops::FilterType::Triangle) };
            film.into_rgb8()
        }
        None => RgbImage::new(wide, high),
    };
    let mut all = under.into_raw();
    for (dot, over) in all.chunks_exact_mut(3).zip(picture.dots.chunks_exact(4)) {
        let shows = 255 - u32::from(over[3]);
        for (part, over) in dot.iter_mut().zip([over[2], over[1], over[0]]) {
            *part = (u32::from(over) + (u32::from(*part) * shows + 127) / 255).min(255) as u8;
        }
    }
    let mut jpeg = Vec::new();
    JpegEncoder::new_with_quality(&mut jpeg, 92).encode(&all, wide, high, ExtendedColorType::Rgb8)?;
    Ok(format!("data:image/jpeg;base64,{}", BASE64_STANDARD.encode(jpeg)))
}

impl Desk {
    fn is_in_town(&self) -> bool {
        self.in_3d() && self.view == View::Home && self.town.is_ready()
    }

    // Games was asked for. While less movement is wanted, one fades into the other.
    pub(super) fn begin_way_in(&mut self) {
        if crate::calm::is_on() || self.stage != Stage::Bombers || self.table.shows.now() > 0.0 {
            return;
        }
        let from = if self.is_in_town() { Room::Town } else { Room::Flat };
        // One of them is on its way already.
        let shown = self.town.shows.now();
        if shown != if from == Room::Town { 1.0 } else { 0.0 } {
            return;
        }
        self.ways.begin(Way::In(from));
        if from == Room::Town {
            tell_town(json!({ "flies": "in" }));
        }
    }

    // Out of the games, to where they were opened from. False if it can't be this way.
    fn begin_way_out(&mut self, cx: &mut Context<Self>) -> bool {
        let is_at_desk = self.is_at_table() && self.table.hides_all() && self.table.hears();
        let is_in_menu = self.menu_is_on() && self.menu_hides() && self.table.out_is_free();
        let from = if self.is_in_town() { Room::Town } else { Room::Flat };
        // From the menu to the flat Home the computer has only something else on its screen.
        let can = if from == Room::Town { is_at_desk || is_in_menu } else { is_at_desk && !self.town.shows.on };
        if self.ways.is_on() || !can || crate::calm::is_on() {
            return false;
        }
        self.leave_games_closed();
        self.ways.begin(Way::Out(from));
        if is_in_menu {
            self.menu.hold();
            self.ways.desk_is_in = true;
        }
        cx.notify();
        true
    }

    // To where the games were opened from.
    pub(super) fn leave_games(&mut self, cx: &mut Context<Self>) {
        if !self.begin_way_out(cx) {
            self.show_games(false, cx);
        }
    }

    // Something else is wanted meanwhile.
    pub(super) fn end_way(&mut self) {
        if self.ways.now.is_some_and(|(way, _)| matches!(way, Way::In(Room::Town) | Way::Out(Room::Town))) {
            tell_town(json!({ "flies": "home" }));
        }
        let (told_still, gone) = (self.ways.told_still, std::mem::take(&mut self.ways.gone));
        self.ways = Ways { told_still, gone, ..Ways::new() };
    }

    // Any key while it moves. True if it was for that.
    pub(super) fn skip_way(&mut self, is_held: bool) -> bool {
        if self.stage != Stage::Bombers || !(self.ways.is_on() || self.ways.goes_on.is_some()) {
            return false;
        }
        // The key that began it, still down.
        if !is_held && !self.ways.skips {
            (self.ways.skips, self.ways.goes_on) = (true, None);
            tell_town(json!({ "skip": true }));
            self.ways.stands_until = Some(Instant::now() + STANDS);
        }
        true
    }

    // Before each frame, after Home in 3D and before the desk have been told what they have to know.
    pub(super) fn keep_way(&mut self, scale: f32, cx: &mut Context<Self>) {
        let now = Instant::now();
        let ways = &mut self.ways;
        ways.stands_until = ways.stands_until.filter(|until| now < *until);
        ways.goes_on = ways.goes_on.filter(|since| since.elapsed() < GOES_ON);
        let is_still = crate::calm::is_on() || ways.stands_until.is_some();
        if self.table.hears() && ways.told_still != Some(is_still) {
            ways.told_still = Some(is_still);
            tell_desk(json!({ "still": is_still }));
        }
        let Some((way, step)) = ways.now else { return };
        // A game was started from somewhere else meanwhile.
        if self.stage != Stage::Bombers {
            return self.end_way();
        }
        // For the page itself there is a limit of its own.
        let waits_for_page = way == Way::In(Room::Flat) && step == Step::Waits || way == Way::In(Room::Town) && self.ways.town_is_in && !self.table.is_ready();
        if waits_for_page {
            self.ways.since = now;
        } else if self.ways.since.elapsed() > LONGEST {
            eprintln!("the way {way:?} stopped at {step:?}");
            return self.give_way_up(cx);
        }
        let next = match (way, step) {
            (Way::In(Room::Flat), Step::Waits) => {
                if !self.table.is_ready() || !self.pages_are_covered() || self.is_all_hidden() {
                    return;
                }
                if self.films.shows.now() > 0.0 {
                    self.ways.film = Film::Asked;
                    play::order(Order::Film(film::Order::Now));
                }
                Step::Draws(0)
            }
            (Way::Out(Room::Flat), Step::Waits) => Step::Draws(DRAWN_BEFORE),
            (_, Step::Draws(left)) if left > 0 => Step::Draws(left - 1),
            (_, Step::Draws(_)) => match picture_taken() {
                Some(Ok(picture)) => {
                    self.ways.dots = Some(picture);
                    Step::Makes
                }
                Some(Err(error)) => {
                    eprintln!("the window can't take a picture of itself: {error:#}");
                    return self.give_way_up(cx);
                }
                None => return,
            },
            (Way::In(Room::Flat) | Way::Out(Room::Flat), Step::Makes) => {
                self.make_home_picture(cx);
                return self.go_on_with(way, cx);
            }
            (Way::In(Room::Town) | Way::Out(Room::Town), Step::Waits) => {
                if !self.menu.is_read() {
                    return;
                }
                self.make_menu_picture(scale, cx);
                Step::Makes
            }
            (Way::In(Room::Town) | Way::Out(Room::Town), Step::Makes) => return self.go_on_with(way, cx),
            (_, Step::Told) => return self.go_on_with(way, cx),
        };
        self.ways.now = Some((way, next));
    }

    fn make_home_picture(&mut self, cx: &mut Context<Self>) {
        if self.ways.makes.is_some() || matches!(self.ways.film, Film::Asked) {
            return;
        }
        let Some(picture) = self.ways.dots.take() else { return };
        let film = match std::mem::replace(&mut self.ways.film, Film::No) {
            // Without it there would be black where it is seen.
            Film::Came(None) => return self.give_way_up(cx),
            Film::Came(film) => film,
            Film::No | Film::Asked => None,
        };
        self.make_address(cx, move || composed(picture, film));
    }

    fn make_menu_picture(&mut self, scale: f32, cx: &mut Context<Self>) {
        let picture = self.take_menu_picture(scale);
        self.make_address(cx, move || super::table::as_address(&picture));
    }

    fn make_address(&mut self, cx: &mut Context<Self>, make: impl FnOnce() -> anyhow::Result<String> + Send + 'static) {
        self.ways.makes = Some(cx.spawn(async move |desk, cx| {
            let address = cx.background_spawn(async move { make() }).await;
            let _ = desk.update(cx, |desk, cx| {
                match address {
                    Ok(address) => desk.ways.address = Some(address.into()),
                    Err(error) => {
                        eprintln!("the picture for the desk can't be made: {error:#}");
                        desk.give_way_up(cx);
                    }
                }
                cx.notify();
            });
        }));
    }

    // The pages are told once the picture is there, and one takes over from the other once both have it over the whole window.
    fn go_on_with(&mut self, way: Way, cx: &mut Context<Self>) {
        let is_told = matches!(self.ways.now, Some((_, Step::Told)));
        let Some(address) = self.ways.address.clone().filter(|_| !is_told) else {
            if is_told {
                self.take_over(way, cx);
            }
            return;
        };
        match way {
            Way::In(Room::Flat) => tell_desk(json!({ "screen": &*address, "out": true, "quick": true })),
            Way::In(Room::Town) => {
                // First it goes to the television, which may be there before the desk's page is.
                if !std::mem::replace(&mut self.ways.town_is_told, true) {
                    tell_town(json!({ "screen": &*address }));
                }
                if !self.ways.town_is_in || !self.table.is_ready() {
                    return;
                }
                tell_desk(json!({ "screen": &*address, "out": true, "quick": true }));
            }
            Way::Out(Room::Flat) => {
                self.table.forget_looks();
                tell_desk(json!({ "screen": &*address, "fades": 200, "go": "computer", "quick": true }));
            }
            Way::Out(Room::Town) => {
                tell_town(json!({ "screen": &*address, "flies": "there" }));
                if !self.ways.desk_is_in {
                    tell_desk(json!({ "screen": &*address, "go": "computer", "quick": true }));
                }
            }
        }
        self.ways.now = Some((way, Step::Told));
    }

    fn take_over(&mut self, way: Way, cx: &mut Context<Self>) {
        let is_there = match way {
            // It answers `out` by itself.
            Way::In(_) => false,
            Way::Out(Room::Flat) => self.ways.desk_is_in,
            Way::Out(Room::Town) => self.ways.desk_is_in && self.ways.town_is_in,
        };
        if !is_there {
            return;
        }
        let skips = self.ways.skips;
        self.end_way();
        self.ways.gone.push(if way == Way::Out(Room::Town) { "to the town" } else { "to Home" });
        self.table.hide_at_once();
        self.menu.out = Fade::still(false, super::games::OUT);
        self.end_table();
        if way == Way::Out(Room::Town) {
            self.town.show_at_once();
            if skips {
                tell_town(json!({ "skip": true }));
            } else {
                self.ways.goes_on = Some(Instant::now());
            }
        }
        cx.notify();
    }

    // The desk has the picture over the whole window, and so has what is there now.
    pub(super) fn desk_takes_over(&mut self) {
        let Some((Way::In(from), Step::Told)) = self.ways.now else { return };
        let skips = self.ways.skips;
        self.ways = Ways { told_still: self.ways.told_still, gone: std::mem::take(&mut self.ways.gone), ..Ways::new() };
        self.ways.gone.push(if from == Room::Town { "from the town" } else { "from Home" });
        self.table.show_at_once();
        self.town.hide_at_once();
        let now = Instant::now();
        if skips {
            self.ways.stands_until = Some(now + STANDS);
        } else {
            self.ways.goes_on = Some(now);
        }
        if from == Room::Flat {
            self.table.forget_looks();
            self.ways.menu_comes = Some(if skips { now } else { now + MENU_COMES });
        }
    }

    pub(super) fn town_is_at_television(&mut self) {
        self.ways.town_is_in = true;
    }

    pub(super) fn desk_is_at_computer(&mut self) {
        self.ways.desk_is_in = true;
    }

    pub(super) fn film_is_now(&mut self, film: Option<Vec<u8>>) {
        if matches!(self.ways.film, Film::Asked) {
            self.ways.film = Film::Came(film);
        }
    }

    // It fades instead.
    pub(super) fn give_way_up(&mut self, cx: &mut Context<Self>) {
        let goes_out = self.ways.is_going_out();
        self.end_way();
        if goes_out {
            self.show_games(false, cx);
        }
        cx.notify();
    }

    // ---- for the self-check ----

    pub fn ways_gone(&self) -> &[&'static str] {
        &self.ways.gone
    }

    pub fn is_on_the_way(&self) -> bool {
        self.ways.is_on() || self.ways.goes_on.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wallpaper_is_seen_where_the_window_lets_it_through() {
        let film = RgbImage::from_pixel(8, 8, image::Rgb([200, 100, 0]));
        let mut bytes = Vec::new();
        JpegEncoder::new_with_quality(&mut bytes, 100).encode_image(&film).unwrap();
        // The left half is solid blue, and through the right one half of the film is seen.
        let dots = (0..64).flat_map(|nth| if nth % 8 < 4 { [255, 0, 0, 255] } else { [0, 0, 0, 128] }).collect();
        let address = composed(Picture { wide: 8, high: 8, dots }, Some(bytes)).unwrap();
        let jpeg = BASE64_STANDARD.decode(address.strip_prefix("data:image/jpeg;base64,").unwrap()).unwrap();
        let seen = image::load_from_memory(&jpeg).unwrap().into_rgb8();
        let is_near = |at: (u32, u32), is: [u8; 3]| seen.get_pixel(at.0, at.1).0.iter().zip(is).all(|(one, two)| one.abs_diff(two) < 24);
        assert!(is_near((1, 4), [0, 0, 255]), "{:?}", seen.get_pixel(1, 4));
        assert!(is_near((6, 4), [100, 50, 0]), "{:?}", seen.get_pixel(6, 4));
    }

    #[test]
    fn home_is_only_drawn_under_the_desk_for_its_picture() {
        let mut ways = Ways::new();
        assert!(!ways.is_on() && ways.draw().is_none());
        ways.begin(Way::Out(Room::Flat));
        assert!(ways.is_going_out() && !ways.draws_home() && !ways.needs_town());
        ways.now = Some((Way::Out(Room::Flat), Step::Draws(1)));
        assert!(ways.draws_home() && ways.draw_over_home().is_some() && ways.draw().is_none());
        ways.now = Some((Way::Out(Room::Flat), Step::Draws(0)));
        assert!(ways.draw_over_home().is_some() && ways.draw().is_some());
        ways.now = Some((Way::In(Room::Flat), Step::Draws(0)));
        assert!(ways.draw_over_home().is_none() && ways.draw().is_some() && ways.is_going_in());
    }
}
