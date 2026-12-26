// What is locked: the screen over all of Bombers, the place in a pane or before the games that asks for the PIN, and the panel where
// the user makes one and says what it is for. Bombers' brain keeps the PIN and decides. Here it is only typed and passed on.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::time::{SystemTime, UNIX_EPOCH};

use bombers_shared::{Ask, By, EVERYTHING, GAMES, Locking, OPEN, Secret};
use gpui::KeyDownEvent;

use super::*;
use crate::field::Field;

const FADES: Duration = Duration::from_millis(420);
const SLIDES: Duration = Duration::from_millis(340);
const SHAKES: Duration = Duration::from_millis(420);
const LANDS: Duration = Duration::from_millis(170);
const SWITCHES: Duration = Duration::from_millis(200);
// The brain says no to a shorter one. Here it is said before it is typed twice.
const LEAST: usize = 4;
const LONGEST: usize = 64;
const MOST_DOTS: usize = 16;
const DOT: f32 = 9.0;
const PIN: (f32, f32) = (248.0, 44.0);

const WIDE: f32 = 440.0;
const HEAD: f32 = 50.0;
const LINE: f32 = 38.0;
const ASKS: f32 = 176.0;
const SAYS: f32 = 48.0;
const FOOT: f32 = 50.0;
const AIR: f32 = 8.0;

// What can be pressed, for the self-check.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Spot {
    Pin,
    Done,
    Forgot,
    Switch(String),
    NewPin,
    Off,
}

// What a PIN is typed for. All of Bombers is a section too.
#[derive(Clone, Debug, PartialEq)]
enum Place {
    Section(String),
    Panel,
}

#[derive(Clone, PartialEq)]
enum Step {
    Type,
    New,
    Again(Secret),
}

// What the brain was asked, and what it means when it did it.
enum Asked {
    Open,
    Knows(Secret),
    New(Secret),
    These(BTreeSet<String>),
    Off,
}

pub(super) struct Locks {
    pub(super) out: Fade,
    whole: Fade,
    pub(super) games: Fade,
    // What was wanted of the games.
    then: Option<Do>,
    // Between asking for the PIN and what is locked.
    listed: Fade,
    pin: Entity<Field>,
    // How many letters there are, and since when.
    typed: (usize, Instant),
    place: Option<Place>,
    step: Step,
    forgot: bool,
    asked: Option<(u64, Asked)>,
    // Only while the panel is out: every change there needs it again.
    knows: Option<Secret>,
    picked: BTreeSet<String>,
    switched: Option<(String, Instant)>,
    trouble: Option<String>,
    shook: Option<Instant>,
    art: Rc<Art>,
    began: Instant,
    // Counts down what is left to wait.
    ticks: Option<Task<()>>,
    scroll: ScrollHandle,
    spots: Rc<RefCell<HashMap<Spot, Rect>>>,
}

impl Locks {
    pub(super) fn new(is_closed: bool, cx: &mut Context<Desk>) -> Locks {
        let pin = cx.new(|cx| Field::secret(LONGEST, cx));
        cx.observe(&pin, |desk, pin, cx| {
            let many = pin.read(cx).text().chars().count();
            if desk.locks.typed.0 != many {
                desk.locks.typed = (many, Instant::now());
                if many > 0 {
                    desk.locks.trouble = None;
                }
            }
            cx.notify();
        })
        .detach();
        Locks {
            out: Fade::still(false, SLIDES),
            whole: Fade::still(is_closed, FADES),
            games: Fade::still(false, SLIDES),
            then: None,
            listed: Fade::still(false, SLIDES),
            pin,
            typed: (0, Instant::now()),
            place: None,
            step: Step::Type,
            forgot: false,
            asked: None,
            knows: None,
            picked: BTreeSet::new(),
            switched: None,
            trouble: None,
            shook: None,
            art: saver::read_art(),
            began: Instant::now(),
            ticks: None,
            scroll: ScrollHandle::new(),
            spots: Rc::default(),
        }
    }

    pub(super) fn is_moving(&self) -> bool {
        let is_new = |since: Option<Instant>, takes| since.is_some_and(|since| since.elapsed() < takes);
        self.whole.on
            || self.whole.is_moving()
            || self.out.is_moving()
            || self.games.is_moving()
            || self.listed.is_moving()
            || self.asked.is_some()
            || self.typed.1.elapsed() < LANDS
            || is_new(self.shook, SHAKES)
            || is_new(self.switched.as_ref().map(|(_, since)| *since), SWITCHES)
    }

