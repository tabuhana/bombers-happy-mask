// The apps menu: everything there is to open, with its picture, and a search on top that finds all that Bombers can do. What there is
// and how it is found comes from the brain. A setting that has to be told which one shows its choices right here. It is also where a
// picture on Home is told what it opens.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use bombers_shared::{By, Key, PAGE, Sort, Takes, Thing, WEB, Wrong, address, find};
use gpui::{KeyDownEvent, RenderImage};

use super::drawings::{a_box, draw_pieces, drawing};
use super::*;
use crate::field::{self, Backspace, Field, Left, Right};

const COMES: Duration = Duration::from_millis(300);
const LONGEST: usize = 60;
const HEAD: f32 = 58.0;
// One app: its picture, and its name in two lines at most.
const APP: (f32, f32) = (122.0, 116.0);
const PICTURE: f32 = 56.0;
const ACROSS: usize = 7;
const DOWN: usize = 4;
const LINE: f32 = 40.0;
const AIR: f32 = 14.0;
const MOST_LINES: usize = 24;
const MOST_PAGES: usize = 8;
// A picture that is read is this wide, for the sharpest screens.
const READ: u32 = 168;
// In its own dots.
const SMALLEST: i32 = 32;
// What shows its choices better somewhere else: the moving cards, and the sound panel.
const HAVE_A_PLACE: [&str; 4] = ["theme", "volume", "mute", "speakers"];

// One that is there to pick.
#[derive(Clone, Debug, PartialEq)]
struct One {
    what: Do,
    name: String,
    // With a picture, and not only a line.
    is_app: bool,
    // The choice that is on now.
    is_now: bool,
    // It has to be told which one, so picking it shows those.
    leads_on: bool,
    picture: Option<PathBuf>,
}

pub(super) struct Apps {
    pub(super) out: Fade,
    search: Entity<Field>,
    typed: String,
    // The setting whose choices are shown.
    within: Option<String>,
    // The picture on Home that will do what is picked, instead of it being done now.
    asks_for: Option<Vec<u32>>,
    nth: usize,
    scroll: ScrollHandle,
    pictures: HashMap<PathBuf, Arc<RenderImage>>,
    reads: HashSet<PathBuf>,
    spots: Rc<RefCell<HashMap<String, Rect>>>,
}

impl Apps {
    pub(super) fn new(cx: &mut Context<Desk>) -> Apps {
        let search = cx.new(|cx| Field::new(LONGEST, cx));
        cx.observe(&search, |desk, search, cx| {
            let typed = search.read(cx).text();
            if desk.apps.typed != typed {
                desk.apps.typed = typed.into();
                desk.pick_app(0);
            }
            cx.notify();
        })
        .detach();
        Apps {
            out: Fade::still(false, COMES),
            search,
            typed: String::new(),
            within: None,
            asks_for: None,
            nth: 0,
            scroll: ScrollHandle::new(),
            pictures: HashMap::new(),
            reads: HashSet::new(),
            spots: Rc::default(),
        }
    }

    pub(super) fn focus(&self, cx: &App) -> FocusHandle {
        self.search.read(cx).focus.clone()
    }

    fn mark(&self, what: &Do) -> impl IntoElement + use<> {
        let (spots, what) = (self.spots.clone(), what.to_string());
        canvas(
            move |bounds, _, _| {
                let ((x, y), size) = (inside(bounds.origin), bounds.size);
                spots.borrow_mut().insert(what, Rect { x, y, w: size.width.into(), h: size.height.into() });
            },
            |_, _, _, _| (),
        )
        .absolute()
        .inset_0()
    }
}

fn sign_in_middle(size: f32, sign: AnyElement) -> Div {
    div().relative().size(px(size)).flex_none().child(row().size_full().justify_center().child(sign))
}

// The menu of games is something to open too.
fn is_app(thing: &Thing) -> bool {
    matches!(thing.sort, Sort::Part | Sort::Game | Sort::Added) || thing.id == "game"
}

fn each_of(thing: &Thing) -> impl Iterator<Item = Do> {
    thing.choices().iter().map(|choice| Do::new(&thing.id).with(&choice.id))
}

