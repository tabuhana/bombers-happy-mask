// The whole window: the inner screen area that holds Home, the panes over it, or a game, and the bar that slides over it.

mod added;
mod apps;
mod books;
pub mod calendar;
pub mod clock;
mod film;
mod cards;
mod consoles;
mod dock;
mod does;
mod drawings;
pub(crate) mod dress;
mod flaps;
mod games;
pub mod habits;
mod home;
mod keys;
mod locks;
pub mod fitness;
pub mod money;
pub mod moods;
mod old_saves;
mod parts;
mod picker;
pub mod player;
mod saver;
pub mod scenes;
mod sees;
mod sound;
mod stands;
mod table;
pub mod town;
mod views;
mod volume;
mod walls;
mod ways;
pub mod weather;

use std::rc::Rc;
use std::time::{Duration, Instant};

use bombers_shared::{Do, Heard, Sound, SoundKind};
use futures::StreamExt;
use futures::channel::mpsc::UnboundedReceiver;
use gpui::{
    AnyElement, AnyWindowHandle, App, AppContext, Context, CursorStyle, DispatchPhase, Div, Entity, FocusHandle, InteractiveElement, IntoElement, ObjectFit,
    MouseButton, SharedString, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Render, Rgba, ScrollHandle, Stateful, StatefulInteractiveElement, Styled, StyledImage, Task,
    Window, WindowBackgroundAppearance, WindowControlArea, actions, canvas, div, img, point, prelude::FluentBuilder, px, rgb, rgba,
};

use crate::art::Art;
use crate::board::{Face, Widget};
use crate::book::Notebook;
use crate::brain::Brain;
use crate::drops::{self, Carried};
use crate::field::{Redo, Undo};
use crate::games::{Game, Runs};
use crate::jar::Jars;
use crate::kit::emoji;
use crate::look::*;
use crate::play::{self, News, Order};
use crate::screens::{Screen, choose};
use crate::settings::Settings;
use crate::terminal::{Tells, Terminal};
use crate::theme::{Theme, faint};
use gpui_renderer_d3d11::{Glass, window_shape};
use crate::tree::{Aim, Along, Rect, Side, Tree, way_to_split};

use added::Added;
use apps::Apps;
use books::Books;
use calendar::DatePage;
use clock::ClockPage;
use weather::RainPage;
use fitness::FitnessPage;
use money::MoneyPage;
use consoles::{Consoles, Runner};
use dock::{Dock, Held};
use dress::Dress;
use flaps::Flap;
use habits::HabitPage;
pub use home::Ready;
pub use stands::Falls;
use games::Menu;
use home::{Grip, Home};
use keys::Keys;
pub use keys::Spot as KeySpot;
use locks::Locks;
pub use locks::Spot as LockSpot;
use moods::MoodPage;
use old_saves::OldSaves;
use picker::Picker;
use table::Table;
use player::{Player, Slide};
pub use saver::Launch;
use saver::Saver;
use parts::Written;
use sees::Towns;
pub use sees::Watched;
use town::Town;
pub use volume::Spot as SoundSpot;
use views::Views;
use volume::Volume;
use walls::Walls;
use ways::Ways;

actions!(bombers, [LetGo]);

const PANE_MOVES: Duration = Duration::from_millis(460);
const PANE_FADES: Duration = Duration::from_millis(300);
const MARKER_MOVES: Duration = Duration::from_millis(220);
const NUDGE: Duration = Duration::from_millis(320);
// How far the mouse goes before a press on a pane's bar is a drag.
const LIFTS_AFTER: f32 = 6.0;
const VIEW_FADES: Duration = Duration::from_millis(420);
const GAME_FADES: Duration = Duration::from_millis(520);
// A game that hasn't drawn by then is shown as it is, with the way back over it.
const LONGEST_WAIT: Duration = Duration::from_secs(5);
// How far the bar reaches into the inner area. Home and the panes start under it, a game doesn't.
const UNDER_BAR: f32 = BAR_AIR + BAR - RIM;
// As Bombers' own bars do it.
const BAR_SLIDES: Duration = Duration::from_millis(420);
const BAR_STAYS: Duration = Duration::from_millis(600);

pub const RIM: f32 = 6.0;
// As Bombers' own bar floats: clear of the rim on every side.
const BAR_AIR: f32 = RIM + BAR_LIES;
const BAR: f32 = 40.0;
// How near the top the mouse brings the bar out.
const TOUCH: f32 = RIM + 4.0;
// On the outside the bar is as high as the plate above the content, which starts at the same height either way.
const BAR_OUTSIDE: f32 = RIM + UNDER_BAR;
const INSET: f32 = 8.0;

// Panes and widgets are the window over again, smaller: a thin frame, and a bar of their own that floats inside and stays.
const STRIP_AIR: f32 = BAR_LIES;
const STRIP: f32 = 30.0;

// The keys in the bar, and the wider one that counts the panes.
const KEY: f32 = 32.0;
const PLACE: f32 = 36.0;
const PLACE_OF_PANES: f32 = 52.0;
const BETWEEN: f32 = 2.0;
const STEPS: Duration = Duration::from_millis(380);

// How wide a frame draws the inner area's round corners. It reaches well past the window's own.
const AROUND: f32 = 100.0;
const ROUNDEST_OVER_A_GAME: f32 = 20.0;

struct Glide {
    from: Rect,
    to: Rect,
    began: Instant,
    takes: Duration,
}

impl Glide {
    fn still(at: Rect) -> Glide {
        Glide { from: at, to: at, began: Instant::now(), takes: PANE_MOVES }
    }

    fn now(&self) -> Rect {
        self.from.toward(self.to, ease(share(self.began, self.takes)))
    }

    fn go(&mut self, to: Rect) {
        if self.to != to {
            *self = Glide { from: self.now(), to, began: Instant::now(), takes: self.takes };
        }
    }

    fn is_moving(&self) -> bool {
        self.from != self.to && self.began.elapsed() < self.takes
    }
}

// The window's bar, which comes out from under the rim and goes back there.
struct Bar {
    out: Fade,
    // Puts it away once the mouse has been gone long enough.
    lingers: Option<Task<()>>,
    // Out for good, which is everywhere but over a game.
    stays: bool,
    // The window is being dragged by it, or resized.
    held: bool,
    has_mouse: bool,
}

// What the pressed mouse is holding.
enum Hand {
    Pane { id: u32, pressed: (f32, f32), at: (f32, f32), lifted: Option<Instant>, aim: Option<Aim> },
    // The line before that pane, and how far from its middle it was taken.
    Line { after: u32, off: f32 },
    // Something on Home.
    Board(Grip),
    // Home in 3D, which turns.
    Town,
    // How loud that is, or everything.
    Volume(Option<String>),
    // Something for the bar at the bottom.
    Dock(Held),
    // A line or a band of the music player.
    Music(Slide),
    // The hour that is on the rain map.
    Rain,
}

struct Pane {
    id: u32,
    // Nothing yet, while the user picks what to open here.
    screen: Option<Screen>,
    terminal: Option<Entity<Terminal>>,
    book: Option<Entity<Notebook>>,
    // One that was added with Link, instead of a screen of Bombers' own.
    app: Option<Added>,
    filled: Instant,
    nudged: Option<Instant>,
    // Put behind the one that is expanded.
    tucked: Fade,
    scroll: ScrollHandle,
    glide: Glide,
    closed: Option<Instant>,
}

// Where the user is, as the keys on the left of the bar show it.
#[derive(Clone, Copy, PartialEq)]
enum Stands {
    Home,
    Panes,
    Game,
}

#[derive(Clone, Copy, PartialEq)]
enum View {
    Home,
    Panes,
}

#[derive(Clone, Copy, PartialEq)]
enum Stage {
    Bombers,
    Waiting,
    Leaving(Instant),
    Game,
    Returning { began: Instant, ends_game: bool },
}

