// The bar at the bottom, with what the user keeps there and what is open besides. It waits under the edge for the mouse, or for its
// key, and lies over whatever is there, so nothing makes room for it. What is kept and in which order, the brain remembers.

use std::collections::HashMap;

use bombers_shared::{Ask, OPEN};

use super::*;

// How quick a spring is, and how firm: under one it goes a little too far, and comes back.
const COMES: (f32, f32) = (30.0, 0.72);
const FOLLOWS: (f32, f32) = (21.0, 0.62);
const LEAVES: (f32, f32) = (30.0, 1.0);
// Closer than this it is there.
const THERE: f32 = 0.002;
const STAYS: Duration = Duration::from_millis(280);
const GROWS: Duration = Duration::from_millis(120);
const MAKES_ROOM: Duration = Duration::from_millis(180);
const ASKS: Duration = Duration::from_millis(140);
const GROWN: f32 = 0.15;
const ICON: f32 = 36.0;
const APART: f32 = 12.0;
const AIR: f32 = 8.0;
// Before what is only open there is a line.
const PARTS: f32 = 13.0;
// How far above the bar something can be let go and still land in it.
const REACHES: f32 = 46.0;
// Until the brain has said what is kept, as when an older copy is all there is.
const AT_FIRST: [&str; 4] = ["apps", "open notebook", "open terminal", "game"];

// It goes on from where it is and as fast as it was, so it can turn round halfway.
struct Spring {
    to: f32,
    from: f32,
    speed: f32,
    since: Instant,
    kind: (f32, f32),
}

impl Spring {
    fn away() -> Spring {
        Spring { to: 0.0, from: 0.0, speed: 0.0, since: Instant::now(), kind: LEAVES }
    }

    // Where it is after that long, and how fast it goes.
    fn after(&self, t: f32) -> (f32, f32) {
        let (quick, firm) = self.kind;
        let (off, calms) = (self.from - self.to, (-quick * firm * t).exp());
        let (at, speed) = if firm < 1.0 {
            let swings = quick * (1.0 - firm * firm).sqrt();
            let b = (self.speed + quick * firm * off) / swings;
            let (sin, cos) = (swings * t).sin_cos();
            (off * cos + b * sin, (b * swings - quick * firm * off) * cos - (off * swings + quick * firm * b) * sin)
        } else {
            let b = self.speed + quick * off;
            (off + b * t, b - quick * (off + b * t))
        };
        (self.to + at * calms, speed * calms)
    }

    fn is_moving(&self) -> bool {
        let (at, speed) = self.after(self.since.elapsed().as_secs_f32());
        (at - self.to).abs() > THERE || (speed / self.kind.0).abs() > THERE
    }

    fn now(&self) -> f32 {
        if self.is_moving() { self.after(self.since.elapsed().as_secs_f32()).0 } else { self.to }
    }

    fn go(&mut self, on: bool, kind: (f32, f32)) {
        let to = if on { 1.0 } else { 0.0 };
        if self.to != to {
            let (from, speed) = if self.is_moving() { self.after(self.since.elapsed().as_secs_f32()) } else { (self.to, 0.0) };
            *self = Spring { to, from, speed, since: Instant::now(), kind };
        }
    }
}

// Something that is dragged along the bar, or into it.
pub(super) struct Held {
    what: Do,
    pressed: (f32, f32),
    at: (f32, f32),
    is_lifted: bool,
}

// The right click: what it is about, and where that is when it isn't in the bar.
struct Asks {
    what: Do,
    at: Option<Rect>,
    out: Fade,
}

pub(super) struct Dock {
    out: Spring,
    // What is on it comes just behind it.
    follows: Spring,
    // From left to right, and how many of them are kept there.
    shown: Vec<Do>,
    kept: usize,
    // How far along each one is, and how wide all of it.
    places: HashMap<Do, Glide>,
    wide: Glide,
    grows: HashMap<Do, Fade>,
    asks: Option<Asks>,
    // The press that ends a drag isn't meant for what is under it.
    was_dragged: bool,
    is_near: bool,
    // By its key. It stays until the key, or until the mouse has been there and left.
    called: bool,
    lingers: Option<Task<()>>,
}

