// A terminal in a pane: the user's own shell, with keys, mouse, scrolling, copying and dropped files. Running it and knowing what
// is on its screen is Alacritty's part, drawing it is ours.

mod draw;
mod keys;
mod shell;
mod signs;

use std::borrow::Cow;
use std::cell::Cell;
use std::ops::Range;
use std::process::ExitStatus;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use alacritty_terminal::Term;
use alacritty_terminal::event::{Event, EventListener, WindowSize};
use alacritty_terminal::event_loop::{EventLoop, EventLoopSender, Msg};
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Line, Point as Place, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::{Config, TermMode};
use alacritty_terminal::tty;
use alacritty_terminal::vte::ansi::Rgb;
use futures::StreamExt;
use futures::channel::mpsc::{UnboundedSender, unbounded};
use gpui::{
    App, AppContext, Bounds, ClipboardEntry, ClipboardItem, Context, CursorStyle, ElementInputHandler, EntityInputHandler, EventEmitter,
    FocusHandle, InteractiveElement, IntoElement, KeyBinding, KeyDownEvent, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    NoAction, ParentElement, Pixels, Point, Render, Rgba, ScrollDelta, ScrollEvent, Styled, Task, UTF16Selection, Window, canvas, div, point,
    prelude::FluentBuilder, px, size,
};

use crate::drops::{self, Given};
use crate::look::{ease, letters, words};
use crate::theme::Lines;
use draw::{Cells, Marks, Sight};
use shell::Shell;
pub use draw::Stamps;
pub use shell::forget_who_started_us;

// Clear of the paper's edge.
const AIR: f32 = 14.0;
const AIR_ABOVE: f32 = 8.0;
const REMEMBERS: usize = 10_000;
const SLIDES: Duration = Duration::from_millis(160);
// While a pane is being resized by hand the shell hears of it no more often than this.
const SIZES_EVERY: Duration = Duration::from_millis(50);
const PULLS_EVERY: Duration = Duration::from_millis(40);
// A shell that ends sooner never really started.
const AT_ONCE: Duration = Duration::from_secs(2);

// What the pane it is in hears.
pub enum Tells {
    Ended,
    Say(String),
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Many {
    columns: usize,
    lines: usize,
    cell: (u16, u16),
}

impl Dimensions for Many {
    fn total_lines(&self) -> usize {
        self.lines
    }

    fn screen_lines(&self) -> usize {
        self.lines
    }

