// Home: a board the user lays out. Widgets, icons and pictures lie where they were put, and Arrange unlocks them.

mod opens;
mod shelf;
mod skies;

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use gpui::{ClipboardEntry, Entity, KeyDownEvent, Modifiers, PathBuilder, PathPromptOptions, RenderImage, SharedString, fill, size, svg};

use super::*;
use crate::board::{
    Board, Cut, Extent, Guide, Letters, Look, Page, Place, Print, Side, Size, Source, Spot, Style, TAPE_WIDTHS, Tape, Thing, WIDEST_BORDER,
    WRITE_HERE, What, Widget, Words, line_up, refit, turn_to,
};
use crate::drops::{self, Given};
use crate::field::Field;
use crate::kit::Follows;
use crate::studio::{ART, Card, Drawn, FRAMES, INKS, Kept, Studio, TAPES, WALLPAPERS, Wall, film_ending, print_on};
use crate::theme::{blend, contrast};
use opens::around_it;
use skies::{Skies, Veil};

const GLIDES: Duration = Duration::from_millis(460);
const COMES: Duration = Duration::from_millis(320);
const SLIDES: Duration = Duration::from_millis(340);
const WALL_FADES: Duration = Duration::from_millis(600);
const NOTE_STAYS: Duration = Duration::from_millis(3600);
// How far the mouse goes before a press is a drag.
const SLACK: f32 = 4.0;
// How far something comes up when a press would open it.
const LIFTS: f32 = 5.0;
const HANDLE: f32 = 11.0;
const HANDLE_TOUCH: f32 = 11.0;
// The key on an edge that has no words yet, and how big a picture is before there is room for it.
const WRITES: f32 = 22.0;
const WRITES_FROM: f32 = 96.0;
const TRACK: f32 = 78.0;
const KNOB: f32 = 12.0;
// The rail on the left, its keys, and the shelf that comes out of it.
const RAIL: f32 = 66.0;
const RAIL_KEY: f32 = 56.0;
const RAIL_AIR: f32 = 5.0;
const SHELF: f32 = 244.0;
// With the sizes of a widget on it, which are as big there as they are on Home: a small one, a big one and what is between them.
const SHELF_OPEN: f32 = 192.0 + 8.0 + 260.0 + 28.0;
pub(super) const TILE: f32 = 108.0;
const TOOLS: f32 = 42.0;
const TOOLS_AIR: f32 = 12.0;
// How far apart several new pictures land.
const APART: f32 = 26.0;
const LONGEST_WORDS: usize = 60;
const UNDOS: usize = 100;
// The widest a picture is drawn while it is being turned, so it keeps up with the hand.
const WIDEST_TURNING: u32 = 420;
const DOTS_APART: f32 = 28.0;
const DOT: u32 = 0xFFFFFF38;
const CARD_PHOTO: u32 = 0xE6DFD6;
const CARD_INK: u32 = 0x8D8478;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Tab {
    Widgets,
    Pictures,
    Words,
    Wallpaper,
    Time,
    Weather,
    Theme,
    // Only in 3D.
    Models,
    Behind,
}

const TABS: [(Tab, &str, &str); 7] = [
    (Tab::Widgets, "widgets", "Widgets"),
    (Tab::Pictures, "picture", "Pictures"),
    (Tab::Words, "type", "Words"),
    (Tab::Wallpaper, "wall", "Wallpaper"),
    (Tab::Time, "time", "Time"),
    (Tab::Weather, "rain", "Weather"),
    (Tab::Theme, "theme", "Theme"),
];
const TABS_IN_3D: [(Tab, &str, &str); 5] = [
    (Tab::Models, "cube", "Models"),
    (Tab::Time, "time", "Time"),
    (Tab::Weather, "rain", "Weather"),
    (Tab::Behind, "trees", "Behind"),
    (Tab::Theme, "theme", "Theme"),
];

// What a press on a picked thing takes hold of.
#[derive(Clone, Copy, PartialEq)]
enum Handle {
    Corner((f32, f32)),
    Turner,
    TapeEnd(f32),
    Write(Side),
}

// Whose look the keys change.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Whose {
    Picked,
    New,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Dial {
    Border(Whose),
    TapeWidth,
    // The window's own, which the brain keeps.
    Round,
    Thick,
    Gap,
    Glass,
    Frost,
    // The colour behind the 3D Home.
    Hue,
    Depth,
    Light,
}

impl Dial {
    fn nth(self) -> usize {
        match self {
            Dial::Border(Whose::Picked) => 0,
            Dial::Border(Whose::New) => 1,
            Dial::TapeWidth => 2,
            Dial::Round => 3,
            Dial::Thick => 4,
            Dial::Gap => 5,
            Dial::Glass => 6,
            Dial::Frost => 7,
            Dial::Hue => 8,
            Dial::Depth => 9,
            Dial::Light => 10,
        }
    }

    // The setting it turns, if it is one.
    pub(super) fn id(self) -> Option<&'static str> {
        match self {
            Dial::Border(_) | Dial::TapeWidth | Dial::Hue | Dial::Depth | Dial::Light => None,
            Dial::Round => Some("corners"),
            Dial::Thick => Some("border"),
            Dial::Gap => Some("gaps"),
            Dial::Glass => Some("glass"),
            Dial::Frost => Some("frost"),
        }
    }
}

// Where the user's own picture goes.
#[derive(Clone, Copy, PartialEq)]
enum Goes {
    // At that point, or in the middle.
    Home(Option<(f32, f32)>),
    Wall,
    Tape(u32),
}

// What the mouse holds on the board.
pub(super) enum Grip {
    // Let go without moving, it can still turn out to be a press on an edge to write on.
    Things { pressed: (f32, f32), were: Vec<(u32, Spot)>, moves: bool, writes: Option<(u32, Side)> },
    Tape { id: u32, off: (f32, f32) },
    TapeEnd { id: u32, end: f32 },
    // Picking letters.
    Words,
    Dial(Dial),
    Corner { id: u32, corner: (f32, f32), was: Spot, off: (f32, f32) },
    Turner { id: u32, off: f32, below: bool },
    Net { from: (f32, f32), to: (f32, f32), had: Vec<u32> },
    // Something on the shelf: a drag carries it onto the board, and a press adds it, or shows the sizes it comes in.
    Fresh { what: What, pressed: (f32, f32), leads_on: bool },
}

pub(super) struct Shown {
    look: Look,
    ink: u32,
    wide: u32,
    turn: f32,
    card: Arc<Card>,
    drawn: Drawn,
}

// Made before the window shows, so nothing on Home appears late.
pub struct Ready {
    pub(super) studio: Studio,
    file: PathBuf,
    pub(super) board: Board,
    // Told once Home can be seen.
    pub(super) icons_went: bool,
    cards: HashMap<u32, Shown>,
    pub(super) wall: Wall,
    art: Vec<(Look, Arc<RenderImage>)>,
    // The small pictures of the wallpapers on the shelf.
    walls: HashMap<Source, Arc<RenderImage>>,
}

pub(super) struct Home {
    pub(super) ready: Ready,
    // The board when the mouse took hold of something.
    was: Option<Board>,
    before: Vec<Board>,
    after: Vec<Board>,
    // The edge being written on, and the board from before: one undo takes back all of it.
    writing: Option<(u32, Side, Board)>,
    words: Entity<Field>,
    // The tape of the picked picture is picked, rather than the picture.
    on_tape: bool,
    // Where each slider's track begins, as it was last drawn.
    tracks: Rc<[Cell<(f32, f32)>; 11]>,
    arranging: Fade,
    picked: Vec<u32>,
    shelf: Fade,
    tab: Tab,
    tab_was: Tab,
    tab_since: Instant,
    // The widget whose sizes are on the shelf, and the shelf as wide as they need.
    looks_at: Option<(Screen, Instant)>,
    // Where the shelf drew each size of a widget.
    samples: shelf::Samples,
    widens: Fade,
    follows: Follows,
    // What opens something and has the mouse or the keys on it.
    lifted: HashMap<u32, Fade>,
    under_mouse: Option<u32>,
    under_keys: Option<u32>,
    skies: Skies,
    // Rail and shelf are out of the way while something is in the hand.
    tucked: Fade,
    // Pictures from outside, held over the board: where, and how many.
    carried: ((f32, f32), usize),
    landing: Fade,
    tools: Fade,
    // What the tools were last for, while they leave.
    tools_for: Option<u32>,
    tools_on_top: bool,
    guides: Vec<Guide>,
    cursor: CursorStyle,
    glides: HashMap<u32, (Place, Instant)>,
    came: HashMap<u32, Instant>,
    leaving: Vec<(Thing, Instant)>,
    drawing: HashSet<u32>,
    broken: HashSet<u32>,
    wall_was: Option<(Wall, Instant)>,
    // The one that is on, or about to be. The picker tries on others than the board's.
    wears: Source,
    note: Option<(SharedString, Instant)>,
}

// Up to 20 Home was kept in another file. Those versions still read it, so it stays there as they left it.
const FILE_BEFORE: &str = "home.json";

fn read(file: &Path) -> Option<Board> {
    let saved = std::fs::read(file).ok()?;
    serde_json::from_slice(&saved).inspect_err(|error| eprintln!("{} could not be read: {error}", file.display())).ok()
}

// Home, and whether icons by themselves went from it. The apps menu has all of them now.
fn load(file: &Path, studio: &Studio) -> (Board, bool) {
    if let Some(mut board) = read(file) {
        board.settle();
        return (board, false);
    }
    if file.exists() {
        // Kept aside, so whatever is wrong with it can still be put right by hand.
        let _ = std::fs::rename(file, file.with_file_name("board-broken.json"));
    }
    let Some(mut board) = read(&file.with_file_name(FILE_BEFORE)) else { return (Board::first(), false) };
    find_walls(&mut board, studio);
    board.settle();
    let many = board.things.len();
    board.things.retain(|thing| !matches!(thing.what, What::Icon(_)));
    let went = board.things.len() < many;
    (board, went)
}

// Up to 20 there was one wallpaper, and the picker showed every picture that was ever added.
fn find_walls(board: &mut Board, studio: &Studio) {
    if matches!(board.wallpaper, Source::File(_)) && !board.walls.contains(&board.wallpaper) {
        board.walls.insert(0, board.wallpaper.clone());
    }
    let is_used = |board: &Board, source: &Source| {
        board.things.iter().any(|thing| match &thing.what {
            What::Picture(look) => look.source == *source || matches!(&look.style.tape, Some(Tape { print: Print::Own(own), .. }) if own == source),
            _ => false,
        })
    };
    for own in studio.own() {
        if !board.walls.contains(&own) && !is_used(board, &own) && studio.is_a_wall(&own) {
            board.walls.push(own);
        }
    }
}

fn draw(studio: &Studio, look: Look, ink: u32, wide: u32, turn: f32, known: Option<Arc<Card>>) -> anyhow::Result<Shown> {
    let card = match known {
        Some(card) => card,
        None => Arc::new(studio.card(&look, wide, ink)?),
    };
    let drawn = card.turned(turn)?;
    Ok(Shown { look, ink, wide, turn, card, drawn })
}

// What can be read on the wallpaper there. Only words with no paper and no colour of their own ask.
fn ink_for(look: &Look, spot: Spot, page: Page, wall: &Wall, veil: &Veil) -> u32 {
    let is_asking = look.style.frame.is_none() && matches!(&look.source, Source::Words(Words { colour: None, .. }));
    if !is_asking {
        return INKS[0];
    }
    let (w, h) = (page.w, page.h + UNDER_BAR);
    let seen = |along: f32| {
        let (x, y) = spot.point(along, 0.0);
        veil.over(wall.at((x / w, (y + UNDER_BAR) / h), w / h), (y + UNDER_BAR) / h)
    };
    // The one that is easier to read where it is hardest.
    let worst = |ink: u32| [-0.8, -0.3, 0.3, 0.8].into_iter().map(|along| contrast(rgb(ink), seen(along))).fold(f32::MAX, f32::min);
    if worst(INKS[0]) * 1.15 >= worst(INKS[1]) { INKS[0] } else { INKS[1] }
}

impl Ready {
    pub fn make(studio: Studio, file: PathBuf, page: (f32, f32)) -> anyhow::Result<Ready> {
        let (mut board, icons_went) = load(&file, &studio);
        // A copy that is lost leaves by itself.
        board.walls.retain(|wall| studio.copy_of(wall).is_some_and(|copy| copy.exists()));
        if studio.copy_of(&board.wallpaper).is_some_and(|copy| !copy.exists()) {
            board.wallpaper = Source::art(WALLPAPERS[0]);
        }
        let page = Page { w: page.0 - RIM * 2.0, h: page.1 - RIM * 2.0 - UNDER_BAR };
        let wall = studio.wallpaper(&board.wallpaper).or_else(|error| {
            eprintln!("the wallpaper could not be read: {error}");
            studio.wallpaper(&Source::art(WALLPAPERS[0]))
        })?;
        let mut cards = HashMap::new();
        for thing in &board.things {
            if let What::Picture(look) = &thing.what {
                let spot = thing.spot(page);
                let ink = ink_for(look, spot, page, &wall, &Veil::default());
                match draw(&studio, look.clone(), ink, spot.w.round().max(1.0) as u32, thing.at.turn, None) {
                    Ok(card) => drop(cards.insert(thing.id, card)),
                    // It is told, and Home opens without it.
                    Err(error) => eprintln!("a picture on Home could not be drawn: {error:#}"),
                }
            }
        }
        let art = ART.iter().map(|(name, shape)| {
            let source = Source::art(name);
            let thumb = studio.thumb(&source)?;
            let style = if *name == "art-lake" { Style::default() } else { Style::bare() };
            Ok((Look::new(source, *shape, style), thumb))
        });
        let art = art.collect::<anyhow::Result<_>>()?;
        let all = WALLPAPERS.iter().map(|name| Source::art(name)).chain(board.walls.iter().cloned());
        let walls = all.filter_map(|wall| studio.thumb(&wall).map(|thumb| (wall, thumb)).ok()).collect();
        Ok(Ready { studio, file, board, icons_went, cards, wall, art, walls })
    }
}