    // What is locked is there to change, and nothing is asked.
    fn lists(&self) -> bool {
        self.knows.is_some() && self.step == Step::Type
    }

    fn mark(&self, spot: Spot) -> impl IntoElement + use<> {
        let spots = self.spots.clone();
        canvas(
            move |bounds, _, _| {
                let ((x, y), size) = (inside(bounds.origin), bounds.size);
                spots.borrow_mut().insert(spot, Rect { x, y, w: size.width.into(), h: size.height.into() });
            },
            |_, _, _, _| (),
        )
        .absolute()
        .inset_0()
    }
}

// The colours of a place that asks for the PIN: a pane's paper, or the window itself.
#[derive(Clone, Copy)]
struct Inks {
    ink: Rgba,
    soft: Rgba,
    well: Rgba,
    line: Rgba,
    mark: Rgba,
}

impl Inks {
    fn of_window() -> Inks {
        let colours = colours();
        Inks { ink: colours.ink, soft: colours.ink_soft, well: colours.well, line: colours.edge, mark: colours.accent }
    }

    fn of_page() -> Inks {
        let sheet = sheet();
        Inks { ink: sheet.ink, soft: sheet.soft, well: sheet.tint, line: sheet.edge, mark: sheet.mark }
    }
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_millis() as u64)
}

fn left(next_try: Option<u64>, now: u64) -> u64 {
    next_try.map_or(0, |at| at.saturating_sub(now))
}

fn in_words(left: u64) -> String {
    match left.div_ceil(1000) {
        1 => "Again in 1 second".into(),
        seconds @ ..=90 => format!("Again in {seconds} seconds"),
        seconds => format!("Again in {} minutes", seconds.div_ceil(60)),
    }
}

fn button(id: &'static str, says: &'static str, inks: Inks) -> Stateful<Div> {
    row()
        .id(id)
        .relative()
        .justify_center()
        .h(px(30.0))
        .px(px(12.0))
        .flex_none()
        .rounded(corners(border() + 4.0))
        .border_1()
        .border_color(inks.line)
        .bg(inks.well)
        .hover(move |key| key.border_color(inks.ink))
        .child(strong(says, 0.86))
}

impl Desk {
    // ---- what may be seen ----

    pub(super) fn shows_screen(&self, screen: Screen) -> bool {
        self.brain.state.lock.shows(screen.id())
    }

    fn is_all_locked(&self) -> bool {
        !self.brain.state.lock.shows_anything()
    }

    // Nothing of Bombers can be seen, so nothing of it has to be drawn.
    pub(super) fn is_all_hidden(&self) -> bool {
        (self.saver.has_window() && self.saver.hides_all()) || (self.locks.whole.on && !self.locks.whole.is_moving())
    }

    // Before each frame: what was locked goes away, and what was opened comes back.
    pub(super) fn keep_locks(&mut self, cx: &mut Context<Self>) {
        let is_all = self.is_all_locked();
        if is_all && !self.locks.whole.on {
            (self.locks.art, self.locks.began) = (saver::read_art(), Instant::now());
            self.put_panels_away(cx);
            self.hand = None;
            if self.is_arranging() {
                self.arrange_home(false, cx);
            }
        }
        self.locks.whole.go(is_all);
        if !self.brain.state.lock.shows(GAMES) {
            if self.is_at_games() || matches!(self.stage, Stage::Waiting | Stage::Leaving(_) | Stage::Game) {
                self.leave_menu(cx);
                self.back(false, cx);
            }
        } else if self.locks.games.on {
            self.locks.games.go(false);
            if let Some(what) = self.locks.then.take() {
                self.press_for(what, cx);
            }
        }
        if is_all {
            self.locks.games.go(false);
        }
        let place = self.place_for_pin();
        if self.locks.place != place {
            self.locks.place = place;
            self.begin_pin(cx);
        }
        self.locks.listed.go(self.locks.out.on && self.locks.lists());
        let left = left(self.brain.state.lock.next_try, now());
        if left > 0 && self.locks.place.is_some() && self.locks.ticks.is_none() {
            self.locks.ticks = Some(cx.spawn(async move |desk, cx| {
                cx.background_executor().timer(Duration::from_millis((left - 1) % 1000 + 1)).await;
                let _ = desk.update(cx, |desk, cx| {
                    desk.locks.ticks = None;
                    cx.notify();
                });
            }));
        }
    }

