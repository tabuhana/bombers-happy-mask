// Apps that were added with Link, in a pane like any other. The page itself is a window of its own under GPUI's drawing (see
// `crate::added`) that is seen through a hole in the pane. Until it is there, and whenever something else is about to lie there,
// the pane is closed over it with the app's picture.

use bombers_shared::Do;
use gpui_renderer_d3d11::window_hole;

use super::*;
use crate::added::{self, Order as To, Said};

// What the list calls opening one.
pub(super) const START: &str = "start";
const BARES: Duration = Duration::from_millis(200);

enum State {
    // Link gets it ready, which takes a while for one with a server of its own.
    Starts,
    // Its page is on the way.
    Comes,
    Open,
    Broke(String),
}

pub(super) struct Added {
    pub(super) id: String,
    name: SharedString,
    // Its pane, which its window goes by too.
    pane: u32,
    state: State,
    // Nothing of ours lies over the page.
    bare: Fade,
    plays: bool,
    // As its window was told last.
    fit: Option<([i32; 4], (i32, i32))>,
    shown: bool,
    quiet: Option<bool>,
    // While Link still gets it ready. Without it, nobody waits for that any more.
    _starts: Option<Task<()>>,
}

impl Drop for Added {
    fn drop(&mut self) {
        play::order(Order::Added(self.pane, To::Close));
    }
}

impl Added {
    pub(super) fn name(&self) -> SharedString {
        self.name.clone()
    }

    pub(super) fn is_moving(&self) -> bool {
        self.bare.is_moving()
    }
}

impl Desk {
    fn name_of_added(&self, id: &str) -> Option<String> {
        let start = self.brain.state.list.iter().find(|thing| thing.id == START)?;
        start.choices().iter().find(|choice| choice.id == id).map(|choice| choice.name.clone())
    }

    // Whether that was one of them.
    pub(super) fn opens_added(&mut self, what: &Do, cx: &mut Context<Self>) -> bool {
        let Some(id) = what.with.as_deref().filter(|_| what.id == START) else { return false };
        let Some(name) = self.name_of_added(id) else { return false };
        self.leave_menu(cx);
        self.back(false, cx);
        let there = self.panes.iter().find(|pane| pane.closed.is_none() && pane.app.as_ref().is_some_and(|app| app.id == id)).map(|pane| pane.id);
        if let Some(pane) = there {
            // One that stopped is opened again.
            if self.panes.iter().any(|one| one.id == pane && matches!(&one.app, Some(Added { state: State::Broke(_), .. }))) {
                self.put_added(pane, id.to_owned(), name, cx);
            }
            if self.expanded.is_some_and(|expanded| expanded != pane) {
                self.expanded = None;
            }
            self.use_pane(pane, cx);
        } else {
            self.expanded = None;
            let host = self.host();
            if self.tree.is_none() || host.is_some() {
                self.add(None, host, None, cx);
            }
            if let Some(pane) = self.in_use {
                self.put_added(pane, id.to_owned(), name, cx);
            }
        }
        self.arrange(false);
        self.look_at(View::Panes);
        cx.notify();
        true
    }

    fn put_added(&mut self, pane: u32, id: String, name: String, cx: &mut Context<Self>) {
        let asked = id.clone();
        let starts = cx.spawn(async move |desk, cx| {
            let held = cx.background_spawn(async move { added::hold(&asked) }).await;
            _ = desk.update(cx, |desk, cx| {
                let back = u32::from(desk.worn(None).sheet.top) >> 8;
                if let Some(app) = desk.added(pane) {
                    match held {
                        Ok(holding) => {
                            app.state = State::Comes;
                            play::order(Order::Added(pane, To::Open { holding: Box::new(holding), back, quiet: false }));
                        }
                        Err(why) => app.state = State::Broke(why.to_string()),
                    }
                }
                cx.notify();
            });
        });
        let Some(at) = self.pane(pane) else { return };
        // The one before goes first: it has the same number.
        at.app = None;
        (at.screen, at.terminal, at.filled, at.scroll) = (None, None, Instant::now(), ScrollHandle::new());
        at.app = Some(Added {
            id,
            name: name.into(),
            pane,
            state: State::Starts,
            bare: Fade::still(false, BARES),
            plays: false,
            fit: None,
            shown: false,
            quiet: None,
            _starts: Some(starts),
        });
    }

    fn added(&mut self, pane: u32) -> Option<&mut Added> {
        self.pane(pane)?.app.as_mut()
    }

    pub(super) fn hear_added(&mut self, pane: u32, news: added::News, cx: &mut Context<Self>) {
        match news {
            added::News::Key(nth) => {
                if let Some(what) = self.page_keys.get(nth).cloned() {
                    self.press_for(what, cx);
                }
            }
            added::News::Said(Said::Entered) => self.use_pane(pane, cx),
            added::News::Said(said) => {
                let Some(app) = self.added(pane) else { return };
                match said {
                    Said::Opened => app.state = State::Open,
                    Said::Plays(on) => {
                        app.plays = on;
                        self.say_sounds();
                    }
                    Said::Broke(why) => {
                        (app.state, app.plays, app.shown, app.fit) = (State::Broke(why), false, false, None);
                        play::order(Order::Added(pane, To::Close));
                        self.say_sounds();
                    }
                    Said::Entered => {}
                }
            }
        }
        cx.notify();
    }