impl Home {
    pub(super) fn widgets(&self) -> impl Iterator<Item = Screen> {
        self.ready.board.things.iter().filter_map(|thing| if let What::Widget(widget) = thing.what { Some(widget.screen) } else { None })
    }

    pub fn new(ready: Ready, cx: &mut Context<Desk>) -> Home {
        let words = cx.new(|cx| Field::new(LONGEST_WORDS, cx));
        cx.observe(&words, |desk, _, cx| desk.words_changed(cx)).detach();
        Home {
            wears: ready.board.wallpaper.clone(),
            ready,
            was: None,
            before: Vec::new(),
            after: Vec::new(),
            writing: None,
            words,
            on_tape: false,
            tracks: Rc::default(),
            arranging: Fade::still(false, SLIDES),
            picked: Vec::new(),
            shelf: Fade::still(false, SLIDES),
            tab: Tab::Widgets,
            tab_was: Tab::Widgets,
            tab_since: Instant::now() - SLIDES,
            looks_at: None,
            samples: shelf::Samples::default(),
            widens: Fade::still(false, SLIDES),
            follows: Follows::default(),
            lifted: HashMap::new(),
            under_mouse: None,
            under_keys: None,
            skies: Skies::new(),
            tucked: Fade::still(false, SLIDES),
            carried: ((0.0, 0.0), 0),
            landing: Fade::still(false, COMES),
            tools: Fade::still(false, SLIDES),
            tools_for: None,
            tools_on_top: false,
            guides: Vec::new(),
            cursor: CursorStyle::Arrow,
            glides: HashMap::new(),
            came: HashMap::new(),
            leaving: Vec::new(),
            drawing: HashSet::new(),
            broken: HashSet::new(),
            wall_was: None,
            note: None,
        }
    }

    // Where a thing is right now, on its way or not.
    fn place(&self, thing: &Thing) -> Place {
        match self.glides.get(&thing.id) {
            Some((from, since)) => from.toward(thing.at, ease(share(*since, GLIDES))),
            None => thing.at,
        }
    }

    pub fn is_moving(&self) -> bool {
        self.is_settling() || self.note.is_some()
    }

    // Everything but the note, which goes by itself.
    fn is_settling(&self) -> bool {
        self.arranging.is_moving()
            || self.shelf.is_moving()
            || self.tab_since.elapsed() < SLIDES
            || self.widens.is_moving()
            || self.skies.is_moving()
            || self.looks_at.is_some_and(|(_, since)| since.elapsed() < SLIDES)
            || self.lifted.values().any(Fade::is_moving)
            || self.tucked.is_moving()
            || self.landing.is_moving()
            || self.tools.is_moving()
            || !self.glides.is_empty()
            || !self.came.is_empty()
            || !self.leaving.is_empty()
            || self.wall_was.is_some()
    }

    fn tidy(&mut self) {
        self.glides.retain(|_, (_, since)| since.elapsed() < GLIDES);
        self.came.retain(|_, since| since.elapsed() < COMES);
        self.leaving.retain(|(_, since)| since.elapsed() < COMES);
        self.lifted.retain(|_, lift| lift.on || lift.is_moving());
        self.wall_was.take_if(|(_, since)| since.elapsed() >= WALL_FADES);
        self.note.take_if(|(_, since)| since.elapsed() >= NOTE_STAYS);
    }

    fn save(&self) {
        if let Err(error) = crate::settings::write(&self.ready.file, &self.ready.board) {
            eprintln!("Home could not be saved: {error}");
        }
    }

    // Keeps what the board was, for undo, if anything really changed.
    fn commit(&mut self, was: Board) {
        // What came and went again, like words that were never written, is no change. Only the count of what was made knows of it.
        let made = std::mem::replace(&mut self.ready.board.made, was.made);
        let is_same = was == self.ready.board;
        self.ready.board.made = made;
        if !is_same {
            self.before.push(was);
            if self.before.len() > UNDOS {
                self.before.remove(0);
            }
            self.after.clear();
            self.save();
        }
    }

    // Sends everything on its way from how the board was to how it is.
    fn set_off(&mut self, was: &Board) {
        let now = Instant::now();
        for thing in &self.ready.board.things {
            match was.thing(thing.id) {
                Some(old) if old.at != thing.at && (old.what == thing.what || matches!((&old.what, &thing.what), (What::Widget(_), What::Widget(_)))) => {
                    self.glides.insert(thing.id, (self.place(old), now));
                }
                Some(_) => {}
                None => {
                    self.came.insert(thing.id, now);
                }
            }
        }
        for old in was.things.iter().filter(|old| self.ready.board.thing(old.id).is_none()) {
            self.leaving.push((old.clone(), now));
        }
    }

    fn only_picked(&self) -> Option<&Thing> {
        match self.picked[..] {
            [id] => self.ready.board.thing(id),
            _ => None,
        }
    }

    fn picked_picture(&self) -> Option<(&Thing, &Look)> {
        self.only_picked().and_then(|thing| if let What::Picture(look) = &thing.what { Some((thing, look)) } else { None })
    }

    fn picked_tape(&self) -> Option<&Tape> {
        self.picked_picture().filter(|_| self.on_tape).and_then(|(_, look)| look.style.tape.as_ref())
    }
}

impl Home {
    pub(super) fn wallpaper(&self) -> &Source {
        &self.ready.board.wallpaper
    }

    pub(super) fn wears(&self, source: &Source) -> bool {
        self.wears == *source && self.wall_was.is_none()
    }

    pub(super) fn studio(&self) -> &Studio {
        &self.ready.studio
    }

    // What the file was called that it was taken from.
    pub(super) fn keeps_still(&self) -> Option<bool> {
        self.ready.board.still
    }

    // What was said is no longer true.
    pub(super) fn hush(&mut self) {
        self.note = None;
    }

    pub(super) fn name_of(&self, source: &Source) -> Option<String> {
        Some(self.ready.board.came_from(source)?.file_stem()?.to_string_lossy().into_owned())
    }
}

impl Desk {
    fn page(&self) -> Page {
        Page { w: self.space.0.max(1.0), h: (self.space.1 - UNDER_BAR).max(1.0) }
    }

    fn board(&mut self) -> &mut Board {
        &mut self.home.ready.board
    }

    // A change made by a key rather than by hand: everything glides to where it goes.
    pub(super) fn change(&mut self, cx: &mut Context<Self>, does: impl FnOnce(&mut Board, Page)) {
        self.stop_writing(cx);
        let (was, page) = (self.home.ready.board.clone(), self.page());
        does(self.board(), page);
        self.home.set_off(&was);
        self.follow_wallpaper(&was, cx);
        self.home.commit(was);
        self.home.picked.retain(|id| self.home.ready.board.thing(*id).is_some());
        self.follow_picks();
        cx.notify();
    }

    // Several things that open the same are one from then on.
    pub fn make_it_open(&mut self, things: &[u32], opens: Option<Do>, cx: &mut Context<Self>) {
        self.change(cx, |board, _| {
            if opens.is_some() && things.len() > 1 && !board.is_one(things) {
                board.put_together(things);
            }
            board.set_opens(things, opens);
        });
    }

    // Whether there was a step to take.
    pub(super) fn step_back(&mut self, forward: bool, cx: &mut Context<Self>) -> bool {
        if self.in_3d() {
            cx.notify();
            return self.town.step(forward);
        }
        self.stop_writing(cx);
        let home = &mut self.home;
        let Some(board) = (if forward { home.after.pop() } else { home.before.pop() }) else { return false };
        let was = std::mem::replace(&mut home.ready.board, board);
        home.set_off(&was);
        if forward { home.before.push(was.clone()) } else { home.after.push(was.clone()) }
        home.save();
        home.picked.retain(|id| home.ready.board.thing(*id).is_some());
        self.follow_wallpaper(&was, cx);
        self.follow_picks();
        cx.notify();
        true
    }

    fn follow_wallpaper(&mut self, was: &Board, cx: &mut Context<Self>) {
        let source = self.home.ready.board.wallpaper.clone();
        if source != was.wallpaper {
            self.wear_wall(source, cx);
        }
    }

    pub(super) fn choose_wall(&mut self, source: Source, cx: &mut Context<Self>) {
        self.change(cx, |board, _| board.wallpaper = source);
    }

    pub(super) fn hang_wall(&mut self, source: Source, from: &Path, cx: &mut Context<Self>) {
        self.read_thumb(source.clone(), cx);
        self.change(cx, |board, _| {
            board.remember(&source, from);
            board.add_wall(source);
        });
    }

    pub(super) fn set_still(&mut self, still: Option<bool>, cx: &mut Context<Self>) {
        self.change(cx, |board, _| board.still = still);
    }

    // Off the list. The user's own file isn't touched, and undo brings it back.
    pub(super) fn drop_own_wall(&mut self, wall: &Source, cx: &mut Context<Self>) {
        self.change(cx, |board, _| board.drop_wall(wall, Source::art(WALLPAPERS[0])));
        self.say("It is off the list. Ctrl+Z brings it back");
    }

    // The ones that come with Bombers, and then the user's own, the newest first.
    pub(super) fn all_walls(&self) -> Vec<Source> {
        WALLPAPERS.iter().map(|name| Source::art(name)).chain(self.home.ready.board.walls.iter().cloned()).collect()
    }

    pub(super) fn choose_wall_file(&mut self, cx: &mut Context<Self>) {
        self.choose_picture(Goes::Wall, cx);
    }

    pub(super) fn take_wall(&mut self, given: Vec<Given>, cx: &mut Context<Self>) {
        self.take_in(given, Goes::Wall, cx);
    }

    pub(super) fn wear_wall(&mut self, source: Source, cx: &mut Context<Self>) {
        if self.home.wears == source {
            return;
        }
        self.home.wears = source.clone();
        self.wear_again(cx);
    }

    // The same one, whose picture may be another one now.
    pub(super) fn wear_again(&mut self, cx: &mut Context<Self>) {
        let source = self.home.wears.clone();
        let studio = self.home.ready.studio.clone();
        cx.spawn(async move |desk, cx| {
            let wanted = source.clone();
            let drawn = cx.background_spawn(async move { studio.wallpaper(&source) }).await;
            let _ = desk.update(cx, |desk, cx| {
                if desk.home.wears != wanted {
                    return;
                }
                match drawn {
                    Ok(wall) => {
                        let old = std::mem::replace(&mut desk.home.ready.wall, wall);
                        desk.home.wall_was = Some((old, Instant::now()));
                    }
                    Err(error) => eprintln!("the wallpaper could not be read: {error}"),
                }
                cx.notify();
            });
        })
        .detach();
    }

    // ---- arranging ----

    pub fn is_arranging(&self) -> bool {
        self.home.arranging.on
    }

    pub fn arrange_home(&mut self, on: bool, cx: &mut Context<Self>) {
        self.home.arranging.go(on);
        if on && !self.tabs().iter().any(|(tab, ..)| *tab == self.home.tab) {
            self.home.tab = self.tabs()[0].0;
            self.home.tab_was = self.home.tab;
        }
        if on {
            self.home.under_keys = None;
        } else {
            self.home.shelf.go(false);
            self.home.looks_at = None;
            self.home.widens.go(false);
            self.pick(Vec::new(), cx);
        }
        cx.notify();
    }

    fn pick(&mut self, ids: Vec<u32>, cx: &mut Context<Self>) {
        self.stop_writing(cx);
        self.home.picked = ids;
        self.home.on_tape = false;
        self.follow_picks();
        cx.notify();
    }

    // The tools are for what is picked.
    fn follow_picks(&mut self) {
        let page = self.page();
        let home = &mut self.home;
        home.tools.go(!home.picked.is_empty());
        let spots = home.picked.iter().filter_map(|id| home.ready.board.thing(*id)).map(|thing| thing.spot(page));
        if let Some(extent) = Extent::of(spots) {
            let room = TOOLS + TOOLS_AIR * 2.0;
            home.tools_on_top = extent.bottom > page.h - room && extent.top > room;
            home.tools_for = home.picked.first().copied();
        }
    }

    // ---- writing on a picture ----