impl Default for Dock {
    fn default() -> Dock {
        Dock {
            out: Spring::away(),
            follows: Spring::away(),
            shown: Vec::new(),
            kept: 0,
            places: HashMap::new(),
            wide: Glide { takes: MAKES_ROOM, ..Glide::still(Rect::default()) },
            grows: HashMap::new(),
            asks: None,
            was_dragged: false,
            is_near: false,
            called: false,
            lingers: None,
        }
    }
}

impl Dock {
    pub(super) fn is_there(&self) -> bool {
        self.out.to > 0.0 || self.out.now() > 0.0
    }

    pub(super) fn is_moving(&self) -> bool {
        self.out.is_moving()
            || self.follows.is_moving()
            || self.wide.is_moving()
            || self.places.values().any(Glide::is_moving)
            || self.grows.values().any(Fade::is_moving)
            || self.asks.as_ref().is_some_and(|asks| asks.out.is_moving())
    }

    // For the words that would lie under it.
    pub(super) fn takes(&self) -> f32 {
        self.out.now().clamp(0.0, 1.0)
    }

    pub(super) fn was_dragged(&self) -> bool {
        self.was_dragged
    }

    pub(super) fn is_asking(&self) -> bool {
        self.asks.as_ref().is_some_and(|asks| asks.out.on)
    }
}

// How far from its left side each one begins, and how wide that makes the bar.
fn along(many: usize, kept: usize) -> (Vec<f32>, f32) {
    let parts = |nth: usize| if nth >= kept && kept > 0 { PARTS } else { 0.0 };
    let at = |nth: usize| AIR + (ICON + APART) * nth as f32 + parts(nth);
    let wide = match many.checked_sub(1) {
        Some(last) => at(last) + ICON + AIR,
        None => AIR * 2.0,
    };
    ((0..many).map(at).collect(), wide)
}

// What is kept but isn't on this PC now stays where it was between the others.
fn with_the_missing(before: &[Do], is_here: impl Fn(&Do) -> bool, now: Vec<Do>) -> Vec<Do> {
    let mut now = now.into_iter();
    let mut all: Vec<Do> = before.iter().filter_map(|one| if is_here(one) { now.next() } else { Some(one.clone()) }).collect();
    all.extend(now);
    all
}

impl Desk {
    // Over a game the bottom is the game's. While Home is arranged, its tools are where the bar would be.
    pub(super) fn has_dock(&self) -> bool {
        !self.is_at_games() && !matches!(self.stage, Stage::Leaving(_) | Stage::Game) && !(self.view == View::Home && self.is_arranging())
    }

    fn is_on_list(&self, what: &Do) -> bool {
        what.check(&self.brain.state.list).is_ok()
    }

    // What the user keeps in it, all of it that is on this PC.
    fn kept(&self) -> Vec<Do> {
        let state = &self.brain.state;
        if state.chosen.bar.is_empty() && !self.brain.is_here {
            return AT_FIRST.iter().filter_map(|line| Do::read(line)).collect();
        }
        state.chosen.bar.iter().filter(|what| self.is_on_list(what)).cloned().collect()
    }

    pub(super) fn is_kept_in_dock(&self, what: &Do) -> bool {
        self.kept().contains(what)
    }

    fn is_open(&self, what: &Do) -> bool {
        match what.id.as_str() {
            "game" => self.game_is_open,
            OPEN => {
                let screen = what.with.as_deref().and_then(Screen::of);
                screen.is_some() && self.panes.iter().any(|pane| pane.closed.is_none() && pane.screen == screen)
            }
            _ => false,
        }
    }