    // Everywhere in the panes but where something of ours lies over them.
    fn pages_have_mouse(&self) -> bool {
        let is_covered = self.volume.out.on
            || self.flap.out.on
            || self.apps.out.on
            || self.keys.out.on
            || self.locks.out.on
            || self.locks.games.on
            || self.picker.round.out.on
            || self.walls.round.out.on
            || self.saver.has_window()
            || self.hand.is_some()
            || self.dock_is_on();
        self.is_in_panes() && !self.is_all_hidden() && self.brain.state.lock.shows_anything() && !is_covered
    }

    // Before each frame: where each page is, whether it can be seen, and what has the mouse and the keys.
    pub(super) fn keep_added(&mut self, scale: f32) {
        self.pages_scale = scale;
        let in_panes = self.is_in_panes();
        // Home comes over them, which fades like they do. What lies in a window of its own doesn't.
        let fades = self.view == View::Home && self.stage == Stage::Bombers && !self.in_3d() && !self.is_at_games() && self.view_since.elapsed() < VIEW_FADES;
        let is_seen = (in_panes || fades) && !self.table.on && !self.is_all_hidden();
        let (lock, brain) = (self.brain.state.lock.clone(), &self.brain);
        let rims = self.panes.iter().filter(|pane| pane.app.is_some()).map(|pane| (pane.id, wearing(self.worn(pane.screen), || border() + frame_rim()))).collect::<Vec<_>>();
        for (id, rim) in rims {
            let Some(pane) = self.panes.iter_mut().find(|pane| pane.id == id) else { continue };
            let (now, to) = (page_of(pane.drawn_at(), rim), page_of(pane.glide.to, rim));
            let is_tucked = pane.tucked.now() == 1.0;
            let Some(app) = &mut pane.app else { continue };
            let is_open = matches!(app.state, State::Open);
            app.bare.go(is_open && is_seen && !is_tucked && lock.shows(&app.id));
            if !matches!(app.state, State::Comes | State::Open) {
                continue;
            }
            let shown = app.bare.now() > 0.0 || app.bare.on || (matches!(app.state, State::Comes) && in_panes);
            let dots = |at: f32| (at + RIM) * scale;
            let at = [dots(now.x).floor(), dots(now.y).floor(), dots(now.x + now.w).ceil(), dots(now.y + now.h).ceil()].map(|side| side as i32);
            let long = |long: f32| ((long * scale).ceil() as i32 + 1).max(1);
            let fit = ([at[0], at[1], (at[2] - at[0]).max(1), (at[3] - at[1]).max(1)], (long(to.w), long(to.h)));
            if shown && app.fit != Some(fit) {
                app.fit = Some(fit);
                play::order(Order::Added(id, To::Fit { at: fit.0, page: fit.1 }));
            }
            if app.shown != shown {
                app.shown = shown;
                play::order(Order::Added(id, To::Show(shown)));
            }
            // How loud is up to its page alone, but not whether it can be heard.
            let quiet = brain.level(&sound_of(&app.id)).is_some_and(|level| level == 0.0);
            if app.quiet != Some(quiet) {
                app.quiet = Some(quiet);
                play::order(Order::Added(id, To::Quiet(quiet)));
            }
        }
        let has_mouse = self.pages_have_mouse();
        if self.pages_mouse != has_mouse {
            self.pages_mouse = has_mouse;
            play::order(Order::AddedMouse(has_mouse));
        }
        let to = self.panes.iter().find(|pane| Some(pane.id) == self.in_use && pane.closed.is_none());
        let to = to.filter(|pane| has_mouse && pane.app.as_ref().is_some_and(|app| app.bare.on)).map(|pane| pane.id);
        if self.pages_keys != to {
            self.pages_keys = to;
            play::order(Order::AddedKeys(to));
        }
    }

    // Before a web view that lies over them is seen, they are closed over.
    pub(super) fn pages_are_covered(&self) -> bool {
        self.panes.iter().all(|pane| pane.app.as_ref().is_none_or(|app| app.bare.now() == 0.0))
    }

    pub(super) fn sees_pages(&self) -> bool {
        self.panes.iter().any(|pane| pane.app.as_ref().is_some_and(|app| app.bare.now() > 0.0))
    }

    pub(super) fn sounds_of_added(&self) -> Vec<Sound> {
        let apps = self.panes.iter().filter(|pane| pane.closed.is_none()).filter_map(|pane| pane.app.as_ref());
        apps.filter(|app| app.plays)
            .map(|app| Sound {
                id: sound_of(&app.id),
                name: app.name.to_string(),
                kind: SoundKind::App,
                section: Some(app.id.clone()),
                is_playing: true,
                has_music: false,
                song: None,
                can: Vec::new(),
            })
            .collect()
    }