    // A picture gets another look, and its photo stays where it is.
    fn look_again(&mut self, id: u32, does: impl FnOnce(&mut Look)) {
        let page = self.page();
        if let Some(thing) = self.board().thing_mut(id)
            && let What::Picture(mut look) = thing.what.clone()
        {
            does(&mut look);
            self.home.ready.studio.fit_words(&mut look);
            if let Some(thing) = self.board().thing_mut(id) {
                thing.restyle(look, page);
            }
        }
    }

    fn write_on(&mut self, id: u32, side: Side, cx: &mut Context<Self>) {
        self.pick(vec![id], cx);
        let Some((_, look)) = self.home.picked_picture() else { return };
        let words = look.words(side).to_string();
        self.home.writing = Some((id, side, self.home.ready.board.clone()));
        self.home.words.update(cx, |field, _| field.start_on(&words));
        self.look_again(id, |look| look.writing = Some(side));
        self.home.shelf.go(false);
        cx.notify();
    }

    fn stop_writing(&mut self, cx: &mut Context<Self>) {
        if let Some((id, side, was)) = self.home.writing.take() {
            self.look_again(id, |look| {
                look.writing = None;
                let words = look.words(side).trim().to_string();
                look.set_words(side, words);
            });
            // Words that don't say anything aren't there.
            let is_empty = |thing: &Thing| thing.id == id && matches!(&thing.what, What::Picture(look) if look.is_words() && look.words(Side::Inside).is_empty());
            self.board().things.retain(|thing| !is_empty(thing));
            self.home.picked.retain(|id| self.home.ready.board.thing(*id).is_some());
            self.home.commit(was);
            cx.notify();
        }
    }

    fn words_changed(&mut self, cx: &mut Context<Self>) {
        let Some((id, side, _)) = self.home.writing else { return };
        let words = self.home.words.read(cx).text().to_string();
        self.look_again(id, |look| look.set_words(side, words));
        self.home.save();
        cx.notify();
    }

    // The picture being written on, and which edge.
    fn written_on(&self) -> Option<(Spot, &Look, Side)> {
        let (id, side, _) = self.home.writing.as_ref()?;
        let thing = self.home.ready.board.thing(*id)?;
        let What::Picture(look) = &thing.what else { return None };
        Some((thing.what.spot(self.home.place(thing), self.page()), look, *side))
    }

    // How far along the card a letter begins, in the card's own unit.
    fn letter_begins(&self, look: &Look, side: Side, at: usize) -> f32 {
        let (words, (w, _), size) = (look.words(side), look.size(), look.letters(side));
        let long = |words: &str| self.home.ready.studio.measure(words, look.family(), size);
        if words.is_empty() {
            return (w - long(WRITE_HERE)) / 2.0;
        }
        (w - long(words)) / 2.0 + long(words.get(..at).unwrap_or(words))
    }

    fn letter_at(&self, at: (f32, f32), cx: &Context<Self>) -> Option<usize> {
        let (spot, look, side) = self.written_on()?;
        let (x, _) = look.on_card(spot, at);
        let far = |stop: &usize| (self.letter_begins(look, side, *stop) - x).abs();
        self.home.words.read(cx).stops().min_by(|a, b| far(a).total_cmp(&far(b)))
    }

    // ---- styling ----

    fn restyle(&mut self, whose: Whose, cx: &mut Context<Self>, does: impl Fn(&mut Style)) {
        self.stop_writing(cx);
        let was = self.home.ready.board.clone();
        match whose {
            Whose::New => does(&mut self.board().comes_in),
            Whose::Picked => {
                for id in self.home.picked.clone() {
                    self.look_again(id, |look| does(&mut look.style));
                }
            }
        }
        self.home.commit(was);
        self.follow_picks();
        cx.notify();
    }

    fn change_tape(&mut self, cx: &mut Context<Self>, does: impl Fn(&mut Tape)) {
        self.restyle(Whose::Picked, cx, |style| if let Some(tape) = &mut style.tape { does(tape) });
    }

    // To the tape of the picked picture, which gets one if it has none.
    fn press_tape(&mut self, cx: &mut Context<Self>) {
        self.restyle(Whose::Picked, cx, |style| {
            style.tape.get_or_insert_default();
        });
        self.home.on_tape = !self.home.on_tape;
        cx.notify();
    }

    fn take_dial(&mut self, dial: Dial, x: f32, cx: &mut Context<Self>) {
        self.stop_writing(cx);
        self.home.was = Some(self.home.ready.board.clone());
        self.hand = Some(Hand::Board(Grip::Dial(dial)));
        self.turn_dial(dial, x, cx);
        cx.notify();
    }

    fn turn_dial(&mut self, dial: Dial, x: f32, cx: &mut Context<Self>) {
        let (begins, _) = self.home.tracks[dial.nth()].get();
        let along = ((x - begins - KNOB / 2.0) / (TRACK - KNOB)).clamp(0.0, 1.0);
        let border = (along * WIDEST_BORDER).round();
        match dial {
            Dial::Border(Whose::New) => self.board().comes_in.border = border,
            Dial::Border(Whose::Picked) => {
                for id in self.home.picked.clone() {
                    self.look_again(id, |look| look.style.border = border);
                }
            }
            Dial::TapeWidth => {
                for id in self.home.picked.clone() {
                    self.look_again(id, |look| {
                        if let Some(tape) = &mut look.style.tape {
                            tape.h = mix(TAPE_WIDTHS.0, TAPE_WIDTHS.1, along).round();
                        }
                    });
                }
            }
            Dial::Hue | Dial::Depth | Dial::Light => self.turn_tone(dial, along, cx),
            _ => {
                if let Some(id) = dial.id() {
                    self.turn_shape(id, along, cx);
                }
            }
        }
    }

    fn remove_picked(&mut self, cx: &mut Context<Self>) {
        if self.home.picked_tape().is_some() {
            self.home.on_tape = false;
            return self.restyle(Whose::Picked, cx, |style| style.tape = None);
        }
        let ids = self.home.picked.clone();
        self.change(cx, |board, _| board.things.retain(|thing| !ids.contains(&thing.id)));
    }

    fn copy_picked(&mut self, cx: &mut Context<Self>) {
        let ids = self.home.picked.clone();
        let mut fresh = Vec::new();
        self.change(cx, |board, page| {
            let is_picture = |board: &Board, id: u32| matches!(board.thing(id), Some(Thing { what: What::Picture(_), .. }));
            let pictures = ids.into_iter().filter(|id| is_picture(board, *id)).collect::<Vec<_>>();
            fresh = board.copy(&pictures, page);
        });
        if !fresh.is_empty() {
            self.pick(fresh, cx);
        }
    }

    // ---- the mouse on the board ----

    fn on_page(&self, at: gpui::Point<gpui::Pixels>) -> (f32, f32) {
        let (x, y) = inside(at);
        (x, y - UNDER_BAR)
    }

    // The turning handle goes below when there is no room for it above. It stays on its side while it is held.
    fn turner_is_below(&self, spot: Spot) -> bool {
        match self.hand {
            Some(Hand::Board(Grip::Turner { below, .. })) => below,
            _ => spot.turner(false).1 < HANDLE,
        }
    }

    fn handle_at(&self, at: (f32, f32)) -> Option<(u32, Handle)> {
        if self.home.writing.is_some() {
            return None;
        }
        let thing = self.home.only_picked()?;
        let spot = thing.spot(self.page());
        let near = |(x, y): (f32, f32), by: f32| (at.0 - x).hypot(at.1 - y) <= by;
        if let (Some(_), What::Picture(look)) = (self.home.picked_tape(), &thing.what) {
            let tape = look.tape_on(spot)?;
            let end = [-1.0, 1.0].into_iter().find(|end| near(tape.point(*end, 0.0), HANDLE_TOUCH))?;
            return Some((thing.id, Handle::TapeEnd(end)));
        }
        if thing.turns() && near(spot.turner(self.turner_is_below(spot)), HANDLE_TOUCH) {
            return Some((thing.id, Handle::Turner));
        }
        if let Some((side, _)) = writable(thing, spot).into_iter().find(|(_, middle)| near(*middle, WRITES / 2.0)) {
            return Some((thing.id, Handle::Write(side)));
        }
        let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
        let corner = corners.into_iter().find(|(x, y)| near(spot.point(*x, *y), HANDLE_TOUCH))?;
        Some((thing.id, Handle::Corner(corner)))
    }

    // The tape of the picked picture, if it is there at that point.
    fn tape_at(&self, at: (f32, f32)) -> Option<(u32, Spot)> {
        let (thing, look) = self.home.picked_picture()?;
        let tape = look.tape_on(thing.spot(self.page()))?;
        tape.has(at.0, at.1).then_some((thing.id, tape))
    }

    fn press_page(&mut self, press: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let (at, page) = (self.on_page(press.position), self.page());
        if let Some((spot, look, side)) = self.written_on()
            && look.edge_at(spot, at) == Some(side)
            && let Some(letter) = self.letter_at(at, cx)
        {
            let (further, twice) = (press.modifiers.shift, press.click_count == 2);
            self.home.words.update(cx, |field, cx| field.press(letter, further, twice, window, cx));
            self.hand = Some(Hand::Board(Grip::Words));
            return;
        }
        self.stop_writing(cx);
        self.home.shelf.go(false);
        self.home.glides.clear();
        let handle = self.handle_at(at);
        if let Some((id, Handle::Write(side))) = handle {
            return self.write_on(id, side, cx);
        }
        let grip = if let Some((id, handle)) = handle
            && let Some(thing) = self.home.ready.board.thing(id)
        {
            let spot = thing.spot(page);
            match handle {
                Handle::Corner(corner) => {
                    let (x, y) = spot.point(corner.0, corner.1);
                    Grip::Corner { id, corner, was: spot, off: (at.0 - x, at.1 - y) }
                }
                Handle::TapeEnd(end) => Grip::TapeEnd { id, end },
                Handle::Turner | Handle::Write(_) => {
                    Grip::Turner { id, off: spot.turn - turn_to((spot.x, spot.y), at, true), below: self.turner_is_below(spot) }
                }
            }
        } else if let Some((id, tape)) = self.tape_at(at) {
            self.home.on_tape = true;
            Grip::Tape { id, off: (at.0 - tape.x, at.1 - tape.y) }
        } else if let Some(id) = self.home.ready.board.hit(page, at) {
            // An edge of a picture that is picked already can be written on.
            let edge = self.home.picked_picture().filter(|(thing, _)| thing.id == id && !press.modifiers.shift);
            let writes = edge.and_then(|(thing, look)| Some((id, look.edge_at(thing.spot(page), at)?)));
            let mut picked = self.home.picked.clone();
            let with = self.home.ready.board.with(id);
            if press.modifiers.shift {
                if picked.contains(&id) { picked.retain(|had| !with.contains(had)) } else { picked.extend(with) }
            } else if press.click_count == 2 {
                // Out of what it was put together with, by itself.
                picked = vec![id];
            } else if !picked.contains(&id) {
                picked = with;
            }
            let was_alone = self.home.picked == [id];
            self.pick(picked, cx);
            if press.click_count == 2
                && was_alone
                && let Some((thing, look)) = self.home.picked_picture()
            {
                let is_high = look.on_card(thing.spot(page), at).1 < look.size().1 * 0.25;
                if look.is_words() {
                    return self.write_on(id, Side::Inside, cx);
                } else if look.takes_words() {
                    return self.write_on(id, if is_high { Side::Above } else { Side::Below }, cx);
                }
            }
            let spots = self.home.picked.iter().filter_map(|id| Some((*id, self.home.ready.board.thing(*id)?.spot(page))));
            Grip::Things { pressed: at, were: spots.collect(), moves: false, writes }
        } else {
            let had = if press.modifiers.shift { self.home.picked.clone() } else { Vec::new() };
            self.pick(had.clone(), cx);
            Grip::Net { from: at, to: at, had }
        };
        self.home.was = Some(self.home.ready.board.clone());
        self.hand = Some(Hand::Board(grip));
        cx.notify();
    }