    fn place_for_pin(&self) -> Option<Place> {
        if self.is_all_locked() {
            return Some(Place::Section(EVERYTHING.into()));
        }
        if self.locks.out.on {
            return Some(Place::Panel);
        }
        if self.locks.games.on {
            return Some(Place::Section(GAMES.into()));
        }
        let is_under = self.apps.out.on || self.keys.out.on || self.picker.round.out.on || self.walls.round.out.on;
        if is_under || !self.is_in_panes() {
            return None;
        }
        let pane = self.panes.iter().find(|pane| Some(pane.id) == self.in_use && pane.closed.is_none())?;
        let id = pane.screen.map(Screen::id).or(pane.app.as_ref().map(|app| app.id.as_str()))?;
        (!self.brain.state.lock.shows(id)).then(|| Place::Section(id.into()))
    }

    // Something of the games is wanted, and they are locked. Once they are opened it is done.
    pub(super) fn ask_for_games(&mut self, then: Do, cx: &mut Context<Self>) {
        if self.is_all_locked() {
            return;
        }
        self.put_panels_away(cx);
        self.locks.then = Some(then);
        self.locks.games.go(true);
        cx.notify();
    }

    pub(super) fn leave_games_closed(&mut self) {
        self.locks.games.go(false);
        self.locks.then = None;
    }

    // Nothing was done for that long. A game counts as doing something: Windows may not notice a controller.
    pub(super) fn lock_by_itself(&mut self, idle: Duration, cx: &mut Context<Self>) {
        let state = &self.brain.state;
        let after = state.chosen.word("lock-after").and_then(|minutes| minutes.parse::<u64>().ok());
        let is_time = after.is_some_and(|minutes| idle >= Duration::from_secs(minutes * 60));
        let is_any_open = state.lock.is_made && state.lock.locked.iter().any(|id| state.lock.open.contains(id));
        if is_time && is_any_open && self.stage == Stage::Bombers {
            self.choose_it(Do::new("lock"), cx);
        }
    }

    // ---- typing it ----

    pub(super) fn takes_pin(&self) -> bool {
        match self.locks.place {
            Some(Place::Panel) => !self.locks.lists(),
            Some(Place::Section(_)) => true,
            None => false,
        }
    }

    pub(super) fn focus_of_pin(&self, cx: &App) -> FocusHandle {
        self.locks.pin.read(cx).focus.clone()
    }

    fn clear_pin(&mut self, cx: &mut Context<Self>) {
        self.locks.pin.update(cx, |pin, cx| {
            pin.start_on("");
            cx.notify();
        });
        self.locks.typed = (0, Instant::now());
    }

    // From the start, for wherever it is typed now. Without a PIN there is only one to make.
    fn begin_pin(&mut self, cx: &mut Context<Self>) {
        self.clear_pin(cx);
        let is_made = self.brain.state.lock.is_made;
        self.locks.step = if is_made { Step::Type } else { Step::New };
        (self.locks.forgot, self.locks.trouble, self.locks.shook) = (false, None, None);
    }

    fn no_pin(&mut self, why: impl Into<String>) {
        (self.locks.trouble, self.locks.shook) = (Some(why.into()), Some(Instant::now()));
    }

    // Comes back with whether nobody else needs it. What is typed goes on to the field by itself.
    pub(super) fn press_in_locks(&mut self, press: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        let is_all = self.is_all_locked();
        if !(is_all || self.takes_pin()) || (press.keystroke.key == "escape" && !is_all) {
            return false;
        }
        if press.keystroke.key == "enter" {
            cx.stop_propagation();
            self.give_pin(cx);
            return true;
        }
        let Some(what) = self.brain.does(&press.keystroke).cloned() else { return true };
        if !is_all {
            return false;
        }
        // The sound's keys still work. The brain says no to all else.
        cx.stop_propagation();
        let is_bombers = what.check(&self.brain.state.list).is_ok_and(|thing| thing.by == By::Bombers);
        if is_bombers && !press.is_held {
            self.choose_it(what, cx);
        }
        true
    }