pub struct Desk {
    window: AnyWindowHandle,
    brain: Brain,
    // What the brain couldn't read, once it has been said.
    troubles: Vec<String>,
    home: Home,
    pub town: Town,
    films: film::Films,
    pub jars: Jars,
    pub scenes: scenes::Scenes,
    pub moods: MoodPage,
    pub habits: HabitPage,
    pub calendar: DatePage,
    pub clock: ClockPage,
    pub money: MoneyPage,
    pub fitness: FitnessPage,
    flap: Flap,
    pub towns: Towns,
    pub rain: RainPage,
    watched: Vec<Watched>,
    pub player: Player,
    pub focus: FocusHandle,
    tree: Option<Tree>,
    panes: Vec<Pane>,
    in_use: Option<u32>,
    expanded: Option<u32>,
    // The key for it, which a pane on its own has no use for.
    expand_key: Fade,
    // The key for the panes, which is there while any are open.
    panes_key: Fade,
    stood: Stands,
    stands: Stands,
    stepped: Instant,
    hand: Option<Hand>,
    marker: Glide,
    marker_shows: Fade,
    made: u32,
    view: View,
    view_since: Instant,
    space: (f32, f32),
    bar: Bar,
    volume: Volume,
    apps: Apps,
    keys: Keys,
    locks: Locks,
    picker: Picker,
    walls: Walls,
    menu: Menu,
    pub table: Table,
    ways: Ways,
    views: Views,
    consoles: Consoles,
    saver: Saver,
    // When it was first there.
    opened: Instant,
    dock: Dock,
    pub settings: Settings,
    dress: Dress,
    // How far the bars have gone outside. Over a game the window's bar always floats.
    outside: Fade,
    strips_outside: Fade,
    mouse_was_here: bool,
    stage: Stage,
    // The one that is open, or was last.
    game: Game,
    game_is_open: bool,
    game_drew: bool,
    // Anything of it can be heard, its page can be told how loud it may be, and what it was told.
    game_plays: bool,
    game_hears: bool,
    game_told: Option<String>,
    // What it had saved in the Bombers from before, while the brain is asked for that, and what ends the waiting for it to open.
    old_saves: Option<OldSaves>,
    opening: Option<Task<()>>,
    // What is under the window can be seen through it.
    sees_through: bool,
    // What the pages of added apps were told: whether the mouse is theirs, which one has the keys, and what each of Bombers' own does.
    pages_mouse: bool,
    pages_keys: Option<u32>,
    page_keys: Vec<Do>,
    // Dots to a point, as the pages were last laid out.
    pages_scale: f32,
    written: Written,
    books: Books,
    pub paces: Vec<String>,
    // What the game's page said to the self-check.
    pub page_said: Option<String>,
    // When each frame was drawn, once the self-check has asked.
    times: Option<Vec<Option<Instant>>>,
}