    pub(super) fn drag_page(&mut self, to: (f32, f32), keys: Modifiers, cx: &mut Context<Self>) {
        let (page, to) = (self.page(), (to.0, to.1 - UNDER_BAR));
        let Some(Hand::Board(mut grip)) = self.hand.take() else { return };
        match &mut grip {
            Grip::Words => {
                if let Some(letter) = self.letter_at(to, cx) {
                    self.home.words.update(cx, |field, cx| field.drag(letter, cx));
                }
            }
            Grip::Dial(dial) => {
                let dial = *dial;
                self.turn_dial(dial, to.0, cx);
            }
            Grip::Tape { id, off } => {
                let to = (to.0 - off.0, to.1 - off.1);
                self.move_tape(*id, |tape| Spot { x: to.0, y: to.1, ..tape });
            }
            Grip::TapeEnd { id, end } => self.move_tape(*id, |tape| tape.end_pulled(*end, to)),
            Grip::Things { pressed, were, moves, .. } => {
                let by = (to.0 - pressed.0, to.1 - pressed.1);
                *moves |= by.0.hypot(by.1) >= SLACK;
                if *moves {
                    self.home.tucked.go(true);
                    let moved = |by: (f32, f32)| {
                        were.iter().map(move |(id, spot)| (*id, Spot { x: spot.x + by.0, y: spot.y + by.1, ..*spot }))
                    };
                    let others: Vec<Extent> = self.home.ready.board.things.iter()
                        .filter(|thing| were.iter().all(|(id, _)| *id != thing.id))
                        .map(|thing| thing.spot(page).extent())
                        .collect();
                    let mut nudge = (0.0, 0.0);
                    self.home.guides.clear();
                    if let Some(extent) = Extent::of(moved(by).map(|(_, spot)| spot)).filter(|_| !keys.alt) {
                        (nudge, self.home.guides) = line_up(extent, &others, page, INSET);
                    }
                    for (id, spot) in moved((by.0 + nudge.0, by.1 + nudge.1)) {
                        if let Some(thing) = self.board().thing_mut(id) {
                            thing.put(spot, page);
                        }
                    }
                }
            }
            Grip::Corner { id, corner, was, off } => {
                self.home.tucked.go(true);
                if let Some(thing) = self.home.ready.board.thing(*id).cloned() {
                    let pulled = |keeps| was.pulled(*corner, (to.0 - off.0, to.1 - off.1), keeps, thing.least());
                    if let What::Widget(widget) = thing.what {
                        // It jumps to the next size it comes in.
                        let to = widget.pulled_to(pulled(false), page);
                        if to != widget {
                            let from = self.home.place(&thing);
                            self.board().set_widget(*id, to, Some(*corner), page);
                            self.home.glides.insert(*id, (from, Instant::now()));
                        }
                    } else if let Some(thing) = self.board().thing_mut(*id) {
                        thing.put(pulled(true), page);
                    }
                }
            }
            Grip::Turner { id, off, .. } => {
                self.home.tucked.go(true);
                if let Some(thing) = self.board().thing_mut(*id) {
                    let spot = thing.spot(page);
                    let turn = turn_to((spot.x, spot.y), to, true) + *off;
                    let turn = if keys.shift { (turn / 15.0).round() * 15.0 } else { turn };
                    let straight = (turn / 90.0).round() * 90.0;
                    let turn = if (turn - straight).abs() < 3.0 && !keys.alt { straight } else { turn };
                    thing.at.turn = (turn + 540.0).rem_euclid(360.0) - 180.0;
                }
            }
            Grip::Net { from, to: end, had } => {
                *end = to;
                let net = Extent::between(*from, to);
                let mut picked = had.clone();
                for thing in &self.home.ready.board.things {
                    if !picked.contains(&thing.id) && thing.spot(page).extent().touches(net) {
                        picked.extend(self.home.ready.board.with(thing.id));
                    }
                }
                self.home.picked = picked;
            }
            Grip::Fresh { what, pressed, .. } => {
                if (to.0 - pressed.0).hypot(to.1 - pressed.1) >= SLACK {
                    self.home.tucked.go(true);
                    // The tools were for something else.
                    self.home.tools.go(false);
                    self.home.was = Some(self.home.ready.board.clone());
                    let id = self.board().put_new(what.clone(), to, page);
                    self.home.came.insert(id, Instant::now());
                    self.home.picked = vec![id];
                    let were = self.home.ready.board.thing(id).map(|thing| (id, thing.spot(page))).into_iter().collect();
                    grip = Grip::Things { pressed: to, were, moves: true, writes: None };
                }
            }
        }
        self.hand = Some(Hand::Board(grip));
        cx.notify();
    }

    fn move_tape(&mut self, id: u32, to: impl FnOnce(Spot) -> Spot) {
        self.home.tucked.go(true);
        let page = self.page();
        if let Some(thing) = self.board().thing_mut(id) {
            let spot = thing.spot(page);
            if let What::Picture(look) = &mut thing.what
                && let Some(tape) = look.tape_on(spot)
            {
                look.put_tape(spot, to(tape));
            }
        }
    }

    pub(super) fn drop_page(&mut self, grip: Grip, cx: &mut Context<Self>) {
        self.home.tucked.go(false);
        self.home.guides.clear();
        match &grip {
            Grip::Fresh { what: What::Widget(widget), leads_on: true, .. } => self.look_at_sizes(widget.screen, cx),
            Grip::Fresh { what, .. } => self.press_shelf(what.clone(), cx),
            _ => {}
        }
        let is_words = |look: &Look| look.is_words() && look.words(Side::Inside).is_empty();
        if let Grip::Things { were, moves: true, .. } = &grip {
            let ids: Vec<u32> = were.iter().map(|(id, _)| *id).collect();
            self.board().keep_in(&ids);
        }
        if let Some(was) = self.home.was.take() {
            self.home.commit(was);
        }
        self.town.keep_tone();
        self.follow_picks();
        // New words are written as soon as they lie.
        if let Some(id) = self.home.picked_picture().filter(|(_, look)| is_words(look) && matches!(grip, Grip::Things { moves: true, .. })).map(|(thing, _)| thing.id) {
            self.write_on(id, Side::Inside, cx);
        }
        if let Grip::Things { moves: false, writes: Some((id, side)), .. } = grip {
            self.write_on(id, side, cx);
        }
        cx.notify();
    }

    // Escape takes back one thing at a time.
    pub(super) fn let_go(&mut self, cx: &mut Context<Self>) {
        if self.saver.has_window() {
            self.show_saver(false, cx);
        } else if self.stage == Stage::Waiting && self.is_from_desk() {
            // Its camera is still on the way to the console.
            self.back(false, cx);
        } else if self.let_go_of_locks(cx) {
        } else if self.dock.is_asking() {
            self.stop_asking(cx);
        } else if self.picker.round.out.on {
            self.show_picker(false, cx);
        } else if self.walls.round.out.on {
            self.show_walls(false, cx);
        } else if self.apps.out.on {
            self.let_go_of_apps(cx);
        } else if self.keys.out.on {
            self.let_go_of_keys(cx);
        } else if self.hand.is_none() && self.volume.out.on {
            self.show_volume(false, cx);
        } else if self.hand.is_none() && self.let_go_in_parts(cx) {
        } else if self.hand.is_none() && self.dock_is_called() {
            self.call_dock(false, cx);
        } else if self.hand.is_none() && self.stage == Stage::Bombers && (self.menu.out.on || self.table.on) {
            self.step_out_of_games(cx);
        } else if self.hand.is_none() && self.let_go_in_books(cx) {
        } else if self.hand.is_none() && self.types_in_music() {
            self.type_in_music(false, cx);
        } else if self.hand.is_none() && self.types_town() {
            self.choose_town(false, cx);
        } else if matches!(self.hand, Some(Hand::Board(_))) {
            self.hand = None;
            self.home.tucked.go(false);
            self.home.guides.clear();
            self.town.drop_tone();
            if let Some(was) = self.home.was.take() {
                let now = std::mem::replace(self.board(), was);
                self.home.set_off(&now);
                self.home.picked.retain(|id| self.home.ready.board.thing(*id).is_some());
            }
            self.follow_picks();
        } else if self.hand.is_some() {
            self.drop_it((0.0, 0.0), false, cx);
        } else if self.home.writing.is_some() {
            self.stop_writing(cx);
        } else if self.home.shelf.on {
            self.home.shelf.go(false);
        } else if self.home.on_tape {
            self.home.on_tape = false;
        } else if !self.home.picked.is_empty() {
            self.pick(Vec::new(), cx);
        } else if self.home.arranging.on {
            self.arrange_home(false, cx);
        } else {
            self.lift_with_keys(None);
        }
        cx.notify();
    }

    // The mouse says what a press would do.
    pub(super) fn hover_page(&mut self, at: (f32, f32), cx: &mut Context<Self>) {
        if !self.home.arranging.on {
            return;
        }
        let at = (at.0, at.1 - UNDER_BAR);
        let cursor = match self.handle_at(at) {
            Some((_, Handle::Turner | Handle::Write(_) | Handle::TapeEnd(_))) => CursorStyle::PointingHand,
            Some((id, Handle::Corner((x, y)))) => {
                let turn = self.home.ready.board.thing(id).map_or(0.0, |thing| thing.at.turn);
                let slope = (y.atan2(x).to_degrees() + turn).rem_euclid(180.0);
                match slope {
                    ..22.5 | 157.5.. => CursorStyle::ResizeLeftRight,
                    22.5..67.5 => CursorStyle::ResizeUpLeftDownRight,
                    67.5..112.5 => CursorStyle::ResizeUpDown,
                    _ => CursorStyle::ResizeUpRightDownLeft,
                }
            }
            None if self.edge_under(at) => CursorStyle::IBeam,
            None if self.home.ready.board.hit(self.page(), at).is_some() => CursorStyle::OpenHand,
            None => CursorStyle::Arrow,
        };
        if cursor != self.home.cursor {
            self.home.cursor = cursor;
            cx.notify();
        }
    }

    // An edge a press would write on.
    fn edge_under(&self, at: (f32, f32)) -> bool {
        let picked = self.home.picked_picture().filter(|_| self.tape_at(at).is_none());
        picked.is_some_and(|(thing, look)| look.edge_at(thing.spot(self.page()), at).is_some())
    }

    // Bombers' own keys come first, also when a terminal has the rest.
    pub(super) fn press_own_key(&mut self, press: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        // The press that leaves it does nothing else.
        if self.saver.has_window() {
            cx.stop_propagation();
            return self.show_saver(false, cx);
        }
        if self.press_in_locks(press, cx) {
            return;
        }
        if self.skip_way(press.is_held) {
            return cx.stop_propagation();
        }
        if self.picker.round.out.on {
            return self.press_in_picker(press, cx);
        }
        if self.walls.round.out.on {
            return self.press_in_walls(press, cx);
        }
        if self.apps.out.on {
            return self.press_in_apps(press, cx);
        }
        if self.keys.out.on {
            return self.press_in_keys(press, cx);
        }
        if (self.hand.is_some() || self.volume.out.on || self.dock_is_called()) && press.keystroke.key == "escape" {
            cx.stop_propagation();
            return self.let_go(cx);
        }
        if (self.menu_is_on() && self.press_in_menu(press, cx)) || (self.is_at_table() && self.press_in_table(press)) {
            return cx.stop_propagation();
        }
        if (self.types_town() && self.press_in_towns(press, cx)) || self.press_in_parts(press, cx) || self.press_in_music(press, cx) || self.press_in_books(press, cx) {
            return cx.stop_propagation();
        }
        if let Some(what) = self.brain.does(&press.keystroke).cloned() {
            cx.stop_propagation();
            // Held down it would close every pane there is.
            if !press.is_held {
                self.press_for(what, cx);
            }
        }
    }

    pub(super) fn press_key(&mut self, press: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.view != View::Home || self.stage != Stage::Bombers || self.is_at_games() || self.takes_pin() {
            return;
        }
        let (key, keys) = (press.keystroke.key.as_str(), press.keystroke.modifiers);
        if self.in_3d() {
            if self.home.arranging.on && keys.control && matches!(key, "z" | "y") {
                self.step_back(keys.shift || key == "y", cx);
            }
            return;
        }
        let on_board = self.home.writing.is_none();
        if keys.control && key == "v" && on_board {
            self.paste_picture(cx);
        }
        if !self.home.arranging.on {
            return self.go_by_key(key, keys, cx);
        }
        match key {
            "g" if keys.control && on_board => self.put_picked_together(!keys.shift, cx),
            "enter" => self.stop_writing(cx),
            "z" | "y" if keys.control => _ = self.step_back(keys.shift || key == "y", cx),
            "d" if keys.control => self.copy_picked(cx),
            "a" if keys.control && on_board => {
                let all = self.home.ready.board.things.iter().map(|thing| thing.id).collect();
                self.pick(all, cx);
            }
            "delete" | "backspace" if on_board => self.remove_picked(cx),
            "left" | "right" | "up" | "down" if on_board && !self.home.picked.is_empty() => {
                let far = if keys.shift { 10.0 } else { 1.0 };
                let (x, y) = match key {
                    "left" => (-far, 0.0),
                    "right" => (far, 0.0),
                    "up" => (0.0, -far),
                    _ => (0.0, far),
                };
                let ids = self.home.picked.clone();
                self.change(cx, |board, page| {
                    for id in &ids {
                        if let Some(thing) = board.thing_mut(*id) {
                            thing.at.x += x / page.w;
                            thing.at.y += y / page.h;
                        }
                    }
                    board.keep_in(&ids);
                });
                // A step this small is there at once.
                self.home.glides.clear();
            }
            _ => {}
        }
    }

    // ---- adding ----

    fn press_shelf(&mut self, what: What, cx: &mut Context<Self>) {
        let shelf = if self.home.shelf.on { RAIL + self.shelf_is() + INSET } else { 0.0 };
        // The one that is on Home becomes this one, or goes when it is this one already.
        if let What::Widget(wanted) = what
            && let Some((id, is)) = self.home.ready.board.widget(wanted.screen)
        {
            if (is.face, is.size) == (wanted.face, wanted.size) {
                self.change(cx, |board, _| board.things.retain(|thing| thing.id != id));
            } else {
                self.change(cx, |board, page| board.set_widget(id, Widget { hue: is.hue, ..wanted }, None, page));
                self.pick(vec![id], cx);
            }
            return;
        }
        let mut fresh = 0;
        let step = (self.home.ready.board.things.len() % 6) as f32 * 20.0 - 50.0;
        let is_words = matches!(&what, What::Picture(look) if look.is_words());
        let was = self.home.ready.board.clone();
        self.change(cx, |board, page| fresh = board.put_new(what, ((page.w + shelf) / 2.0 + step, page.h / 2.0 + step), page));
        self.pick(vec![fresh], cx);
        if is_words {
            // One undo takes back the words and what was written.
            self.home.before.pop();
            self.write_on(fresh, Side::Inside, cx);
            if let Some((.., before)) = &mut self.home.writing {
                *before = was;
            }
        }
    }

