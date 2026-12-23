// The whole window: the inner screen area that holds Home, the panes over it, or a game, and the bar that slides over it.

use std::rc::Rc;
use std::time::{Duration, Instant};

use futures::StreamExt;
use futures::channel::mpsc::UnboundedReceiver;
use gpui::{
    AnyElement, App, Context, DispatchPhase, Div, FocusHandle, FontWeight, InteractiveElement, IntoElement, ObjectFit,
    MouseMoveEvent, ParentElement, Render, ScrollHandle, Stateful, StatefulInteractiveElement, Styled, StyledImage, Task,
    Window, WindowBackgroundAppearance, WindowControlArea, actions, canvas, div, img, point, prelude::FluentBuilder, px, rgb,
};

use crate::art::{Art, Piece};
use crate::look::*;
use crate::play::{self, News, Order};
use crate::screens::{Said, Screen};
use crate::tree::{Along, Rect, Tree, way_to_split};

actions!(bombers, [Swap]);

const GAME: &str = "apex-burn";
const GAME_NAME: &str = "Apex Burn";

const PANE_MOVES: Duration = Duration::from_millis(460);
const PANE_FADES: Duration = Duration::from_millis(300);
const VIEW_FADES: Duration = Duration::from_millis(420);
const GAME_FADES: Duration = Duration::from_millis(380);
// A game that hasn't drawn by then is shown as it is, with the way back over it.
const LONGEST_WAIT: Duration = Duration::from_secs(5);
// As Bombers' own bars do it.
const BAR_SLIDES: Duration = Duration::from_millis(420);
const BAR_STAYS: Duration = Duration::from_millis(600);

pub const RIM: f32 = 6.0;
// As Bombers' own bar floats: clear of the rim on every side.
const BAR_AIR: f32 = RIM + 4.0;
const BAR: f32 = 34.0;
// How near the top the mouse brings the bar out.
const TOUCH: f32 = RIM + 4.0;
const INSET: f32 = 8.0;

// Panes and widgets are the window over again, smaller: a thin frame, and a bar of their own that floats inside and stays.
const FRAME_RIM: f32 = 4.0;
const STRIP_AIR: f32 = 4.0;
const STRIP: f32 = 30.0;

// The inner area's round corners, and how wide a frame draws them.
const ROUND: f32 = 8.4;
const AROUND: f32 = 20.0;

struct Glide {
    from: Rect,
    to: Rect,
    began: Instant,
}

impl Glide {
    fn still(at: Rect) -> Glide {
        Glide { from: at, to: at, began: Instant::now() }
    }

    fn now(&self) -> Rect {
        self.from.toward(self.to, ease(share(self.began, PANE_MOVES)))
    }

    fn go(&mut self, to: Rect) {
        if self.to != to {
            *self = Glide { from: self.now(), to, began: Instant::now() };
        }
    }

    fn is_moving(&self) -> bool {
        self.from != self.to && self.began.elapsed() < PANE_MOVES
    }
}

// The window's bar, which comes out from under the rim and goes back there.
struct Bar {
    out: bool,
    from: f32,
    since: Instant,
    // Puts it away once the mouse has been gone long enough.
    lingers: Option<Task<()>>,
    // Home keeps it out.
    stays: bool,
    // The window is being dragged by it, or resized.
    held: bool,
    has_mouse: bool,
}

impl Bar {
    fn now(&self) -> f32 {
        let to = if self.out { 1.0 } else { 0.0 };
        self.from + (to - self.from) * ease(share(self.since, BAR_SLIDES))
    }

    fn go(&mut self, out: bool) {
        if self.out != out {
            (self.from, self.since, self.out) = (self.now(), Instant::now(), out);
        }
    }

    fn is_moving(&self) -> bool {
        self.since.elapsed() < BAR_SLIDES
    }
}

fn share(began: Instant, of: Duration) -> f32 {
    (began.elapsed().as_secs_f32() / of.as_secs_f32()).min(1.0)
}