// What is there for these words. The apps come first, with the best match on top, and then all else that can be done.
fn ones(list: &[Thing], typed: &str, within: Option<&str>, now: impl Fn(&str) -> Option<String>) -> Vec<One> {
    let line = |what: Do| {
        let thing = list.iter().find(|thing| thing.id == what.id);
        let choice = what.with.as_ref().and_then(|with| thing?.choices().iter().find(|choice| choice.id == *with));
        let is_app = thing.is_some_and(is_app);
        One {
            // An app goes by its own name. Anything else says what it belongs to as well.
            name: choice.filter(|_| is_app || within.is_some()).map_or_else(|| what.shown(list), |choice| choice.name.clone()),
            is_now: what.with.is_some() && !is_app && now(&what.id) == what.with,
            leads_on: false,
            picture: None,
            is_app,
            what,
        }
    };
    if let Some(thing) = within.and_then(|within| list.iter().find(|thing| thing.id == within)) {
        if typed.trim().is_empty() {
            return each_of(thing).map(line).collect();
        }
        let found = find(std::slice::from_ref(thing), typed);
        return found.iter().filter(|one| one.choice.is_some()).map(|one| line(one.does())).collect();
    }
    let mut all: Vec<One> = Vec::new();
    let mut put = |one: One| {
        if one.what.id != "apps" && !all.iter().any(|known| known.what == one.what) {
            all.push(one);
        }
    };
    if typed.trim().is_empty() {
        // The games are many, so whatever was added stands before them.
        let place = |thing: &Thing| match thing.sort {
            _ if thing.id == "game" => 2,
            Sort::Game => 3,
            Sort::Added => 1,
            _ => 0,
        };
        let mut apps: Vec<&Thing> = list.iter().filter(|thing| is_app(thing)).collect();
        apps.sort_by_key(|thing| place(thing));
        for thing in apps {
            match &thing.takes {
                Takes::One(_) => each_of(thing).for_each(|what| put(line(what))),
                _ => put(line(Do::new(&thing.id))),
            }
        }
        return all;
    }
    for found in find(list, typed) {
        let what = found.does();
        match what.check(list) {
            Ok(_) => put(line(what)),
            Err(Wrong::Unfinished(_)) if is_app(found.thing) => each_of(found.thing).for_each(|what| put(line(what))),
            Err(Wrong::Unfinished(_)) => {
                let leads_on = matches!(found.thing.takes, Takes::One(_)) && found.thing.by == By::Bombers && !HAVE_A_PLACE.contains(&what.id.as_str());
                put(One { leads_on, ..line(what) });
            }
            Err(_) => {}
        }
    }
    let (mut apps, mut lines): (Vec<One>, Vec<One>) = all.into_iter().partition(|one| one.is_app);
    lines.truncate(MOST_LINES);
    apps.append(&mut lines);
    apps
}

// Where an arrow goes. The apps stand in rows, and the lines come under them.
fn step(key: &str, nth: usize, apps: usize, all: usize, across: usize) -> usize {
    if all == 0 {
        return 0;
    }
    let last_row = apps.saturating_sub(1) / across * across;
    match key {
        "left" if nth < apps => (nth + all - 1) % all,
        "right" if nth < apps => (nth + 1) % all,
        "up" if nth < apps && nth < across => {
            // Round to the end: the last line, or the same place in the last row.
            if all > apps { all - 1 } else { (last_row + nth).min(apps - 1) }
        }
        "up" if nth < apps => nth - across,
        "up" if nth == apps && apps > 0 => last_row,
        "up" => (nth + all - 1) % all,
        "down" if nth < apps && nth >= last_row => if all > apps { apps } else { nth - last_row },
        "down" if nth < apps => (nth + across).min(apps - 1),
        "down" => (nth + 1) % all,
        _ => nth,
    }
}

impl Desk {
    pub(super) fn show_apps(&mut self, on: bool, cx: &mut Context<Self>) {
        if on == self.apps.out.on {
            return;
        }
        if on {
            self.put_panels_away(cx);
            self.apps.asks_for = None;
            self.brain.look_for_apps();
            self.look_within(None, cx);
            self.read_app_pictures(cx);
        } else {
            self.stop_asking(cx);
        }
        self.apps.out.go(on);
        cx.notify();
    }