    fn choose_picture(&mut self, goes: Goes, cx: &mut Context<Self>) {
        let multiple = !matches!(goes, Goes::Tape(_));
        let chosen = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple, prompt: None });
        cx.spawn(async move |desk, cx| {
            if let Ok(Ok(Some(paths))) = chosen.await {
                let given = paths.into_iter().map(Given::Path).collect();
                let _ = desk.update(cx, |desk, cx| desk.take_in(given, goes, cx));
            }
        })
        .detach();
    }

    fn paste_picture(&mut self, cx: &mut Context<Self>) {
        let entries = cx.read_from_clipboard().map(|item| item.into_entries().collect::<Vec<_>>()).unwrap_or_default();
        let mut given = Vec::new();
        for entry in entries {
            match entry {
                ClipboardEntry::Image(image) => given.push(Given::Bytes { name: "pasted".into(), bytes: image.bytes }),
                ClipboardEntry::ExternalPaths(paths) => given.extend(paths.paths().iter().cloned().map(Given::Path)),
                ClipboardEntry::String(_) => {}
            }
        }
        self.take_in(given, Goes::Home(None), cx);
    }

    // What Windows says about pictures and files dragged over the window.
    pub(super) fn hear_carried(&mut self, carried: Carried, cx: &mut Context<Self>) {
        if !self.brain.state.lock.shows_anything() {
            return;
        }
        if self.saver.has_window() {
            if let Carried::Dropped { given, .. } = carried {
                self.take_art(given, cx);
            }
            return;
        }
        if self.walls.round.out.on {
            match carried {
                Carried::Dropped { given, .. } if given.is_empty() => self.say("That picture couldn’t be taken from there"),
                Carried::Dropped { given, .. } => self.drop_wall(given, cx),
                Carried::Over { .. } | Carried::Gone => return,
            }
            return cx.notify();
        }
        if self.desk_takes_drops() {
            match carried {
                Carried::Over { .. } => self.drag_over_desk(true),
                Carried::Gone => self.drag_over_desk(false),
                Carried::Dropped { given, .. } => self.drop_on_desk(given),
            }
            return;
        }
        let over = match &carried {
            Carried::Over { at, .. } | Carried::Dropped { at, .. } => Some((at.0 - RIM, at.1 - RIM)),
            Carried::Gone => None,
        };
        let onto = over.and_then(|(x, y)| self.terminals().find(|(.., at)| at.has(x, y)).map(|(id, terminal, at)| (id, terminal.clone(), at)));
        let is_dropped = matches!(carried, Carried::Dropped { .. });
        if self.hand.is_none() {
            self.mark(onto.as_ref().filter(|_| !is_dropped).map(|(.., at)| *at));
        }
        if let Some((id, terminal, _)) = onto {
            if let Carried::Dropped { given, .. } = carried {
                self.use_pane(id, cx);
                if given.is_empty() {
                    self.say("That couldn’t be taken from there");
                }
                terminal.update(cx, |terminal, cx| terminal.take(given, cx));
            }
            return cx.notify();
        }
        let onto_book = over.and_then(|(x, y)| self.books_seen().find(|(.., at)| at.has(x, y)).map(|(id, book, at)| (id, book.clone(), at)));
        if let Some((id, book, pane)) = onto_book {
            self.mark((self.hand.is_none() && !is_dropped).then_some(pane));
            if let Carried::Dropped { at, given } = carried {
                self.use_pane(id, cx);
                self.drop_in_book(book, at, given, cx);
            }
            return cx.notify();
        }
        let onto_music = over.and_then(|(x, y)| self.music_at().filter(|(_, at)| at.has(x, y)));
        if let Some((id, at)) = onto_music {
            self.mark((self.hand.is_none() && !is_dropped).then_some(at));
            if let Carried::Dropped { given, .. } = carried {
                self.use_pane(id, cx);
                let paths = given.into_iter().filter_map(|given| if let Given::Path(path) = given { Some(path.to_string_lossy().into_owned()) } else { None });
                self.add_music(paths.collect(), cx);
            }
            return cx.notify();
        }
        let on_page = |(x, y): (f32, f32)| (x - RIM, y - RIM - UNDER_BAR);
        match carried {
            Carried::Over { at, many } => {
                self.home.carried = (on_page(at), many);
                self.home.landing.go(true);
                self.home.tucked.go(true);
            }
            Carried::Gone if !self.home.landing.on => return,
            Carried::Gone => {
                self.home.landing.go(false);
                self.home.tucked.go(false);
            }
            Carried::Dropped { at, given } => {
                self.home.tucked.go(false);
                if given.is_empty() {
                    self.home.landing.go(false);
                    self.say("That picture couldn’t be taken from there");
                }
                self.take_in(given, Goes::Home(Some(on_page(at))), cx);
            }
        }
        cx.notify();
    }

    pub(super) fn say(&mut self, what: impl Into<SharedString>) {
        self.home.note = Some((what.into(), Instant::now()));
    }

    fn take_in(&mut self, given: Vec<Given>, goes: Goes, cx: &mut Context<Self>) {
        if given.is_empty() {
            return;
        }
        // A video can only be a wallpaper, wherever it was let go of.
        let is_film = |given: &Given| matches!(given, Given::Path(path) if film_ending(path).is_some());
        let (films, given): (Vec<Given>, Vec<Given>) = given.into_iter().partition(|given| !matches!(goes, Goes::Tape(_)) && is_film(given));
        if !films.is_empty() {
            self.home.landing.go(false);
            self.take_films(films.into_iter().filter_map(|film| if let Given::Path(path) = film { Some(path) } else { None }).collect(), cx);
        }
        if given.is_empty() {
            return cx.notify();
        }
        let studio = self.home.ready.studio.clone();
        cx.spawn(async move |desk, cx| {
            let kept = cx.background_spawn(async move {
                let keep = |given: Given| {
                    let kept = match &given {
                        Given::Path(path) => studio.keep(&std::fs::read(path)?),
                        Given::Bytes { bytes, .. } => studio.keep(bytes),
                    }?;
                    // What isn't a file yet becomes one, now that it is known to be a picture.
                    anyhow::Ok((kept, drops::keep(given)?))
                };
                given.into_iter().map(keep).collect::<Vec<_>>()
            });
            let kept = kept.await;
            let _ = desk.update(cx, |desk, cx| {
                // The empty card stayed where it was dropped until now.
                desk.home.landing.go(false);
                let failed = kept.iter().filter(|kept| kept.is_err()).count();
                let pictures: Vec<(Kept, PathBuf)> = kept.into_iter().flatten().collect();
                if failed > 0 {
                    desk.say("That isn’t a picture that can be opened here");
                }
                match goes {
                    _ if pictures.is_empty() => {}
                    Goes::Home(at) => {
                        let mut fresh = Vec::new();
                        desk.change(cx, |board, page| {
                            let (x, y) = at.unwrap_or((page.w / 2.0, page.h / 2.0));
                            for (nth, (Kept { source, shape, is_cut_out }, path)) in pictures.into_iter().enumerate() {
                                board.remember(&source, &path);
                                let off = nth as f32 * APART;
                                let style = if is_cut_out { Style::bare() } else { board.comes_in.clone() };
                                fresh.push(board.put_new(What::Picture(Look::new(source, shape, style)), (x + off, y + off), page));
                            }
                        });
                        desk.arrange_home(true, cx);
                        desk.pick(fresh, cx);
                    }
                    // The first of several is the newest, and is put up.
                    Goes::Wall => {
                        for (kept, _) in &pictures {
                            desk.read_thumb(kept.source.clone(), cx);
                        }
                        desk.change(cx, |board, _| {
                            for (kept, path) in pictures.into_iter().rev() {
                                board.remember(&kept.source, &path);
                                board.add_wall(kept.source);
                            }
                        });
                    }
                    Goes::Tape(id) => {
                        let Some((Kept { source, .. }, path)) = pictures.into_iter().next() else { return };
                        let was = desk.home.ready.board.clone();
                        desk.board().remember(&source, &path);
                        desk.look_again(id, |look| {
                            if let Some(tape) = &mut look.style.tape {
                                tape.print = Print::Own(source);
                            }
                        });
                        desk.home.commit(was);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    // Where one of the user's own pictures is: the file it was taken from, or our copy when that is gone.
    pub fn path_of(&self, source: &Source) -> Option<PathBuf> {
        let Ready { board, studio, .. } = &self.home.ready;
        board.came_from(source).filter(|path| path.is_file()).map(Path::to_owned).or_else(|| studio.copy_of(source))
    }

    // ---- drawing ----

    // Sees to it that every picture is drawn as it should look now. The old one stays until the new one is ready.
    pub(super) fn draw_pictures(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.home.tidy();
        // The keys go to a terminal or a notebook while its pane is in use, and to the words while there is an edge to write on. The list of keys
        // and the themes lie over all of it.
        let types = self.terminal_in_use().filter(|_| !self.flap.out.on).map(|terminal| terminal.read(cx).focus.clone()).or_else(|| self.book_in_use().map(|book| book.read(cx).wants(cx)));
        let wanted = match types {
            _ if self.picker.round.out.on || self.walls.round.out.on || self.saver.has_window() => self.focus.clone(),
            _ if self.takes_pin() => self.focus_of_pin(cx),
            _ if self.apps.out.on => self.apps.focus(cx),
            _ if self.keys.out.on => self.keys.focus(cx).unwrap_or_else(|| self.focus.clone()),
            // The panel under the bar lies over the panes.
            _ if self.flap.out.on => self.parts_want(cx).unwrap_or_else(|| self.focus.clone()),
            Some(focus) => focus,
            None if self.part_in_use().is_some() && self.parts_want(cx).is_some() => self.parts_want(cx).unwrap_or_else(|| self.focus.clone()),
            None if self.types_in_music() => self.player.focus(cx),
            None if self.types_town() => self.towns.search.read(cx).focus.clone(),
            None if self.home.writing.is_some() => self.home.words.read(cx).focus.clone(),
            None => self.focus.clone(),
        };
        if !wanted.is_focused(window) {
            wanted.focus(window, cx);
        }
        let (page, scale) = (self.page(), window.scale_factor());
        let is_sizing = matches!(self.hand, Some(Hand::Board(Grip::Corner { .. })));
        let turning = match self.hand {
            Some(Hand::Board(Grip::Turner { id, .. })) => Some(id),
            _ => None,
        };
        let veil = self.veil();
        let home = &mut self.home;
        for thing in &home.ready.board.things {
            let What::Picture(look) = &thing.what else { continue };
            let ink = ink_for(look, thing.spot(page), page, &home.ready.wall, &veil);
            if home.drawing.contains(&thing.id) || home.broken.contains(&thing.id) {
                continue;
            }
            let shown = home.ready.cards.get(&thing.id).filter(|shown| shown.look == *look && shown.ink == ink);
            let wide = match shown {
                Some(shown) if is_sizing => shown.wide,
                _ => (thing.spot(page).w * scale).round().clamp(16.0, 2600.0) as u32,
            };
            let wide = if turning == Some(thing.id) { wide.min(WIDEST_TURNING) } else { wide };
            let turn = home.place(thing).turn;
            let shown = shown.filter(|shown| shown.wide == wide);
            if shown.is_some_and(|shown| shown.turn == turn) {
                continue;
            }
            let (id, look, known, studio) = (thing.id, look.clone(), shown.map(|shown| shown.card.clone()), home.ready.studio.clone());
            home.drawing.insert(id);
            cx.spawn(async move |desk, cx| {
                let drawn = cx.background_spawn(async move { draw(&studio, look, ink, wide, turn, known) }).await;
                let _ = desk.update(cx, |desk, cx| {
                    desk.home.drawing.remove(&id);
                    match drawn {
                        Ok(shown) => {
                            if let Some(old) = desk.home.ready.cards.insert(id, shown) {
                                cx.drop_image(old.drawn.image, None);
                            }
                        }
                        Err(error) => {
                            eprintln!("a picture could not be drawn: {error}");
                            desk.home.broken.insert(id);
                        }
                    }
                    cx.notify();
                });
            })
            .detach();
        }
    }

    pub(super) fn draw_wallpaper(&self) -> Div {
        let wall = |wall: &Wall| img(wall.image.clone()).absolute().size_full().object_fit(ObjectFit::Cover);
        let home = &self.home;
        // What moves lies under the window, and its still gives way to it.
        let still = 1.0 - self.films.shows.now();
        let pictures = div().absolute().size_full().opacity(still).map(|under| match &home.wall_was {
            Some((old, since)) => {
                under.child(wall(old)).child(div().absolute().size_full().opacity(ease(share(*since, WALL_FADES))).child(wall(&home.ready.wall)))
            }
            None => under.child(wall(&home.ready.wall)),
        });
        div().absolute().size_full().when(still > 0.0, |all| all.child(pictures))
        .children(home.skies.draw())
    }

    pub(super) fn draw_home(&self, shown: f32, cx: &mut Context<Self>) -> AnyElement {
        let page = self.page();
        // Home steps back a little as the panes come over it.
        let zoom = 0.965 + 0.035 * shown;
        let seen = move |spot: Spot| Spot {
            x: page.w * 0.5 + (spot.x - page.w * 0.5) * zoom,
            y: page.h * 0.6 + (spot.y - page.h * 0.6) * zoom,
            w: spot.w * zoom,
            h: spot.h * zoom,
            turn: spot.turn,
        };
        let home = &self.home;
        let (arranging, landing) = (home.arranging.now(), home.landing.now());
        let live = shown >= 1.0 && !home.arranging.on;
        let mut things = Vec::new();
        for thing in &home.ready.board.things {
            let come = home.came.get(&thing.id).map_or(1.0, |since| ease(share(*since, COMES)));
            let spot = seen(thing.what.spot(home.place(thing), page));
            things.push(self.draw_thing(thing, spot, come, live, cx));
        }
        for (thing, since) in &home.leaving {
            things.push(self.draw_thing(thing, seen(thing.spot(page)), 1.0 - ease(share(*since, COMES)), false, cx));
        }
        let board = div()
            .id("board")
            .absolute()
            .top(px(UNDER_BAR))
            .left_0()
            .right_0()
            .bottom_0()
            .when(arranging.max(landing) > 0.0, |board| board.child(dots(arranging.max(landing))))
            .children(things)
            .when(home.arranging.on, |board| {
                let cursor = match &self.hand {
                    Some(Hand::Board(Grip::Things { moves: true, .. })) => CursorStyle::ClosedHand,
                    _ => home.cursor,
                };
                let over = div()
                    .id("over the board")
                    .absolute()
                    .inset_0()
                    .occlude()
                    .cursor(cursor)
                    .on_mouse_down(MouseButton::Left, cx.listener(Self::press_page));
                board.child(over).children(self.draw_marks(cx))
            })
            .children((landing > 0.0).then(|| self.draw_carried(landing)).into_iter().flatten())
            .children((arranging > 0.0 && !self.in_3d()).then(|| self.draw_shelf(cx)))
            .children((home.tools.now() > 0.0).then(|| self.draw_tools(cx)).flatten());
        div().absolute().size_full().opacity(shown).child(board).into_any_element()
    }

    // Over whatever is there.
    pub(super) fn draw_note(&self) -> Option<Div> {
        self.home.note.as_ref().map(|(text, since)| note(text, *since, self.home.tools.now().max(self.dock.takes())))
    }

    // An empty card for every picture on its way in, right where it will be.
    fn draw_carried(&self, shows: f32) -> Vec<AnyElement> {
        let (at, many) = self.home.carried;
        let card = |nth: usize| {
            let off = nth as f32 * APART;
            self.empty_card((at.0 + off, at.1 + off), 0.9 + 0.1 * shows).opacity(shows).into_any_element()
        };
        (0..many.min(4)).map(card).collect()
    }

    // How a new picture comes in, before there is one.
    fn empty_card(&self, middle: (f32, f32), size: f32) -> Div {
        let look = Look::new(Source::art("art-lake"), 1.25, self.home.ready.board.comes_in.clone());
        let ((w, h), (side, above, _), (across, down)) = (look.size(), look.edges(), look.photo());
        let place = Rect { x: middle.0 - w * size / 2.0, y: middle.1 - h * size / 2.0, w: w * size, h: h * size };
        let photo = Rect { x: side * size, y: above * size, w: across * size, h: down * size };
        let (round, round_photo) = match look.style.cut {
            Cut::Square => (3.0, 0.0),
            Cut::Soft => (12.0 + side * 0.6, 12.0),
            Cut::Round => (w / 2.0, across / 2.0),
        };
        at_rect(div(), place)
            .rounded(px(round * size))
            .when_some(look.style.frame.and_then(|frame| FRAMES.get(frame)), |card, (paper, _)| card.bg(rgb(*paper)))
            .shadow(shadow())
            .child(
                at_rect(row(), photo)
                    .justify_center()
                    .rounded(px(round_photo * size))
                    .bg(rgb(CARD_PHOTO))
                    .child(icon("picture", 2.6 * size, ink(CARD_INK))),
            )
            .children(look.style.tape.as_ref().map(|tape| {
                let (x, y) = ((tape.x + 1.0) * w / 2.0, (tape.y + 1.0) * h / 2.0);
                let at = Rect { x: (x - tape.w / 2.0) * size, y: (y - tape.h / 2.0) * size, w: tape.w * size, h: tape.h * size };
                at_rect(div(), at).bg(rgb(tape.colour))
            }))
    }

    fn draw_thing(&self, thing: &Thing, spot: Spot, come: f32, live: bool, cx: &mut Context<Self>) -> AnyElement {
        let size = 0.9 + 0.1 * come;
        // It comes a little nearer when a press would open it.
        let lift = self.home.lifted.get(&thing.id).map_or(0.0, Fade::now);
        let spot = Spot { y: spot.y - LIFTS * lift, ..spot };
        let around = |w: f32, h: f32| Rect { x: spot.x - w * size / 2.0, y: spot.y - h * size / 2.0, w: w * size, h: h * size };
        match &thing.what {
            What::Widget(widget) => {
                let is_called = self.home.under_keys == Some(thing.id);
                self.widget(thing.id, *widget, around(spot.w, spot.h), live, cx).when(is_called, |widget| widget.border_color(colours().accent)).opacity(come).into_any_element()
            }
            What::Icon(_) => div().into_any_element(),
            What::Picture(look) => match self.home.ready.cards.get(&thing.id) {
                Some(shown) => {
                    // What is drawn may still have the look from before, so it goes where its own photo belongs.
                    let spot = refit(spot, look, &shown.look);
                    let (w, h) = (spot.w * shown.drawn.w * size, spot.w * shown.drawn.h * size);
                    let at = Rect { x: spot.x - w / 2.0, y: spot.y - h / 2.0, w, h };
                    let picture = at_rect(img(shown.drawn.image.clone()).object_fit(ObjectFit::Fill), at).opacity(come);
                    let Some(does) = thing.opens.clone().filter(|_| live) else { return picture.into_any_element() };
                    let id = thing.id;
                    // What the keys are on has a border, since that has no mouse over it.
                    let called = (self.home.under_keys == Some(self.leads(id))).then(|| around_it(spot));
                    // Only the picture itself, not the corners it leaves when it is turned. What lies under it doesn't feel the mouse then.
                    let is_over = self.home.under_mouse == Some(self.leads(id));
                    let takes = at_rect(div().id(("opens", id)).cursor_pointer(), at)
                        .when(is_over, |takes| takes.block_mouse_except_scroll())
                        .on_click(cx.listener(move |desk, press: &gpui::ClickEvent, _, cx| {
                            let (x, y) = desk.on_page(press.position());
                            if spot.has(x, y) {
                                cx.stop_propagation();
                                desk.go_or_do(does.clone(), cx);
                            }
                        }))
                        .on_mouse_move(cx.listener(move |desk, mouse: &MouseMoveEvent, _, cx| {
                            let (x, y) = desk.on_page(mouse.position);
                            desk.lift_under_mouse(id, spot.has(x, y), cx);
                        }))
                        .on_hover(cx.listener(move |desk, is_over: &bool, _, cx| if !is_over { desk.lift_under_mouse(id, false, cx) }));
                    div().child(picture).child(takes).children(called).into_any_element()
                }
                None => div().into_any_element(),
            },
        }
    }

    // From a place on the board to one in the inner area, where the panes are.
    pub(super) fn from_home(&self, at: Rect) -> Rect {
        Rect { y: at.y + UNDER_BAR, ..at }
    }

    // What shows while arranging: what is picked, its handles, and what it lines up with.
    fn draw_marks(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let (page, home) = (self.page(), &self.home);
        let mut out = Vec::new();
        for guide in &home.guides {
            let line = div().absolute().bg(colours().accent);
            out.push(match guide {
                Guide::Down(x) => line.left(px(x - 0.5)).top_0().w(px(1.0)).h_full().into_any_element(),
                Guide::Across(y) => line.top(px(y - 0.5)).left_0().h(px(1.0)).w_full().into_any_element(),
            });
        }
        let spots: Vec<Spot> =
            home.picked.iter().filter_map(|id| home.ready.board.thing(*id)).map(|thing| thing.what.spot(home.place(thing), page)).collect();
        // On its tape, only the tape has marks.
        let tape = home.picked_tape().and(home.picked_picture());
        let tape = tape.and_then(|(thing, look)| look.tape_on(thing.what.spot(home.place(thing), page)));
        let spots = tape.map_or(spots, |tape| vec![tape]);
        let is_held = matches!(self.hand, Some(Hand::Board(Grip::Things { moves: true, .. })));
        let alone = home.only_picked().filter(|_| !is_held && tape.is_none() && home.writing.is_none());
        let turner = alone.filter(|thing| thing.turns()).is_some();
        let below = spots.first().is_some_and(|spot| self.turner_is_below(*spot));
        let outlines = spots.clone();
        out.push(
            canvas(
                |_, _, _| (),
                move |bounds, _, window, _| {
                    let at = |(x, y): (f32, f32)| bounds.origin + point(px(x), px(y));
                    for spot in outlines {
                        let mut line = PathBuilder::stroke(px(1.5));
                        let [a, b, c, d] = spot.corners();
                        line.move_to(at(a));
                        for corner in [b, c, d] {
                            line.line_to(at(corner));
                        }
                        line.close();
                        if turner {
                            line.move_to(at(spot.point(0.0, if below { 1.0 } else { -1.0 })));
                            line.line_to(at(spot.turner(below)));
                        }
                        if let Ok(line) = line.build() {
                            window.paint_path(line, colours().accent);
                        }
                    }
                },
            )
            .absolute()
            .size_full()
            .into_any_element(),
        );
        let handle = |(x, y): (f32, f32)| {
            let half = HANDLE / 2.0;
            at_rect(div(), Rect { x: x - half, y: y - half, w: HANDLE, h: HANDLE })
                .rounded_full()
                .bg(rgb(WHITE))
                .border(px(1.5))
                .border_color(colours().accent)
                .into_any_element()
        };
        if let (Some(_), [spot]) = (alone, &spots[..]) {
            out.extend(spot.corners().map(handle));
            if turner {
                out.push(handle(spot.turner(below)));
            }
        }
        if let Some(tape) = tape {
            out.extend([-1.0, 1.0].map(|end| handle(tape.point(end, 0.0))));
        }
        if let (Some(thing), [spot]) = (alone, &spots[..]) {
            for (_, (x, y)) in writable(thing, *spot) {
                let half = WRITES / 2.0;
                out.push(
                    at_rect(row(), Rect { x: x - half, y: y - half, w: WRITES, h: WRITES })
                        .justify_center()
                        .rounded_full()
                        .bg(rgb(WHITE))
                        .border(px(1.5))
                        .border_color(colours().accent)
                        .child(icon("type", 0.86, ink_on(rgb(WHITE))))
                        .into_any_element(),
                );
            }
        }
        out.extend(self.draw_caret(cx).into_iter().flatten());
        if let Some(Hand::Board(Grip::Net { from, to, .. })) = &self.hand {
            let net = Extent::between(*from, *to);
            let at = Rect { x: net.left, y: net.top, w: net.right - net.left, h: net.bottom - net.top };
            out.push(at_rect(div(), at).border_1().border_color(colours().accent).bg(colours().marker).into_any_element());
        }
        out
    }

    // The caret and what is selected, turned with the picture, and what takes the keys.
    fn draw_caret(&self, cx: &mut Context<Self>) -> Option<[AnyElement; 2]> {
        let (spot, look, side) = self.written_on()?;
        let field = self.home.words.read(cx);
        let ink = self.home.ready.cards.get(&self.home.writing.as_ref()?.0).map_or(INKS[0], |shown| shown.ink);
        let colour = &match (&look.source, look.style.frame.and_then(|frame| FRAMES.get(frame))) {
            (Source::Words(Words { colour: Some(own), .. }), _) => *own,
            (_, Some((_, ink))) => *ink,
            _ => ink,
        };
        let (size, line) = (look.letters(side), look.line(side));
        let on_page = |x: f32, y: f32| look.from_card(spot, (x, line + y * size));
        let from_to = |letters: Range<usize>, top: f32, bottom: f32| {
            let (from, to) = (self.letter_begins(look, side, letters.start), self.letter_begins(look, side, letters.end));
            [on_page(from, top), on_page(to, top), on_page(to, bottom), on_page(from, bottom)]
        };
        let selected = field.selected();
        let mut shapes = Vec::new();
        if selected.is_empty() {
            let at = self.letter_begins(look, side, selected.start);
            let half = 0.8 * look.size().0 / spot.w;
            shapes.push((
                [on_page(at - half, -0.68), on_page(at + half, -0.68), on_page(at + half, 0.68), on_page(at - half, 0.68)],
                rgb(*colour),
            ));
        } else {
            shapes.push((from_to(selected, -0.68, 0.68), colours().selected));
        }
        if let Some(marked) = field.marked() {
            shapes.push((from_to(marked, 0.6, 0.68), rgb(*colour)));
        }
        let around = Extent::between(on_page(0.0, -0.7), on_page(look.size().0, 0.7));
        let place = Rect { x: around.left, y: around.top, w: around.right - around.left, h: around.bottom - around.top };
        let drawn = canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                for ([a, b, c, d], colour) in shapes {
                    let at = |(x, y): (f32, f32)| bounds.origin + point(px(x), px(y));
                    let mut shape = PathBuilder::fill();
                    shape.move_to(at(a));
                    for corner in [b, c, d] {
                        shape.line_to(at(corner));
                    }
                    shape.close();
                    if let Ok(shape) = shape.build() {
                        window.paint_path(shape, colour);
                    }
                }
            },
        );
        Some([
            drawn.absolute().size_full().into_any_element(),
            at_rect(div(), place).child(self.home.words.clone()).into_any_element(),
        ])
    }

    // ---- the shelf, on the left ----

    fn tabs(&self) -> &'static [(Tab, &'static str, &'static str)] {
        if self.in_3d() { &TABS_IN_3D } else { &TABS }
    }

    pub(super) fn rail_shows(&self) -> bool {
        self.home.arranging.now() > 0.0
    }

    // How much of the width is behind the rail, and the shelf while it is out.
    pub(super) fn rail_takes(&self) -> f32 {
        RAIL + INSET + if self.home.shelf.on { self.shelf_is() } else { 0.0 }
    }

    pub(super) fn draw_shelf(&self, cx: &mut Context<Self>) -> AnyElement {
        let (page, home) = (self.page(), &self.home);
        let comes = home.arranging.now() * (1.0 - home.tucked.now());
        let out = home.shelf.now();
        let step = RAIL_KEY + BETWEEN;
        let tabs = self.tabs();
        let nth = |wanted: Tab| tabs.iter().position(|(tab, ..)| *tab == wanted).unwrap_or_default() as f32;
        let slid = mix(nth(home.tab_was), nth(home.tab), ease(share(home.tab_since, SLIDES)));
        let keys = tabs.iter().map(|&(tab, sign, name)| {
            column()
                .id(name)
                .items_center()
                .justify_center()
                .gap(em(0.35))
                .size(px(RAIL_KEY))
                .rounded(corners(border() + RAIL_AIR))
                .when(!home.shelf.on || tab != home.tab, |key| key.hover(|key| key.bg(colours().hover)))
                .child(icon(sign, 1.5, colours().ink))
                .child(words(name, 0.74))
                .on_click(cx.listener(move |desk, _, _, cx| desk.press_rail(tab, cx)))
        });
        let keys: Vec<_> = keys.collect();
        let inner = match home.tab {
            Tab::Widgets => self.shelf_widgets(cx),
            Tab::Pictures => self.shelf_pictures(cx),
            Tab::Words => self.shelf_words(cx),
            Tab::Wallpaper => self.shelf_wallpapers(cx),
            Tab::Theme => self.shelf_themes(cx),
            Tab::Models => self.shelf_looks(cx),
            Tab::Time if self.in_3d() => self.shelf_times(cx),
            Tab::Weather if self.in_3d() => self.shelf_weather(cx),
            Tab::Time => self.shelf_hours(cx),
            Tab::Weather => self.shelf_skies(cx),
            Tab::Behind => self.shelf_behind(cx),
        };
        // One piece: the shelf grows out of the rail, whose keys stay where they are.
        let shelf = self.shelf_is();
        let (w, short) = (RAIL + shelf * out, step * tabs.len() as f32 - BETWEEN + RAIL_AIR * 2.0 + 2.0);
        let at = Rect { x: INSET - (w + INSET + 40.0) * (1.0 - comes), y: INSET, w, h: mix(short, page.h - INSET * 2.0, out) };
        at_rect(panel(), at)
            .occlude()
            .shadow(shadow())
            .text_color(colours().ink)
            .child(
                div().absolute().inset_0().overflow_hidden().when(out > 0.0, |inside| {
                    let plate = Rect { x: RAIL_AIR, y: RAIL_AIR + step * slid, w: RAIL_KEY, h: RAIL_KEY };
                    inside.child(at_rect(div(), plate).rounded(corners(border() + RAIL_AIR)).bg(colours().on).opacity(out)).child(
                        div()
                            .id("shelf")
                            .absolute()
                            .left(px(RAIL))
                            .top_0()
                            .bottom_0()
                            .w(px(shelf - 2.0))
                            .opacity(out)
                            .overflow_y_scroll()
                            .track_scroll(&home.follows.column)
                            .pl(px(4.0))
                            .pr(px(10.0))
                            .py(px(RAIL_AIR + 3.0))
                            .child(inner),
                    )
                }),
            )
            .child(column().absolute().left(px(RAIL_AIR)).top(px(RAIL_AIR)).gap(px(BETWEEN)).children(keys))
            .into_any_element()
    }

    fn press_rail(&mut self, tab: Tab, cx: &mut Context<Self>) {
        self.home.looks_at = None;
        self.home.widens.go(false);
        let home = &mut self.home;
        let closes = home.shelf.on && home.tab == tab;
        // Coming out, the plate is already there.
        home.tab_was = if home.shelf.on { home.tab } else { tab };
        (home.tab, home.tab_since) = (tab, Instant::now());
        home.shelf.go(!closes);
        home.follows.column.set_offset(point(px(0.0), px(0.0)));
        if tab == Tab::Wallpaper && !closes {
            self.look_for_papers(cx);
        }
        cx.notify();
    }

    // The rail with that page out, wherever the user was.
    pub(super) fn show_tab(&mut self, tab: Tab, cx: &mut Context<Self>) {
        let is_here = self.in_3d() && TABS_IN_3D.iter().any(|(there, ..)| *there == tab);
        self.to_board(is_here, cx);
        if !self.home.shelf.on || self.home.tab != tab {
            self.press_rail(tab, cx);
        }
    }

    // A press on the shelf adds it. A drag carries it out.
    fn fresh(what: What, leads_on: bool, cx: &mut Context<Self>) -> impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static {
        cx.listener(move |desk, press: &MouseDownEvent, _, cx| {
            desk.stop_writing(cx);
            let pressed = desk.on_page(press.position);
            desk.hand = Some(Hand::Board(Grip::Fresh { what: what.clone(), pressed, leads_on }));
        })
    }

    fn shelf_pictures(&self, cx: &mut Context<Self>) -> Div {
        let own = row()
            .id("own picture")
            .justify_center()
            .gap(em(0.5))
            .w(px(TILE * 2.0 + 8.0))
            .h(px(38.0))
            .rounded(corners(4.0))
            .bg(colours().accent)
            .hover(|key| key.bg(colours().accent_lit))
            .text_color(ink_on(colours().accent))
            .child(icon("picture", 1.05, ink_on(colours().accent)))
            .child(strong("Choose a picture", 0.9))
            .on_click(cx.listener(|desk, _, _, cx| desk.choose_picture(Goes::Home(None), cx)));
        let art = self.home.ready.art.iter().enumerate().map(|(nth, (look, thumb))| {
            tile(("art", nth), 112.0)
                .p(em(0.6))
                .child(img(thumb.clone()).size_full().object_fit(ObjectFit::Contain))
                .on_mouse_down(MouseButton::Left, Self::fresh(What::Picture(look.clone()), false, cx))
        });
        let art: Vec<Stateful<Div>> = art.collect();
        let style = &self.home.ready.board.comes_in;
        let look = Look::new(Source::art("art-lake"), 1.25, style.clone());
        let (wide, high) = (TILE * 2.0 + 8.0, 136.0);
        let size = (high - 26.0) / look.size().1;
        let tape = tool("tape").when(style.tape.is_some(), |key| key.bg(colours().on)).on_click(cx.listener(|desk, _, _, cx| {
            desk.restyle(Whose::New, cx, |style| style.tape = if style.tape.is_some() { None } else { Some(Tape::default()) });
        }));
        column()
            .gap(px(8.0))
            .child(own)
            .child(strong("New pictures", 0.9).mt(px(6.0)))
            .child(
                div()
                    .relative()
                    .w(px(wide))
                    .h(px(high))
                    .rounded(corners(2.0))
                    .bg(colours().well)
                    .child(self.empty_card((wide / 2.0, high / 2.0), size)),
            )
            .child(row().w(px(wide)).justify_between().children(self.frame_keys(Whose::New, style, cx)))
            .child(
                row()
                    .w(px(wide))
                    .justify_between()
                    .child(row().gap(px(3.0)).children(self.cut_keys(Whose::New, style, cx)))
                    .child(tape),
            )
            .when(style.frame.is_some(), |shelf| {
                shelf.child(self.dial("Border", Dial::Border(Whose::New), style.border / WIDEST_BORDER, cx))
            })
            .child(strong("Ready made", 0.9).mt(px(6.0)))
            .child(div().flex().flex_wrap().gap(px(8.0)).children(art))
    }

    // ---- keys for a look ----

    fn frame_keys(&self, whose: Whose, style: &Style, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let frames = [None].into_iter().chain((0..FRAMES.len()).map(Some));
        let key = |(nth, frame): (usize, Option<usize>)| {
            let sign = match frame {
                Some(frame) => swatch(FRAMES[frame].0),
                None => icon("x", 0.86, colours().ink).into_any_element(),
            };
            ring(("frame", nth), style.frame == frame)
                .child(sign)
                .on_click(cx.listener(move |desk, _, _, cx| desk.restyle(whose, cx, |style| style.frame = frame)))
                .into_any_element()
        };
        frames.enumerate().map(key).collect()
    }

    fn cut_keys(&self, whose: Whose, style: &Style, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let key = |(id, cut, round): (&'static str, Cut, f32)| {
            bare_tool(id)
                .when(style.cut == cut, |key| key.bg(colours().on))
                .child(div().size(px(14.0)).rounded(px(round)).border(px(1.8)).border_color(colours().ink))
                .on_click(cx.listener(move |desk, _, _, cx| desk.restyle(whose, cx, |style| style.cut = cut)))
                .into_any_element()
        };
        [("square", Cut::Square, 0.0), ("soft", Cut::Soft, 5.0), ("round", Cut::Round, 7.0)].map(key).into()
    }

    pub(super) fn dial(&self, name: &'static str, dial: Dial, along: f32, cx: &mut Context<Self>) -> Stateful<Div> {
        let tracks = self.home.tracks.clone();
        let track = canvas(move |bounds, _, _| tracks[dial.nth()].set(inside(bounds.origin)), |_, _, _, _| ()).absolute().size_full();
        let knob = Rect { x: (TRACK - KNOB) * along.clamp(0.0, 1.0), y: 3.0, w: KNOB, h: KNOB };
        row()
            .id((name, dial.nth()))
            .flex_none()
            .gap(px(8.0))
            .px(px(5.0))
            .child(words(name, 0.82))
            .child(
                div()
                    .relative()
                    .w(px(TRACK))
                    .h(px(KNOB + 6.0))
                    .child(track)
                    .child(at_rect(div(), Rect { x: 0.0, y: KNOB / 2.0 + 1.0, w: TRACK, h: 4.0 }).rounded_full().bg(colours().on))
                    .child(at_rect(div(), Rect { x: 0.0, y: KNOB / 2.0 + 1.0, w: knob.x + KNOB / 2.0, h: 4.0 }).rounded_full().bg(colours().accent))
                    .child(at_rect(div(), knob).rounded_full().bg(rgb(WHITE)))
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |desk, press: &MouseDownEvent, _, cx| desk.take_dial(dial, inside(press.position).0, cx)),
                    ),
            )
    }

    // The tools for the tape, while it is picked.
    fn tape_keys(&self, tape: &Tape, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut keys: Vec<AnyElement> = Vec::new();
        for (nth, colour) in TAPES.into_iter().enumerate() {
            let key = ring(("tape colour", nth), tape.colour == colour).child(swatch(colour));
            keys.push(key.on_click(cx.listener(move |desk, _, _, cx| desk.change_tape(cx, |tape| tape.colour = colour))).into_any_element());
        }
        keys.push(line().into_any_element());
        let prints = [
            ("plain", Print::Plain, None),
            ("stripes", Print::Stripes, Some("print-stripes")),
            ("dots", Print::Dots, Some("print-dots")),
            ("checks", Print::Checks, Some("print-checks")),
        ];
        for (id, print, sign) in prints {
            let piece = div().w(px(24.0)).h(px(16.0)).rounded(px(2.0)).overflow_hidden().bg(rgb(tape.colour)).children(
                sign.map(|sign| svg().path(sign).w(px(24.0)).h(px(16.0)).text_color(ink(print_on(tape.colour)))),
            );
            let key = bare_tool(id).w(px(32.0)).when(tape.print == print, |key| key.bg(colours().on)).child(piece);
            keys.push(key.on_click(cx.listener(move |desk, _, _, cx| desk.change_tape(cx, |tape| tape.print = print.clone()))).into_any_element());
        }
        let own = tool("picture").when(matches!(tape.print, Print::Own(_)), |key| key.bg(colours().on));
        let own = own.on_click(cx.listener(|desk, _, _, cx| if let Some(id) = desk.home.tools_for { desk.choose_picture(Goes::Tape(id), cx) }));
        keys.push(own.into_any_element());
        keys.push(line().into_any_element());
        let along = (tape.h - TAPE_WIDTHS.0) / (TAPE_WIDTHS.1 - TAPE_WIDTHS.0);
        keys.push(self.dial("Width", Dial::TapeWidth, along, cx).into_any_element());
        keys.push(line().into_any_element());
        keys
    }

    // ---- the tools for what is picked ----

    fn draw_tools(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let home = &self.home;
        let first = home.ready.board.thing(home.tools_for?)?;
        let several = home.picked.len() > 1;
        let is_picture = |id: &u32| matches!(home.ready.board.thing(*id), Some(Thing { what: What::Picture(_), .. }));
        let look = match &first.what {
            What::Picture(look) if !several => Some(look),
            _ => None,
        };
        let shows = home.tools.now();
        let mut keys: Vec<AnyElement> = Vec::new();
        let on_tape = home.picked_tape();
        if let Some(tape) = on_tape {
            keys = self.tape_keys(tape, cx);
        } else if let (What::Widget(widget), false) = (&first.what, several) {
            keys = self.widget_keys(first.id, *widget, cx);
        } else if let Some(look) = look {
            if let Source::Words(words) = &look.source {
                keys = self.words_keys(words, cx);
            }
            keys.extend(self.frame_keys(Whose::Picked, &look.style, cx));
            keys.push(line().into_any_element());
            if look.style.frame.is_some() {
                keys.push(self.dial("Border", Dial::Border(Whose::Picked), look.style.border / WIDEST_BORDER, cx).into_any_element());
                keys.push(line().into_any_element());
            }
            // Words have no corners of their own to cut.
            if !look.is_words() {
                keys.extend(self.cut_keys(Whose::Picked, &look.style, cx));
                keys.push(line().into_any_element());
            }
        }
        if look.is_some_and(|look| !look.is_words()) {
            let tape = tool("tape").when(on_tape.is_some(), |key| key.bg(colours().on));
            keys.push(tape.on_click(cx.listener(|desk, _, _, cx| desk.press_tape(cx))).into_any_element());
        }
        for (sign, up) in [("front", true), ("back", false)].into_iter().filter(|_| on_tape.is_none()) {
            let raise = cx.listener(move |desk, _: &gpui::ClickEvent, _, cx| {
                let ids = desk.home.picked.clone();
                desk.change(cx, |board, _| board.raise(&ids, up));
            });
            keys.push(tool(sign).on_click(raise).into_any_element());
        }
        if on_tape.is_none() && home.picked.iter().any(is_picture) {
            keys.push(tool("copy").on_click(cx.listener(|desk, _, _, cx| desk.copy_picked(cx))).into_any_element());
        }
        if on_tape.is_none() {
            keys.extend(self.opens_keys(cx));
        }
        // Its file, in the folder it is in.
        if let Some(path) = look.filter(|_| on_tape.is_none()).and_then(|look| self.path_of(&look.source)) {
            keys.push(tool("folder").on_click(cx.listener(move |_, _, _, cx| cx.reveal_path(&path))).into_any_element());
        }
        keys.push(tool("trash").on_click(cx.listener(|desk, _, _, cx| desk.remove_picked(cx))).into_any_element());
        let off = TOOLS_AIR - 14.0 * (1.0 - shows);
        Some(
            div()
                .absolute()
                // In the middle of what the shelf leaves.
                .left(px((RAIL + self.shelf_is() + INSET) * home.shelf.now() * (1.0 - home.tucked.now())))
                .right_0()
                .map(|line| if home.tools_on_top { line.top(px(off)) } else { line.bottom(px(off)) })
                .flex()
                .justify_center()
                .opacity(shows)
                .child(surface(false).occlude().shadow(shadow()).flex().flex_wrap().items_center().justify_center().max_w(px(self.page().w - INSET * 2.0)).min_h(px(TOOLS)).px(px(RAIL_AIR)).gap(px(3.0)).children(keys))
                .into_any_element(),
        )
    }

    // What the window's bar has for Home.
    pub(super) fn home_keys(&self, cx: &mut Context<Self>) -> Div {
        let home = &self.home;
        let keys = row().gap(px(BETWEEN));
        if !home.arranging.on {
            return keys.child(
                key("arrange")
                    .gap(em(0.5))
                    .px(em(0.75))
                    .child(icon("arrange", 1.15, colours().ink))
                    .child(strong("Arrange", 0.9))
                    .on_click(cx.listener(|desk, _, _, cx| desk.arrange_home(true, cx))),
            );
        }
        let (back, forward) = if self.in_3d() { self.town.steps() } else { (!home.before.is_empty(), !home.after.is_empty()) };
        let step = |sign: &'static str, can: bool| {
            key(sign).w(px(PLACE)).child(icon(sign, 1.2, colours().ink).opacity(if can { 1.0 } else { 0.35 }))
        };
        keys.opacity(home.arranging.now())
            .child(step("undo", back).on_click(cx.listener(|desk, _, _, cx| _ = desk.step_back(false, cx))))
            .child(step("redo", forward).on_click(cx.listener(|desk, _, _, cx| _ = desk.step_back(true, cx))))
            .child(
                key("done")
                    .px(em(0.95))
                    .mx(px(3.0))
                    .bg(colours().accent)
                    .hover(|key| key.bg(colours().accent_lit))
                    .text_color(ink_on(colours().accent))
                    .child(strong("Done", 0.9))
                    .on_click(cx.listener(|desk, _, _, cx| desk.arrange_home(false, cx))),
            )
    }

    // ---- for the self-check ----

    // Where a point on the board is in the window.
    pub fn in_window((x, y): (f32, f32)) -> (f32, f32) {
        (x + RIM, y + RIM + UNDER_BAR)
    }

    pub fn things(&self) -> Vec<(u32, What, Spot)> {
        let page = self.page();
        self.home.ready.board.things.iter().map(|thing| (thing.id, thing.what.clone(), thing.spot(page))).collect()
    }

    pub fn picked(&self) -> Vec<u32> {
        self.home.picked.clone()
    }

    #[cfg(feature = "pictures")]
    pub fn is_carrying(&self) -> bool {
        self.home.landing.on
    }

    pub fn shelf_is_out(&self) -> bool {
        self.home.shelf.on && !self.home.tucked.on
    }

    pub fn is_drawn(&self) -> bool {
        self.home.drawing.is_empty() && !self.home.is_settling()
    }

    pub fn is_saved(&self) -> bool {
        read(&self.home.ready.file).as_ref() == Some(&self.home.ready.board)
    }

    // Where to take hold of a slider, and to let go for that much of it. The picked picture's border, the new ones', the tape's width.
    pub fn slider(&self, nth: usize, along: f32) -> f32 {
        RIM + self.home.tracks[nth].get().0 + KNOB / 2.0 + (TRACK - KNOB) * along
    }

    // How far down that slider is.
    pub fn slider_line(&self, nth: usize) -> f32 {
        RIM + self.home.tracks[nth].get().1 + KNOB / 2.0 + 3.0
    }

    // The middle of the tools.
    pub fn tools_line(&self) -> f32 {
        Self::in_window((0.0, if self.home.tools_on_top { TOOLS_AIR } else { self.page().h - TOOLS_AIR - TOOLS } + TOOLS / 2.0)).1
    }

    pub fn is_writing(&self) -> bool {
        self.home.writing.is_some()
    }

    #[cfg(feature = "pictures")]
    pub fn comes_in(&mut self, style: Style, cx: &mut Context<Self>) {
        self.restyle(Whose::New, cx, |comes_in| *comes_in = style.clone());
    }

    pub fn dress(&mut self, cx: &mut Context<Self>, does: impl Fn(&mut Style)) {
        self.restyle(Whose::Picked, cx, does);
    }

    // Without the hand that drops it, which only the build that saves pictures has.
    #[cfg(not(feature = "pictures"))]
    pub fn put_on_home(&mut self, file: PathBuf, at: (f32, f32), cx: &mut Context<Self>) {
        self.take_in(vec![Given::Path(file)], Goes::Home(Some(at)), cx);
    }

    pub fn tape_with(&mut self, file: PathBuf, cx: &mut Context<Self>) {
        if let Some(id) = self.home.tools_for {
            self.take_in(vec![Given::Path(file)], Goes::Tape(id), cx);
        }
    }

    pub fn show_shelf(&mut self, nth: usize, cx: &mut Context<Self>) {
        self.show_tab(self.tabs()[nth].0, cx);
    }

    pub fn shelf_shows(&self) -> Option<&'static str> {
        self.tabs().iter().find(|(tab, ..)| self.home.shelf.on && *tab == self.home.tab).map(|(.., name)| *name)
    }

    pub fn noted(&self) -> Option<String> {
        self.home.note.as_ref().map(|(text, _)| text.to_string())
    }

    pub fn take_wallpaper(&mut self, name: &str, cx: &mut Context<Self>) {
        self.change(cx, |board, _| board.wallpaper = Source::art(name));
    }

    // How long a picture that wide takes to draw, and then to turn, in milliseconds.
    pub fn time_a_picture(&self, wide: u32) -> anyhow::Result<(f32, f32)> {
        let look = Look { below: "lake day, august".into(), ..Look::new(Source::art("art-lake"), 1.0, Style::default()) };
        let start = Instant::now();
        let card = self.home.ready.studio.card(&look, wide, 0)?;
        let drawn = start.elapsed();
        card.turned(20.0)?;
        Ok((drawn.as_secs_f32() * 1000.0, (start.elapsed() - drawn).as_secs_f32() * 1000.0))
    }

    pub fn undo_all(&mut self, cx: &mut Context<Self>) -> usize {
        let steps = self.home.before.len();
        for _ in 0..steps {
            self.step_back(false, cx);
        }
        steps
    }
}