struct Pane {
    id: u32,
    screen: Screen,
    scroll: ScrollHandle,
    glide: Glide,
    closed: Option<Instant>,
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
    art: Rc<Art>,
    pub said: Said,
    pub focus: FocusHandle,
    tree: Option<Tree>,
    panes: Vec<Pane>,
    in_use: Option<u32>,
    made: u32,
    view: View,
    view_since: Instant,
    space: (f32, f32),
    bar: Bar,
    mouse_was_here: bool,
    stage: Stage,
    game_is_open: bool,
    pub paces: Vec<String>,
}

impl Desk {
    pub fn new(art: Art, mut news: UnboundedReceiver<News>, cx: &mut Context<Desk>) -> Desk {
        cx.spawn(async move |desk, cx| {
            while let Some(news) = news.next().await {
                if desk.update(cx, |desk, cx| desk.hear(news, cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        // The clock.
        cx.spawn(async move |desk, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(5)).await;
                if desk.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        })
        .detach();
        Desk {
            art: Rc::new(art),
            said: Said::default(),
            focus: cx.focus_handle(),
            tree: None,
            panes: Vec::new(),
            in_use: None,
            made: 0,
            view: View::Home,
            view_since: Instant::now() - VIEW_FADES,
            space: (0.0, 0.0),
            bar: Bar {
                out: true,
                from: 1.0,
                since: Instant::now(),
                lingers: None,
                stays: true,
                held: false,
                has_mouse: false,
            },
            mouse_was_here: false,
            stage: Stage::Bombers,
            game_is_open: false,
            paces: Vec::new(),
        }
    }

    fn all(&self) -> Rect {
        Rect { x: INSET, y: INSET, w: self.space.0 - INSET * 2.0, h: self.space.1 - INSET * 2.0 }
    }

    fn placed(&self) -> Vec<(u32, Rect)> {
        let mut out = Vec::new();
        if let Some(tree) = &self.tree {
            tree.place(self.all(), &mut out);
        }
        out
    }

    fn pane(&mut self, id: u32) -> Option<&mut Pane> {
        self.panes.iter_mut().find(|pane| pane.id == id && pane.closed.is_none())
    }

    fn arrange(&mut self, at_once: bool) {
        for (id, rect) in self.placed() {
            if let Some(pane) = self.pane(id) {
                if at_once { pane.glide = Glide::still(rect) } else { pane.glide.go(rect) }
            }
        }
    }

    fn look_at(&mut self, view: View) {
        if self.view != view {
            self.view = view;
            // Turning back halfway carries on from where the fade had got to.
            let left = VIEW_FADES.saturating_sub(self.view_since.elapsed());
            self.view_since = Instant::now().checked_sub(left).unwrap_or_else(Instant::now);
        }
    }

    // The pane in use splits, or the roomiest one that can.
    fn host(&self) -> Option<(u32, Along)> {
        let mut placed = self.placed();
        placed.sort_by(|(_, a), (_, b)| (b.w * b.h).total_cmp(&(a.w * a.h)));
        placed.sort_by_key(|(id, _)| Some(*id) != self.in_use);
        placed.into_iter().find_map(|(id, rect)| Some((id, way_to_split(rect)?)))
    }

    pub fn open(&mut self, screen: Screen, from: Option<Rect>, cx: &mut Context<Self>) {
        let id = self.made + 1;
        match &mut self.tree {
            None => self.tree = Some(Tree::Pane(id)),
            Some(_) => match self.host() {
                Some((host, along)) => {
                    if let Some(tree) = &mut self.tree {
                        tree.split(host, along, id);
                    }
                }
                None => {
                    let full = self.in_use.and_then(|id| self.pane(id));
                    if let Some(pane) = full {
                        pane.screen = screen;
                        pane.scroll = ScrollHandle::new();
                    }
                    self.look_at(View::Panes);
                    cx.notify();
                    return;
                }
            },
        }
        self.made = id;
        self.in_use = Some(id);
        let to = self.placed().into_iter().find(|(placed, _)| *placed == id).map(|(_, rect)| rect).unwrap_or_default();
        self.panes.push(Pane {
            id,
            screen,
            scroll: ScrollHandle::new(),
            glide: Glide::still(from.unwrap_or_else(|| to.shrunk(0.95))),
            closed: None,
        });
        self.arrange(false);
        self.look_at(View::Panes);
        cx.notify();
    }

    fn close(&mut self, id: u32, cx: &mut Context<Self>) {
        let Some(pane) = self.pane(id) else { return };
        pane.closed = Some(Instant::now());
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
    pub fn arrangement(&self) -> Vec<(Screen, Rect, f32)> {
        let screen = |id| self.panes.iter().find(|pane| pane.id == id);
        self.placed()
            .into_iter()
            .filter_map(|(id, rect)| screen(id).map(|pane| (pane.screen, rect, f32::from(pane.scroll.offset().y))))
            .collect()
    }

    pub fn scroll_last(&mut self, by: f32) {
        if let Some(pane) = self.panes.last() {
            pane.scroll.set_offset(point(px(0.0), px(-by)));
        }
    }

    // ---- the bar ----

    pub fn mouse_at(&mut self, y: f32, cx: &mut Context<Self>) {
        let on = y < if self.bar.out { BAR_AIR + BAR } else { TOUCH };
        self.give_bar_mouse(on);
        if !on {
            self.linger(cx);
            return;
        }
        self.bring_bar(cx);
    }

    fn bring_bar(&mut self, cx: &mut Context<Self>) {
        self.bar.lingers = None;
        if !self.bar.out {
            self.bar.go(true);
            cx.notify();
        }
    }

    fn linger(&mut self, cx: &mut Context<Self>) {
        if self.bar.stays {
            self.give_bar_mouse(false);
            return;
        }
        if !self.bar.out || self.bar.held || self.bar.lingers.is_some() {
            return;
        }
        self.bar.lingers = Some(cx.spawn(async move |desk, cx| {
            cx.background_executor().timer(BAR_STAYS).await;
            let _ = desk.update(cx, |desk, cx| {
                desk.bar.lingers = None;
                desk.give_bar_mouse(false);
                desk.bar.go(false);
                cx.notify();
            });
        }));
    }

    fn give_bar_mouse(&mut self, on: bool) {
        if self.bar.has_mouse != on {
            self.bar.has_mouse = on;
            play::order(Order::Bar(on));
        }
    }

    // It hides over an open pane or a game, never on Home.
    fn keep_bar(&mut self, cx: &mut Context<Self>) {
        let stays = self.view == View::Home && !matches!(self.stage, Stage::Leaving(_) | Stage::Game);
        if self.bar.stays == stays {
            return;
        }
        self.bar.stays = stays;
        if stays {
            self.bring_bar(cx);
        } else if !self.bar.has_mouse {
            self.linger(cx);
        }
    }

    pub fn bar_is_out(&self) -> bool {
        self.bar.out && !self.bar.is_moving()
    }

    pub fn bar_is_away(&self) -> bool {
        !self.bar.out && !self.bar.is_moving()
    }

    // The pane opened last and where it is in the window, for the self-check.
    pub fn last_pane(&self) -> Option<(u32, Rect)> {
        let pane = self.panes.iter().rev().find(|pane| pane.closed.is_none())?;
        let at = pane.glide.to;
        Some((pane.id, Rect { x: at.x + RIM, y: at.y + RIM, ..at }))
    }

    // ---- the swap ----

    pub fn is_in_game(&self) -> bool {
        self.stage == Stage::Game
    }

    pub fn is_home(&self) -> bool {
        self.stage == Stage::Bombers
    }

    pub fn has_game(&self) -> bool {
        self.game_is_open
    }

    fn to_game(&mut self, cx: &mut Context<Self>) {
        if self.stage != Stage::Bombers {
            return;
        }
        if self.game_is_open {
            play::order(Order::Show);
            self.leave(cx);
            return;
        }
        self.game_is_open = true;
        self.stage = Stage::Waiting;
        play::order(Order::Open(GAME));
        cx.spawn(async move |desk, cx| {
            cx.background_executor().timer(LONGEST_WAIT).await;
            let _ = desk.update(cx, |desk, cx| if desk.stage == Stage::Waiting { desk.leave(cx) });
        })
        .detach();
        cx.notify();
    }

    fn leave(&mut self, cx: &mut Context<Self>) {
        self.stage = Stage::Leaving(Instant::now());
        play::order(Order::Enter);
        cx.notify();
    }

    pub fn back(&mut self, ends_game: bool, cx: &mut Context<Self>) {
        match self.stage {
            Stage::Leaving(_) | Stage::Game => {
                self.stage = Stage::Returning { began: Instant::now(), ends_game };
                play::order(Order::Leave);
            }
            Stage::Waiting => {
                self.stage = Stage::Bombers;
                self.game_is_open = false;
                play::order(Order::Close);
            }
            Stage::Bombers | Stage::Returning { .. } => {}
        }
        cx.notify();
    }

    pub fn swap(&mut self, cx: &mut Context<Self>) {
        match self.stage {
            Stage::Bombers => self.to_game(cx),
            _ => self.back(false, cx),
        }
    }

    fn hear(&mut self, news: News, cx: &mut Context<Self>) {
        match news {
            News::Drew if self.stage == Stage::Waiting => self.leave(cx),
            News::Drew | News::Pictured => {}
            News::Back => self.back(false, cx),
            News::Top if self.stage == Stage::Game => self.mouse_at(0.0, cx),
            // Out of the window, or over to the bar, which then hears of it.
            News::OverTop if !self.mouse_was_here => self.linger(cx),
            News::Top | News::OverTop => {}
            News::Held(held) => {
                self.bar.held = held;
                self.bar.lingers = None;
                self.linger(cx);
            }
            News::Pace(pace) => {
                eprintln!("[test] {GAME_NAME}: {pace}");
                self.paces.push(pace);
            }
            News::Broke(why) => {
                eprintln!("[test] {GAME_NAME} stopped: {why}");
                self.back(true, cx);
            }
        }
    }

    // How much of the window is Bombers', from none to all of it. Ends the steps that have run their time.
    fn cover(&mut self, window: &mut Window) -> f32 {
        match self.stage {
            Stage::Bombers | Stage::Waiting => 1.0,
            Stage::Game => 0.0,
            Stage::Leaving(began) => {
                window.set_background_appearance(WindowBackgroundAppearance::Transparent);
                let along = share(began, GAME_FADES);
                if along >= 1.0 {
                    self.stage = Stage::Game;
                }
                1.0 - ease(along)
            }
            Stage::Returning { began, ends_game } => {
                let along = share(began, GAME_FADES);
                if along >= 1.0 {
                    self.stage = Stage::Bombers;
                    self.game_is_open &= !ends_game;
                    play::order(if ends_game { Order::Close } else { Order::Hide });
                    window.set_background_appearance(WindowBackgroundAppearance::Opaque);
                }
                ease(along)
            }
        }
    }

    // The bomb mark: out of a game, or between Home and the panes.
    pub fn press_mark(&mut self, cx: &mut Context<Self>) {
        if self.stage != Stage::Bombers {
            self.back(true, cx);
        } else if self.tree.is_some() {
            self.look_at(if self.view == View::Home { View::Panes } else { View::Home });
            cx.notify();
        }
    }

    // ---- drawing ----

    fn bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let on_home = self.view == View::Home;
        let open = self.tree.as_ref().map_or(0, |_| self.placed().len());
        let playing = self.game_is_open;
        surface(false)
            .flex()
            .items_center()
            .size_full()
            .occlude()
            .shadow(shadow())
            .px(px(2.0))
            .gap(em(0.15))
            .child(
                key("home")
                    .relative()
                    .when(on_home && open > 0, |key| key.bg(rgb(BAR_ON)))
                    .child(
                        div()
                            .relative()
                            .size(em(1.15))
                            .child(icon("bomb", 1.15, ink(BAR_INK)).absolute().top_0().left_0())
                            .child(icon("spark", 1.15, ink(ACCENT)).absolute().top_0().left_0()),
                    )
                    .when(on_home, |key| {
                        let dots = (0..open.min(3)).map(|_| dot(0.24, ACCENT));
                        key.child(
                            column().absolute().right(em(0.2)).top_0().bottom_0().justify_center().gap(em(0.18)).children(dots),
                        )
                    })
                    .on_click(cx.listener(|desk, _, _, cx| desk.press_mark(cx))),
            )
            .child(
                key("games")
                    .group("games")
                    .relative()
                    .when(self.stage != Stage::Bombers, |key| key.bg(rgb(BAR_ON)))
                    .child(
                        icon("pad", 1.15, ink(if playing { BAR_INK } else { BAR_INK_SOFT }))
                            .group_hover("games", |icon| icon.text_color(ink(BAR_INK))),
                    )
                    .when(playing, |key| {
                        key.child(row().absolute().right(em(0.2)).top_0().bottom_0().child(dot(0.24, ACCENT)))
                    })
                    .on_click(cx.listener(|desk, _, _, cx| desk.swap(cx))),
            )
            .child(div().flex_1().h_full().window_control_area(WindowControlArea::Drag))
            .child(words(clock(), 0.93).px(em(0.6)).font_weight(FontWeight::MEDIUM))
            .child(window_key("\u{E921}", WindowControlArea::Min, BAR_HOVER))
            .child(window_key("\u{E922}", WindowControlArea::Max, BAR_HOVER))
            .child(window_key("\u{E8BB}", WindowControlArea::Close, CLOSE))
    }

    fn home(&self, shown: f32, cx: &mut Context<Self>) -> AnyElement {
        let art = &self.art;
        // Home steps back a little as the panes come over it.
        let size = 0.965 + 0.035 * shown;
        // It starts under the bar, which stays out here.
        let under = BAR_AIR + BAR - RIM;
        let (w, h) = (self.space.0, self.space.1 - under);
        let space = move |x: f32, y: f32, sw: f32, sh: f32| Rect {
            x: w * 0.5 + (x / 100.0 - 0.5) * w * size,
            y: under + h * 0.6 + (y / 100.0 - 0.6) * h * size,
            w: w * sw / 100.0 * size,
            h: h * sh / 100.0 * size,
        };
        let hang = |piece: &Piece, at: Rect| at_rect(img(piece.image.clone()).object_fit(ObjectFit::Fill), piece.place(at));
        let mut widget = |screen: Screen, at: Rect| self.widget(screen, at, shown >= 1.0, cx).into_any_element();
        div()
            .absolute()
            .size_full()
            .opacity(shown)
            .child(widget(Screen::Weather, space(3.5, 6.0, 25.0, 31.0)))
            .child(hang(&art.poster, space(30.5, 4.5, 15.5, 43.0)))
            .child(widget(Screen::Gifts, space(48.5, 8.0, 18.5, 36.0)))
            .child(hang(&art.polaroid, space(70.0, 5.0, 17.0, 38.0)))
            .child(hang(&art.sticker, space(24.6, 35.0, 8.0, 13.0)))
            .child(widget(Screen::Moods, space(5.0, 43.0, 21.0, 27.0)))
            .child(widget(Screen::Food, space(28.0, 52.0, 27.5, 36.0)))
            .child(widget(Screen::Piranesi, space(58.5, 49.0, 20.0, 38.0)))
            .child(hang(&art.flowers, space(81.0, 46.0, 14.5, 47.0)))
            .into_any_element()
    }

    fn widget(&self, screen: Screen, at: Rect, live: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        at_rect(frame(false), at)
            .shadow(shadow())
            .id(screen.name())
            .child(paper(screen).child(div().size_full().pt(px(STRIP_AIR + STRIP)).child(screen.face(&self.said))).child(strip(screen, false)))
            .when(live, |widget| {
                widget
                    .cursor_pointer()
                    .hover(|widget| widget.border_color(edge(true)).bg(rgb(FRAME_IN_USE)))
                    .on_click(cx.listener(move |desk, _, _, cx| desk.open(screen, Some(at), cx)))
            })
    }

    fn draw_pane(&self, pane: &Pane, cx: &mut Context<Self>) -> AnyElement {
        let id = pane.id;
        let in_use = self.in_use == Some(id);
        let gone = pane.closed.map_or(0.0, |since| ease(share(since, PANE_FADES)));
        let at = pane.glide.now().shrunk(1.0 - 0.06 * gone);
        // Laid out for where the pane is going, so nothing jumps about on the way.
        let (w, h) = (pane.glide.to.w - 2.0 - FRAME_RIM * 2.0, pane.glide.to.h - 2.0 - FRAME_RIM * 2.0 - STRIP_AIR - STRIP);
        let screen = pane.screen;
        // Its bar covers the pane, so it has to hear the press itself.
        let press = cx.listener(move |desk, _, _, cx| desk.use_pane(id, cx));
        at_rect(frame(in_use), at)
            .id(("pane", id))
            .opacity(1.0 - gone)
            .occlude()
            .on_mouse_down(gpui::MouseButton::Left, cx.listener(move |desk, _, _, cx| desk.use_pane(id, cx)))
            .child(
                paper(screen)
                    .child(
                        div()
                            .id(("screen", id))
                            .size_full()
                            // What scrolls goes under the bar.
                            .pt(px(STRIP_AIR + STRIP))
                            .overflow_y_scroll()
                            .track_scroll(&pane.scroll)
                            .child(screen.full(id, w, h, &self.said, cx)),
                    )
                    .child(
                        strip(screen, in_use).occlude().on_mouse_down(gpui::MouseButton::Left, press).child(
                            row()
                                .id(("close", id))
                                .justify_center()
                                .size(px(24.0))
                                .rounded(px(5.0))
                                .hover(|key| key.bg(rgb(CLOSE)))
                                .child(icon("x", 0.98, ink(FRAME_INK)))
                                .on_click(cx.listener(move |desk, _, _, cx| desk.close(id, cx))),
                        ),
                    ),
            )
            .into_any_element()
    }

    fn use_pane(&mut self, id: u32, cx: &mut Context<Self>) {
        if self.pane(id).is_some() {
            self.in_use = Some(id);
            cx.notify();
        }
    }

    // Home or the panes. A game shows through as this fades.
    fn bombers(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let turned = ease(share(self.view_since, VIEW_FADES));
        let home = if self.view == View::Home { turned } else { 1.0 - turned };
        let panes: Vec<AnyElement> =
            if home < 1.0 { self.panes.iter().map(|pane| self.draw_pane(pane, cx)).collect() } else { Vec::new() };
        div()
            .absolute()
            .size_full()
            .child(img(self.art.wallpaper.clone()).absolute().size_full().object_fit(ObjectFit::Cover))
            .when(home > 0.0, |desk| desk.child(self.home(home, cx)))
            .when(home < 1.0, |desk| desk.child(div().absolute().size_full().opacity(1.0 - home).children(panes)))
    }

    // The plate round the inner area. Its inside edge gives a game, or Home, its round corners.
    fn plate(&self) -> Div {
        div()
            .absolute()
            .top(px(RIM - AROUND))
            .left(px(RIM - AROUND))
            .right(px(RIM - AROUND))
            .bottom(px(RIM - AROUND))
            .rounded(px(ROUND + AROUND))
            .border(px(AROUND))
            .border_color(rgb(PLATE))
    }

    fn is_moving(&self) -> bool {
        self.view_since.elapsed() < VIEW_FADES
            || self.bar.is_moving()
            || matches!(self.stage, Stage::Leaving(_) | Stage::Returning { .. })
            || self.panes.iter().any(|pane| pane.closed.is_some() || pane.glide.is_moving())
    }
}

impl Render for Desk {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let size = window.viewport_size();
        let space = (f32::from(size.width) - RIM * 2.0, f32::from(size.height) - RIM * 2.0);
        if space != self.space {
            self.space = space;
            self.arrange(true);
        }
        self.panes.retain(|pane| pane.closed.is_none_or(|since| since.elapsed() < PANE_FADES));
        let cover = self.cover(window);
        self.keep_bar(cx);
        // Over a game the mouse goes to another window, and all that comes of it here is that it left.
        let mouse_is_here = window.is_window_hovered();
        if self.mouse_was_here && !mouse_is_here {
            self.linger(cx);
        }
        self.mouse_was_here = mouse_is_here;
        // Away, it lies past the window's edge, its shadow too.
        let lies = BAR_AIR - (BAR_AIR + BAR + 36.0) * (1.0 - self.bar.now());
        let desk = cx.entity().downgrade();
        if self.is_moving() {
            window.request_animation_frame();
        }
        div()
            .size_full()
            .relative()
            .track_focus(&self.focus)
            .on_action(cx.listener(|desk, _: &Swap, _, cx| desk.swap(cx)))
            .font_family(SANS)
            .text_size(em(1.0))
            .text_color(ink(BAR_INK))
            .child(
                div()
                    .absolute()
                    .top(px(RIM))
                    .left(px(RIM))
                    .right(px(RIM))
                    .bottom(px(RIM))
                    .overflow_hidden()
                    .opacity(cover)
                    .when(cover > 0.0, |inner| inner.child(self.bombers(cx))),
            )
            .child(
                div()
                    .absolute()
                    .top(px(lies))
                    .left(px(BAR_AIR))
                    .right(px(BAR_AIR))
                    .h(px(BAR))
                    .child(self.bar(cx)),
            )
            .child(self.plate())
            .child(canvas(
                |_, _, _| (),
                move |_, _, window, _| {
                    window.on_mouse_event(move |mouse: &MouseMoveEvent, phase, _, cx| {
                        if phase == DispatchPhase::Capture && mouse.pressed_button.is_none() {
                            let _ = desk.update(cx, |desk, cx| {
                                // It can be gone again before the next frame.
                                desk.mouse_was_here = true;
                                desk.mouse_at(f32::from(mouse.position.y), cx);
                            });
                        }
                    });
                },
            ))
    }
}

fn at_rect<T: Styled>(what: T, at: Rect) -> T {
    what.absolute().left(px(at.x)).top(px(at.y)).w(px(at.w)).h(px(at.h))
}

fn frame(in_use: bool) -> Div {
    surface(in_use).flex().flex_col().p(px(FRAME_RIM))
}

// The bar of a pane or a widget, floating on its own background.
fn strip(screen: Screen, in_use: bool) -> Div {
    surface(in_use)
        .absolute()
        .top(px(STRIP_AIR))
        .left(px(STRIP_AIR))
        .right(px(STRIP_AIR))
        .h(px(STRIP))
        .shadow(shadow())
        .flex()
        .items_center()
        .pl(em(0.6))
        .pr(px(2.0))
        .gap(em(0.5))
        .text_color(ink(FRAME_INK))
        .child(icon(screen.icon(), 0.99, ink(FRAME_INK)))
        .child(strong(screen.name(), 0.86).flex_1().min_w_0().truncate())
}

fn paper(screen: Screen) -> Div {
    div()
        .relative()
        .flex_1()
        .min_h_0()
        .rounded(px(PAPER_ROUND))
        .overflow_hidden()
        .bg(screen.paper())
        .text_color(ink(screen.ink()))
}

fn key(id: &'static str) -> Stateful<Div> {
    row().id(id).justify_center().h(px(26.0)).px(em(0.6)).rounded(px(5.0)).hover(|key| key.bg(rgb(BAR_HOVER)))
}

fn window_key(sign: &'static str, does: WindowControlArea, hover: u32) -> Stateful<Div> {
    row()
        .id(sign)
        .justify_center()
        .w(px(34.0))
        .h(px(26.0))
        .rounded(px(5.0))
        .font_family(WINDOWS_ICONS)
        .text_color(ink(BAR_INK_SOFT))
        .hover(move |key| key.bg(rgb(hover)).text_color(ink(BAR_INK)))
        .window_control_area(does)
        .child(words(sign, 0.72))
}

fn clock() -> String {
    let now = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    format!("{}:{:02}", now.wHour, now.wMinute)
}

pub fn bind(cx: &mut App) {
    cx.bind_keys([gpui::KeyBinding::new("f10", Swap, None)]);
}