    pub fn choose_what_it_opens(&mut self, things: Vec<u32>, cx: &mut Context<Self>) {
        self.show_apps(true, cx);
        self.apps.asks_for = Some(things);
    }

    // With nothing typed yet.
    fn look_within(&mut self, within: Option<String>, cx: &mut Context<Self>) {
        self.apps.search.update(cx, |search, cx| {
            search.start_on("");
            cx.notify();
        });
        self.apps.typed.clear();
        self.apps.within = within;
        // On the choice that is on now.
        let now = self.apps_now().iter().position(|one| one.is_now).unwrap_or(0);
        self.pick_app(now);
        cx.notify();
    }

    fn pick_app(&mut self, nth: usize) {
        self.apps.nth = nth;
        self.apps.scroll.scroll_to_item(self.row_of(nth));
    }

    // Which child of what scrolls it is in: a row of apps, or a line.
    fn row_of(&self, nth: usize) -> usize {
        let apps = self.apps_now().iter().filter(|one| one.is_app).count();
        if nth < apps { nth / self.apps_across() } else { apps.div_ceil(self.apps_across()) + nth - apps }
    }

    fn apps_now(&self) -> Vec<One> {
        let state = &self.brain.state;
        let now = |id: &str| state.chosen.word(id).map(str::to_owned);
        let mut all = ones(&state.list, &self.apps.typed, self.apps.within.as_deref(), now);
        if self.apps.within.is_none() {
            all.extend(self.found_elsewhere(&self.apps.typed));
        }
        for one in &mut all {
            one.picture = self.picture_for(&one.what);
        }
        all
    }

    // A page of the notebook by its name, and an address on the web as it was typed. They aren't on the brain's list one by one.
    fn found_elsewhere(&self, typed: &str) -> Vec<One> {
        let one = |id: &str, with: String, name: String| One { what: Do::new(id).with(&with), name, is_app: false, is_now: false, leads_on: false, picture: None };
        let mut all: Vec<One> = Vec::new();
        if self.shows_screen(Screen::Notebook) {
            all.extend(self.pages_like(typed).into_iter().take(MOST_PAGES).map(|(id, name)| one(PAGE, id, name)));
        }
        let typed = typed.trim();
        let is_address = typed.contains("://") || typed.split('/').next().is_some_and(|site| site.contains('.') && !site.starts_with('.') && !site.ends_with('.'));
        if let Some(address) = address(typed).filter(|_| is_address) {
            all.push(one(WEB, address, typed.to_owned()));
        }
        all
    }

    // The file it brings, if it does.
    fn picture_for(&self, what: &Do) -> Option<PathBuf> {
        let with = what.with.as_deref()?;
        if what.id == "play" {
            return self.menu.game(with)?.icon.clone();
        }
        let thing = self.brain.state.list.iter().find(|thing| thing.id == what.id)?;
        thing.choices().iter().find(|choice| choice.id == with)?.picture.as_ref().map(PathBuf::from)
    }

    // Each one once, and away from the window. Until then it has its first letter, and one too small to make big keeps it.
    pub(super) fn read_app_pictures(&mut self, cx: &mut Context<Self>) {
        let of_apps = self.apps_now().into_iter().filter_map(|one| one.picture);
        let of_bar = self.brain.state.chosen.bar.iter().filter_map(|what| self.picture_for(what));
        let wanted: HashSet<PathBuf> = of_apps.chain(of_bar).filter(|path| !self.apps.reads.contains(path)).collect();
        for path in wanted {
            self.apps.reads.insert(path.clone());
            let studio = self.home.ready.studio.clone();
            cx.spawn(async move |desk, cx| {
                let from = path.clone();
                let read = cx.background_spawn(async move { studio.sign(&std::fs::read(from)?, READ) }).await;
                let _ = desk.update(cx, |desk, cx| {
                    match read {
                        Ok(picture) if picture.size(0).width.0 < SMALLEST => {}
                        Ok(picture) => _ = desk.apps.pictures.insert(path, picture),
                        Err(error) => eprintln!("an app's picture can't be read: {error:#}"),
                    }
                    cx.notify();
                });
            })
            .detach();
        }
    }