    fn give_pin(&mut self, cx: &mut Context<Self>) {
        let typed = Secret::new(self.locks.pin.read(cx).text());
        let lock = &self.brain.state.lock;
        let waits = self.locks.step == Step::Type && left(lock.next_try, now()) > 0;
        if self.locks.asked.is_some() || waits || typed.reveal().is_empty() {
            return;
        }
        let Some(place) = self.locks.place.clone() else { return };
        let locked = lock.locked.clone();
        self.clear_pin(cx);
        self.locks.trouble = None;
        match self.locks.step.clone() {
            Step::Type => match place {
                Place::Section(id) => self.ask_lock(Some(typed), Locking::Open(id), Asked::Open),
                // Locking what is locked changes nothing, and says whether it is the right one.
                Place::Panel => self.ask_lock(Some(typed.clone()), Locking::These(locked), Asked::Knows(typed)),
            },
            Step::New if typed.reveal().chars().count() < LEAST => self.no_pin(format!("At least {LEAST} characters")),
            Step::New => self.locks.step = Step::Again(typed),
            Step::Again(first) if first != typed => {
                self.locks.step = Step::New;
                self.no_pin("Those two weren’t the same");
            }
            Step::Again(_) => {
                let to = if self.locks.forgot { Locking::Forgotten(typed.clone()) } else { Locking::NewPin(typed.clone()) };
                self.ask_lock(self.locks.knows.clone(), to, Asked::New(typed));
            }
        }
        cx.notify();
    }

    fn ask_lock(&mut self, pin: Option<Secret>, to: Locking, asked: Asked) {
        let mut number = 0;
        let is_heard = self.brain.ask(|n| {
            number = n;
            Ask::Lock { n, pin, to }
        });
        if is_heard {
            self.locks.asked = Some((number, asked));
        } else {
            self.no_pin("Bombers isn’t on yet");
        }
    }

    // Whether that was the answer to something asked here.
    pub(super) fn lock_answered(&mut self, n: u64, trouble: Option<&str>, cx: &mut Context<Self>) -> bool {
        let Some((_, asked)) = self.locks.asked.take_if(|(asked, _)| *asked == n) else { return false };
        if let Some(why) = trouble {
            let is_wrong = matches!(asked, Asked::Open | Asked::Knows(_)) && self.brain.state.lock.next_try.is_some();
            self.no_pin(if is_wrong { "That isn’t your PIN" } else { why });
            if matches!(asked, Asked::New(_)) {
                self.locks.step = Step::New;
            }
            self.locks.picked = self.brain.state.lock.locked.clone();
            return true;
        }
        match asked {
            Asked::Open => {}
            Asked::Knows(pin) => self.begin_list(pin),
            Asked::New(pin) => {
                (self.locks.step, self.locks.forgot) = (Step::Type, false);
                match self.locks.place.clone() {
                    Some(Place::Section(id)) => self.ask_lock(Some(pin), Locking::Open(id), Asked::Open),
                    Some(Place::Panel) => self.begin_list(pin),
                    None => {}
                }
            }
            // More was switched meanwhile.
            Asked::These(sent) if sent != self.locks.picked => self.send_picked(),
            Asked::These(_) => {}
            Asked::Off => self.show_locks(false, cx),
        }
        true
    }

    // Nobody is there to answer any more.
    pub(super) fn lock_unanswered(&mut self) {
        self.locks.asked = None;
    }

    fn begin_list(&mut self, pin: Secret) {
        if self.locks.out.on {
            self.locks.knows = Some(pin);
            self.locks.picked = self.brain.state.lock.locked.clone();
        }
    }

    fn forget_pin(&mut self, cx: &mut Context<Self>) {
        self.clear_pin(cx);
        (self.locks.step, self.locks.forgot, self.locks.trouble) = (Step::New, true, None);
        cx.notify();
    }

    // One step back, or out of it.
    pub(super) fn let_go_of_locks(&mut self, cx: &mut Context<Self>) -> bool {
        let is_all = self.is_all_locked();
        let is_out = self.locks.out.on || self.locks.games.on;
        if !(is_all || is_out) {
            return false;
        }
        if self.locks.step != Step::Type && self.brain.state.lock.is_made {
            self.begin_pin(cx);
        } else if self.locks.out.on {
            self.show_locks(false, cx);
        } else if self.locks.games.on {
            self.leave_games_closed();
        } else {
            self.clear_pin(cx);
        }
        cx.notify();
        true
    }

    // ---- the panel ----

    pub(super) fn show_locks(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.locks.out.on != on {
            self.locks.out.go(on);
            // It is known no longer than it has to be.
            self.locks.knows = None;
            self.locks.scroll.set_offset(point(px(0.0), px(0.0)));
        }
        cx.notify();
    }