    // While something is carried over it, that has its place there already.
    fn dock_now(&self) -> (Vec<Do>, usize) {
        let mut all = self.kept();
        if let Some(Hand::Dock(held)) = &self.hand
            && held.is_lifted
        {
            all.retain(|what| *what != held.what);
            if let Some(nth) = self.lands_in_dock(held.at, all.len()) {
                all.insert(nth, held.what.clone());
            }
        }
        let kept = all.len();
        let panes = self.panes.iter().filter(|pane| pane.closed.is_none()).filter_map(|pane| pane.screen);
        let open = panes.map(|screen| Do::new(OPEN).with(screen.id())).chain(self.game_is_open.then(|| Do::new("game")));
        for what in open {
            let is_held = matches!(&self.hand, Some(Hand::Dock(held)) if held.is_lifted && held.what == what);
            if !all.contains(&what) && !is_held {
                all.push(what);
            }
        }
        (all, kept)
    }

    // Which place among those that many is under the mouse.
    fn lands_in_dock(&self, (x, y): (f32, f32), many: usize) -> Option<usize> {
        let at = self.dock_at();
        let is_over = y > at.y - REACHES && x > at.x - ICON && x < at.x + at.w + ICON;
        is_over.then(|| (((x - at.x - AIR + APART / 2.0) / (ICON + APART)) as usize).min(many))
    }

    pub(super) fn keep_dock(&mut self) {
        let is_here = self.has_dock();
        let (shown, kept) = self.dock_now();
        let is_held = matches!(&self.hand, Some(Hand::Dock(held)) if held.is_lifted);
        let dock = &mut self.dock;
        if !is_here || shown.is_empty() {
            (dock.is_near, dock.called, dock.lingers) = (false, false, None);
        }
        if !is_here && dock.asks.as_ref().is_some_and(|asks| asks.at.is_none()) {
            dock.asks = None;
        }
        let asks_here = dock.asks.as_ref().is_some_and(|asks| asks.at.is_none() && asks.out.on);
        let on = is_here && (dock.is_near || dock.called || is_held || asks_here);
        dock.out.go(on, if on { COMES } else { LEAVES });
        dock.follows.go(on, if on { FOLLOWS } else { LEAVES });
        if !on {
            dock.grows.values_mut().for_each(|grows| grows.go(false));
        }
        if dock.asks.as_ref().is_some_and(|asks| !asks.out.on && !asks.out.is_moving()) {
            dock.asks = None;
        }
        let (places, wide) = along(shown.len(), kept);
        // While nobody sees it, each is where it belongs at once.
        let is_seen = dock.out.now() > 0.0;
        let wide = Rect { w: wide, ..Rect::default() };
        if is_seen { dock.wide.go(wide) } else { dock.wide = Glide { takes: MAKES_ROOM, ..Glide::still(wide) } }
        dock.places.retain(|what, _| shown.contains(what));
        dock.grows.retain(|what, _| shown.contains(what));
        for (what, x) in shown.iter().zip(places) {
            let at = Rect { x, ..Rect::default() };
            match dock.places.get_mut(what) {
                Some(place) if is_seen => place.go(at),
                _ => _ = dock.places.insert(what.clone(), Glide { takes: MAKES_ROOM, ..Glide::still(at) }),
            }
        }
        (dock.shown, dock.kept) = (shown, kept);
    }

    pub(super) fn call_dock(&mut self, on: bool, cx: &mut Context<Self>) {
        (self.dock.called, self.dock.is_near, self.dock.lingers) = (on, false, None);
        self.stop_asking(cx);
        cx.notify();
    }

    pub(super) fn dock_is_called(&self) -> bool {
        self.dock.called
    }

    pub(super) fn dock_is_on(&self) -> bool {
        self.dock.out.to > 0.0
    }