    // It has every key while it is out. What isn't taken here is typed in the search.
    pub(super) fn press_in_apps(&mut self, press: &KeyDownEvent, cx: &mut Context<Self>) {
        if let Some(what) = self.brain.does(&press.keystroke).cloned() {
            cx.stop_propagation();
            if !press.is_held {
                self.show_apps(false, cx);
                // Its own key only puts it away.
                if what.id != "apps" {
                    self.press_for(what, cx);
                }
            }
            return;
        }
        if press.keystroke.modifiers.modified() {
            return;
        }
        match press.keystroke.key.as_str() {
            key @ ("up" | "down") => self.step_in_apps(key, cx),
            "tab" => self.step_in_apps("down", cx),
            "enter" if press.is_held => {}
            "enter" => {
                if let Some(one) = self.apps_now().into_iter().nth(self.apps.nth) {
                    self.do_app(one, cx);
                }
            }
            _ => return,
        }
        cx.stop_propagation();
    }

    fn step_in_apps(&mut self, key: &str, cx: &mut Context<Self>) {
        let all = self.apps_now();
        let apps = all.iter().filter(|one| one.is_app).count();
        self.pick_app(step(key, self.apps.nth, apps, all.len(), self.apps_across()));
        cx.notify();
    }

    // Along the apps it is a step. In a line, and in what was typed, it is the caret's.
    fn arrow_in_apps(&mut self, key: &str, cx: &mut Context<Self>) {
        if self.apps_now().get(self.apps.nth).is_some_and(|one| one.is_app) {
            cx.stop_propagation();
            self.step_in_apps(key, cx);
        }
    }

    fn do_app(&mut self, one: One, cx: &mut Context<Self>) {
        if one.leads_on {
            return self.look_within(Some(one.what.id), cx);
        }
        self.show_apps(false, cx);
        match self.apps.asks_for.take() {
            Some(things) => self.make_it_open(&things, Some(one.what), cx),
            None => self.go_or_do(one.what, cx),
        }
    }

    // Escape goes back out of a setting, takes back what was typed, and then puts it away.
    pub(super) fn let_go_of_apps(&mut self, cx: &mut Context<Self>) {
        if self.apps.within.is_some() || !self.apps.typed.is_empty() {
            self.look_within(None, cx);
        } else {
            self.show_apps(false, cx);
        }
    }

    // ---- drawing ----

    fn apps_across(&self) -> usize {
        (((self.space.0 - INSET * 2.0 - AIR * 2.0) / APP.0) as usize).clamp(2, ACROSS)
    }

    // As high as all the apps need, so it stays that high while a search leaves fewer.
    fn apps_at(&self) -> Rect {
        let (w, h) = self.space;
        let across = self.apps_across();
        let apps = ones(&self.brain.state.list, "", None, |_| None).len();
        let rows = apps.div_ceil(across).clamp(2, DOWN);
        let wide = across as f32 * APP.0 + AIR * 2.0 + border() * 2.0;
        let high = (HEAD + rows as f32 * APP.1 + AIR + border() * 2.0).min(h - UNDER_BAR - INSET * 2.0);
        // In the middle of the window, but never over the bar.
        Rect { x: (w - wide) / 2.0, y: ((h - high) / 2.0).max(UNDER_BAR + INSET), w: wide, h: high }
    }

