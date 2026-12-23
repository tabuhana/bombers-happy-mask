// Home: a board the user lays out. Widgets, icons and pictures lie where they were put, and Arrange unlocks them.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui::{ClipboardEntry, Entity, KeyDownEvent, Modifiers, PathBuilder, PathPromptOptions, RenderImage, SharedString, fill, size};

use super::*;
use crate::board::{Board, Extent, Guide, Look, Page, Place, Source, Spot, Thing, What, line_up, refit, turn_to};
use crate::drops::Given;
use crate::field::Field;
use crate::studio::{ART, Card, Drawn, FRAMES, Studio, WALLPAPERS};

const GLIDES: Duration = Duration::from_millis(460);
const COMES: Duration = Duration::from_millis(320);
const SLIDES: Duration = Duration::from_millis(340);
const WALL_FADES: Duration = Duration::from_millis(600);
const NOTE_STAYS: Duration = Duration::from_millis(3600);
// How far the mouse goes before a press is a drag.
const SLACK: f32 = 4.0;
const HANDLE: f32 = 11.0;
const HANDLE_TOUCH: f32 = 11.0;
// The rail on the left, its keys, and the shelf that comes out of it.
const RAIL: f32 = 66.0;
const RAIL_KEY: f32 = 56.0;
const RAIL_AIR: f32 = 5.0;
const SHELF: f32 = 244.0;
const TILE: f32 = 108.0;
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
const QUIET: u32 = 0x302A38;
const CARD: u32 = 0xFCFBF7;
const CARD_PHOTO: u32 = 0xE6DFD6;
const CARD_INK: u32 = 0x8D8478;

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Widgets,
    Pictures,
    Wallpaper,
}

const TABS: [(Tab, &str, &str); 3] =
    [(Tab::Widgets, "widgets", "Widgets"), (Tab::Pictures, "picture", "Pictures"), (Tab::Wallpaper, "wall", "Wallpaper")];

// What the mouse holds on the board.
pub(super) enum Grip {
    Things { pressed: (f32, f32), were: Vec<(u32, Spot)>, moves: bool },
    Corner { id: u32, corner: (f32, f32), was: Spot, off: (f32, f32) },
    Turner { id: u32, off: f32, below: bool },
    Net { from: (f32, f32), to: (f32, f32), had: Vec<u32> },
    // Something on the shelf: a press adds it, a drag carries it onto the board.
    Fresh { what: What, pressed: (f32, f32) },
}

pub(super) struct Shown {
    look: Look,
    wide: u32,
    turn: f32,
    card: Arc<Card>,
    drawn: Drawn,
}

// Made before the window shows, so nothing on Home appears late.
pub struct Ready {
    studio: Studio,
    file: PathBuf,
    board: Board,
    cards: HashMap<u32, Shown>,
    wall: Arc<RenderImage>,
    art: Vec<(Look, Arc<RenderImage>)>,
    walls: Vec<(Source, Arc<RenderImage>)>,
}

pub(super) struct Home {
    ready: Ready,
    // The board when the mouse took hold of something.
    was: Option<Board>,
    before: Vec<Board>,
    after: Vec<Board>,
    // One undo takes back a whole line of typing.
    typing: bool,
    arranging: Fade,
    picked: Vec<u32>,
    shelf: Fade,
    tab: Tab,
    tab_was: Tab,
    tab_since: Instant,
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
    wall_was: Option<(Arc<RenderImage>, Instant)>,
    above: Entity<Field>,
    below: Entity<Field>,
    note: Option<(SharedString, Instant)>,
}

fn load(file: &Path) -> Board {
    let Ok(saved) = std::fs::read(file) else { return Board::first() };
    serde_json::from_slice(&saved).unwrap_or_else(|error| {
        // Kept aside, so whatever is wrong with it can still be put right by hand.
        eprintln!("Home could not be read ({error}). It is kept as home-broken.json.");
        let _ = std::fs::rename(file, file.with_file_name("home-broken.json"));
        Board::first()
    })
}

fn draw(studio: &Studio, look: Look, wide: u32, turn: f32, known: Option<Arc<Card>>) -> anyhow::Result<Shown> {
    let card = match known {
        Some(card) => card,
        None => Arc::new(studio.card(&look, wide)?),
    };
    let drawn = card.turned(turn)?;
    Ok(Shown { look, wide, turn, card, drawn })
}

impl Ready {
    pub fn make(studio: Studio, file: PathBuf, page: (f32, f32)) -> anyhow::Result<Ready> {
        let board = load(&file);
        let page = Page { w: page.0 - RIM * 2.0, h: page.1 - RIM * 2.0 - UNDER_BAR };
        let mut cards = HashMap::new();
        for thing in &board.things {
            if let What::Picture(look) = &thing.what {
                let wide = thing.spot(page).w.round().max(1.0) as u32;
                cards.insert(thing.id, draw(&studio, look.clone(), wide, thing.at.turn, None)?);
            }
        }
        let wall = studio.wallpaper(&board.wallpaper).or_else(|error| {
            eprintln!("the wallpaper could not be read: {error}");
            studio.wallpaper(&Source::art(WALLPAPERS[0]))
        })?;
        let art = ART.iter().map(|(name, shape)| {
            let source = Source::art(name);
            let thumb = studio.thumb(&source)?;
            let look = if *name == "art-lake" { Look::framed(source, *shape) } else { Look::bare(source, *shape) };
            Ok((look, thumb))
        });
        let art = art.collect::<anyhow::Result<_>>()?;
        let walls = WALLPAPERS.iter().map(|name| Ok((Source::art(name), studio.thumb(&Source::art(name))?)));
        let walls = walls.collect::<anyhow::Result<_>>()?;
        Ok(Ready { studio, file, board, cards, wall, art, walls })
    }
}