    pub(super) fn mouse_near_dock(&mut self, (x, y): (f32, f32), cx: &mut Context<Self>) {
        let touches = y >= self.space.1 + RIM - TOUCH;
        if self.has_dock() && (touches || (self.dock_is_on() && self.dock_has((x, y)))) {
            self.dock.lingers = None;
            if !self.dock.is_near {
                self.dock.is_near = true;
                cx.notify();
            }
        } else {
            self.leave_dock(cx);
        }
    }

    pub(super) fn leave_dock(&mut self, cx: &mut Context<Self>) {
        if !self.dock.is_near || self.dock.lingers.is_some() {
            return;
        }
        self.dock.lingers = Some(cx.spawn(async move |desk, cx| {
            cx.background_executor().timer(STAYS).await;
            let _ = desk.update(cx, |desk, cx| {
                (desk.dock.is_near, desk.dock.called, desk.dock.lingers) = (false, false, None);
                cx.notify();
            });
        }));
    }

    // Inside the window's rim, once it is out.
    fn dock_at(&self) -> Rect {
        let (w, h) = (self.dock.wide.now().w, ICON + AIR * 2.0);
        Rect { x: (self.space.0 - w) / 2.0, y: self.space.1 - BAR_LIES - h, w, h }
    }

    // With the small player beside it, and what is between them.
    fn dock_has(&self, (x, y): (f32, f32)) -> bool {
        let dock = self.dock_at();
        let all = self.small_player_at(dock).map_or(dock, |player| Rect { w: player.x + player.w - dock.x, ..dock });
        all.has(x, y)
    }

    fn press_dock(&mut self, what: Do, cx: &mut Context<Self>) {
        if self.dock.was_dragged {
            return;
        }
        self.dock.called = false;
        self.stop_asking(cx);
        self.go_or_do(what, cx);
    }

    // What is open already is gone to. Anything else is done.
    pub(super) fn go_or_do(&mut self, what: Do, cx: &mut Context<Self>) {
        let there = what.with.as_deref().and_then(Screen::of).filter(|_| what.id == OPEN);
        let there = there.and_then(|screen| self.panes.iter().find(|pane| pane.closed.is_none() && pane.screen == Some(screen)));
        let Some(id) = there.map(|pane| pane.id) else { return self.press_for(what, cx) };
        self.leave_menu(cx);
        self.back(false, cx);
        if self.expanded.is_some_and(|expanded| expanded != id) {
            self.expanded = None;
            self.arrange(false);
        }
        self.use_pane(id, cx);
        self.look_at(View::Panes);
    }

    // ---- moving, keeping and removing ----

    // From the bar itself, or from the apps menu.
    pub(super) fn take_for_dock(&mut self, what: Do, at: (f32, f32)) {
        self.dock.was_dragged = false;
        self.hand = Some(Hand::Dock(Held { what, pressed: at, at, is_lifted: false }));
    }

    pub(super) fn drag_dock(&mut self, to: (f32, f32), cx: &mut Context<Self>) {
        let Some(Hand::Dock(held)) = &mut self.hand else { return };
        held.at = to;
        if !held.is_lifted && (to.0 - held.pressed.0).hypot(to.1 - held.pressed.1) >= LIFTS_AFTER {
            held.is_lifted = true;
            // Out of the menu's way, so the bar is there to be put into.
            self.stop_asking(cx);
            self.show_apps(false, cx);
        }
        cx.notify();
    }

    pub(super) fn drop_in_dock(&mut self, held: Held, lands: bool, cx: &mut Context<Self>) {
        cx.notify();
        if !held.is_lifted {
            return;
        }
        self.dock.was_dragged = true;
        // It stays until the mouse has left it.
        self.dock.is_near = true;
        self.leave_dock(cx);
        let mut kept = self.kept();
        kept.retain(|what| *what != held.what);
        if let Some(nth) = self.lands_in_dock(held.at, kept.len()).filter(|_| lands) {
            kept.insert(nth, held.what);
            let all = with_the_missing(&self.brain.state.chosen.bar, |what| self.is_on_list(what), kept);
            self.keep_bar_as(all, cx);
        }
    }