    // It comes up from the bottom, where its mark in the bar is.
    pub(super) fn draw_apps(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let out = self.apps.out.now();
        if out == 0.0 {
            return None;
        }
        self.apps.spots.borrow_mut().clear();
        let at = self.apps_at();
        let at = Rect { y: at.y + (self.space.1 - at.y + SHADOW_REACHES) * (1.0 - out), ..at };
        let all = self.apps_now();
        let apps = all.iter().filter(|one| one.is_app).count();
        let across = self.apps_across();
        let rows = all[..apps].chunks(across).enumerate().map(|(row_nth, ones)| {
            let ones = ones.iter().enumerate().map(|(nth, one)| self.draw_app(row_nth * across + nth, one, cx)).collect::<Vec<_>>();
            row().items_start().h(px(APP.1)).flex_none().children(ones).into_any_element()
        });
        let mut inside: Vec<AnyElement> = rows.collect();
        inside.extend(all[apps..].iter().enumerate().map(|(nth, one)| self.draw_app_line(apps + nth, one, cx)));
        if all.is_empty() {
            inside.push(row().h(px(APP.1)).justify_center().child(words("Nothing here goes by that", 1.0)).into_any_element());
        }
        let list = column()
            .id("apps")
            .flex_1()
            .min_h_0()
            .px(px(AIR))
            .pb(px(AIR))
            .overflow_y_scroll()
            .track_scroll(&self.apps.scroll)
            .children(inside);
        let panel = at_rect(panel(), at)
            .occlude()
            .shadow(shadow())
            .text_color(colours().ink)
            .flex()
            .flex_col()
            .capture_action(cx.listener(|desk, _: &Left, _, cx| desk.arrow_in_apps("left", cx)))
            .capture_action(cx.listener(|desk, _: &Right, _, cx| desk.arrow_in_apps("right", cx)))
            .capture_action(cx.listener(|desk, _: &Backspace, _, cx| {
                if desk.apps.typed.is_empty() && desk.apps.within.is_some() {
                    cx.stop_propagation();
                    desk.look_within(None, cx);
                }
            }))
            // A press on what a right click brought isn't beside it.
            .on_mouse_down_out(cx.listener(|desk, _, _, cx| {
                if !desk.dock.is_asking() {
                    desk.show_apps(false, cx);
                }
            }))
            .child(self.draw_app_search(cx))
            .child(list);
        // A press beside it only puts it away.
        let beside = div().id("beside the apps").absolute().inset_0().when(self.apps.out.on, |beside| beside.occlude());
        Some(div().absolute().inset_0().child(beside).child(panel).into_any_element())
    }

    fn draw_app_search(&self, cx: &mut Context<Self>) -> Div {
        let within = self.apps.within.as_ref().and_then(|id| self.brain.state.list.iter().find(|thing| thing.id == *id)).map(|thing| thing.name.clone());
        let hint = if self.apps.asks_for.is_some() { "What does it open?" } else { "Search" };
        let line = field::line(&self.apps.search, Some(hint).filter(|_| within.is_none()), 1.12, colours().ink_soft, Some(colours().accent), cx);
        let out_of = within.map(|name| {
            row()
                .id("out of a setting")
                .h(px(30.0))
                .px(px(10.0))
                .gap(px(6.0))
                .flex_none()
                .rounded(corners(border() + 4.0))
                .bg(colours().on)
                .child(strong(name, 0.92))
                .child(icon("x", 0.8, colours().ink))
                .on_click(cx.listener(|desk, _, _, cx| desk.look_within(None, cx)))
        });
        row().h(px(HEAD)).flex_none().px(px(AIR + 10.0)).gap(px(12.0)).child(icon("search", 1.3, colours().ink)).children(out_of).child(line)
    }

    // A drawing in the theme's colours, a picture of its own, or its first letter.
    pub(super) fn draw_sign(&self, what: &Do, size: f32) -> Div {
        let sign = div().relative().size(px(size)).flex_none();
        if let Some(pieces) = drawing(&what.to_string()) {
            return sign.children(draw_pieces(pieces));
        }
        if let Some(picture) = self.picture_for(what).and_then(|path| self.apps.pictures.get(&path)) {
            return sign.child(img(picture.clone()).size_full().rounded(small_corners(size * 0.2)).object_fit(ObjectFit::Cover));
        }
        if [PAGE, WEB].contains(&what.id.as_str()) {
            let page = what.with.as_deref().filter(|_| what.id == PAGE).and_then(|id| self.page_name(id));
            let of_page = page.and_then(|(sign, _)| sign).map(|sign| emoji(sign, size / 20.0).into_any_element());
            let sign = of_page.unwrap_or_else(|| icon(if what.id == PAGE { "page" } else { "globe" }, size / 17.0, colours().ink).into_any_element());
            return sign_in_middle(size, sign);
        }
        let thing = self.brain.state.list.iter().find(|thing| thing.id == what.id);
        if thing.is_some_and(|thing| thing.sort == Sort::Added) {
            return sign.children(draw_pieces(a_box()));
        }
        let choice = thing.and_then(|thing| thing.choices().iter().find(|choice| Some(&choice.id) == what.with.as_ref()));
        let name = choice.map(|choice| &choice.name).or(thing.map(|thing| &thing.name));
        let first: String = name.map_or("", String::as_str).chars().take(1).collect();
        let letter = row().size_full().justify_center().rounded(small_corners(size * 0.2)).border_1().border_color(edge(false)).bg(colours().well);
        sign.child(letter.child(strong(first, size / 24.0)))
    }