    fn columns(&self) -> usize {
        self.columns
    }
}

impl From<Many> for WindowSize {
    fn from(many: Many) -> WindowSize {
        WindowSize { num_lines: many.lines as u16, num_cols: many.columns as u16, cell_width: many.cell.0, cell_height: many.cell.1 }
    }
}

// Hears the shell on its own thread. However much it says between two frames, that is one thing to draw.
#[derive(Clone)]
struct Ear {
    tell: UnboundedSender<Event>,
    has_told: Arc<AtomicBool>,
}

impl EventListener for Ear {
    fn send_event(&self, event: Event) {
        if !matches!(event, Event::Wakeup) || !self.has_told.swap(true, Ordering::AcqRel) {
            let _ = self.tell.unbounded_send(event);
        }
    }
}

// The line to a shell. Letting go of it ends the shell, and all that runs in it.
struct Talk(EventLoopSender);

impl Drop for Talk {
    fn drop(&mut self) {
        let _ = self.0.send(Msg::Shutdown);
    }
}

struct Runs {
    term: Arc<FairMutex<Term<Ear>>>,
    talk: Option<Talk>,
    has_told: Arc<AtomicBool>,
    began: Instant,
    pid: Option<u32>,
    ended: Option<ExitStatus>,
}

enum Is {
    Nothing,
    On(Runs),
    // It couldn't start, and why.
    Failed(String),
}

// The mouse, held down over it.
enum Hold {
    Choosing,
    // The program has it, and this is the button.
    Theirs(u8),
}

pub struct Terminal {
    pub focus: FocusHandle,
    shell: Option<Arc<Shell>>,
    is: Is,
    // Typed before it was there.
    early: Vec<u8>,
    lines: Option<Lines>,
    cells: Option<Cells>,
    room: (f32, f32),
    wanted: Many,
    many: Many,
    sized: Instant,
    sizing: Option<Task<()>>,
    // Where its first cell was drawn.
    at: Rc<Cell<Point<Pixels>>>,
    hold: Option<Hold>,
    mouse: Point<Pixels>,
    pulling: Option<Task<()>>,
    // Parts of a line the wheel has gone and the lines haven't yet.
    owed: f32,
    slips: (f32, Instant),
    has_keys: bool,
    // What an input method is still putting together.
    marked: String,
    next: (f32, f32),
}

impl EventEmitter<Tells> for Terminal {}

pub fn bind(cx: &mut App) {
    // Elsewhere it lets go of things.
    cx.bind_keys([KeyBinding::new("escape", NoAction {}, Some("Terminal"))]);
}

impl Terminal {
    pub fn new(cx: &mut Context<Terminal>) -> Terminal {
        let fonts = cx.text_system().clone();
        let found = cx.background_spawn(async move { Shell::find(&fonts.all_font_names()) });
        cx.spawn(async move |terminal, cx| {
            let found = found.await;
            let _ = terminal.update(cx, |terminal, cx| {
                terminal.shell = Some(Arc::new(found));
                cx.notify();
            });
        })
        .detach();
        let none = Many { columns: 80, lines: 24, cell: (8, 16) };
        Terminal {
            focus: cx.focus_handle(),
            shell: None,
            is: Is::Nothing,
            early: Vec::new(),
            lines: None,
            cells: None,
            room: (0.0, 0.0),
            wanted: none,
            many: none,
            sized: Instant::now(),
            sizing: None,
            at: Rc::default(),
            hold: None,
            mouse: Point::default(),
            pulling: None,
            owed: 0.0,
            slips: (0.0, Instant::now()),
            has_keys: false,
            marked: String::new(),
            next: (0.0, 0.0),
        }
    }

    // Before each frame: what it is drawn in, and how much room its pane has once it is where it is going.
    pub fn fit(&mut self, lines: Lines, room: (f32, f32), window: &Window, cx: &mut Context<Self>) {
        (self.lines, self.room) = (Some(lines), room);
        let Some(shell) = &self.shell else { return };
        let scale = window.scale_factor();
        if self.cells.as_ref().is_none_or(|cells| cells.scale != scale) {
            self.cells = Some(Cells::new(&shell.font, scale, window));
        }
        let Some(cells) = &self.cells else { return };
        let (columns, lines) = cells.many(room.0 - AIR * 2.0, room.1 - AIR - AIR_ABOVE);
        let dots = |n: f32| (n * scale).round() as u16;
        self.wanted = Many { columns, lines, cell: (dots(cells.wide), dots(cells.high)) };
        match self.is {
            Is::Nothing => self.start(shell.clone(), cx),
            Is::On(_) => self.resize(cx),
            Is::Failed(_) => {}
        }
    }

    fn resize(&mut self, cx: &mut Context<Self>) {
        let Is::On(runs) = &self.is else { return };
        let Some(talk) = runs.talk.as_ref().filter(|_| self.wanted != self.many) else { return };
        if let Some(wait) = SIZES_EVERY.checked_sub(self.sized.elapsed()) {
            if self.sizing.is_none() {
                self.sizing = Some(cx.spawn(async move |terminal, cx| {
                    cx.background_executor().timer(wait).await;
                    let _ = terminal.update(cx, |terminal, cx| {
                        terminal.sizing = None;
                        terminal.resize(cx);
                        cx.notify();
                    });
                }));
            }
            return;
        }
        runs.term.lock().resize(self.wanted);
        let _ = talk.0.send(Msg::Resize(self.wanted.into()));
        // What Git Bash stands on often loses the first thing it is sent after a new size. This way that is no letter.
        let _ = talk.0.send(Msg::Input(keys::SHIFT_LET_GO.into()));
        (self.many, self.sized) = (self.wanted, Instant::now());
    }