    fn switch(&mut self, id: &str, cx: &mut Context<Self>) {
        if !self.locks.picked.remove(id) {
            self.locks.picked.insert(id.into());
        }
        self.locks.switched = Some((id.into(), Instant::now()));
        self.locks.trouble = None;
        if self.locks.asked.is_none() {
            self.send_picked();
        }
        cx.notify();
    }

    fn send_picked(&mut self) {
        let picked = self.locks.picked.clone();
        self.ask_lock(self.locks.knows.clone(), Locking::These(picked.clone()), Asked::These(picked));
    }

    // Everything that can be locked: its id, its name and its picture.
    fn lockable(&self) -> Vec<(String, String, &'static str)> {
        let first = [(EVERYTHING.to_owned(), "All of Bombers".to_owned(), "bomb"), (GAMES.to_owned(), "Games".to_owned(), "pad")];
        let open = self.brain.state.list.iter().find(|thing| thing.id == OPEN);
        let open = open.map_or(&[][..], |thing| thing.choices());
        let sections = open.iter().map(|choice| (choice.id.clone(), choice.name.clone(), Screen::of(&choice.id).map_or("opens", Screen::icon)));
        first.into_iter().chain(sections).collect()
    }

    fn locks_at(&self) -> Rect {
        let (w, h) = self.space;
        let trouble = if self.locks.trouble.is_some() { LINE } else { 0.0 };
        let lists = HEAD + LINE * self.lockable().len() as f32 + SAYS + trouble + FOOT * 2.0 + AIR;
        let high = mix(HEAD + ASKS, lists, self.locks.listed.now()) + border() * 2.0;
        let wide = WIDE.min(w - INSET * 2.0);
        Rect { x: (w - wide) / 2.0, y: UNDER_BAR + INSET, w: wide, h: high.min(h - UNDER_BAR - INSET * 2.0) }
    }

    pub(super) fn draw_locks(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let out = self.locks.out.now();
        if out == 0.0 {
            return None;
        }
        let at = self.locks_at();
        let at = Rect { y: at.y - (at.y + at.h + SHADOW_REACHES) * (1.0 - out), ..at };
        let head = row().h(px(HEAD)).flex_none().px(px(AIR + 10.0)).gap(px(11.0)).child(icon("lock", 1.2, colours().ink)).child(strong("What is locked", 1.0));
        let listed = self.locks.listed.now();
        let body = if self.locks.listed.on || (listed > 0.0 && !self.locks.out.on) {
            self.draw_list(cx).opacity(listed)
        } else {
            column().flex_1().items_center().justify_center().pb(px(AIR * 2.0)).opacity(1.0 - listed).child(self.draw_pin(Inks::of_window(), true, cx))
        };
        let panel = at_rect(panel(), at)
            .occlude()
            .shadow(shadow())
            .text_color(colours().ink)
            .flex()
            .flex_col()
            .overflow_hidden()
            .on_mouse_down_out(cx.listener(|desk, _, _, cx| desk.show_locks(false, cx)))
            .child(head)
            .child(body);
        // A press beside it only puts it away.
        let beside = div().id("beside the locks").absolute().inset_0().when(self.locks.out.on, |beside| beside.occlude());
        Some(div().absolute().inset_0().child(beside).child(panel).into_any_element())
    }