    fn draw_app(&self, nth: usize, one: &One, cx: &mut Context<Self>) -> AnyElement {
        let is_picked = nth == self.apps.nth;
        let (does, takes, asks) = (one.clone(), one.what.clone(), one.what.clone());
        let name = words(one.name.clone(), 0.94).text_center().line_clamp(2).px(px(7.0)).py(px(2.0)).rounded(small_corners(5.0));
        column()
            .id(("app", nth))
            .relative()
            .w(px(APP.0))
            .h_full()
            .flex_none()
            .items_center()
            .pt(px(8.0))
            .gap(px(5.0))
            .cursor_pointer()
            .child(self.apps.mark(&one.what))
            .child(self.draw_sign(&one.what, PICTURE))
            // Only the name of the one that is picked lights up.
            .child(name.max_w(px(APP.0 - 6.0)).when(is_picked, |name| name.bg(colours().on)))
            .on_mouse_move(cx.listener(move |desk, _, _, cx| desk.mouse_on_app(nth, cx)))
            // It can be dragged into the bar at the bottom.
            .on_mouse_down(MouseButton::Left, cx.listener(move |desk, press: &MouseDownEvent, _, _| desk.take_for_dock(takes.clone(), inside(press.position))))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |desk, _, _, cx| {
                    let at = desk.apps.spots.borrow().get(&asks.to_string()).copied();
                    desk.ask_about(asks.clone(), at, cx);
                }),
            )
            .on_click(cx.listener(move |desk, _, _, cx| {
                if !desk.dock.was_dragged() {
                    desk.do_app(does.clone(), cx);
                }
            }))
            .into_any_element()
    }

    fn draw_app_line(&self, nth: usize, one: &One, cx: &mut Context<Self>) -> AnyElement {
        let does = one.clone();
        let key = self.brain.state.chosen.key_of(&one.what).map(Key::shown);
        let caps = key.map(|key| row().h(px(24.0)).px(px(8.0)).rounded(small_corners(5.0)).border_1().border_color(edge(false)).bg(colours().well).child(strong(key, 0.8)));
        row()
            .id(("app line", nth))
            .relative()
            .h(px(LINE))
            .w_full()
            .flex_none()
            .px(px(12.0))
            .gap(px(10.0))
            .rounded(corners(border() + 6.0))
            .cursor_pointer()
            .when(nth == self.apps.nth, |line| line.bg(colours().on))
            .child(self.apps.mark(&one.what))
            .children([PAGE, WEB].contains(&one.what.id.as_str()).then(|| self.draw_sign(&one.what, 20.0)))
            .child(one_line(words(one.name.clone(), 1.0)).flex_1())
            .children(caps)
            .when(one.is_now, |line| line.child(icon("tick", 1.0, colours().ink)))
            .on_mouse_move(cx.listener(move |desk, _, _, cx| desk.mouse_on_app(nth, cx)))
            .on_click(cx.listener(move |desk, _, _, cx| desk.do_app(does.clone(), cx)))
            .into_any_element()
    }

    // Without scrolling, or what is under the mouse would run away from it.
    fn mouse_on_app(&mut self, nth: usize, cx: &mut Context<Self>) {
        if self.apps.nth != nth {
            self.apps.nth = nth;
            cx.notify();
        }
    }

    // ---- for the self-check ----

    pub fn apps_are_out(&self) -> bool {
        self.apps.out.on && !self.apps.out.is_moving()
    }

    pub fn apps_are_away(&self) -> bool {
        !self.apps.out.on && !self.apps.out.is_moving()
    }

    // What is there to pick, as it is typed, and which one is.
    pub fn app_lines(&self) -> (Vec<String>, usize) {
        (self.apps_now().iter().map(|one| one.what.to_string()).collect(), self.apps.nth)
    }

    pub fn app_pictures_are_read(&self) -> bool {
        self.apps_now().iter().filter_map(|one| one.picture.as_ref()).all(|path| self.apps.pictures.contains_key(path))
    }

    // The middle of one, in the window.
    pub fn app_spot(&self, what: &str) -> Option<(f32, f32)> {
        self.apps.spots.borrow().get(what).map(|at| (at.x + at.w / 2.0 + RIM, at.y + at.h / 2.0 + RIM))
    }
}