    fn start(&mut self, shell: Arc<Shell>, cx: &mut Context<Self>) {
        let (tell, mut heard) = unbounded();
        let has_told = Arc::new(AtomicBool::new(false));
        let ear = Ear { tell, has_told: has_told.clone() };
        self.many = self.wanted;
        let many = self.many;
        let config = Config { scrolling_history: REMEMBERS, ..Config::default() };
        let term = Arc::new(FairMutex::new(Term::new(config, &many, ear.clone())));
        self.is = Is::On(Runs { term: term.clone(), talk: None, has_told, began: Instant::now(), pid: None, ended: None });
        let line = shell.line.clone();
        let opened = cx.background_spawn(async move {
            let pty = tty::new(&shell.options(), many.into(), 0)?;
            let pid = pty.child_watcher().pid();
            let runs = EventLoop::new(term, ear, pty, true, false)?;
            let talk = Talk(runs.channel());
            runs.spawn();
            std::io::Result::Ok((talk, pid.map(u32::from)))
        });
        cx.spawn(async move |terminal, cx| {
            let opened = opened.await;
            // Gone meanwhile, it takes the shell with it.
            let _ = terminal.update(cx, |terminal, cx| terminal.is_open(opened, &line, cx));
            while let Some(event) = heard.next().await {
                if terminal.update(cx, |terminal, cx| terminal.hear(event, cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    fn is_open(&mut self, opened: std::io::Result<(Talk, Option<u32>)>, line: &str, cx: &mut Context<Self>) {
        let Is::On(runs) = &mut self.is else { return };
        match opened {
            Ok((talk, pid)) => {
                (runs.talk, runs.pid) = (Some(talk), pid);
                let early = std::mem::take(&mut self.early);
                self.send(early);
            }
            Err(error) => self.is = Is::Failed(format!("{line} can’t be started: {error}")),
        }
        cx.notify();
    }

    fn send(&mut self, bytes: impl Into<Cow<'static, [u8]>>) {
        let bytes = bytes.into();
        match &self.is {
            _ if bytes.is_empty() => {}
            Is::On(Runs { talk: Some(talk), .. }) => _ = talk.0.send(Msg::Input(bytes)),
            Is::On(_) | Is::Nothing => self.early.extend_from_slice(&bytes),
            Is::Failed(_) => {}
        }
    }

    fn hear(&mut self, event: Event, cx: &mut Context<Self>) {
        match event {
            Event::Wakeup | Event::MouseCursorDirty | Event::CursorBlinkingChange => cx.notify(),
            Event::PtyWrite(text) => self.send(text.into_bytes()),
            Event::ColorRequest(nth, answer) => {
                let Some(lines) = &self.lines else { return };
                let [r, g, b, _] = u32::from(draw::named(lines, nth)).to_be_bytes();
                self.send(answer(Rgb { r, g, b }).into_bytes());
            }
            Event::TextAreaSizeRequest(answer) => self.send(answer(self.many.into()).into_bytes()),
            Event::ClipboardStore(_, text) => cx.write_to_clipboard(ClipboardItem::new_string(text)),
            Event::ChildExit(how) => {
                if let Is::On(runs) = &mut self.is {
                    runs.ended = Some(how);
                }
            }
            Event::Exit => self.ended(cx),
            // A program can't read what the user has copied, and nothing makes a sound.
            Event::ClipboardLoad(..) | Event::Bell | Event::Title(_) | Event::ResetTitle => {}
        }
    }

    // The pane goes with it, unless it never got anywhere. Then it says what the shell said.
    fn ended(&mut self, cx: &mut Context<Self>) {
        let Is::On(runs) = &self.is else { return };
        let is_fine = runs.ended.is_none_or(|how| how.success()) || runs.began.elapsed() > AT_ONCE;
        if is_fine {
            return cx.emit(Tells::Ended);
        }
        let said = self.says();
        let line = self.shell.as_ref().map(|shell| shell.line.as_str()).unwrap_or_default();
        self.is = Is::Failed(format!("{line} stopped at once. {}", said.trim()));
        cx.notify();
    }

    fn with<T>(&self, does: impl FnOnce(&mut Term<Ear>) -> T) -> Option<T> {
        match &self.is {
            Is::On(runs) => Some(does(&mut runs.term.lock())),
            _ => None,
        }
    }

    fn mode(&self) -> TermMode {
        self.with(|term| *term.mode()).unwrap_or(TermMode::NONE)
    }

    // ---- typing ----

    fn type_in(&mut self, bytes: impl Into<Cow<'static, [u8]>>, cx: &mut Context<Self>) {
        self.with(|term| term.selection = None);
        self.scroll(Scroll::Bottom, cx);
        self.send(bytes);
        cx.notify();
    }

    fn press(&mut self, press: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        // It is a letter made with AltGr, which comes as text.
        if press.prefer_character_input {
            return;
        }
        let key = &press.keystroke;
        if matches!(self.is, Is::Failed(_)) && key.key == "enter" {
            self.is = Is::Nothing;
            cx.stop_propagation();
            return cx.notify();
        }
        let mode = self.mode();
        let Modifiers { control, alt, shift, .. } = key.modifiers;
        let page = |scroll: Scroll| Some(scroll).filter(|_| !mode.contains(TermMode::ALT_SCREEN));
        let scrolls = match key.key.as_str() {
            "pageup" if shift && !control && !alt => page(Scroll::PageUp),
            "pagedown" if shift && !control && !alt => page(Scroll::PageDown),
            "home" if shift && control && !alt => page(Scroll::Top),
            "end" if shift && control && !alt => page(Scroll::Bottom),
            _ => None,
        };
        let is_done = match key.key.as_str() {
            _ if scrolls.is_some() => true,
            "c" if control && !alt => self.copy(cx) || shift,
            "insert" if control && !alt && !shift => self.copy(cx),
            "v" if control && !alt => self.paste(cx) || shift,
            "insert" if shift && !control && !alt => self.paste(cx),
            _ => false,
        };
        if let Some(scrolls) = scrolls {
            self.scroll(scrolls, cx);
        }
        if !is_done {
            let Some(bytes) = keys::key(key, mode) else { return };
            self.type_in(bytes, cx);
        }
        cx.stop_propagation();
    }

    // Whether there was anything to copy.
    fn copy(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(text) = self.chosen() else { return false };
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.with(|term| term.selection = None);
        cx.notify();
        true
    }

    pub fn chosen(&self) -> Option<String> {
        self.with(|term| term.selection_to_string()).flatten().filter(|text| !text.is_empty())
    }

    // Whether there was anything to paste.
    fn paste(&mut self, cx: &mut Context<Self>) -> bool {
        let entries = cx.read_from_clipboard().map(|item| item.into_entries().collect::<Vec<_>>()).unwrap_or_default();
        let (mut text, mut given) = (String::new(), Vec::new());
        for entry in entries {
            match entry {
                ClipboardEntry::String(words) => text.push_str(words.text()),
                ClipboardEntry::Image(image) => given.push(Given::Bytes { name: "pasted".into(), bytes: image.bytes }),
                ClipboardEntry::ExternalPaths(paths) => given.extend(paths.paths().iter().cloned().map(Given::Path)),
            }
        }
        if !text.is_empty() {
            self.put(&text, cx);
        } else if !given.is_empty() {
            self.take(given, cx);
        } else {
            return false;
        }
        true
    }

    pub fn put(&mut self, text: &str, cx: &mut Context<Self>) {
        self.type_in(keys::pasted(text, self.mode()), cx);
    }

    // Files dropped on it, or pasted: where they are is typed. What isn't a file yet becomes one first.
    pub fn take(&mut self, given: Vec<Given>, cx: &mut Context<Self>) {
        let Some(shell) = self.shell.clone() else { return };
        let kept = cx.background_spawn(async move { given.into_iter().map(drops::keep).collect::<Vec<_>>() });
        cx.spawn(async move |terminal, cx| {
            let kept = kept.await;
            let _ = terminal.update(cx, |terminal, cx| {
                for error in kept.iter().filter_map(|kept| kept.as_ref().err()) {
                    cx.emit(Tells::Say(format!("That couldn’t be kept as a file: {error}")));
                }
                let paths: Vec<String> = kept.into_iter().flatten().map(|path| shell.tongue.path(&path)).collect();
                if !paths.is_empty() {
                    terminal.put(&(paths.join(" ") + " "), cx);
                }
            });
        })
        .detach();
    }

    // ---- the mouse ----

    // The cell under it, how far over that it is, and where that is on the screen.
    fn under(&self, mouse: Point<Pixels>) -> Option<(Place, Side, (usize, usize))> {
        let cells = self.cells.as_ref()?;
        let at = mouse - self.at.get();
        let (x, y) = (f32::from(at.x) / cells.wide, f32::from(at.y) / cells.high);
        let column = x.clamp(0.0, self.many.columns as f32 - 1.0) as usize;
        let line = y.clamp(0.0, self.many.lines as f32 - 1.0) as usize;
        let side = if x - (column as f32) < 0.5 { Side::Left } else { Side::Right };
        let scrolled = self.with(|term| term.grid().display_offset())?;
        Some((Place::new(Line(line as i32 - scrolled as i32), Column(column)), side, (column, line)))
    }

    // Whether the program wants the mouse. Shift keeps it here.
    fn is_theirs(&self, held: Modifiers) -> bool {
        !held.shift && self.mode().intersects(TermMode::MOUSE_MODE)
    }

    fn report(&mut self, button: u8, is_down: bool, held: Modifiers, mouse: Point<Pixels>) {
        if let Some((.., at)) = self.under(mouse) {
            let bytes = keys::mouse(button, is_down, held, at, self.mode());
            self.send(bytes);
        }
    }

    fn mouse_down(&mut self, press: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let Some((place, side, _)) = self.under(press.position) else { return };
        let held = press.modifiers;
        let button = match press.button {
            MouseButton::Left => 0,
            MouseButton::Middle => 1,
            MouseButton::Right => 2,
            _ => return,
        };
        self.mouse = press.position;
        if self.is_theirs(held) {
            self.hold = Some(Hold::Theirs(button));
            return self.report(button, true, held, press.position);
        }
        match press.button {
            MouseButton::Left => {
                self.with(|term| match &mut term.selection {
                    Some(chosen) if held.shift => chosen.update(place, side),
                    chosen => {
                        let kind = match press.click_count {
                            _ if held.alt => SelectionType::Block,
                            2 => SelectionType::Semantic,
                            count if count > 2 => SelectionType::Lines,
                            _ => SelectionType::Simple,
                        };
                        *chosen = Some(Selection::new(kind, place, side));
                    }
                });
                self.hold = Some(Hold::Choosing);
            }
            MouseButton::Right => _ = self.copy(cx) || self.paste(cx),
            _ => {}
        }
        cx.notify();
    }

    fn mouse_move(&mut self, mouse: &MouseMoveEvent, is_over: bool, cx: &mut Context<Self>) {
        let (was, held) = (self.mouse, mouse.modifiers);
        self.mouse = mouse.position;
        match self.hold {
            Some(Hold::Choosing) if mouse.pressed_button == Some(MouseButton::Left) => {
                self.choose_to_mouse(cx);
                self.pull(cx);
            }
            // It was let go of outside the window.
            Some(Hold::Choosing) => self.hold = None,
            Some(Hold::Theirs(_)) | None => {
                let mode = self.mode();
                let button = match self.hold {
                    Some(Hold::Theirs(button)) if mode.intersects(TermMode::MOUSE_DRAG | TermMode::MOUSE_MOTION) => button,
                    None if is_over && self.is_theirs(held) && mode.contains(TermMode::MOUSE_MOTION) => keys::NONE,
                    _ => return,
                };
                let cell = |at| self.under(at).map(|(.., at)| at);
                if cell(was) != cell(mouse.position) {
                    self.report(button + keys::MOVED, true, held, mouse.position);
                }
            }
        }
    }

    fn mouse_up(&mut self, up: &MouseUpEvent, cx: &mut Context<Self>) {
        self.pulling = None;
        match self.hold.take() {
            Some(Hold::Theirs(button)) => self.report(button, false, up.modifiers, up.position),
            Some(Hold::Choosing) => {
                self.with(|term| {
                    if term.selection.as_ref().is_some_and(Selection::is_empty) {
                        term.selection = None;
                    }
                });
                cx.notify();
            }
            None => {}
        }
    }

    fn choose_to_mouse(&mut self, cx: &mut Context<Self>) {
        let Some((place, side, _)) = self.under(self.mouse) else { return };
        self.with(|term| {
            if let Some(chosen) = &mut term.selection {
                chosen.update(place, side);
            }
        });
        cx.notify();
    }

    // How many lines the mouse is above it, or below.
    fn beyond(&self) -> i32 {
        let Some(cells) = &self.cells else { return 0 };
        let y = f32::from(self.mouse.y - self.at.get().y) / cells.high;
        let below = y - self.many.lines as f32;
        if y < 0.0 { (-y).ceil() as i32 } else if below > 0.0 { -(below.ceil() as i32) } else { 0 }
    }

    // Held past the top or the bottom while choosing, it goes on scrolling.
    fn pull(&mut self, cx: &mut Context<Self>) {
        if self.beyond() == 0 {
            self.pulling = None;
        } else if self.pulling.is_none() {
            self.pulling = Some(cx.spawn(async move |terminal, cx| {
                loop {
                    let pulled = terminal.update(cx, |terminal, cx| {
                        terminal.scroll(Scroll::Delta(terminal.beyond().clamp(-8, 8)), cx);
                        terminal.choose_to_mouse(cx);
                    });
                    if pulled.is_err() {
                        break;
                    }
                    cx.background_executor().timer(PULLS_EVERY).await;
                }
            }));
        }
    }

    fn wheel(&mut self, wheel: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        let Some(cells) = &self.cells else { return };
        self.owed += match wheel.delta {
            ScrollDelta::Lines(lines) => lines.y,
            ScrollDelta::Pixels(far) => f32::from(far.y) / cells.high,
        };
        let lines = self.owed.trunc();
        self.owed -= lines;
        cx.stop_propagation();
        if lines == 0.0 {
            return;
        }
        let (mode, many) = (self.mode(), lines.abs() as usize);
        if self.is_theirs(wheel.modifiers) {
            let button = if lines > 0.0 { keys::WHEEL_UP } else { keys::WHEEL_DOWN };
            for _ in 0..many {
                self.report(button, true, wheel.modifiers, wheel.position);
            }
        } else if mode.contains(TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL) {
            // A program that fills the screen has nothing above it, and gets arrows.
            let arrow = if lines > 0.0 { "up" } else { "down" };
            let arrow = gpui::Keystroke { key: arrow.into(), ..Default::default() };
            self.send(keys::key(&arrow, mode).unwrap_or_default().repeat(many));
        } else {
            self.scroll(Scroll::Delta(lines as i32), cx);
        }
    }

    fn slip(&self) -> f32 {
        let (from, since) = self.slips;
        from * (1.0 - ease(since.elapsed().as_secs_f32() / SLIDES.as_secs_f32()))
    }

    // It is there at once, and what is drawn slides after it.
    pub fn scroll(&mut self, to: Scroll, cx: &mut Context<Self>) {
        let moved = self.with(|term| {
            let was = term.grid().display_offset();
            term.scroll_display(to);
            was as f32 - term.grid().display_offset() as f32
        });
        if let Some(moved) = moved.filter(|moved| *moved != 0.0) {
            // From far off it comes in only at the end.
            let most = self.many.lines as f32;
            self.slips = ((self.slip() + moved).clamp(-most, most), Instant::now());
            cx.notify();
        }
    }

    // ---- drawing ----

    fn sight(&mut self, window: &Window) -> Option<Sight> {
        let Is::On(runs) = &self.is else { return None };
        let marks = Marks { slips: self.slip(), has_keys: self.has_keys };
        // Whatever comes from here on is for the next frame.
        runs.has_told.store(false, Ordering::Release);
        let term = runs.term.lock();
        Some(draw::look(&term, self.cells.as_ref()?, self.lines.as_ref()?, marks, window))
    }

    // Programs can ask to hear whether the keys go to them.
    fn mind_keys(&mut self, window: &Window) {
        // The self-check never brings its window to the front.
        let has_keys = self.focus.is_focused(window) && (window.is_window_active() || crate::is_checking());
        if has_keys != self.has_keys {
            self.has_keys = has_keys;
            if self.mode().contains(TermMode::FOCUS_IN_OUT) {
                self.send(if has_keys { &b"\x1b[I"[..] } else { &b"\x1b[O"[..] });
            }
        }
    }

    // ---- for the self-check ----

    pub fn says(&self) -> String {
        let all = self.with(|term| {
            let last = Place::new(term.bottommost_line(), term.last_column());
            term.bounds_to_string(Place::new(Line(0), Column(0)), last)
        });
        match &self.is {
            Is::Failed(why) => why.clone(),
            _ => all.unwrap_or_default(),
        }
    }

    pub fn size(&self) -> (usize, usize) {
        (self.many.columns, self.many.lines)
    }

    pub fn scrolled(&self) -> usize {
        self.with(|term| term.grid().display_offset()).unwrap_or(0)
    }

    pub fn pid(&self) -> Option<u32> {
        match &self.is {
            Is::On(runs) => runs.pid,
            _ => None,
        }
    }

    // The middle of a cell, in the window.
    pub fn cell(&self, column: usize, line: usize) -> (f32, f32) {
        let (at, cells) = (self.at.get(), self.cells.as_ref().expect("it is drawn"));
        (f32::from(at.x) + (column as f32 + 0.5) * cells.wide, f32::from(at.y) + (line as f32 + 0.5) * cells.high)
    }
}

impl Render for Terminal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.mind_keys(window);
        let sight = self.sight(window);
        if self.slips.0 != 0.0 && self.slips.1.elapsed() < SLIDES {
            window.request_animation_frame();
        }
        if let Some(sight) = &sight {
            self.next = sight.next();
        }
        let (terminal, focus, at) = (cx.entity(), self.focus.clone(), self.at.clone());
        let lines = self.lines.expect("it is fitted before it is drawn");
        let failed = match &self.is {
            Is::Failed(why) => Some(why.clone()),
            _ => None,
        };
        let composing = (!self.marked.is_empty()).then(|| self.composing(lines.ink, lines.chosen));
        let theirs = self.is_theirs(Modifiers::default());
        div()
            .id("terminal")
            .relative()
            .w_full()
            .h(px(self.room.1))
            .key_context("Terminal")
            .track_focus(&self.focus)
            .cursor(if theirs { CursorStyle::Arrow } else { CursorStyle::IBeam })
            .on_key_down(cx.listener(Self::press))
            .on_any_mouse_down(cx.listener(Self::mouse_down))
            .on_scroll(cx.listener(Self::wheel))
            .text_color(lines.ink)
            .when_some(failed, |terminal, why| {
                terminal.px(px(AIR)).pt(px(AIR_ABOVE)).child(words(why, 0.95)).child(words("Press Enter to try again", 0.95).mt(px(10.0)))
            })
            .child(
                canvas(
                    |bounds, window, _| window.insert_hitbox(bounds, gpui::HitboxBehavior::Normal),
                    move |bounds, hitbox, window, cx| {
                        at.set(bounds.origin + point(px(AIR), px(AIR_ABOVE)));
                        window.handle_input(&focus, ElementInputHandler::new(bounds, terminal.clone()), cx);
                        if let Some(sight) = &sight {
                            sight.paint(at.get(), window, cx);
                        }
                        let moves = terminal.clone();
                        window.on_mouse_event(move |mouse: &MouseMoveEvent, phase, window, cx| {
                            if phase == gpui::DispatchPhase::Capture {
                                let is_over = hitbox.is_hovered(window);
                                moves.update(cx, |terminal, cx| terminal.mouse_move(mouse, is_over, cx));
                            }
                        });
                        window.on_mouse_event(move |up: &MouseUpEvent, phase, _, cx| {
                            if phase == gpui::DispatchPhase::Capture {
                                terminal.update(cx, |terminal, cx| terminal.mouse_up(up, cx));
                            }
                        });
                    },
                )
                .absolute()
                .inset_0(),
            )
            .children(composing)
    }
}

impl Terminal {
    fn composing(&self, ink: Rgba, ground: Rgba) -> impl IntoElement {
        let (x, y) = self.next;
        div()
            .absolute()
            .left(px(AIR + x))
            .top(px(AIR_ABOVE + y))
            .bg(ground)
            .text_color(ink)
            .text_size(letters(1.0))
            .underline()
            .child(self.marked.clone())
    }
}

// Letters come from here, also those put together from several keys.
impl EntityInputHandler for Terminal {
    fn text_for_range(&mut self, _: Range<usize>, _: &mut Option<Range<usize>>, _: &mut Window, _: &mut Context<Self>) -> Option<String> {
        None
    }

    fn selected_text_range(&mut self, _: bool, _: &mut Window, _: &mut Context<Self>) -> Option<UTF16Selection> {
        Some(UTF16Selection { range: 0..0, reversed: false })
    }

    fn set_selected_text_range(&mut self, _: Range<usize>, _: &mut Window, _: &mut Context<Self>) {}

    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.marked.encode_utf16().count())
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        (!self.marked.is_empty()).then(|| 0..self.marked.encode_utf16().count())
    }

    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.marked.clear();
        cx.notify();
    }

    fn replace_text_in_range(&mut self, _: Option<Range<usize>>, text: &str, _: &mut Window, cx: &mut Context<Self>) {
        self.marked.clear();
        self.type_in(text.to_owned().into_bytes(), cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        text: &str,
        _: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.marked = text.into();
        window.notify_text_input_changed(&self.focus);
        cx.notify();
    }

    fn bounds_for_range(&mut self, _: Range<usize>, bounds: Bounds<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<Bounds<Pixels>> {
        let (cells, (x, y)) = (self.cells.as_ref()?, self.next);
        Some(Bounds::new(bounds.origin + point(px(AIR + x), px(AIR_ABOVE + y)), size(px(cells.wide), px(cells.high))))
    }

    fn selection_bounds_for_range(
        &mut self,
        range: Range<usize>,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Bounds<Pixels>> {
        self.bounds_for_range(range, bounds, window, cx).into_iter().collect()
    }

    fn character_index_for_point(&mut self, _: Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        None
    }
}