    fn draw_list(&self, cx: &mut Context<Self>) -> Div {
        let inks = Inks::of_window();
        let lines = self.lockable().into_iter().map(|(id, name, sign)| self.draw_switch(id, name, sign, cx)).collect::<Vec<_>>();
        let after = self.brain.state.chosen.word("lock-after").unwrap_or("off").to_owned();
        let choices = self.brain.state.list.iter().find(|thing| thing.id == "lock-after");
        let choices = choices.map_or(&[][..], |thing| thing.choices()).iter().enumerate().map(|(nth, choice)| {
            let id = choice.id.clone();
            let says = if id == "off" { "Off".to_owned() } else { format!("{id} min") };
            row()
                .id(("lock after", nth))
                .h(px(28.0))
                .px(px(9.0))
                .rounded(corners(border() + 4.0))
                .when(id == after, |choice| choice.bg(colours().on))
                .hover(|choice| choice.bg(colours().hover))
                .child(strong(says, 0.84))
                .on_click(cx.listener(move |desk, _, _, cx| desk.choose_it(Do::new("lock-after").with(&id), cx)))
        });
        let choices = choices.collect::<Vec<_>>();
        let foot = || row().h(px(FOOT)).flex_none().px(px(AIR + 10.0)).gap(px(6.0)).border_t_1().border_color(edge(false));
        column()
            .flex_1()
            .min_h_0()
            .child(column().id("locks").flex_1().min_h_0().px(px(AIR)).overflow_y_scroll().track_scroll(&self.locks.scroll).children(lines))
            .children(self.locks.trouble.clone().map(|why| row().h(px(LINE)).flex_none().px(px(AIR + 10.0)).child(one_line(strong(why, 0.92)))))
            .child(
                // Whoever locks something has to know how far that goes.
                row().h(px(SAYS)).flex_none().px(px(AIR + 10.0)).child(
                    words("This hides them in Bombers. The files can still be opened outside it, also from the terminal.", 0.88).flex_1().min_w_0().line_height(gpui::relative(1.35)),
                ),
            )
            .child(foot().child(one_line(words("Lock by itself", 0.92)).flex_1()).children(choices))
            .child(
                foot()
                    .child(button("lock now", "Lock now", inks).on_click(cx.listener(|desk, _, _, cx| {
                        desk.show_locks(false, cx);
                        desk.choose_it(Do::new("lock"), cx);
                    })))
                    .child(div().flex_1())
                    .child(button("another pin", "Another PIN", inks).child(self.locks.mark(Spot::NewPin)).on_click(cx.listener(|desk, _, _, cx| {
                        desk.clear_pin(cx);
                        (desk.locks.step, desk.locks.trouble) = (Step::New, None);
                        cx.notify();
                    })))
                    .child(button("no lock", "Take the lock off", inks).child(self.locks.mark(Spot::Off)).on_click(cx.listener(|desk, _, _, cx| {
                        if desk.locks.asked.is_none() {
                            desk.ask_lock(desk.locks.knows.clone(), Locking::Off, Asked::Off);
                        }
                        cx.notify();
                    }))),
            )
    }

    fn draw_switch(&self, id: String, name: String, sign: &'static str, cx: &mut Context<Self>) -> AnyElement {
        let is_on = self.locks.picked.contains(&id);
        let moved = self.locks.switched.as_ref().filter(|(switched, _)| *switched == id).map_or(1.0, |(_, since)| ease(share(*since, SWITCHES)));
        let along = if is_on { moved } else { 1.0 - moved };
        let (wide, high, knob) = (36.0, 20.0, 14.0);
        let switch = div()
            .relative()
            .flex_none()
            .w(px(wide))
            .h(px(high))
            .rounded_full()
            .bg(crate::theme::blend(colours().well, colours().accent, along))
            .border_1()
            .border_color(edge(false))
            .child(
                div()
                    .absolute()
                    .top(px((high - knob) / 2.0 - 1.0))
                    .left(px(mix(3.0, wide - knob - 3.0, along) - 1.0))
                    .size(px(knob))
                    .rounded_full()
                    .bg(crate::theme::blend(colours().ink, ink_on(colours().accent), along)),
            );
        let switches = id.clone();
        row()
            .id(SharedString::from(format!("lock {id}")))
            .relative()
            .h(px(LINE))
            .flex_none()
            .px(px(10.0))
            .gap(px(11.0))
            .rounded(corners(border() + 4.0))
            .hover(|line| line.bg(colours().hover))
            .child(self.locks.mark(Spot::Switch(id)))
            .child(icon(sign, 1.15, colours().ink))
            .child(one_line(words(name, 0.96)).flex_1())
            .child(switch)
            .on_click(cx.listener(move |desk, _, _, cx| desk.switch(&switches, cx)))
            .into_any_element()
    }

    // ---- where the PIN is typed ----