#[cfg(test)]
mod tests {
    use bombers_shared::Choice;

    use super::*;

    fn thing(id: &str, sort: Sort, choices: &[&str]) -> Thing {
        Thing {
            id: id.into(),
            name: id.into(),
            words: String::new(),
            by: if sort == Sort::Setting { By::Bombers } else { By::Look },
            sort,
            takes: if choices.is_empty() { Takes::Nothing } else { Takes::One(choices.iter().map(|id| Choice::new(id, id, "")).collect()) },
            of: Vec::new(),
        }
    }

    fn list() -> Vec<Thing> {
        vec![
            thing("home", Sort::Action, &[]),
            thing("open", Sort::Part, &["notebook", "weather"]),
            thing("play", Sort::Game, &["pinball"]),
            thing("game", Sort::Action, &[]),
            thing("apps", Sort::Action, &[]),
            thing("theme", Sort::Setting, &["nord", "winter"]),
            thing("view", Sort::Setting, &["flat", "3d"]),
        ]
    }

    fn there(typed: &str, within: Option<&str>) -> Vec<String> {
        let now = |id: &str| (id == "view").then(|| "3d".to_owned());
        ones(&list(), typed, within, now).iter().map(|one| format!("{}{}", one.what, if one.is_now { " *" } else { "" })).collect()
    }

    #[test]
    fn with_nothing_typed_it_has_all_that_opens_and_nothing_else() {
        assert_eq!(there("", None), ["open notebook", "open weather", "game", "play pinball"]);
    }

    #[test]
    fn a_search_finds_apps_first_and_then_the_rest() {
        assert_eq!(there("w", None)[0], "open weather");
        assert!(there("w", None).contains(&"theme winter".to_owned()));
        assert_eq!(there("home", None)[0], "home");
        assert!(there("apps", None).is_empty());
    }

    #[test]
    fn a_setting_shows_its_choices_with_the_one_that_is_on() {
        let all = ones(&list(), "view", None, |_| None);
        assert!(all.iter().any(|one| one.what == Do::new("view") && one.leads_on));
        assert!(!ones(&list(), "theme", None, |_| None).iter().any(|one| one.leads_on));
        assert_eq!(there("", Some("view")), ["view flat", "view 3d *"]);
        assert_eq!(there("fl", Some("view")), ["view flat"]);
    }

    #[test]
    fn the_arrows_reach_every_one() {
        // Nine apps, seven across, and two lines.
        let go = |key: &str, nth: usize| step(key, nth, 9, 11, 7);
        assert_eq!((go("right", 6), go("left", 0), go("down", 0), go("down", 5)), (7, 10, 7, 8));
        assert_eq!((go("down", 7), go("up", 9), go("down", 10), go("up", 2)), (9, 7, 0, 10));
        // No lines: up from the first row is the last one.
        assert_eq!((step("up", 3, 9, 9, 7), step("down", 8, 9, 9, 7)), (8, 1));
        // Only lines, and nothing at all.
        assert_eq!((step("up", 0, 0, 3, 7), step("down", 2, 0, 3, 7), step("down", 0, 0, 0, 7)), (2, 0, 0));
        for nth in 0..11 {
            for key in ["up", "down", "left", "right"] {
                assert!(go(key, nth) < 11);
            }
        }
    }
}