    // It is so at once. The brain says the same a moment later.
    fn keep_bar_as(&mut self, all: Vec<Do>, cx: &mut Context<Self>) {
        if self.brain.state.chosen.bar == all {
            return;
        }
        let bar = Some(all.clone());
        if self.brain.ask(|n| Ask::Bar { n, bar }) {
            self.brain.state.chosen.bar = all;
        } else {
            self.say("Bombers isn’t on, so the bar stays as it is");
        }
        cx.notify();
    }

    fn keep_in_dock(&mut self, what: &Do, on: bool, cx: &mut Context<Self>) {
        let mut all = self.brain.state.chosen.bar.clone();
        all.retain(|known| known != what);
        if on {
            all.push(what.clone());
        }
        self.keep_bar_as(all, cx);
    }

    // The right click. Somewhere else than in the bar, it says where.
    pub fn ask_about(&mut self, what: Do, at: Option<Rect>, cx: &mut Context<Self>) {
        let mut out = Fade::still(false, ASKS);
        out.go(true);
        self.dock.asks = Some(Asks { what, at, out });
        cx.notify();
    }

    pub(super) fn stop_asking(&mut self, cx: &mut Context<Self>) {
        if let Some(asks) = &mut self.dock.asks {
            asks.out.go(false);
            cx.notify();
        }
    }

    // ---- drawing ----

    pub(super) fn draw_dock(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (out, follows) = (self.dock.out.now(), self.dock.follows.now());
        if out == 0.0 && !self.dock.out.is_moving() && !self.dock.follows.is_moving() {
            return None;
        }
        let at = self.dock_at();
        // Its shadow goes too.
        let far = at.h + BAR_LIES + SHADOW_REACHES;
        let player = self.small_player_at(at).map(|player| Rect { y: player.y + far * (1.0 - out), ..player });
        let player = player.and_then(|at| self.draw_small_player(at, cx));
        let at = Rect { y: at.y + far * (1.0 - out), ..at };
        // What is on it stays inside it.
        let behind = ((out - follows) * far * 0.4).clamp(-AIR, AIR);
        let held = match &self.hand {
            Some(Hand::Dock(held)) if held.is_lifted => Some(&held.what),
            _ => None,
        };
        let icons = self.dock.shown.iter().filter(|what| held != Some(*what)).map(|what| {
            let size = ICON * (1.0 + GROWN * self.dock.grows.get(what).map_or(0.0, Fade::now));
            let along = self.dock.places.get(what).map_or(0.0, |place| place.now().x);
            // From the edge, and to both sides.
            let left = along - (size - ICON) / 2.0;
            let [hovers, takes, does, asks] = [what, what, what, what].map(Do::clone);
            div()
                .id(gpui::SharedString::from(format!("dock {what}")))
                .absolute()
                .left(px(left))
                .bottom(px(AIR - behind))
                .size(px(size))
                .cursor_pointer()
                .child(self.draw_sign(what, size))
                .when(self.is_open(what), |icon| {
                    icon.child(row().absolute().left_0().right_0().bottom(px(-6.0)).justify_center().child(dot(0.28, colours().accent)))
                })
                .on_hover(cx.listener(move |desk, is_over: &bool, _, cx| {
                    desk.dock.grows.entry(hovers.clone()).or_insert_with(|| Fade::still(false, GROWS)).go(*is_over);
                    cx.notify();
                }))
                .on_mouse_down(MouseButton::Left, cx.listener(move |desk, press: &MouseDownEvent, _, _| desk.take_for_dock(takes.clone(), inside(press.position))))
                .on_mouse_down(MouseButton::Right, cx.listener(move |desk, _, _, cx| desk.ask_about(asks.clone(), None, cx)))
                .on_click(cx.listener(move |desk, _, _, cx| desk.press_dock(does.clone(), cx)))
        });
        let icons: Vec<_> = icons.collect();
        let is_parted = self.dock.kept > 0 && self.dock.kept < self.dock.shown.len();
        let line = is_parted.then(|| {
            let after = AIR + (ICON + APART) * self.dock.kept as f32 - APART / 2.0 + PARTS / 2.0;
            div().absolute().left(px(after)).top(px(AIR + 5.0)).bottom(px(AIR + 5.0)).w(px(1.0)).bg(edge(false))
        });
        let ground = surface(false).absolute().inset_0().shadow(shadow());
        let dock = at_rect(div(), at).occlude().child(ground).children(line).children(icons);
        Some(div().absolute().inset_0().child(dock).children(player).into_any_element())
    }