impl Desk {
    pub fn new(
        (mut brain, mut heard): (Brain, UnboundedReceiver<Heard>),
        ready: Ready,
        mut news: UnboundedReceiver<News>,
        mut carried: UnboundedReceiver<Carried>,
        window: AnyWindowHandle,
        launch: (Rc<Art>, Instant),
        cx: &mut Context<Desk>,
    ) -> Desk {
        let early = std::mem::take(&mut brain.early);
        cx.spawn(async move |desk, cx| {
            let _ = desk.update(cx, |desk, cx| early.iter().for_each(|(n, what)| desk.answer(*n, what, cx)));
            while let Some(heard) = heard.next().await {
                if desk.update(cx, |desk, cx| desk.hear_brain(heard, cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        cx.spawn(async move |desk, cx| {
            while let Some(news) = news.next().await {
                if desk.update(cx, |desk, cx| desk.hear(news, cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        cx.spawn(async move |desk, cx| {
            while let Some(carried) = carried.next().await {
                if desk.update(cx, |desk, cx| desk.hear_carried(carried, cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        // The clock.
        cx.spawn(async move |desk, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(5)).await;
                let ticks = desk.update(cx, |desk, cx| {
                    if !crate::is_checking() {
                        // Windows doesn't notice a controller, so a game that was just left counts as something done.
                        let idle = play::idle().min(desk.stepped.elapsed());
                        desk.saver_by_itself(idle, cx);
                        desk.lock_by_itself(idle, cx);
                    }
                    cx.notify();
                });
                if ticks.is_err() {
                    break;
                }
            }
        })
        .detach();
        let settings = Settings::of(&brain.state.chosen);
        crate::region::follow(crate::region::Region::of(&brain.state.chosen));
        brain.keep_copy(cx.background_executor());
        let mut desk = Desk {
            window,
            troubles: Vec::new(),
            home: Home::new(ready, cx),
            town: Town::new(settings.in_3d),
            films: film::Films::new(),
            jars: Jars::new(cx.svg_renderer()),
            scenes: scenes::Scenes::new(),
            moods: MoodPage::new(cx),
            habits: HabitPage::new(cx),
            calendar: DatePage::new(cx),
            clock: ClockPage::new(cx),
            money: MoneyPage::new(cx),
            fitness: FitnessPage::new(cx),
            flap: Flap::new(),
            towns: Towns::new(cx),
            rain: RainPage::new(),
            watched: Vec::new(),
            player: Player::new(cx),
            focus: cx.focus_handle(),
            tree: None,
            panes: Vec::new(),
            in_use: None,
            expanded: None,
            expand_key: Fade::still(false, PANE_FADES),
            panes_key: Fade::still(false, STEPS),
            stood: Stands::Home,
            stands: Stands::Home,
            stepped: Instant::now() - STEPS,
            hand: None,
            marker: Glide { takes: MARKER_MOVES, ..Glide::still(Rect::default()) },
            marker_shows: Fade::still(false, MARKER_MOVES),
            made: 0,
            view: View::Home,
            view_since: Instant::now() - VIEW_FADES,
            space: (0.0, 0.0),
            bar: Bar {
                out: Fade::still(true, BAR_SLIDES),
                lingers: None,
                stays: true,
                held: false,
                has_mouse: false,
            },
            volume: Volume::default(),
            apps: Apps::new(cx),
            keys: Keys::new(cx),
            locks: Locks::new(!brain.state.lock.shows_anything(), cx),
            picker: Picker::default(),
            walls: Walls::default(),
            menu: Menu::new(crate::games()),
            // The other checks are of the menu by itself.
            ways: Ways::new(),
            views: Views::new(),
            table: Table::new(crate::games_desk().is_some() && (!crate::is_checking() || crate::check::has_desk())),
            consoles: Consoles::new(crate::console_program().filter(|_| !crate::is_checking() || crate::check::has_desk()), cx),
            saver: Saver::after(launch),
            opened: Instant::now(),
            dock: Dock::default(),
            dress: Dress::new(Theme::all(&brain.state.themes), &settings),
            outside: Fade::still(settings.bars_outside, BAR_SLIDES),
            strips_outside: Fade::still(settings.bars_outside, BAR_SLIDES),
            settings,
            brain,
            mouse_was_here: false,
            stage: Stage::Bombers,
            game: Game::default(),
            game_is_open: false,
            game_drew: false,
            game_plays: false,
            game_hears: false,
            game_told: None,
            old_saves: None,
            opening: None,
            sees_through: false,
            pages_mouse: false,
            pages_keys: None,
            page_keys: Vec::new(),
            pages_scale: 1.0,
            written: Written::default(),
            books: Books::new(),
            paces: Vec::new(),
            page_said: None,
            times: None,
        };
        desk.tell_own_keys();
        desk
    }

    // Before another one comes: only one of them is ever out.
    fn put_panels_away(&mut self, cx: &mut Context<Self>) {
        self.show_apps(false, cx);
        self.show_picker(false, cx);
        self.show_walls(false, cx);
        self.show_keys(false, cx);
        self.show_locks(false, cx);
        self.show_volume(false, cx);
        self.show_flap(None, cx);
        self.call_dock(false, cx);
    }

    fn whole(&self) -> Rect {
        let gap = self.gap();
        Rect { x: gap, y: UNDER_BAR + gap, w: self.space.0 - gap * 2.0, h: self.space.1 - UNDER_BAR - gap * 2.0 }
    }

    fn placed(&self) -> Vec<(u32, Rect)> {
        self.tree.as_ref().map(|tree| tree.place(self.whole(), self.gap()).0).unwrap_or_default()
    }

    fn pane(&mut self, id: u32) -> Option<&mut Pane> {
        self.panes.iter_mut().find(|pane| pane.id == id && pane.closed.is_none())
    }

    fn arrange(&mut self, at_once: bool) {
        let (whole, expanded) = (self.whole(), self.expanded);
        let placed = self.placed();
        self.expand_key.go(placed.len() > 1);
        for (id, rect) in placed {
            if let Some(pane) = self.pane(id) {
                let rect = if expanded == Some(id) { whole } else { rect };
                pane.tucked.go(expanded.is_some_and(|expanded| expanded != id));
                if at_once { pane.glide = Glide::still(rect) } else { pane.glide.go(rect) }
            }
        }
    }

    fn look_at(&mut self, view: View) {
        if self.view != view {
            self.view = view;
            self.hand = None;
            // Turning back halfway carries on from where the fade had got to.
            let left = VIEW_FADES.saturating_sub(self.view_since.elapsed());
            self.view_since = Instant::now().checked_sub(left).unwrap_or_else(Instant::now);
        }
    }

    // The pane in use splits, or the roomiest one that can.
    fn host(&self) -> Option<(u32, Side)> {
        let (mut placed, gap) = (self.placed(), self.gap());
        placed.sort_by(|(_, a), (_, b)| (b.w * b.h).total_cmp(&(a.w * a.h)));
        placed.sort_by_key(|(id, _)| Some(*id) != self.in_use);
        placed.into_iter().find_map(|(id, rect)| Some((id, way_to_split(rect, gap)?)))
    }

    pub fn open(&mut self, screen: Screen, from: Option<Rect>, cx: &mut Context<Self>) {
        self.expanded = None;
        let host = self.host();
        if self.tree.is_none() || host.is_some() {
            self.add(Some(screen), host, from, cx);
        } else if let Some(id) = self.in_use {
            self.choose(id, screen, cx);
        }
        self.arrange(false);
        self.look_at(View::Panes);
        cx.notify();
    }

    fn add(&mut self, screen: Option<Screen>, host: Option<(u32, Side)>, from: Option<Rect>, cx: &mut Context<Self>) {
        self.made += 1;
        let id = self.made;
        match (&mut self.tree, host) {
            (Some(tree), Some((host, side))) => tree.split(host, side, id),
            _ => self.tree = Some(Tree::Pane(id)),
        }
        self.in_use = Some(id);
        let to = self.placed().into_iter().find(|(placed, _)| *placed == id).map(|(_, rect)| rect).unwrap_or_default();
        let (now, book) = (Instant::now(), self.book_for(screen, cx));
        self.panes.push(Pane {
            id,
            screen,
            terminal: terminal_for(id, screen, cx),
            book,
            app: None,
            filled: now,
            nudged: None,
            tucked: Fade::still(false, PANE_FADES),
            scroll: ScrollHandle::new(),
            glide: Glide::still(from.unwrap_or_else(|| to.shrunk(0.95))),
            closed: None,
        });
    }

    pub fn choose(&mut self, id: u32, screen: Screen, cx: &mut Context<Self>) {
        self.leave_book(id, cx);
        let (terminal, book) = (terminal_for(id, Some(screen), cx), self.book_for(Some(screen), cx));
        if let Some(pane) = self.pane(id) {
            (pane.screen, pane.terminal, pane.book, pane.app) = (Some(screen), terminal, book, None);
            pane.filled = Instant::now();
            pane.scroll = ScrollHandle::new();
        }
        self.in_use = Some(id);
        cx.notify();
    }

    fn split(&mut self, id: u32, cx: &mut Context<Self>) {
        let gap = self.gap();
        let way = self.placed().into_iter().find(|(placed, _)| *placed == id).and_then(|(_, rect)| way_to_split(rect, gap));
        if let Some(side) = way {
            self.expanded = None;
            self.add(None, Some((id, side)), None, cx);
            self.arrange(false);
        } else if let Some(pane) = self.pane(id) {
            pane.nudged = Some(Instant::now());
        }
        cx.notify();
    }

    pub fn expand(&mut self, id: u32, cx: &mut Context<Self>) {
        self.expanded = if self.expanded == Some(id) { None } else { Some(id) };
        self.in_use = Some(id);
        self.raise(id);
        self.arrange(false);
        cx.notify();
    }

    // Draws it over the others on its way.
    fn raise(&mut self, id: u32) {
        if self.panes.iter().any(|pane| pane.id == id && pane.app.is_some()) {
            play::order(Order::Added(id, crate::added::Order::Raise));
        }
        self.panes.sort_by_key(|pane| pane.id == id);
    }

    // ---- a pane or a line in the hand ----

    fn take_pane(&mut self, id: u32, at: (f32, f32), cx: &mut Context<Self>) {
        self.use_pane(id, cx);
        if self.expanded.is_none() && self.placed().len() > 1 {
            self.hand = Some(Hand::Pane { id, pressed: at, at, lifted: None, aim: None });
        }
    }

    fn take_line(&mut self, after: u32, at: (f32, f32)) {
        let line = self.tree.as_ref().and_then(|tree| tree.place(self.whole(), self.gap()).1.into_iter().find(|line| line.after == after));
        if let Some(line) = line {
            let along = if line.along == Along::Row { at.0 } else { at.1 };
            self.hand = Some(Hand::Line { after, off: along - line.middle() });
        }
    }

    fn drag(&mut self, to: (f32, f32), keys: gpui::Modifiers, cx: &mut Context<Self>) {
        if matches!(self.hand, Some(Hand::Board(_))) {
            return self.drag_page(to, keys, cx);
        }
        if matches!(self.hand, Some(Hand::Town)) {
            return play::order(Order::TownMouse(play::Mouse::Drag, to.0, to.1));
        }
        if let Some(Hand::Volume(one)) = &self.hand {
            let one = one.clone();
            return self.drag_volume(one.as_deref(), to.0, cx);
        }
        if matches!(self.hand, Some(Hand::Dock(_))) {
            return self.drag_dock(to, cx);
        }
        if let Some(Hand::Music(slide)) = self.hand {
            return self.drag_slide(slide, to, cx);
        }
        if matches!(self.hand, Some(Hand::Rain)) {
            return self.drag_rain(to, cx);
        }
        let (all, gap) = (self.whole(), self.gap());
        let Some(tree) = &mut self.tree else { return };
        match &mut self.hand {
            None | Some(Hand::Board(_) | Hand::Town | Hand::Volume(_) | Hand::Dock(_) | Hand::Music(_) | Hand::Rain) => return,
            Some(Hand::Line { after, off }) => {
                let Some(line) = tree.place(all, gap).1.into_iter().find(|line| line.after == *after) else { return };
                let along = if line.along == Along::Row { to.0 } else { to.1 };
                tree.set_share(*after, line.share_at(along - *off));
                self.arrange(true);
            }
            Some(Hand::Pane { id, pressed, at, lifted, aim }) => {
                *at = to;
                if lifted.is_none() && (to.0 - pressed.0).hypot(to.1 - pressed.1) < LIFTS_AFTER {
                    return;
                }
                lifted.get_or_insert_with(Instant::now);
                let landing = tree.aim(all, gap, *id, to.0, to.1);
                *aim = landing.map(|(aim, _)| aim);
                self.mark(landing.map(|(_, part)| part));
            }
        }
        cx.notify();
    }

    // Where what is carried would land, which goes over from one part to the next.
    fn mark(&mut self, part: Option<Rect>) {
        if let Some(part) = part {
            if self.marker_shows.now() > 0.0 {
                self.marker.go(part);
            } else {
                self.marker = Glide { takes: MARKER_MOVES, ..Glide::still(part) };
            }
        }
        self.marker_shows.go(part.is_some());
    }

    // ---- terminals ----

    fn is_in_panes(&self) -> bool {
        self.stage == Stage::Bombers && self.view == View::Panes && !self.is_at_games()
    }

    // The one the keys go to.
    pub fn terminal_in_use(&self) -> Option<&Entity<Terminal>> {
        let pane = self.panes.iter().find(|pane| Some(pane.id) == self.in_use && pane.closed.is_none())?;
        pane.terminal.as_ref().filter(|_| self.is_in_panes() && self.shows_screen(Screen::Terminal))
    }

    // Those that can be seen, and where.
    fn terminals(&self) -> impl Iterator<Item = (u32, &Entity<Terminal>, Rect)> {
        let shows = self.is_in_panes() && self.shows_screen(Screen::Terminal);
        let seen = move |pane: &&Pane| shows && pane.closed.is_none() && self.expanded.is_none_or(|expanded| expanded == pane.id);
        self.panes.iter().filter(seen).filter_map(|pane| Some((pane.id, pane.terminal.as_ref()?, pane.glide.to)))
    }

    // What takes things dropped on it, in the window's own units.
    fn takes_drops(&self) -> Vec<Rect> {
        if !self.brain.state.lock.shows_anything() {
            return Vec::new();
        }
        let is_on_board = self.view == View::Home && self.stage == Stage::Bombers && !self.in_3d() && !self.is_at_games();
        if self.saver.has_window() || self.walls.round.out.on || is_on_board || self.desk_takes_drops() {
            return vec![Rect { x: 0.0, y: 0.0, w: self.space.0 + RIM * 2.0, h: self.space.1 + RIM * 2.0 }];
        }
        let places = self.terminals().map(|(.., at)| at).chain(self.books_seen().map(|(.., at)| at)).chain(self.music_at().map(|(_, at)| at));
        places.map(|at| Rect { x: at.x + RIM, y: at.y + RIM, ..at }).collect()
    }

    // The music player's pane, while it can be seen.
    fn music_at(&self) -> Option<(u32, Rect)> {
        let is_seen = |pane: &&Pane| self.is_in_panes() && self.shows_screen(Screen::Music) && pane.closed.is_none() && self.expanded.is_none_or(|expanded| expanded == pane.id);
        self.panes.iter().filter(is_seen).find(|pane| pane.screen == Some(Screen::Music)).map(|pane| (pane.id, pane.glide.to))
    }

    // Before each frame: every terminal knows its colours and how much room it has.
    fn fit_terminals(&self, window: &Window, cx: &mut Context<Self>) {
        let worn = self.worn(Some(Screen::Terminal));
        for pane in self.panes.iter().filter(|pane| pane.closed.is_none()) {
            if let Some(terminal) = &pane.terminal {
                let room = wearing(worn, || pane.room());
                terminal.update(cx, |terminal, cx| terminal.fit(worn.lines, room, window, cx));
            }
        }
    }

    fn drop_it(&mut self, at: (f32, f32), lands: bool, cx: &mut Context<Self>) {
        let Some(hand) = self.hand.take() else { return };
        if matches!(hand, Hand::Town) {
            let does = if lands { play::Mouse::Release } else { play::Mouse::Move };
            play::order(Order::TownMouse(does, at.0, at.1));
            return cx.notify();
        }
        if matches!(hand, Hand::Rain) {
            return cx.notify();
        }
        if matches!(hand, Hand::Music(_)) {
            return self.drop_slide(lands, cx);
        }
        if matches!(hand, Hand::Volume(_)) {
            // It can have been let go anywhere.
            if lands {
                self.mouse_at(at, cx);
            }
            return cx.notify();
        }
        self.marker_shows.go(false);
        let hand = match hand {
            Hand::Board(grip) => return self.drop_page(grip, cx),
            Hand::Dock(held) => return self.drop_in_dock(held, lands, cx),
            hand => hand,
        };
        if let (Hand::Pane { id, aim: Some(aim), .. }, Some(tree), true) = (hand, &mut self.tree, lands) {
            *tree = tree.moved(id, aim);
            self.raise(id);
            self.arrange(false);
        }
        cx.notify();
    }

    pub fn close(&mut self, id: u32, cx: &mut Context<Self>) {
        self.leave_book(id, cx);
        let Some(pane) = self.pane(id) else { return };
        pane.closed = Some(Instant::now());
        if self.expanded == Some(id) {
            self.expanded = None;
        }
        if let Some(tree) = self.tree.take() {
            let (left, next) = tree.without(id);
            self.tree = left;
            self.in_use = next;
        }
        if self.tree.is_none() {
            self.look_at(View::Home);
        }
        self.arrange(false);
        cx.notify();
    }

    // What is open where, for the self-check to compare.
    pub fn arrangement(&self) -> Vec<(Option<Screen>, Rect, f32)> {
        let screen = |id| self.panes.iter().find(|pane| pane.id == id);
        self.placed()
            .into_iter()
            .filter_map(|(id, rect)| screen(id).map(|pane| (pane.screen, rect, f32::from(pane.scroll.offset().y))))
            .collect()
    }

    pub fn scroll_last(&mut self, by: f32) {
        if let Some(pane) = self.panes.iter().max_by_key(|pane| pane.id) {
            pane.scroll.set_offset(point(px(0.0), px(-by)));
        }
    }

    // ---- the bar ----

    // Counted from the inner area.
    pub fn mouse_at(&mut self, at: (f32, f32), cx: &mut Context<Self>) {
        self.mouse_near_dock(at, cx);
        let on = at.1 + RIM < if self.bar.out.on { BAR_AIR + BAR } else { TOUCH } || self.volume_has(at);
        self.give_bar_mouse(on);
        if !on {
            self.linger(cx);
            return;
        }
        self.bring_bar(cx);
    }

    fn bring_bar(&mut self, cx: &mut Context<Self>) {
        self.bar.lingers = None;
        if !self.bar.out.on {
            self.bar.out.go(true);
            cx.notify();
        }
    }

    fn linger(&mut self, cx: &mut Context<Self>) {
        if self.bar.stays {
            self.give_bar_mouse(false);
            return;
        }
        if !self.bar.out.on || self.bar.held || self.bar.lingers.is_some() || matches!(self.hand, Some(Hand::Volume(_))) {
            return;
        }
        self.bar.lingers = Some(cx.spawn(async move |desk, cx| {
            cx.background_executor().timer(BAR_STAYS).await;
            let _ = desk.update(cx, |desk, cx| desk.put_bar_away(cx));
        }));
    }

    fn put_bar_away(&mut self, cx: &mut Context<Self>) {
        self.bar.lingers = None;
        self.give_bar_mouse(false);
        self.bar.out.go(false);
        self.volume.out.go(false);
        cx.notify();
    }

    fn give_bar_mouse(&mut self, on: bool) {
        if self.bar.has_mouse != on {
            self.bar.has_mouse = on;
            play::order(Order::Bar(on));
        }
    }

    // It hides over a game, never over Home or the panes.
    fn keep_bar(&mut self, cx: &mut Context<Self>) {
        let stays = !matches!(self.stage, Stage::Leaving(_) | Stage::Game);
        self.outside.go(self.settings.bars_outside && stays);
        self.strips_outside.go(self.settings.bars_outside);
        self.panes_key.go(self.tree.is_some());
        let stands = match (self.stage, self.view) {
            _ if self.is_at_games() => Stands::Game,
            (Stage::Waiting | Stage::Leaving(_) | Stage::Game, _) => Stands::Game,
            (_, View::Home) => Stands::Home,
            (_, View::Panes) => Stands::Panes,
        };
        if stands != self.stands {
            (self.stood, self.stands, self.stepped) = (self.stands, stands, Instant::now());
        }
        if self.bar.stays == stays {
            return;
        }
        self.bar.stays = stays;
        if stays {
            self.bring_bar(cx);
        } else if !self.bar.held {
            // It makes room at once, also when the mouse is still on the key that opened the game.
            self.put_bar_away(cx);
        }
    }

    pub fn change_look(&mut self, cx: &mut Context<Self>) {
        // From how it was last chosen, also while the brain hasn't answered yet.
        let are_outside = self.brain.waits("bars", None).map_or(self.settings.bars_outside, |waits| waits == "outside");
        let to = if are_outside { "inside" } else { "outside" };
        self.choose_it(Do::new("bars").with(to), cx);
    }

    // How far the window's bar and the bars inside have gone outside, for the self-check.
    pub fn bars_are_outside(&self) -> (f32, f32) {
        (self.outside.now(), self.strips_outside.now())
    }

    pub fn bar_is_out(&self) -> bool {
        self.bar.out.on && !self.bar.out.is_moving()
    }

    pub fn bar_is_away(&self) -> bool {
        !self.bar.out.on && !self.bar.out.is_moving()
    }

    // Where the panes are in the window, oldest first, for the self-check.
    pub fn panes(&self) -> Vec<(u32, Option<Screen>, Rect)> {
        let mut panes: Vec<_> = self
            .panes
            .iter()
            .filter(|pane| pane.closed.is_none())
            .map(|pane| (pane.id, pane.screen, Rect { x: pane.glide.to.x + RIM, y: pane.glide.to.y + RIM, ..pane.glide.to }))
            .collect();
        panes.sort_by_key(|(id, ..)| *id);
        panes
    }

    // ---- the swap ----

    pub fn is_in_game(&self) -> bool {
        self.stage == Stage::Game
    }

    pub fn is_home(&self) -> bool {
        self.stage == Stage::Bombers
    }

    pub fn is_at_home(&self) -> bool {
        self.stands == Stands::Home
    }

    pub fn has_game(&self) -> bool {
        self.game_is_open
    }

    // One at a time: another one that was going on ends.
    fn to_game(&mut self, game: Game, cx: &mut Context<Self>) {
        if self.stage != Stage::Bombers {
            return;
        }
        if !self.brain.state.lock.shows(bombers_shared::GAMES) {
            return self.ask_for_games(Do::new("play").with(&game.id), cx);
        }
        if self.game_is_open && self.game != game {
            self.game_opens(false);
            // Its program saves and ends the one before by itself.
            if !(self.is_on_console() && game.runs == Runs::OnConsole) {
                self.run_game(Runner::Close);
            }
        }
        if game.runs != Runs::OnConsole {
            self.forget_the_desk();
        }
        self.stay_in_menu();
        self.game = game;
        self.stage = Stage::Waiting;
        cx.notify();
        self.game_drew = self.game_is_open;
        if self.menu.out.on {
            self.menu.dive.go(true);
        }
        if self.game_is_open {
            self.run_game(Runner::Show);
            // Asleep it may not have heard how loud it can be.
            self.game_told = None;
            self.tell_level();
            return;
        }
        self.game_opens(true);
        self.open_game(cx);
    }

    fn go_in(&mut self, cx: &mut Context<Self>) {
        self.stage = Stage::Leaving(Instant::now());
        self.run_game(Runner::Enter);
        cx.notify();
    }

    pub fn back(&mut self, ends_game: bool, cx: &mut Context<Self>) {
        match self.stage {
            Stage::Leaving(_) | Stage::Game => {
                self.stage = Stage::Returning { began: Instant::now(), ends_game };
                self.run_game(Runner::Leave);
                self.hand_game_to_desk(cx);
            }
            Stage::Waiting => {
                self.stage = Stage::Bombers;
                self.menu.dive.go(false);
                self.game_opens(self.game_is_open && !ends_game && self.game_drew);
                self.run_game(if self.game_is_open { Runner::Hide } else { Runner::Close });
                self.turn_desk_round();
            }
            Stage::Bombers | Stage::Returning { .. } => {}
        }
        cx.notify();
    }

    // Between the games menu and a game that is going on. Without one Games only comes and goes.
    pub fn swap(&mut self, cx: &mut Context<Self>) {
        match self.stage {
            Stage::Bombers if self.menu.out.on && self.game_is_open => {
                self.forget_the_desk();
                self.to_game(self.game.clone(), cx);
            }
            Stage::Bombers if self.menu.out.on || self.table.on => self.leave_games(cx),
            Stage::Bombers => self.show_games(true, cx),
            _ => self.back(false, cx),
        }
    }

    fn hear(&mut self, news: News, cx: &mut Context<Self>) {
        match news {
            News::Drew => {
                self.game_drew = true;
                cx.notify();
            }
            News::WantsLevel => self.game_wants_level(),
            News::Plays(plays) => self.game_plays(plays),
            News::Pictured => {}
            News::PageSaid(said) => self.page_said = Some(said),
            News::Town(words) => self.hear_town(&words, cx),
            News::TownBroke(why) => self.town_broke(&why, cx),
            News::Table(words) => self.hear_table(&words, cx),
            News::TableBroke(why) => self.table_broke(&why, cx),
            News::TableWantsLevel => self.table_wants_level(),
            News::Film(news) => self.hear_film(news, cx),
            News::Added(pane, news) => self.hear_added(pane, news, cx),
            News::Room(w, h) => self.console_has_room((w, h)),
            News::Heard(on) => self.console_is_heard(on),
            News::Key { code, down } => self.press_on_console(code, down),
            News::Back => self.back(false, cx),
            News::Lock => self.choose_it(Do::new("lock"), cx),
            News::Top if self.stage == Stage::Game => self.mouse_at((0.0, 0.0), cx),
            // Out of the window, or over to the bar, which then hears of it.
            News::OverTop if !self.mouse_was_here => self.linger(cx),
            News::Top | News::OverTop => {}
            News::Held(held) => {
                self.bar.held = held;
                self.bar.lingers = None;
                self.linger(cx);
            }
            News::Pace(pace) => {
                eprintln!("[test] {}: {pace}", self.game.name);
                self.paces.push(pace);
            }
            News::Broke(why) => {
                eprintln!("[test] {} stopped: {why}", self.game.name);
                self.back(true, cx);
            }
        }
    }

    // How much of the window is Bombers', from none to all of it. Ends the steps that have run their time.
    fn cover(&mut self) -> f32 {
        match self.stage {
            Stage::Bombers | Stage::Waiting => 1.0,
            Stage::Game => 0.0,
            Stage::Leaving(began) => {
                let along = share(began, GAME_FADES);
                if along >= 1.0 {
                    self.stage = Stage::Game;
                }
                1.0 - ease(along)
            }
            Stage::Returning { began, ends_game } => {
                let along = share(began, GAME_FADES);
                // The desk takes the window only once the game's last picture is on its glass.
                if along >= 1.0 && !self.consoles.hides_desk() {
                    self.stage = Stage::Bombers;
                    self.menu.dive.go(false);
                    self.game_opens(self.game_is_open && !ends_game);
                    self.run_game(if ends_game { Runner::Close } else { Runner::Hide });
                }
                ease(along)
            }
        }
    }

    // The bomb mark: out of a game or the games menu, or between Home and the panes.
    pub fn press_mark(&mut self, cx: &mut Context<Self>) {
        if self.stage != Stage::Bombers {
            self.leave_menu(cx);
            self.back(true, cx);
        } else if self.menu.out.on || self.table.on {
            self.look_at(View::Home);
            self.leave_games(cx);
        } else if self.tree.is_some() {
            self.look_at(if self.view == View::Home { View::Panes } else { View::Home });
            cx.notify();
        }
    }

    // To the panes, also out of a game, which goes on behind them.
    fn press_panes(&mut self, cx: &mut Context<Self>) {
        if self.tree.is_some() {
            self.leave_menu(cx);
            self.look_at(View::Panes);
            self.back(false, cx);
        }
    }

    // ---- drawing ----

    fn bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let in_bombers = self.stage == Stage::Bombers && !self.is_at_games();
        let outside = self.outside.now();
        div()
            .relative()
            .flex()
            .items_center()
            .size_full()
            .occlude()
            .child(floats(false, colours().plate, 1.0 - outside, false))
            .child(div().absolute().inset_0().window_control_area(WindowControlArea::Drag))
            .px(px(mix(4.0, 4.0 + RIM, outside)))
            .child(self.places(cx))
            .child(div().flex_1())
            .child(
                row()
                    .occlude()
                    .gap(px(BETWEEN))
                    .child(self.draw_chips(cx))
                    .child(div().w(px(1.0)).h(px(18.0)).mx(px(3.0)).bg(edge(false)))
                    .child(self.volume_key(cx))
                    .when(in_bombers && self.view == View::Home, |keys| keys.child(self.home_keys(cx)))
                    .when(in_bombers, |keys| {
                        keys.child(
                            key("view")
                                .w(px(PLACE))
                                .when(self.in_3d(), |key| key.bg(colours().on))
                                .child(icon("cube", 1.2, colours().ink))
                                .on_click(cx.listener(|desk, _, _, cx| desk.change_view(cx))),
                        )
                    })
                    .when(in_bombers, |keys| {
                        let sign = if self.settings.bars_outside { "bars-out" } else { "bars-in" };
                        keys.child(
                            key("look")
                                .w(px(PLACE))
                                .child(icon(sign, 1.2, colours().ink))
                                .on_click(cx.listener(|desk, _, _, cx| desk.change_look(cx))),
                        )
                    })
                    .child(div().w(px(1.0)).h(px(18.0)).mx(px(5.0)).bg(edge(false)))
                    .child(window_key("\u{E921}", WindowControlArea::Min, colours().hover))
                    .child(window_key("\u{E922}", WindowControlArea::Max, colours().hover))
                    .child(window_key("\u{E8BB}", WindowControlArea::Close, colours().danger)),
            )
    }

    // Home, the panes and the games, with a plate that slides to where the user is.
    fn places(&self, cx: &mut Context<Self>) -> Div {
        let panes = self.panes_key.now();
        let many = self.placed().len();
        let spot = |stands: Stands| match stands {
            Stands::Home => (0.0, PLACE),
            Stands::Panes => (PLACE + BETWEEN, PLACE_OF_PANES * panes),
            Stands::Game => (PLACE + BETWEEN + (PLACE_OF_PANES + BETWEEN) * panes, PLACE),
        };
        let along = ease(share(self.stepped, STEPS));
        let (was, is) = (spot(self.stood), spot(self.stands));
        let plate = Rect { x: mix(was.0, is.0, along), y: 0.0, w: mix(was.1, is.1, along), h: KEY };
        let place = |id: &'static str, stands: Stands| {
            row().id(id).justify_center().h(px(KEY)).flex_none().rounded(corners(0.0)).when(self.stands != stands, |key| {
                key.hover(|key| key.bg(colours().hover))
            })
        };
        row()
            .relative()
            .occlude()
            .child(at_rect(div(), plate).rounded(corners(0.0)).bg(colours().on))
            .child(
                place("home", Stands::Home)
                    .w(px(PLACE))
                    .child(icon("bomb", 1.25, colours().ink))
                    .on_click(cx.listener(|desk, _, _, cx| desk.press_mark(cx))),
            )
            .when(panes > 0.0, |keys| {
                keys.child(
                    place("panes", Stands::Panes)
                        .relative()
                        .ml(px(BETWEEN * panes))
                        .w(px(PLACE_OF_PANES * panes))
                        .overflow_hidden()
                        .opacity(panes)
                        .gap(em(0.4))
                        .child(icon("panes", 1.15, colours().ink))
                        .child(strong(many.max(1).to_string(), 0.86))
                        .on_click(cx.listener(|desk, _, _, cx| desk.press_panes(cx))),
                )
            })
            .child(
                place("games", Stands::Game)
                    .relative()
                    .ml(px(BETWEEN))
                    .w(px(PLACE))
                    .child(icon("pad", 1.25, colours().ink))
                    // One is going on.
                    .when(self.game_is_open, |key| key.child(row().absolute().left_0().right_0().bottom(px(2.0)).justify_center().child(dot(0.26, colours().accent))))
                    .on_click(cx.listener(|desk, _, _, cx| desk.swap(cx))),
            )
    }

    // An app is drawn in its own theme, frame and all.
    fn widget(&self, id: u32, widget: Widget, at: Rect, live: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let worn = self.worn(Some(widget.screen));
        wearing(worn.leaning(widget.hue.map(|hue| worn.sheet.hue(hue))), || match widget.face {
            Face::Scene if self.shows_screen(widget.screen) => self.widget_with_a_scene(id, widget, at, live, cx),
            _ => self.widget_in_its_theme(id, widget.screen, at, live, cx),
        })
    }

    fn widget_in_its_theme(&self, id: u32, screen: Screen, at: Rect, live: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let out = self.strips_outside.now();
        let room = (at.w - frame_rim() * 2.0, at.h - (STRIP_AIR + STRIP) - frame_rim() * 2.0);
        let is_page = screen == Screen::Notebook && self.shows_screen(screen);
        let face = match screen {
            _ if !self.shows_screen(screen) => Some(self.draw_locked_face()),
            _ if is_page => Some(self.draw_pinned(id, (room.1, under_strip(out)), cx)),
            _ => screen.face(self, room, cx),
        };
        let (sign, name) = if is_page { self.pin_is_called(id) } else { (sign_of(screen.icon()), screen.name().into()) };
        let face = div().size_full().pt(px(under_strip(out))).children(face);
        at_rect(frame(false, out), at)
            .shadow(shadow())
            .id(("widget", id))
            .child(paper().child(face))
            .child(over_paper(out).child(strip(sign, name, false, out)))
            .when(live, |widget| {
                widget
                    .cursor_pointer()
                    .hover(hovered)
                    .on_click(cx.listener(move |desk, _, _, cx| match desk.from_home(at) {
                        from if is_page => desk.open_pin(id, from, cx),
                        from => desk.open(screen, Some(from), cx),
                    }))
            })
    }

    // It has no bar: the picture is all of it, and its words lie in the picture.
    fn widget_with_a_scene(&self, id: u32, widget: Widget, at: Rect, live: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let screen = widget.screen;
        at_rect(frame(false, 0.0), at)
            .shadow(shadow())
            .id(("widget", id))
            .child(paper().child(crate::screens::scenes::face(self, id, widget, at, cx)))
            .when(live, |widget| {
                widget
                    .cursor_pointer()
                    .hover(hovered)
                    .on_click(cx.listener(move |desk, _, _, cx| match desk.from_home(at) {
                        from if screen == Screen::Notebook => desk.open_pin(id, from, cx),
                        from => desk.open(screen, Some(from), cx),
                    }))
            })
    }

    fn draw_pane(&self, pane: &Pane, cx: &mut Context<Self>) -> AnyElement {
        wearing(self.worn(pane.screen), || self.draw_pane_in_its_theme(pane, cx))
    }

    fn draw_pane_in_its_theme(&self, pane: &Pane, cx: &mut Context<Self>) -> AnyElement {
        let id = pane.id;
        let in_use = self.in_use == Some(id);
        let is_expanded = self.expanded == Some(id);
        let (gone, tucked) = (pane.gone(), pane.tucked.now());
        let lifted = match self.hand {
            Some(Hand::Pane { id: carried, lifted: Some(since), .. }) if carried == id => ease(share(since, PANE_FADES)),
            _ => 0.0,
        };
        let at = pane.drawn_at().shrunk(1.0 - 0.015 * lifted);
        let (w, h) = pane.room();
        let out = self.strips_outside.now();
        let key_shows = self.expand_key.now();
        let came = ease(share(pane.filled, PANE_FADES));
        let (sign, name) = pane.called(cx);
        let content = match (&pane.terminal, pane.screen) {
            _ if pane.app.is_some() => pane.app.as_ref().map(|app| self.draw_added(app, h, cx)),
            (_, Some(screen)) if !self.shows_screen(screen) => Some(self.draw_locked_pane(screen, h - under_strip(out), cx)),
            (Some(terminal), _) => Some(terminal.clone().into_any_element()),
            _ if pane.book.is_some() => pane.book.as_ref().map(|book| book.update(cx, |book, cx| book.draw((w, h, under_strip(out)), in_use, cx))),
            (None, Some(screen)) => screen.full(id, (w, h), self, cx),
            (None, None) => Some(choose::full(id, h, cx)),
        };
        at_rect(frame(in_use, out), at)
            .id(("pane", id))
            .opacity((1.0 - gone) * (1.0 - tucked))
            .occlude()
            .on_any_mouse_down(cx.listener(move |desk, _, _, cx| desk.use_pane(id, cx)))
            .child(
                paper()
                    .child(
                        div()
                            .id(("screen", id))
                            .size_full()
                            .relative()
                            .top(em(0.4 * (1.0 - came)))
                            .opacity(came)
                            // What scrolls goes under the bar.
                            .pt(px(under_strip(out)))
                            .overflow_y_scroll()
                            .track_scroll(&pane.scroll)
                            .children(content),
                    ),
            )
            .child(
                over_paper(out)
                    .child(
                        strip(sign, name.clone(), in_use, out)
                            .occlude()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |desk, press: &MouseDownEvent, _, cx| {
                                    desk.take_pane(id, inside(press.position), cx);
                                }),
                            )
                            .child(pane_key("split", id, "split", colours().on).on_click(cx.listener(move |desk, _, _, cx| desk.split(id, cx))))
                            .when(key_shows > 0.0, |strip| {
                                strip.child(
                                    pane_key("expand", id, if is_expanded { "shrink" } else { "expand" }, colours().on)
                                        .w(px(24.0 * key_shows))
                                        .overflow_hidden()
                                        .opacity(key_shows)
                                        .on_click(cx.listener(move |desk, _, _, cx| desk.expand(id, cx))),
                                )
                            })
                            .child(pane_key("close", id, "x", colours().danger).on_click(cx.listener(move |desk, _, _, cx| desk.close(id, cx)))),
                    )
            )
            .when(lifted > 0.0, |pane| {
                pane.child(div().absolute().inset_0().rounded(corners(border())).bg(faint(colours().plate, 0.38 * lifted)))
            })
            .into_any_element()
    }

    fn draw_lines(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        if self.expanded.is_some() {
            return Vec::new();
        }
        let lines = self.tree.as_ref().map(|tree| tree.place(self.whole(), self.gap()).1).unwrap_or_default();
        let draw = |line: crate::tree::Line| {
            let held = matches!(self.hand, Some(Hand::Line { after, .. }) if after == line.after);
            let row = line.along == Along::Row;
            let (thick, long) = if held { (4.5, 45.0) } else { (3.6, 36.0) };
            at_rect(div(), if row { line.at.grown(3.0, 0.0) } else { line.at.grown(0.0, 3.0) })
                .id(("line", line.after))
                .group("line")
                .occlude()
                .flex()
                .items_center()
                .justify_center()
                .cursor(if row { CursorStyle::ResizeLeftRight } else { CursorStyle::ResizeUpDown })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |desk, press: &MouseDownEvent, _, cx| {
                        desk.take_line(line.after, inside(press.position));
                        cx.notify();
                    }),
                )
                .child(
                    div()
                        .w(px(if row { thick } else { long }))
                        .h(px(if row { long } else { thick }))
                        .rounded_full()
                        .when(held, |grip| grip.bg(colours().grip))
                        .group_hover("line", |grip| grip.bg(colours().grip)),
                )
                .into_any_element()
        };
        lines.into_iter().map(draw).collect()
    }

    // Over the panes while one is carried: where it would land, and its name under the mouse.
    fn draw_hand(&self, cx: &App) -> Vec<AnyElement> {
        let mut out = Vec::new();
        let shows = self.marker_shows.now();
        if shows > 0.0 {
            out.push(
                at_rect(div(), self.marker.now())
                    .rounded(corners(0.0))
                    .border_2()
                    .border_color(colours().accent)
                    .bg(colours().marker)
                    .opacity(shows)
                    .into_any_element(),
            );
        }
        let cursor = match &self.hand {
            Some(Hand::Line { after, .. }) => {
                let row = self.tree.as_ref().is_some_and(|tree| {
                    tree.place(self.whole(), self.gap()).1.iter().any(|line| line.after == *after && line.along == Along::Row)
                });
                if row { CursorStyle::ResizeLeftRight } else { CursorStyle::ResizeUpDown }
            }
            Some(Hand::Pane { id, at, lifted: Some(since), .. }) => {
                let (sign, name) = self.panes.iter().find(|pane| pane.id == *id).map_or_else(|| (sign_of("plus"), "Open here".into()), |pane| pane.called(cx));
                // A box as wide as any name, so the pill's middle stays under the mouse.
                out.push(
                    div()
                        .absolute()
                        .left(px(at.0 - 150.0))
                        .top(px(at.1 - 17.0))
                        .w(px(300.0))
                        .flex()
                        .justify_center()
                        .opacity(ease(share(*since, MARKER_MOVES)))
                        .child(
                            surface(true)
                                .shadow(shadow())
                                .flex()
                                .items_center()
                                .h(px(34.0))
                                .px(em(0.9))
                                .gap(em(0.5))
                                .text_color(colours().ink)
                                .child(sign)
                                .child(strong(name, 0.86)),
                        )
                        .into_any_element(),
                );
                CursorStyle::ClosedHand
            }
            _ => return out,
        };
        // Nothing under the mouse lights up on the way.
        out.push(div().id("hand").absolute().inset_0().occlude().cursor(cursor).into_any_element());
        out
    }

    fn use_pane(&mut self, id: u32, cx: &mut Context<Self>) {
        if self.pane(id).is_some() {
            self.in_use = Some(id);
            cx.notify();
        }
    }

    // Home or the panes. A game shows through as this fades.
    fn bombers(&self, cx: &mut Context<Self>) -> impl IntoElement {
        // Its picture is taken as it will be.
        let is_pictured = self.ways.draws_home();
        let turned = if is_pictured { 1.0 } else { ease(share(self.view_since, VIEW_FADES)) };
        let home = if self.view == View::Home { turned } else { 1.0 - turned };
        let board = self.town.board.now();
        // Under the games menu nothing of it is seen, and where the games desk is it would hide that.
        let hides = !is_pictured && (self.menu_hides() || self.table.hides_all());
        let stays = if is_pictured { 1.0 } else { 1.0 - self.table.shows.now() };
        let mut panes: Vec<AnyElement> = Vec::new();
        if home < 1.0 && !hides {
            panes.extend(self.panes.iter().filter(|pane| pane.tucked.now() < 1.0).map(|pane| self.draw_pane(pane, cx)));
            panes.extend(self.draw_lines(cx));
            panes.extend(self.draw_hand(cx));
        }
        div()
            .absolute()
            .size_full()
            .when(self.town.shows.on, |desk| desk.child(self.draw_town(cx)))
            .when(home > 0.0 && board > 0.0 && !hides, |desk| desk.child(div().absolute().size_full().opacity(board * stays).child(self.draw_home(home, cx))))
            .when(home < 1.0 && !hides, |desk| desk.child(div().absolute().size_full().opacity((1.0 - home) * stays).children(panes)))
            .children(self.ways.draw())
            .when(self.is_at_table(), |desk| desk.child(self.draw_table(cx)))
            .children(self.draw_menu(cx))
            .children(self.draw_dock(cx))
            .children(self.draw_note())
    }

    // How round the window is, and then the inner area. Each is as far outside the next as it lies from it, so what is between
    // them is as wide in the corners as on the sides.
    fn rounds(&self, window: &Window, cover: f32) -> (f32, f32) {
        if window.is_maximized() || window.is_fullscreen() {
            return (0.0, 0.0);
        }
        let round = f32::from(around(INSET + RIM));
        // A game's own window has square corners, which have to stay under the rim.
        let round = mix(round.min(ROUNDEST_OVER_A_GAME), round, cover);
        (round, (round - RIM).max(0.0))
    }

    // The plate round the inner area. Its inside edge gives a game, or Home, its round corners.
    fn plate(&self, round: f32) -> Div {
        let top = mix(RIM, BAR_OUTSIDE, self.outside.now());
        if is_glass() {
            let glass = Glass { hole: Some((top, RIM)), ..glass(colours().plate, px(round)) };
            return div().absolute().inset_0().bg(glass.fill());
        }
        div()
            .absolute()
            .top(px(top - AROUND))
            .left(px(RIM - AROUND))
            .right(px(RIM - AROUND))
            .bottom(px(RIM - AROUND))
            .rounded(px(round + AROUND))
            .border(px(AROUND))
            .border_color(colours().plate)
    }

    fn is_moving(&self) -> bool {
        !self.what_moves().is_empty()
    }

    // What of it is on its way somewhere.
    pub fn what_moves(&self) -> Vec<&'static str> {
        let all = [
            ("view_since.elapsed", self.view_since.elapsed() < VIEW_FADES),
            ("bar.out.is_moving", self.bar.out.is_moving()),
            ("outside.is_moving", self.outside.is_moving()),
            ("strips_outside.is_moving", self.strips_outside.is_moving()),
            ("expand_key.is_moving", self.expand_key.is_moving()),
            ("panes_key.is_moving", self.panes_key.is_moving()),
            ("stepped.elapsed", self.stepped.elapsed() < STEPS),
            ("volume.is_moving", self.volume.is_moving()),
            ("apps.out.is_moving", self.apps.out.is_moving()),
            ("flap.out.is_moving", self.flap.out.is_moving()),
            ("moods.is_moving", self.moods.is_moving()),
            ("habits.is_moving", self.habits.is_moving()),
            ("clock.is_moving", self.clock.is_moving()),
            ("rain.is_playing", self.rain.is_playing()),
            ("player.small.is_moving", self.player.small.is_moving()),
            ("keys.out.is_moving", self.keys.out.is_moving()),
            ("locks.is_moving", self.locks.is_moving()),
            ("picker.round.is_moving", self.picker.round.is_moving()),
            ("walls.round.is_moving", self.walls.round.is_moving()),
            ("menu_moves", self.menu_moves()),
            ("table.shows.is_moving", self.table.shows.is_moving()),
            ("ways.is_moving", self.ways.is_moving()),
            ("saver.is_moving", self.saver.is_moving()),
            ("dock.is_moving", self.dock.is_moving()),
            ("scenes.hour.is_moving", self.scenes.hour.is_moving()),
            ("home.is_moving", self.home.is_moving()),
            ("books.is_moving", self.books.is_moving()),
            ("town.is_moving", self.town.is_moving()),
            ("films.shows.is_moving", self.films.shows.is_moving()),
            ("dress.is_changing", self.dress.is_changing()),
            ("marker.is_moving", self.marker.is_moving()),
            ("marker_shows.is_moving", self.marker_shows.is_moving()),
            ("hand", matches!(self.hand, Some(Hand::Pane { lifted: Some(since), .. }) if since.elapsed() < PANE_FADES)),
            ("stage", matches!(self.stage, Stage::Leaving(_) | Stage::Returning { .. })),
            ("panes", self.panes.iter().any(Pane::is_moving)),
        ];
        all.into_iter().filter(|(_, moves)| *moves).map(|(what, _)| what).collect()
    }
}

impl Pane {
    fn is_moving(&self) -> bool {
        self.closed.is_some()
            || self.glide.is_moving()
            || self.tucked.is_moving()
            || self.app.as_ref().is_some_and(Added::is_moving)
            || self.filled.elapsed() < PANE_FADES
            || self.nudged.is_some_and(|since| since.elapsed() < NUDGE)
    }
}

impl Render for Desk {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        wear(self.worn(None));
        let size = window.viewport_size();
        let space = (f32::from(size.width) - RIM * 2.0, f32::from(size.height) - RIM * 2.0);
        if space != self.space {
            self.space = space;
            self.arrange(true);
        }
        self.panes.retain(|pane| pane.closed.is_none_or(|since| since.elapsed() < PANE_FADES));
        self.keep_saver();
        self.keep_locks(cx);
        self.keep_seen(cx);
        self.keep_clock(cx);
        self.keep_rain();
        self.keep_books(window, cx);
        self.jars.begin(window);
        self.keep_scenes(window, cx);
        self.keep_added(window.scale_factor());
        self.keep_town(cx);
        self.keep_view(cx);
        self.keep_way(window.scale_factor(), cx);
        self.keep_skies(cx);
        self.keep_film();
        let cover = self.cover();
        self.put_menu_behind(cx);
        self.keep_menu();
        self.keep_consoles();
        self.keep_table(window.scale_factor(), cx);
        let sees_through = matches!(self.stage, Stage::Leaving(_) | Stage::Game | Stage::Returning { .. }) || self.town.shows.now() > 0.0 || self.table.shows.now() > 0.0 || self.films.shows.now() > 0.0 || self.sees_pages();
        if self.sees_through != sees_through {
            self.sees_through = sees_through;
            window.set_background_appearance(if sees_through {
                WindowBackgroundAppearance::Transparent
            } else {
                WindowBackgroundAppearance::Opaque
            });
        }
        let (outer, inner) = self.rounds(window, cover);
        self.keep_bar(cx);
        self.keep_dock();
        self.keep_small_player();
        // A game has the keys to itself.
        if self.stage != Stage::Bombers {
            if self.saver.has_window() {
                self.show_saver(false, cx);
            }
            self.show_apps(false, cx);
            self.show_flap(None, cx);
            self.show_picker(false, cx);
            self.show_walls(false, cx);
            if self.keys.out.on {
                self.show_keys(false, cx);
            }
            if self.locks.out.on {
                self.show_locks(false, cx);
            }
        }
        self.fit_terminals(window, cx);
        drops::welcome(self.takes_drops());
        let is_away = self.view != View::Home || matches!(self.stage, Stage::Waiting | Stage::Leaving(_) | Stage::Game);
        if self.is_arranging() && is_away {
            self.arrange_home(false, cx);
        }
        self.draw_pictures(window, cx);
        // Over a game the mouse goes to another window, and all that comes of it here is that it left.
        let mouse_is_here = window.is_window_hovered();
        if self.mouse_was_here && !mouse_is_here {
            self.linger(cx);
            self.leave_dock(cx);
        }
        self.mouse_was_here = mouse_is_here;
        // Away, it lies past the window's edge, its shadow too.
        let outside = self.outside.now();
        let lies = mix(BAR_AIR, 0.0, outside) - (BAR_AIR + BAR + SHADOW_REACHES) * (1.0 - self.bar.out.now());
        let (side, rim) = (mix(BAR_AIR, 0.0, outside), mix(RIM, 0.0, outside));
        let desk = cx.entity().downgrade();
        // Under it nothing is seen, so nothing is drawn.
        let hides = self.is_all_hidden();
        let goes_on = self.is_moving();
        self.count_frame(goes_on);
        if goes_on {
            window.request_animation_frame();
        }
        div()
            .size_full()
            .relative()
            .track_focus(&self.focus)
            .on_action(cx.listener(|desk, _: &LetGo, _, cx| desk.let_go(cx)))
            // What was typed is taken back where it was typed. This is for what comes before that.
            .on_action(cx.listener(|desk, _: &Undo, _, cx| _ = desk.step_in_books(false, cx) || desk.step_in_parts(false, cx)))
            .on_action(cx.listener(|desk, _: &Redo, _, cx| _ = desk.step_in_books(true, cx) || desk.step_in_parts(true, cx)))
            .capture_key_down(cx.listener(Self::press_own_key))
            .on_key_down(cx.listener(Self::press_key))
            .font_family(sans())
            .text_size(letters(1.0))
            .text_color(colours().ink)
            // Under the rim too, for when that is glass.
            .when(cover > 0.0 && !hides, |window| {
                let stays = if self.ways.draws_home() { 1.0 } else { 1.0 - self.table.shows.now() };
                let shown = cover * (1.0 - self.town.shows.now()) * stays * self.menu_leaves();
                window.child(div().absolute().inset_0().opacity(shown).child(self.draw_wallpaper()))
            })
            .child(
                div()
                    .absolute()
                    .top(px(RIM))
                    .left(px(RIM))
                    .right(px(RIM))
                    .bottom(px(RIM))
                    .overflow_hidden()
                    // The menu falls apart by itself in front of a game.
                    .opacity(if self.menu.out.on { 1.0 } else { cover })
                    .when(cover > 0.0 && !hides, |inner| inner.child(self.bombers(cx))),
            )
            .children(self.ways.draw_over_home())
            .child(self.plate(inner))
            // Over a game too.
            .children([self.draw_locked_games(cx), self.draw_volume(cx), self.draw_flap(cx), self.draw_apps(cx), self.draw_keys(cx), self.draw_locks(cx), self.draw_picker(cx), self.draw_walls(cx), self.draw_over_dock(cx), self.draw_notices(cx)].into_iter().flatten().map(|panel| {
                div().absolute().top(px(RIM)).left(px(RIM)).right(px(RIM)).bottom(px(RIM)).overflow_hidden().child(panel)
            }))
            // Floating, it comes out from under the rim, and its shadow stays off it.
            .child(
                div().absolute().top(px(rim)).left(px(rim)).right(px(rim)).h(px(BAR_AIR + BAR + SHADOW_REACHES)).overflow_hidden().child(
                    div()
                        .absolute()
                        .top(px(lies - rim))
                        .left(px(side - rim))
                        .right(px(side - rim))
                        .h(px(mix(BAR, BAR_OUTSIDE, outside)))
                        .child(self.bar(cx)),
                ),
            )
            .children(self.draw_lock(cx))
            .children(self.draw_saver(cx))
            .when(outer > 0.0, |window| {
                let line = div().absolute().inset_0().rounded(px(outer)).border_1().border_color(edge(false));
                window.child(line).child(div().absolute().inset_0().bg(window_shape(outer)))
            })
            .child(canvas(
                |_, _, _| (),
                move |_, _, window, _| {
                    let lets_go = desk.clone();
                    window.on_mouse_event(move |mouse: &MouseMoveEvent, phase, _, cx| {
                        if phase != DispatchPhase::Capture {
                            return;
                        }
                        let _ = desk.update(cx, |desk, cx| {
                            // It can be gone again before the next frame.
                            desk.mouse_was_here = true;
                            match mouse.pressed_button {
                                Some(MouseButton::Left) => desk.drag(inside(mouse.position), mouse.modifiers, cx),
                                Some(_) => {}
                                None => {
                                    desk.drop_it(inside(mouse.position), false, cx);
                                    desk.mouse_at(inside(mouse.position), cx);
                                    desk.hover_page(inside(mouse.position), cx);
                                }
                            }
                        });
                    });
                    window.on_mouse_event(move |up: &MouseUpEvent, phase, _, cx| {
                        if phase == DispatchPhase::Capture && up.button == MouseButton::Left {
                            let _ = lets_go.update(cx, |desk, cx| desk.drop_it(inside(up.position), true, cx));
                        }
                    });
                },
            ))
    }
}

impl Pane {
    fn called(&self, cx: &App) -> (AnyElement, SharedString) {
        match (&self.app, &self.book, self.screen) {
            (Some(app), ..) => (sign_of("box"), app.name()),
            (None, Some(book), Some(screen)) => {
                let (sign, name) = book.read(cx).called();
                (sign.map_or_else(|| sign_of(screen.icon()), |sign| emoji(sign.to_owned(), 0.95).into_any_element()), name.into())
            }
            (None, None, Some(screen)) => (sign_of(screen.icon()), screen.name().into()),
            (None, _, None) => (sign_of("plus"), "Open here".into()),
        }
    }

    // How far it has gone since it was closed.
    fn gone(&self) -> f32 {
        self.closed.map_or(0.0, |since| ease(share(since, PANE_FADES)))
    }

    fn drawn_at(&self) -> Rect {
        let mut at = self.glide.now().shrunk(1.0 - 0.06 * self.gone() - 0.04 * self.tucked.now());
        if let Some(since) = self.nudged {
            let along = share(since, NUDGE);
            at.x -= 5.0 * (along * std::f32::consts::TAU).sin() * (1.0 - along * 0.3);
        }
        at
    }

    // Laid out for where it is going, so nothing jumps about on the way.
    fn room(&self) -> (f32, f32) {
        let edges = (border() + frame_rim()) * 2.0;
        (self.glide.to.w - edges, self.glide.to.h - edges - STRIP_AIR - STRIP)
    }
}

fn terminal_for(id: u32, screen: Option<Screen>, cx: &mut Context<Desk>) -> Option<Entity<Terminal>> {
    screen.filter(|screen| *screen == Screen::Terminal)?;
    let terminal = cx.new(Terminal::new);
    cx.subscribe(&terminal, move |desk, _, tells, cx| match tells {
        Tells::Ended => desk.close(id, cx),
        Tells::Say(what) => {
            desk.say(what.clone());
            cx.notify();
        }
    })
    .detach();
    Some(terminal)
}

// A point of the window, counted from the inner area.
pub fn inside(at: gpui::Point<gpui::Pixels>) -> (f32, f32) {
    (f32::from(at.x) - RIM, f32::from(at.y) - RIM)
}

fn at_rect<T: Styled>(what: T, at: Rect) -> T {
    what.absolute().left(px(at.x)).top(px(at.y)).w(px(at.w)).h(px(at.h))
}

// A pane's or a widget's frame. With its bar outside, the paper starts under the bar.
fn frame(in_use: bool, outside: f32) -> Div {
    surface(in_use).flex().flex_col().p(px(frame_rim())).pt(px(frame_rim() + STRIP * outside))
}

// How far below the paper's top the content starts. The paper moves the other way, so the content stays put.
fn under_strip(outside: f32) -> f32 {
    STRIP_AIR + STRIP * (1.0 - outside)
}

// Where a pane's or a widget's bar lies. Its shadow doesn't leave the paper.
fn over_paper(outside: f32) -> Div {
    div()
        .absolute()
        .top(px(frame_rim() * (1.0 - outside)))
        .left(px(frame_rim()))
        .right(px(frame_rim()))
        .bottom(px(frame_rim()))
        .overflow_hidden()
}

// The sign in a pane's or a widget's bar.
fn sign_of(name: &'static str) -> AnyElement {
    icon(name, 1.12, colours().ink).into_any_element()
}

fn strip(sign: AnyElement, name: impl Into<SharedString>, in_use: bool, outside: f32) -> Div {
    let air = px(STRIP_AIR * (1.0 - outside));
    div()
        .absolute()
        .top(px(mix(STRIP_AIR, frame_rim() / 2.0, outside)))
        .left(air)
        .right(air)
        .h(px(STRIP))
        .flex()
        .items_center()
        .pl(em(0.6))
        .pr(px(2.0))
        .text_color(colours().ink)
        .when(outside < 1.0, |strip| strip.child(floats(in_use, if in_use { colours().item_in_use } else { colours().item }, 1.0 - outside, true)))
        .child(row().flex_none().mr(em(0.5)).child(sign))
        .child(one_line(strong(name, 0.86)).flex_1())
}

fn pane_key(name: &'static str, id: u32, sign: &'static str, hover: Rgba) -> Stateful<Div> {
    row()
        .id((name, id))
        .justify_center()
        .size(px(24.0))
        .flex_none()
        .rounded(paper_corners(BAR_LIES))
        .hover(move |key| key.bg(hover))
        // A press here doesn't take the pane in the hand.
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(icon(sign, 0.92, colours().ink))
}

fn paper() -> Div {
    div()
        .relative()
        .flex_1()
        .min_h_0()
        .rounded(paper_corners(0.0))
        .overflow_hidden()
        .bg(sheet().paper())
        .text_color(sheet().ink)
}

fn key(id: &'static str) -> Stateful<Div> {
    row().id(id).justify_center().h(px(KEY)).rounded(corners(0.0)).hover(|key| key.bg(colours().hover))
}

fn window_key(sign: &'static str, does: WindowControlArea, hover: Rgba) -> Stateful<Div> {
    row()
        .id(sign)
        .justify_center()
        .occlude()
        .w(px(PLACE))
        .h(px(KEY))
        .rounded(corners(0.0))
        .font_family(WINDOWS_ICONS)
        .text_color(colours().ink)
        .hover(move |key| key.bg(hover))
        .window_control_area(does)
        .child(words(sign, 0.72))
}

fn time_is() -> String {
    crate::region::region().time(jiff::Zoned::now().time())
}

fn day() -> String {
    crate::region::region().day(jiff::Zoned::now().date(), true)
}

pub fn bind(cx: &mut App) {
    crate::field::bind(cx);
    cx.bind_keys([gpui::KeyBinding::new("escape", LetGo, None)]);
    // Of two that fit, the last one counts.
    crate::terminal::bind(cx);
}