    // The line for it, and what is wrong. Elsewhere than where it is typed the line is only there to be pressed.
    fn draw_pin(&self, inks: Inks, is_here: bool, cx: &mut Context<Self>) -> Div {
        let locks = &self.locks;
        let hint = match locks.step {
            _ if !is_here => "Your PIN",
            Step::Type => "Your PIN",
            Step::New if locks.forgot => "A new PIN",
            Step::New => "Make a PIN",
            Step::Again(_) => "Once more",
        };
        let many = if is_here { locks.typed.0 } else { 0 };
        let shakes = locks.shook.filter(|_| is_here).map_or(0.0, |since| {
            let along = share(since, SHAKES);
            (along * std::f32::consts::TAU * 3.0).sin() * 9.0 * (1.0 - along)
        });
        // While it is looked at they go up and down in turn.
        let is_asked = is_here && locks.asked.is_some();
        let at = locks.began.elapsed().as_secs_f32();
        let dots = (0..many.min(MOST_DOTS)).map(|nth| {
            let is_last = nth + 1 == many;
            let size = if is_last { DOT * ease(share(locks.typed.1, LANDS)) } else { DOT };
            row().justify_center().size(px(DOT)).flex_none().child(div().size(px(size)).flex_none().rounded_full().bg(inks.ink))
        });
        let waiting = (0..3).filter(|_| is_asked).map(|nth| {
            let up = ((at * 7.0 - nth as f32 * 0.9).sin().max(0.0) * 5.0).round();
            div().relative().top(px(-up)).size(px(DOT)).flex_none().rounded_full().bg(inks.mark)
        });
        let caret = div().w(px(1.5)).h(px(19.0)).flex_none().when(is_here && !is_asked, |caret| caret.bg(inks.mark));
        let line = row()
            .relative()
            .left(px(shakes))
            .justify_center()
            .w(px(PIN.0))
            .h(px(PIN.1))
            .gap(px(7.0))
            .overflow_hidden()
            .rounded(corners(border()))
            .border_1()
            .border_color(if is_here { inks.mark } else { inks.line })
            .bg(inks.well)
            .children(dots)
            .children(waiting)
            .child(caret)
            .when(many == 0 && !is_asked, |line| line.child(words(hint, 1.0).text_color(inks.soft)))
            .when(is_here, |line| line.child(div().absolute().inset_0().child(locks.pin.clone())).child(locks.mark(Spot::Pin)))
            .when(is_here && many > 0, |line| {
                line.child(
                    row()
                        .id("pin is typed")
                        .absolute()
                        .right(px(6.0))
                        .top(px(5.0))
                        .size(px(32.0))
                        .justify_center()
                        .occlude()
                        .rounded(corners(border() + 5.0))
                        .hover(move |key| key.bg(inks.line))
                        .child(locks.mark(Spot::Done))
                        .child(icon("tick", 1.2, inks.ink))
                        .on_click(cx.listener(|desk, _, _, cx| desk.give_pin(cx))),
                )
            });
        let left = left(self.brain.state.lock.next_try, now());
        let waits = (left > 0 && locks.step == Step::Type && !is_asked).then(|| in_words(left));
        let says = locks.trouble.iter().cloned().chain(waits).collect::<Vec<_>>().join(". ");
        let can_forget = is_here && locks.step == Step::Type && self.brain.state.lock.is_made;
        column()
            .items_center()
            .gap(px(10.0))
            .child(line)
            .child(row().h(px(20.0)).justify_center().when(is_here, |under| under.child(one_line(strong(says, 0.92)))))
            .child(row().h(px(30.0)).when(can_forget, |under| {
                under.child(button("forgot the pin", "I forgot it", inks).child(locks.mark(Spot::Forgot)).on_click(cx.listener(|desk, _, _, cx| desk.forget_pin(cx))))
            }))
    }

    // A pane whose section is closed.
    pub(super) fn draw_locked_pane(&self, screen: Screen, h: f32, cx: &mut Context<Self>) -> AnyElement {
        self.draw_locked_section(screen.id(), h, cx)
    }

    pub(super) fn draw_locked_section(&self, id: &str, h: f32, cx: &mut Context<Self>) -> AnyElement {
        let inks = Inks::of_page();
        let is_here = self.locks.place == Some(Place::Section(id.into())) && !self.is_all_locked();
        column()
            .w_full()
            .h(px(h))
            .items_center()
            .justify_center()
            .gap(px(18.0))
            .text_color(inks.ink)
            .child(icon("lock", 3.0, inks.ink))
            .child(self.draw_pin(inks, is_here, cx))
            .into_any_element()
    }

    pub(super) fn draw_locked_face(&self) -> AnyElement {
        let ink = sheet().ink;
        column().size_full().items_center().justify_center().gap(px(8.0)).child(icon("lock", 1.9, ink)).child(strong("Locked", 0.95).text_color(ink)).into_any_element()
    }

    // Before the games, in the place of their menu.
    pub(super) fn draw_locked_games(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let out = self.locks.games.now();
        if out == 0.0 {
            return None;
        }
        let inks = Inks::of_window();
        let asks = column().items_center().gap(px(18.0)).relative().top(px(16.0 * (1.0 - out))).child(icon("lock", 3.0, inks.ink)).child(strong("Games", 1.5));
        let ground = div()
            .id("locked games")
            .absolute()
            .inset_0()
            .opacity(out)
            .bg(Rgba { a: 1.0, ..colours().plate })
            .text_color(inks.ink)
            .flex()
            .items_center()
            .justify_center()
            .when(self.locks.games.on, |ground| ground.occlude())
            .child(asks.child(self.draw_pin(inks, self.locks.place == Some(Place::Section(GAMES.into())), cx)));
        Some(ground.into_any_element())
    }