    // Over everything else: what is carried, and the answer to a right click.
    pub(super) fn draw_over_dock(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if let Some(Hand::Dock(held)) = &self.hand
            && held.is_lifted
        {
            let size = ICON * (1.0 + GROWN);
            let at = Rect { x: held.at.0 - size / 2.0, y: held.at.1 - size / 2.0, w: size, h: size };
            return Some(at_rect(div(), at).child(self.draw_sign(&held.what, size)).into_any_element());
        }
        self.draw_asks(cx)
    }

    fn draw_asks(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        const WIDE: f32 = 186.0;
        const LINE: f32 = 34.0;
        let asks = self.dock.asks.as_ref()?;
        let what = &asks.what;
        let mut says: Vec<(&'static str, &'static str)> = Vec::new();
        says.push(if self.is_kept_in_dock(what) { ("Remove from the bar", "remove") } else { ("Keep in the bar", "keep") });
        if self.is_open(what) && what.id == OPEN {
            says.push(("Close", "close"));
        }
        if what.id == "apps" {
            says.push(("Put the bar back", "back"));
        }
        let high = LINE * says.len() as f32 + 8.0 + border() * 2.0;
        // On the bar's upper edge, over the icon. In the menu, right under what was pressed.
        let (middle, y) = match asks.at {
            Some(at) => (at.x + at.w / 2.0, (at.y + at.h * 0.62).min(self.space.1 - high - INSET)),
            None => {
                let dock = self.dock_at();
                (dock.x + self.dock.places.get(what)?.to.x + ICON / 2.0, dock.y - high - 6.0)
            }
        };
        let x = (middle - WIDE / 2.0).clamp(INSET, (self.space.0 - WIDE - INSET).max(INSET));
        let shows = asks.out.now();
        let at = Rect { x, y: y + 8.0 * (1.0 - shows), w: WIDE, h: high };
        let lines = says.into_iter().map(|(says, does)| {
            let what = what.clone();
            row()
                .id(does)
                .h(px(LINE))
                .px(px(10.0))
                .rounded(corners(border() + 4.0))
                .cursor_pointer()
                .hover(|line| line.bg(colours().on))
                .child(words(says, 0.98))
                .on_click(cx.listener(move |desk, _, _, cx| {
                    desk.stop_asking(cx);
                    match does {
                        "keep" => desk.keep_in_dock(&what, true, cx),
                        "remove" => desk.keep_in_dock(&what, false, cx),
                        "back" => _ = desk.brain.ask(|n| Ask::Bar { n, bar: None }),
                        _ => desk.close_all_of(&what, cx),
                    }
                }))
        });
        let lines: Vec<_> = lines.collect();
        let flag = at_rect(panel(), at).occlude().shadow(shadow()).opacity(shows).text_color(colours().ink).p(px(4.0)).children(lines);
        Some(flag.on_mouse_down_out(cx.listener(|desk, _, _, cx| desk.stop_asking(cx))).into_any_element())
    }