// The edges of a picture that have no words yet, with where the key for that is.
fn writable(thing: &Thing, spot: Spot) -> Vec<(Side, (f32, f32))> {
    let What::Picture(look) = &thing.what else { return Vec::new() };
    let has_room = look.takes_words() && spot.w.min(spot.h) >= WRITES_FROM;
    let sides = [(Side::Above, spot.point(0.0, -1.0)), (Side::Below, spot.point(0.0, 1.0))];
    sides.into_iter().filter(|(side, _)| has_room && look.words(*side).is_empty()).collect()
}

fn line() -> Div {
    div().w(px(1.0)).h(px(20.0)).flex_none().mx(px(3.0)).bg(edge(false))
}

pub(super) fn ring(id: (&'static str, usize), chosen: bool) -> Stateful<Div> {
    row()
        .id(id)
        .justify_center()
        .size(px(24.0))
        .flex_none()
        .rounded_full()
        .border(px(2.0))
        .border_color(if chosen { colours().accent } else { rgba(0) })
        .hover(move |ring| if chosen { ring } else { ring.border_color(colours().grip) })
}

pub(super) fn swatch(colour: u32) -> AnyElement {
    div().size(px(15.0)).rounded_full().border_1().border_color(edge(false)).bg(rgb(colour)).into_any_element()
}

fn tool(sign: &'static str) -> Stateful<Div> {
    bare_tool(sign).child(icon(sign, 1.15, colours().ink))
}

fn bare_tool(id: &'static str) -> Stateful<Div> {
    row()
        .id(id)
        .justify_center()
        .size(px(TOOLS - RAIL_AIR * 2.0 - 2.0))
        .flex_none()
        .rounded(corners(border() + RAIL_AIR))
        .hover(|key| key.bg(colours().on))
}

fn tile(id: (&'static str, usize), high: f32) -> Stateful<Div> {
    column()
        .id(id)
        .items_center()
        .justify_center()
        .w(px(TILE))
        .h(px(high))
        .rounded(corners(2.0))
        .border(px(2.0))
        .border_color(rgba(0))
        .bg(colours().well)
        .cursor_pointer()
        .hover(|tile| tile.bg(colours().on))
}

// Something to say, at the bottom, above the tools or the row when they are out.
fn note(text: &SharedString, since: Instant, tools: f32) -> Div {
    let along = share(since, NOTE_STAYS);
    let shows = ease((along * 12.0).min(1.0)) * ((1.0 - along) * 8.0).min(1.0);
    div().absolute().left_0().right_0().bottom(px(TOOLS_AIR + (TOOLS + 8.0) * tools)).flex().justify_center().opacity(shows).child(
        surface(false).shadow(shadow()).flex().items_center().h(px(TOOLS)).px(em(1.0)).text_color(colours().ink).child(strong(text.clone(), 0.88)),
    )
}

// The page shows its dots while it is unlocked.
fn dots(shows: f32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
            let colour = rgba((DOT & 0xFFFF_FF00) | ((DOT & 0xFF) as f32 * shows) as u32);
            for down in 0..(h / DOTS_APART).ceil() as usize {
                for along in 0..(w / DOTS_APART).ceil() as usize {
                    let at = point(px((along as f32 + 0.5) * DOTS_APART), px((down as f32 + 0.5) * DOTS_APART));
                    window.paint_quad(fill(gpui::Bounds::new(bounds.origin + at, size(px(2.0), px(2.0))), colour).corner_radii(px(1.0)));
                }
            }
        },
    )
    .absolute()
    .size_full()
}