    // Which keys are Bombers' own in a page too: all that do something.
    pub(super) fn tell_page_keys(&mut self) {
        let keys = self.brain.state.chosen.keys.iter().filter_map(|(key, what)| Some((play::Key::read(&key.to_string())?, what.clone())));
        let (keys, does): (Vec<_>, Vec<_>) = keys.unzip();
        self.page_keys = does;
        play::order(Order::AddedOwnKeys(keys));
    }

    pub(super) fn draw_added(&self, app: &Added, h: f32, cx: &mut Context<Self>) -> AnyElement {
        if !self.brain.state.lock.shows(&app.id) {
            return self.draw_locked_section(&app.id, h, cx);
        }
        let bare = app.bare.now();
        let what = Do::new(START).with(&app.id);
        let cover = |under: Option<AnyElement>| {
            column()
                .absolute()
                .inset_0()
                .items_center()
                .justify_center()
                .gap(px(16.0))
                .px(px(24.0))
                .child(self.draw_sign(&what, 72.0))
                .children(under)
        };
        let face = match &app.state {
            State::Broke(why) => {
                let again = what.clone();
                let says = column()
                    .items_center()
                    .gap(px(14.0))
                    .max_w(px(460.0))
                    .child(words(why.clone(), 1.0).text_center())
                    .child(
                        row()
                            .id("open again")
                            .justify_center()
                            .h(px(KEY))
                            .px(px(16.0))
                            .rounded(small_corners(8.0))
                            .bg(sheet().tint)
                            .hover(|key| key.bg(sheet().tint_on))
                            .child(strong("Open it again", 0.95))
                            .on_click(cx.listener(move |desk, _, _, cx| _ = desk.opens_added(&again, cx))),
                    );
                cover(Some(says.into_any_element()))
            }
            // Its picture is enough: there is nothing to do but to wait.
            State::Starts | State::Comes => cover(None),
            State::Open => cover(None),
        };
        div()
            .relative()
            .w_full()
            .h(px(h))
            .child(face)
            .when(bare > 0.0, |page| page.child(div().absolute().inset_0().opacity(bare).bg(window_hole(f32::from(paper_corners(0.0))))))
            .into_any_element()
    }

    // ---- for the self-check ----

    // Whether its page is there and nothing lies over it.
    pub fn added_is_open(&self, id: &str) -> bool {
        self.panes.iter().filter_map(|pane| pane.app.as_ref()).any(|app| app.id == id && app.bare.now() == 1.0)
    }

    pub fn added_is_closed(&self, id: &str) -> bool {
        self.panes.iter().filter_map(|pane| pane.app.as_ref()).all(|app| app.id != id)
    }

    pub fn sees_added(&self) -> bool {
        self.sees_pages()
    }

    pub fn start_added(&mut self, id: &str, cx: &mut Context<Self>) {
        self.press_for(Do::new(START).with(id), cx);
    }

    pub fn close_added(&mut self, id: &str, cx: &mut Context<Self>) {
        let there = self.panes.iter().find(|pane| pane.app.as_ref().is_some_and(|app| app.id == id));
        if let Some(pane) = there.map(|pane| pane.id) {
            self.close(pane, cx);
        }
    }

    pub fn added_trouble(&self, id: &str) -> Option<&str> {
        let app = self.panes.iter().filter_map(|pane| pane.app.as_ref()).find(|app| app.id == id)?;
        match &app.state {
            State::Broke(why) => Some(why),
            _ => None,
        }
    }

    // Its window covers what is below the bar of its pane, and is no more than a dot off.
    pub fn added_lies_right(&self, id: &str) -> bool {
        let Some(pane) = self.panes.iter().find(|pane| pane.app.as_ref().is_some_and(|app| app.id == id)) else { return false };
        let page = page_of(pane.drawn_at(), wearing(self.worn(None), || border() + frame_rim()));
        let Some((([x, y, w, h], shown), scale)) = added::seat(pane.id).zip(Some(self.pages_scale)) else { return false };
        let near = |dots: i32, at: f32| (dots as f32 - at * scale).abs() <= 1.5;
        shown && near(x, page.x + RIM) && near(y, page.y + RIM) && near(x + w, page.x + RIM + page.w) && near(y + h, page.y + RIM + page.h)
    }

    // Where its window is, and whether it is shown.
    pub fn added_seat(&self, id: &str) -> Option<([i32; 4], bool)> {
        let app = self.panes.iter().filter_map(|pane| pane.app.as_ref()).find(|app| app.id == id)?;
        added::seat(app.pane)
    }
}

// Under this its level is remembered. Its id alone could be that of a game.
fn sound_of(id: &str) -> String {
    format!("added-{id}")
}

// The part of a pane below its bar.
fn page_of(pane: Rect, rim: f32) -> Rect {
    let bar = STRIP_AIR + STRIP;
    Rect { x: pane.x + rim, y: pane.y + rim + bar, w: (pane.w - rim * 2.0).max(1.0), h: (pane.h - rim * 2.0 - bar).max(1.0) }
}