    fn close_all_of(&mut self, what: &Do, cx: &mut Context<Self>) {
        let screen = what.with.as_deref().and_then(Screen::of);
        let open: Vec<u32> = self.panes.iter().filter(|pane| pane.closed.is_none() && screen.is_some() && pane.screen == screen).map(|pane| pane.id).collect();
        for id in open {
            self.close(id, cx);
        }
    }

    // ---- for the self-check ----

    pub fn dock_is_out(&self) -> bool {
        self.dock_is_on() && !self.dock.out.is_moving()
    }

    pub fn dock_is_away(&self) -> bool {
        !self.dock_is_on() && !self.dock.out.is_moving()
    }

    // What is in it, and how many of them are kept.
    pub fn dock_lines(&self) -> (Vec<String>, usize) {
        (self.dock.shown.iter().map(Do::to_string).collect(), self.dock.kept)
    }

    // The middle of one of them, in the window.
    pub fn dock_spot(&self, nth: usize) -> (f32, f32) {
        let (at, places) = (self.dock_at(), along(self.dock.shown.len(), self.dock.kept).0);
        (at.x + RIM + places.get(nth).copied().unwrap_or(0.0) + ICON / 2.0, at.y + RIM + at.h / 2.0)
    }

    pub fn dock_asks(&self) -> bool {
        self.dock.is_asking()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_only_open_stands_behind_a_line() {
        let step = ICON + APART;
        assert_eq!(along(3, 3), (vec![AIR, AIR + step, AIR + step * 2.0], AIR * 2.0 + step * 2.0 + ICON));
        let (places, wide) = along(3, 2);
        assert_eq!((places[1], places[2]), (AIR + step, AIR + step * 2.0 + PARTS));
        assert_eq!(wide, along(3, 3).1 + PARTS);
        // Nothing kept: no line. Nothing at all: still a bar.
        assert_eq!((along(1, 0).0, along(0, 0).1), (vec![AIR], AIR * 2.0));
    }

    #[test]
    fn what_is_missing_keeps_its_place() {
        let all = |lines: &str| lines.split(',').map(|line| Do::read(line).unwrap()).collect::<Vec<_>>();
        let is_here = |what: &Do| what.id != "gone";
        assert_eq!(with_the_missing(&all("apps,gone,game"), is_here, all("game,apps")), all("game,gone,apps"));
        assert_eq!(with_the_missing(&all("apps,gone"), is_here, all("apps,game")), all("apps,gone,game"));
        assert_eq!(with_the_missing(&all("apps,gone,game"), is_here, all("game")), all("game,gone"));
    }

    fn way(from: f32, speed: f32, to: f32, kind: (f32, f32)) -> Vec<f32> {
        let spring = Spring { to, from, speed, since: Instant::now(), kind };
        (0..=60).map(|nth| spring.after(nth as f32 / 100.0).0).collect()
    }

    #[test]
    fn it_springs_out_a_little_too_far_and_stays() {
        let out = way(0.0, 0.0, 1.0, COMES);
        let most = out.iter().copied().fold(0.0, f32::max);
        assert!(out[0] == 0.0 && out[12] > 0.95 && (1.01..1.06).contains(&most), "{out:?}");
        assert!((out[60] - 1.0).abs() < THERE);
        assert!(way(1.0, 0.0, 0.0, LEAVES).iter().all(|at| (0.0..=1.0).contains(at)));
    }

    #[test]
    fn it_turns_round_without_a_jump() {
        let half = Spring { to: 1.0, from: 0.0, speed: 0.0, since: Instant::now(), kind: COMES }.after(0.05);
        let back = way(half.0, half.1, 0.0, LEAVES);
        // It still goes on a little before it comes back.
        assert!(back[0] == half.0 && back[1] > half.0 && back[60].abs() < THERE, "{half:?} {back:?}");
        assert!(back.windows(2).all(|pair| (pair[0] - pair[1]).abs() < 0.12));
    }
}