    // Over the whole window: the time, the user's own art, and the PIN. The window can still be moved, put away and closed.
    pub(super) fn draw_lock(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let out = self.locks.whole.now();
        if out == 0.0 {
            return None;
        }
        let (inks, worn) = (Inks::of_window(), worn());
        let (at, art) = (self.locks.began.elapsed().as_secs_f32(), self.locks.art.clone());
        let air = (self.space.1 * 0.08).min(64.0);
        let time = column()
            .items_center()
            .child(words(time_is(), 5.4).font_family(display()).line_height(gpui::relative(1.05)))
            .child(words(day(), 1.15));
        let letters = canvas(|_, _, _| (), move |bounds, _, window, cx| saver::draw_letters(&art, None, at, &worn, bounds, window, cx)).size_full();
        let window_keys = row()
            .absolute()
            .top(px(BAR_AIR))
            .right(px(BAR_AIR))
            .h(px(BAR))
            .child(window_key("\u{E921}", WindowControlArea::Min, colours().hover))
            .child(window_key("\u{E922}", WindowControlArea::Max, colours().hover))
            .child(window_key("\u{E8BB}", WindowControlArea::Close, colours().danger));
        let screen = div()
            .id("locked")
            .absolute()
            .inset_0()
            .opacity(out)
            .text_color(inks.ink)
            .when(self.locks.whole.on, |screen| screen.occlude())
            .child(canvas(|_, _, _| (), move |bounds, _, window, _| saver::draw_ground(Some(at), &worn, bounds, window)).absolute().size_full())
            .child(
                column()
                    .size_full()
                    .items_center()
                    .pt(px(BAR + air))
                    .pb(px(air))
                    .child(time)
                    .child(div().flex_1().min_h_0().w_full().overflow_hidden().child(letters))
                    .child(self.draw_pin(inks, true, cx)),
            )
            .child(div().absolute().top_0().left_0().right_0().h(px(BAR_AIR + BAR)).window_control_area(WindowControlArea::Drag))
            .child(window_keys);
        Some(screen.into_any_element())
    }

    // ---- for the self-check ----

    pub fn lock(&self) -> &bombers_shared::Lock {
        &self.brain.state.lock
    }

    // Whether the panel, the screen over everything and the one before the games are out, and all of them stand still.
    pub fn locks_out(&self) -> Option<(bool, bool, bool)> {
        let Locks { out, whole, games, listed, .. } = &self.locks;
        let moves = [out, whole, games, listed].iter().any(|fade| fade.is_moving());
        (!moves && self.locks.asked.is_none()).then_some((out.on, whole.on, games.on))
    }

    pub fn lock_lists(&self) -> bool {
        self.locks.lists()
    }

    pub fn lock_trouble(&self) -> Option<&str> {
        self.locks.trouble.as_deref()
    }

    pub fn type_pin(&mut self, pin: &str, cx: &mut Context<Self>) {
        self.locks.pin.update(cx, |field, cx| {
            field.start_on(pin);
            cx.notify();
        });
        self.give_pin(cx);
    }

    // However a check ended, its PIN doesn't stay in Windows.
    pub fn end_locks(&mut self, pin: &str) {
        self.locks.asked = None;
        self.ask_lock(Some(Secret::new(pin)), Locking::Off, Asked::Off);
    }

    // The middle of it, in the window.
    pub fn lock_spot(&self, spot: &Spot) -> Option<(f32, f32)> {
        self.locks.spots.borrow().get(spot).map(|at| (at.x + at.w / 2.0 + RIM, at.y + at.h / 2.0 + RIM))
    }
}

#[cfg(test)]
mod tests {
    use super::{in_words, left};

    #[test]
    fn what_is_left_to_wait_is_said_in_whole_seconds() {
        assert_eq!((left(None, 5), left(Some(4), 5), left(Some(1005), 5)), (0, 0, 1000));
        assert_eq!(in_words(1000), "Again in 1 second");
        assert_eq!(in_words(1001), "Again in 2 seconds");
        assert_eq!(in_words(90_001), "Again in 2 minutes");
    }
}