impl Home {
    pub fn new(ready: Ready, cx: &mut Context<Desk>) -> Home {
        let above = cx.new(|cx| Field::new("Words above", LONGEST_WORDS, cx));
        let below = cx.new(|cx| Field::new("Words below", LONGEST_WORDS, cx));
        for field in [&above, &below] {
            cx.observe(field, |desk, _, cx| desk.words_changed(cx)).detach();
        }
        Home {
            ready,
            was: None,
            before: Vec::new(),
            after: Vec::new(),
            typing: false,
            arranging: Fade::still(false, SLIDES),
            picked: Vec::new(),
            shelf: Fade::still(false, SLIDES),
            tab: Tab::Widgets,
            tab_was: Tab::Widgets,
            tab_since: Instant::now() - SLIDES,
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
            above,
            below,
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
        if was != self.ready.board {
            self.before.push(was);
            if self.before.len() > UNDOS {
                self.before.remove(0);
            }
            self.after.clear();
            self.typing = false;
            self.save();
        }
    }

    // Sends everything on its way from how the board was to how it is.
    fn set_off(&mut self, was: &Board) {
        let now = Instant::now();
        for thing in &self.ready.board.things {
            match was.thing(thing.id) {
                Some(old) if old.what == thing.what && old.at != thing.at => {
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
}

impl Desk {
    fn page(&self) -> Page {
        Page { w: self.space.0.max(1.0), h: (self.space.1 - UNDER_BAR).max(1.0) }
    }

    fn board(&mut self) -> &mut Board {
        &mut self.home.ready.board
    }

    // A change made by a key rather than by hand: everything glides to where it goes.
    fn change(&mut self, cx: &mut Context<Self>, does: impl FnOnce(&mut Board, Page)) {
        let (was, page) = (self.home.ready.board.clone(), self.page());
        does(self.board(), page);
        self.home.set_off(&was);
        self.follow_wallpaper(&was, cx);
        self.home.commit(was);
        self.home.picked.retain(|id| self.home.ready.board.thing(*id).is_some());
        self.follow_picks(cx);
        cx.notify();
    }

    fn step_back(&mut self, forward: bool, cx: &mut Context<Self>) {
        let home = &mut self.home;
        let Some(board) = (if forward { home.after.pop() } else { home.before.pop() }) else { return };
        let was = std::mem::replace(&mut home.ready.board, board);
        home.set_off(&was);
        if forward { home.before.push(was.clone()) } else { home.after.push(was.clone()) }
        home.typing = false;
        home.save();
        home.picked.retain(|id| home.ready.board.thing(*id).is_some());
        self.follow_wallpaper(&was, cx);
        self.follow_picks(cx);
        cx.notify();
    }

    fn follow_wallpaper(&mut self, was: &Board, cx: &mut Context<Self>) {
        let source = self.home.ready.board.wallpaper.clone();
        if source == was.wallpaper {
            return;
        }
        let studio = self.home.ready.studio.clone();
        cx.spawn(async move |desk, cx| {
            let wanted = source.clone();
            let drawn = cx.background_spawn(async move { studio.wallpaper(&source) }).await;
            let _ = desk.update(cx, |desk, cx| {
                if desk.home.ready.board.wallpaper != wanted {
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
        if !on {
            self.home.shelf.go(false);
            self.pick(Vec::new(), cx);
        }
        cx.notify();
    }

    fn pick(&mut self, ids: Vec<u32>, cx: &mut Context<Self>) {
        self.home.picked = ids;
        self.home.typing = false;
        self.follow_picks(cx);
        cx.notify();
    }

    // The tools and the two lines of words show what is picked.
    fn follow_picks(&mut self, cx: &mut Context<Self>) {
        let page = self.page();
        let home = &mut self.home;
        home.tools.go(!home.picked.is_empty());
        let spots = home.picked.iter().filter_map(|id| home.ready.board.thing(*id)).map(|thing| thing.spot(page));
        if let Some(extent) = Extent::of(spots) {
            let room = TOOLS + TOOLS_AIR * 2.0;
            home.tools_on_top = extent.bottom > page.h - room && extent.top > room;
            home.tools_for = home.picked.first().copied();
        }
        if let Some(Thing { what: What::Picture(look), .. }) = home.only_picked() {
            let (above, below) = (look.above.clone(), look.below.clone());
            home.above.clone().update(cx, |field, cx| field.set_text(&above, cx));
            home.below.clone().update(cx, |field, cx| field.set_text(&below, cx));
        }
    }

    fn words_changed(&mut self, cx: &mut Context<Self>) {
        let Some(Thing { id, what: What::Picture(look), .. }) = self.home.only_picked().cloned() else { return };
        let words = |field: &Entity<Field>| field.read(cx).text().to_string();
        let now = Look { above: words(&self.home.above), below: words(&self.home.below), ..look.clone() };
        if now == look {
            return;
        }
        if !self.home.typing {
            let was = self.home.ready.board.clone();
            self.home.before.push(was);
            self.home.after.clear();
            self.home.typing = true;
        }
        let page = self.page();
        if let Some(thing) = self.board().thing_mut(id) {
            thing.restyle(now, page);
        }
        self.home.save();
        cx.notify();
    }

    fn restyle(&mut self, cx: &mut Context<Self>, does: impl Fn(&mut Look)) {
        let ids = self.home.picked.clone();
        self.change(cx, |board, page| {
            for id in ids {
                if let Some(thing) = board.thing_mut(id)
                    && let What::Picture(mut look) = thing.what.clone()
                {
                    does(&mut look);
                    thing.restyle(look, page);
                }
            }
        });
    }

    fn remove_picked(&mut self, cx: &mut Context<Self>) {
        let ids = self.home.picked.clone();
        self.change(cx, |board, _| board.things.retain(|thing| !ids.contains(&thing.id)));
    }

    fn copy_picked(&mut self, cx: &mut Context<Self>) {
        let ids = self.home.picked.clone();
        let mut fresh = Vec::new();
        self.change(cx, |board, page| {
            let is_picture = |board: &Board, id: u32| matches!(board.thing(id), Some(Thing { what: What::Picture(_), .. }));
            let pictures = ids.into_iter().filter(|id| is_picture(board, *id)).collect::<Vec<_>>();
            fresh = pictures.into_iter().filter_map(|id| board.copy(id, page)).collect();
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

    fn handle_at(&self, at: (f32, f32)) -> Option<(u32, Option<(f32, f32)>)> {
        let thing = self.home.only_picked()?;
        let spot = thing.spot(self.page());
        let near = |(x, y): (f32, f32)| (at.0 - x).hypot(at.1 - y) <= HANDLE_TOUCH;
        if thing.turns() && near(spot.turner(self.turner_is_below(spot))) {
            return Some((thing.id, None));
        }
        let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
        corners.into_iter().find(|(x, y)| near(spot.point(*x, *y))).map(|corner| (thing.id, Some(corner)))
    }

    fn press_page(&mut self, press: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.clone().focus(window, cx);
        let (at, page) = (self.on_page(press.position), self.page());
        self.home.shelf.go(false);
        self.home.typing = false;
        self.home.glides.clear();
        let handle = self.handle_at(at);
        let grip = if let Some((id, corner)) = handle
            && let Some(thing) = self.home.ready.board.thing(id)
        {
            let spot = thing.spot(page);
            match corner {
                Some(corner) => {
                    let (x, y) = spot.point(corner.0, corner.1);
                    Grip::Corner { id, corner, was: spot, off: (at.0 - x, at.1 - y) }
                }
                None => Grip::Turner { id, off: spot.turn - turn_to((spot.x, spot.y), at, true), below: self.turner_is_below(spot) },
            }
        } else if let Some(id) = self.home.ready.board.hit(page, at) {
            let mut picked = self.home.picked.clone();
            if press.modifiers.shift {
                if picked.contains(&id) { picked.retain(|had| *had != id) } else { picked.push(id) }
            } else if !picked.contains(&id) {
                picked = vec![id];
            }
            self.pick(picked, cx);
            if press.click_count == 2
                && let Some(Thing { what: What::Picture(look), .. }) = self.home.only_picked()
                && look.frame.is_some()
            {
                let spot = self.home.only_picked().map(|thing| thing.spot(page)).unwrap_or_default();
                let field = if at.1 < spot.y - spot.h * 0.3 { &self.home.above } else { &self.home.below };
                field.read(cx).focus.clone().focus(window, cx);
                return;
            }
            let spots = self.home.picked.iter().filter_map(|id| Some((*id, self.home.ready.board.thing(*id)?.spot(page))));
            Grip::Things { pressed: at, were: spots.collect(), moves: false }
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
            Grip::Things { pressed, were, moves } => {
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
                if let Some(thing) = self.board().thing_mut(*id) {
                    let (keeps, least) = (thing.keeps_shape(), thing.least());
                    thing.put(was.pulled(*corner, (to.0 - off.0, to.1 - off.1), keeps, least), page);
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
                        picked.push(thing.id);
                    }
                }
                self.home.picked = picked;
            }
            Grip::Fresh { what, pressed } => {
                if (to.0 - pressed.0).hypot(to.1 - pressed.1) >= SLACK {
                    self.home.tucked.go(true);
                    // The tools were for something else.
                    self.home.tools.go(false);
                    self.home.was = Some(self.home.ready.board.clone());
                    let id = self.board().put_new(what.clone(), to, page);
                    self.home.came.insert(id, Instant::now());
                    self.home.picked = vec![id];
                    let were = self.home.ready.board.thing(id).map(|thing| (id, thing.spot(page))).into_iter().collect();
                    grip = Grip::Things { pressed: to, were, moves: true };
                }
            }
        }
        self.hand = Some(Hand::Board(grip));
        cx.notify();
    }

    pub(super) fn drop_page(&mut self, grip: Grip, cx: &mut Context<Self>) {
        self.home.tucked.go(false);
        self.home.guides.clear();
        if let Grip::Fresh { what, .. } = &grip {
            self.press_shelf(what.clone(), cx);
        }
        if let Grip::Things { were, moves: true, .. } = &grip {
            let ids: Vec<u32> = were.iter().map(|(id, _)| *id).collect();
            self.board().keep_in(&ids);
        }
        if let Some(was) = self.home.was.take() {
            self.home.commit(was);
        }
        self.follow_picks(cx);
        cx.notify();
    }

    // Escape takes back one thing at a time.
    pub(super) fn let_go(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.hand, Some(Hand::Board(_))) {
            self.hand = None;
            self.home.tucked.go(false);
            self.home.guides.clear();
            if let Some(was) = self.home.was.take() {
                let now = std::mem::replace(self.board(), was);
                self.home.set_off(&now);
                self.home.picked.retain(|id| self.home.ready.board.thing(*id).is_some());
            }
            self.follow_picks(cx);
        } else if self.hand.is_some() {
            self.drop_it(false, cx);
        } else if !self.focus.is_focused(window) {
            self.focus.clone().focus(window, cx);
        } else if self.home.shelf.on {
            self.home.shelf.go(false);
        } else if !self.home.picked.is_empty() {
            self.pick(Vec::new(), cx);
        } else if self.home.arranging.on {
            self.arrange_home(false, cx);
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
            Some((_, None)) => CursorStyle::PointingHand,
            Some((id, Some((x, y)))) => {
                let turn = self.home.ready.board.thing(id).map_or(0.0, |thing| thing.at.turn);
                let slope = (y.atan2(x).to_degrees() + turn).rem_euclid(180.0);
                match slope {
                    ..22.5 | 157.5.. => CursorStyle::ResizeLeftRight,
                    22.5..67.5 => CursorStyle::ResizeUpLeftDownRight,
                    67.5..112.5 => CursorStyle::ResizeUpDown,
                    _ => CursorStyle::ResizeUpRightDownLeft,
                }
            }
            None if self.home.ready.board.hit(self.page(), at).is_some() => CursorStyle::OpenHand,
            None => CursorStyle::Arrow,
        };
        if cursor != self.home.cursor {
            self.home.cursor = cursor;
            cx.notify();
        }
    }

    pub(super) fn press_key(&mut self, press: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.view != View::Home || self.stage != Stage::Bombers {
            return;
        }
        let (key, keys) = (press.keystroke.key.as_str(), press.keystroke.modifiers);
        let on_board = self.focus.is_focused(window);
        if keys.control && key == "v" && on_board {
            self.paste_picture(cx);
        }
        if !self.home.arranging.on {
            return;
        }
        match key {
            "z" if keys.control => self.step_back(keys.shift, cx),
            "y" if keys.control => self.step_back(true, cx),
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
        let shelf = if self.home.shelf.on { RAIL + SHELF + INSET } else { 0.0 };
        if !matches!(what, What::Picture(_)) && self.home.ready.board.has(&what) {
            self.change(cx, |board, _| board.things.retain(|thing| thing.what != what));
            return;
        }
        let mut fresh = 0;
        let step = (self.home.ready.board.things.len() % 6) as f32 * 20.0 - 50.0;
        self.change(cx, |board, page| fresh = board.put_new(what, ((page.w + shelf) / 2.0 + step, page.h / 2.0 + step), page));
        self.pick(vec![fresh], cx);
    }

    fn choose_picture(&mut self, for_wall: bool, cx: &mut Context<Self>) {
        let chosen =
            cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: !for_wall, prompt: None });
        cx.spawn(async move |desk, cx| {
            if let Ok(Ok(Some(paths))) = chosen.await {
                let given = paths.into_iter().map(Given::Path).collect();
                let _ = desk.update(cx, |desk, cx| desk.take_in(given, None, for_wall, cx));
            }
        })
        .detach();
    }

    fn paste_picture(&mut self, cx: &mut Context<Self>) {
        let entries = cx.read_from_clipboard().map(|item| item.into_entries().collect::<Vec<_>>()).unwrap_or_default();
        let mut given = Vec::new();
        for entry in entries {
            match entry {
                ClipboardEntry::Image(image) => given.push(Given::Bytes(image.bytes)),
                ClipboardEntry::ExternalPaths(paths) => given.extend(paths.paths().iter().cloned().map(Given::Path)),
                ClipboardEntry::String(_) => {}
            }
        }
        self.take_in(given, None, false, cx);
    }

    // What Windows says about pictures dragged over the window.
    pub(super) fn hear_carried(&mut self, carried: Carried, cx: &mut Context<Self>) {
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
                self.take_in(given, Some(on_page(at)), false, cx);
            }
        }
        cx.notify();
    }

    fn say(&mut self, what: &'static str) {
        self.home.note = Some((what.into(), Instant::now()));
    }

    fn take_in(&mut self, given: Vec<Given>, at: Option<(f32, f32)>, for_wall: bool, cx: &mut Context<Self>) {
        if given.is_empty() {
            return;
        }
        let studio = self.home.ready.studio.clone();
        cx.spawn(async move |desk, cx| {
            let kept = cx.background_spawn(async move {
                let keep = |given: Given| match given {
                    Given::Path(path) => studio.keep(&std::fs::read(path)?),
                    Given::Bytes(bytes) => studio.keep(&bytes),
                };
                given.into_iter().map(keep).collect::<Vec<_>>()
            });
            let kept = kept.await;
            let _ = desk.update(cx, |desk, cx| {
                // The empty card stayed where it was dropped until now.
                desk.home.landing.go(false);
                let failed = kept.iter().filter(|kept| kept.is_err()).count();
                let pictures: Vec<(Source, f32)> = kept.into_iter().flatten().collect();
                if failed > 0 {
                    desk.say("That isn’t a picture that can be opened here");
                }
                if for_wall {
                    if let Some((source, _)) = pictures.into_iter().next() {
                        desk.change(cx, |board, _| board.wallpaper = source);
                    }
                } else if !pictures.is_empty() {
                    let mut fresh = Vec::new();
                    desk.change(cx, |board, page| {
                        let (x, y) = at.unwrap_or((page.w / 2.0, page.h / 2.0));
                        for (nth, (source, shape)) in pictures.into_iter().enumerate() {
                            let off = nth as f32 * APART;
                            fresh.push(board.put_new(What::Picture(Look::framed(source, shape)), (x + off, y + off), page));
                        }
                    });
                    desk.arrange_home(true, cx);
                    desk.pick(fresh, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    // ---- drawing ----

    // Sees to it that every picture is drawn as it should look now. The old one stays until the new one is ready.
    pub(super) fn draw_pictures(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.home.tidy();
        let (page, scale) = (self.page(), window.scale_factor());
        let is_sizing = matches!(self.hand, Some(Hand::Board(Grip::Corner { .. })));
        let turning = match self.hand {
            Some(Hand::Board(Grip::Turner { id, .. })) => Some(id),
            _ => None,
        };
        let home = &mut self.home;
        for thing in &home.ready.board.things {
            let What::Picture(look) = &thing.what else { continue };
            if home.drawing.contains(&thing.id) || home.broken.contains(&thing.id) {
                continue;
            }
            let shown = home.ready.cards.get(&thing.id).filter(|shown| shown.look == *look);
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
                let drawn = cx.background_spawn(async move { draw(&studio, look, wide, turn, known) }).await;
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
        let wall = |image: &Arc<RenderImage>| img(image.clone()).absolute().size_full().object_fit(ObjectFit::Cover);
        let home = &self.home;
        div().absolute().size_full().map(|under| match &home.wall_was {
            Some((old, since)) => {
                under.child(wall(old)).child(div().absolute().size_full().opacity(ease(share(*since, WALL_FADES))).child(wall(&home.ready.wall)))
            }
            None => under.child(wall(&home.ready.wall)),
        })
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
                board.child(over).children(self.draw_marks())
            })
            .children((landing > 0.0).then(|| self.draw_carried(landing)).into_iter().flatten())
            .children((arranging > 0.0).then(|| self.draw_shelf(cx)))
            .children((home.tools.now() > 0.0).then(|| self.draw_tools(cx)).flatten())
            .children(home.note.as_ref().map(|(text, since)| note(text, *since, home.tools.now())));
        div().absolute().size_full().opacity(shown).child(board).into_any_element()
    }

    // An empty card for every picture on its way in, right where it will be.
    fn draw_carried(&self, shows: f32) -> Vec<AnyElement> {
        let (at, many) = self.home.carried;
        let look = Look::framed(Source::art("art-lake"), 1.25);
        let ((w, h), (side, above, _), (across, down)) = (look.size(), look.edges(), look.photo());
        let size = 0.9 + 0.1 * shows;
        let card = |nth: usize| {
            let off = nth as f32 * APART;
            let place = Rect { x: at.0 + off - w * size / 2.0, y: at.1 + off - h * size / 2.0, w: w * size, h: h * size };
            let photo = Rect { x: side * size, y: above * size, w: across * size, h: down * size };
            at_rect(div(), place)
                .rounded(px(3.0))
                .bg(rgb(CARD))
                .shadow(shadow())
                .opacity(shows)
                .child(at_rect(row(), photo).justify_center().bg(rgb(CARD_PHOTO)).child(icon("picture", 2.6, ink(CARD_INK))))
                .into_any_element()
        };
        (0..many.min(4)).map(card).collect()
    }

    fn draw_thing(&self, thing: &Thing, spot: Spot, come: f32, live: bool, cx: &mut Context<Self>) -> AnyElement {
        let size = 0.9 + 0.1 * come;
        let around = |w: f32, h: f32| Rect { x: spot.x - w * size / 2.0, y: spot.y - h * size / 2.0, w: w * size, h: h * size };
        match &thing.what {
            What::Widget(screen) => self.widget(thing.id, *screen, around(spot.w, spot.h), live, cx).opacity(come).into_any_element(),
            What::Icon(screen) => {
                let (screen, at) = (*screen, around(spot.w, spot.h));
                let part = at.w / 80.0;
                at_rect(surface(false), at)
                    .id(("icon", thing.id))
                    .opacity(come)
                    .shadow(shadow())
                    .p(px(FRAME_RIM * part))
                    .text_color(ink(FRAME_INK))
                    .child(token(screen, 1.7 * part, 0.8 * part))
                    .when(live, |tile| {
                        tile.cursor_pointer()
                            .hover(|tile| tile.border_color(edge(true)).bg(rgb(FRAME_IN_USE)))
                            .on_click(cx.listener(move |desk, _, _, cx| desk.open(screen, Some(desk.from_home(at)), cx)))
                    })
                    .into_any_element()
            }
            What::Picture(look) => match self.home.ready.cards.get(&thing.id) {
                Some(shown) => {
                    // What is drawn may still have the look from before, so it goes where its own photo belongs.
                    let spot = refit(spot, look, &shown.look);
                    let (w, h) = (spot.w * shown.drawn.w * size, spot.w * shown.drawn.h * size);
                    let at = Rect { x: spot.x - w / 2.0, y: spot.y - h / 2.0, w, h };
                    at_rect(img(shown.drawn.image.clone()).object_fit(ObjectFit::Fill), at).opacity(come).into_any_element()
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
    fn draw_marks(&self) -> Vec<AnyElement> {
        let (page, home) = (self.page(), &self.home);
        let mut out = Vec::new();
        for guide in &home.guides {
            let line = div().absolute().bg(rgb(ACCENT));
            out.push(match guide {
                Guide::Down(x) => line.left(px(x - 0.5)).top_0().w(px(1.0)).h_full().into_any_element(),
                Guide::Across(y) => line.top(px(y - 0.5)).left_0().h(px(1.0)).w_full().into_any_element(),
            });
        }
        let spots: Vec<Spot> =
            home.picked.iter().filter_map(|id| home.ready.board.thing(*id)).map(|thing| thing.what.spot(home.place(thing), page)).collect();
        let alone = home.only_picked().filter(|_| !matches!(self.hand, Some(Hand::Board(Grip::Things { moves: true, .. }))));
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
                            window.paint_path(line, rgb(ACCENT));
                        }
                    }
                },
            )
            .absolute()
            .size_full()
            .into_any_element(),
        );
        if let (Some(_), [spot]) = (alone, &spots[..]) {
            let handle = |(x, y): (f32, f32)| {
                let half = HANDLE / 2.0;
                at_rect(div(), Rect { x: x - half, y: y - half, w: HANDLE, h: HANDLE })
                    .rounded_full()
                    .bg(rgb(0xFFFFFF))
                    .border(px(1.5))
                    .border_color(rgb(ACCENT))
                    .into_any_element()
            };
            out.extend(spot.corners().map(handle));
            if turner {
                out.push(handle(spot.turner(below)));
            }
        }
        if let Some(Hand::Board(Grip::Net { from, to, .. })) = &self.hand {
            let net = Extent::between(*from, *to);
            let at = Rect { x: net.left, y: net.top, w: net.right - net.left, h: net.bottom - net.top };
            out.push(at_rect(div(), at).border_1().border_color(rgb(ACCENT)).bg(rgba(MARKER)).into_any_element());
        }
        out
    }

    // ---- the shelf, on the left ----

    fn draw_shelf(&self, cx: &mut Context<Self>) -> AnyElement {
        let (page, home) = (self.page(), &self.home);
        let comes = home.arranging.now() * (1.0 - home.tucked.now());
        let out = home.shelf.now();
        let step = RAIL_KEY + BETWEEN;
        let slid = mix(home.tab_was as usize as f32, home.tab as usize as f32, ease(share(home.tab_since, SLIDES)));
        let keys = TABS.map(|(tab, sign, name)| {
            column()
                .id(name)
                .items_center()
                .justify_center()
                .gap(em(0.35))
                .size(px(RAIL_KEY))
                .rounded(px(KEY_ROUND + 1.0))
                .when(!home.shelf.on || tab != home.tab, |key| key.hover(|key| key.bg(rgb(BAR_HOVER))))
                .child(icon(sign, 1.5, ink(FRAME_INK)))
                .child(words(name, 0.74))
                .on_click(cx.listener(move |desk, _, _, cx| desk.press_rail(tab, cx)))
        });
        let inner = match home.tab {
            Tab::Widgets => self.shelf_widgets(cx),
            Tab::Pictures => self.shelf_pictures(cx),
            Tab::Wallpaper => self.shelf_wallpapers(cx),
        };
        // One piece: the shelf grows out of the rail, whose keys stay where they are.
        let (w, short) = (RAIL + SHELF * out, step * 3.0 - BETWEEN + RAIL_AIR * 2.0 + 2.0);
        let at = Rect { x: INSET - (w + INSET + 40.0) * (1.0 - comes), y: INSET, w, h: mix(short, page.h - INSET * 2.0, out) };
        at_rect(surface(false), at)
            .occlude()
            .shadow(shadow())
            .text_color(ink(FRAME_INK))
            .child(
                div().absolute().inset_0().overflow_hidden().when(out > 0.0, |inside| {
                    let plate = Rect { x: RAIL_AIR, y: RAIL_AIR + step * slid, w: RAIL_KEY, h: RAIL_KEY };
                    inside.child(at_rect(div(), plate).rounded(px(KEY_ROUND + 1.0)).bg(rgb(BAR_ON)).opacity(out)).child(
                        div()
                            .id("shelf")
                            .absolute()
                            .left(px(RAIL))
                            .top_0()
                            .bottom_0()
                            .w(px(SHELF - 2.0))
                            .opacity(out)
                            .overflow_y_scroll()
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
        let home = &mut self.home;
        let closes = home.shelf.on && home.tab == tab;
        // Coming out, the plate is already there.
        home.tab_was = if home.shelf.on { home.tab } else { tab };
        (home.tab, home.tab_since) = (tab, Instant::now());
        home.shelf.go(!closes);
        cx.notify();
    }

    // A press on the shelf adds it. A drag carries it out.
    fn fresh(what: What, cx: &mut Context<Self>) -> impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static {
        cx.listener(move |desk, press: &MouseDownEvent, window, cx| {
            desk.focus.clone().focus(window, cx);
            let pressed = desk.on_page(press.position);
            desk.hand = Some(Hand::Board(Grip::Fresh { what: what.clone(), pressed }));
        })
    }

    fn shelf_widgets(&self, cx: &mut Context<Self>) -> Div {
        let mut choice = |id: &'static str, nth: usize, screen: Screen, what: What, (w, h): (f32, f32)| {
            let on = self.home.ready.board.has(&what);
            tile((id, nth), h)
                .w(px(w))
                .p(px(3.0))
                .when(on, |tile| tile.border_color(rgb(ACCENT)))
                .child(token(screen, 1.45, 0.76))
                .on_mouse_down(MouseButton::Left, Self::fresh(what, cx))
        };
        let grid = |choices: Vec<Stateful<Div>>| div().flex().flex_wrap().gap(px(8.0)).children(choices);
        let widgets = Screen::ALL.into_iter().filter(|screen| screen.has_widget()).enumerate();
        let widgets = widgets.map(|(nth, screen)| choice("widget", nth, screen, What::Widget(screen), (TILE, 78.0))).collect();
        let icons = Screen::ALL.into_iter().enumerate();
        let icons = icons.map(|(nth, screen)| choice("icon", nth, screen, What::Icon(screen), (69.0, 69.0))).collect();
        column().gap(px(8.0)).child(strong("Widgets", 0.9)).child(grid(widgets)).child(strong("Icons", 0.9).mt(px(6.0))).child(grid(icons))
    }

    fn shelf_pictures(&self, cx: &mut Context<Self>) -> Div {
        let own = row()
            .id("own picture")
            .justify_center()
            .gap(em(0.5))
            .h(px(38.0))
            .mb(px(8.0))
            .rounded(px(KEY_ROUND + 1.0))
            .bg(rgb(ACCENT))
            .hover(|key| key.bg(rgb(0xF7C48C)))
            .text_color(ink(PLATE))
            .child(icon("picture", 1.05, ink(PLATE)))
            .child(strong("Choose a picture", 0.9))
            .on_click(cx.listener(|desk, _, _, cx| desk.choose_picture(false, cx)));
        let art = self.home.ready.art.iter().enumerate().map(|(nth, (look, thumb))| {
            tile(("art", nth), 112.0)
                .p(em(0.6))
                .child(img(thumb.clone()).size_full().object_fit(ObjectFit::Contain))
                .on_mouse_down(MouseButton::Left, Self::fresh(What::Picture(look.clone()), cx))
        });
        column().child(own).child(div().flex().flex_wrap().gap(px(8.0)).children(art))
    }

    fn shelf_wallpapers(&self, cx: &mut Context<Self>) -> Div {
        let chosen = &self.home.ready.board.wallpaper;
        let mut walls: Vec<Stateful<Div>> = Vec::new();
        for (nth, (source, thumb)) in self.home.ready.walls.iter().enumerate() {
            let wanted = source.clone();
            walls.push(
                tile(("wall", nth), 66.0)
                    .when(source == chosen, |tile| tile.border_color(rgb(ACCENT)))
                    .child(img(thumb.clone()).size_full().rounded(px(KEY_ROUND - 1.0)).object_fit(ObjectFit::Cover))
                    .on_click(cx.listener(move |desk, _, _, cx| {
                        let wanted = wanted.clone();
                        desk.change(cx, |board, _| board.wallpaper = wanted);
                    })),
            );
        }
        walls.push(
            tile(("wall", walls.len()), 66.0)
                .when(matches!(chosen, Source::File(_)), |tile| tile.border_color(rgb(ACCENT)))
                .gap(em(0.35))
                .child(icon("picture", 1.2, ink(FRAME_INK)))
                .child(strong("Your picture", 0.78))
                .on_click(cx.listener(|desk, _, _, cx| desk.choose_picture(true, cx))),
        );
        div().flex().flex_wrap().gap(px(8.0)).children(walls)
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
        let line = || div().w(px(1.0)).h(px(20.0)).flex_none().mx(px(3.0)).bg(edge(false));
        let shows = home.tools.now();
        let mut keys: Vec<AnyElement> = Vec::new();
        if let Some(look) = look {
            let frames = [None].into_iter().chain((0..FRAMES.len()).map(Some));
            for (nth, frame) in frames.enumerate() {
                let chosen = look.frame == frame;
                keys.push(
                    row()
                        .id(("frame", nth))
                        .justify_center()
                        .size(px(22.0))
                        .flex_none()
                        .rounded_full()
                        .border(px(2.0))
                        .border_color(if chosen { rgb(ACCENT) } else { rgba(0) })
                        .hover(|ring| ring.border_color(rgba(GRIP)))
                        .child(match frame {
                            Some(frame) => div().size(px(14.0)).rounded_full().border_1().border_color(edge(true)).bg(rgb(FRAMES[frame].0)).into_any_element(),
                            None => icon("x", 0.8, ink(BAR_INK_SOFT)).into_any_element(),
                        })
                        .on_click(cx.listener(move |desk, _, _, cx| desk.restyle(cx, |look| look.frame = frame)))
                        .into_any_element(),
                );
            }
            keys.push(line().into_any_element());
            if look.frame.is_some() {
                keys.push(div().w(px(136.0)).child(home.above.clone()).into_any_element());
                keys.push(div().w(px(136.0)).child(home.below.clone()).into_any_element());
                keys.push(line().into_any_element());
            }
            keys.push(
                tool("tape")
                    .when(look.tape, |key| key.bg(rgb(BAR_ON)))
                    .on_click(cx.listener(|desk, _, _, cx| desk.restyle(cx, |look| look.tape = !look.tape)))
                    .into_any_element(),
            );
        }
        for (sign, up) in [("front", true), ("back", false)] {
            let raise = cx.listener(move |desk, _: &gpui::ClickEvent, _, cx| {
                let ids = desk.home.picked.clone();
                desk.change(cx, |board, _| board.raise(&ids, up));
            });
            keys.push(tool(sign).on_click(raise).into_any_element());
        }
        if home.picked.iter().any(is_picture) {
            keys.push(tool("copy").on_click(cx.listener(|desk, _, _, cx| desk.copy_picked(cx))).into_any_element());
        }
        keys.push(tool("trash").on_click(cx.listener(|desk, _, _, cx| desk.remove_picked(cx))).into_any_element());
        let off = TOOLS_AIR - 14.0 * (1.0 - shows);
        Some(
            div()
                .absolute()
                // In the middle of what the shelf leaves.
                .left(px((RAIL + SHELF + INSET) * home.shelf.now() * (1.0 - home.tucked.now())))
                .right_0()
                .map(|line| if home.tools_on_top { line.top(px(off)) } else { line.bottom(px(off)) })
                .flex()
                .justify_center()
                .opacity(shows)
                .child(surface(false).occlude().shadow(shadow()).flex().items_center().h(px(TOOLS)).px(px(RAIL_AIR)).gap(px(3.0)).children(keys))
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
                    .child(icon("arrange", 1.15, ink(BAR_INK)))
                    .child(strong("Arrange", 0.9))
                    .on_click(cx.listener(|desk, _, _, cx| desk.arrange_home(true, cx))),
            );
        }
        let step = |sign: &'static str, can: bool| {
            key(sign).w(px(PLACE)).child(icon(sign, 1.2, ink(BAR_INK)).opacity(if can { 1.0 } else { 0.35 }))
        };
        keys.opacity(home.arranging.now())
            .child(step("undo", !home.before.is_empty()).on_click(cx.listener(|desk, _, _, cx| desk.step_back(false, cx))))
            .child(step("redo", !home.after.is_empty()).on_click(cx.listener(|desk, _, _, cx| desk.step_back(true, cx))))
            .child(
                key("done")
                    .px(em(0.95))
                    .mx(px(3.0))
                    .bg(rgb(ACCENT))
                    .hover(|key| key.bg(rgb(0xF7C48C)))
                    .text_color(ink(PLATE))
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
        load(&self.home.ready.file) == self.home.ready.board
    }

    pub fn write(&mut self, above: &str, below: &str, cx: &mut Context<Self>) {
        self.home.above.clone().update(cx, |field, cx| field.set_text(above, cx));
        self.home.below.clone().update(cx, |field, cx| field.set_text(below, cx));
    }

    pub fn show_shelf(&mut self, nth: usize, cx: &mut Context<Self>) {
        if !self.home.shelf.on || self.home.tab != TABS[nth].0 {
            self.press_rail(TABS[nth].0, cx);
        }
    }

    pub fn take_wallpaper(&mut self, name: &str, cx: &mut Context<Self>) {
        self.change(cx, |board, _| board.wallpaper = Source::art(name));
    }

    // How long a picture that wide takes to draw, and then to turn, in milliseconds.
    pub fn time_a_picture(&self, wide: u32) -> anyhow::Result<(f32, f32)> {
        let look = Look { below: "lake day, august".into(), ..Look::framed(Source::art("art-lake"), 1.0) };
        let start = Instant::now();
        let card = self.home.ready.studio.card(&look, wide)?;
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

fn tool(sign: &'static str) -> Stateful<Div> {
    row()
        .id(sign)
        .justify_center()
        .size(px(TOOLS - RAIL_AIR * 2.0 - 2.0))
        .flex_none()
        .rounded(px(KEY_ROUND))
        .hover(|key| key.bg(rgb(BAR_ON)))
        .child(icon(sign, 1.15, ink(FRAME_INK)))
}

// What stands for a screen: its icon on a piece of its own paper, and its name.
fn token(screen: Screen, sign: f32, name: f32) -> Div {
    column()
        .size_full()
        .items_center()
        .child(
            row()
                .w_full()
                .flex_1()
                .min_h_0()
                .justify_center()
                .rounded(px(PAPER_ROUND))
                .bg(screen.paper())
                .child(icon(screen.icon(), sign, ink(screen.ink()))),
        )
        .child(one_line(words(screen.short_name(), name)).flex_none().max_w_full().pt(em(0.12 * name)))
}

fn tile(id: (&'static str, usize), high: f32) -> Stateful<Div> {
    column()
        .id(id)
        .items_center()
        .justify_center()
        .w(px(TILE))
        .h(px(high))
        .rounded(px(FRAME_ROUND - 2.0))
        .border(px(2.0))
        .border_color(rgba(0))
        .bg(rgb(QUIET))
        .cursor_pointer()
        .hover(|tile| tile.bg(rgb(BAR_ON)))
}

// Something to say, at the bottom, above the tools when they are out.
fn note(text: &SharedString, since: Instant, tools: f32) -> Div {
    let along = share(since, NOTE_STAYS);
    let shows = ease((along * 12.0).min(1.0)) * ((1.0 - along) * 8.0).min(1.0);
    div().absolute().left_0().right_0().bottom(px(TOOLS_AIR + (TOOLS + 8.0) * tools)).flex().justify_center().opacity(shows).child(
        surface(false).shadow(shadow()).flex().items_center().h(px(TOOLS)).px(em(1.0)).text_color(ink(FRAME_INK)).child(strong(text.clone(), 0.88)),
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
