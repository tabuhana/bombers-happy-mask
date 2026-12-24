// The bar at the bottom, with what is opened most, and the weather of Home in 3D. It waits under the edge for the mouse, or for
// its key, and lies over whatever is there, so nothing makes room for it.

use bombers_shared::OPEN;
use gpui::{KeyDownEvent, svg};

use super::*;
use crate::theme::light;

// How quick a spring is, and how firm: under one it goes a little too far, and comes back.
const COMES: (f32, f32) = (30.0, 0.72);
const FOLLOWS: (f32, f32) = (21.0, 0.62);
const LEAVES: (f32, f32) = (30.0, 1.0);
// Closer than this it is there.
const THERE: f32 = 0.002;
const STAYS: Duration = Duration::from_millis(280);
// The brain has no word for the bar yet. Until it has, this key is ours.
const KEY: &str = "m";
const GROWS: Duration = Duration::from_millis(120);
const GROWN: f32 = 0.15;
const ICON: f32 = 36.0;
const APART: f32 = 12.0;
const AIR: f32 = 8.0;
const LINE: f32 = 25.0;
const WEATHER: f32 = 136.0;
// The items, then the weather and the wind.
const SPOTS: usize = 6;

#[derive(Clone, Copy, PartialEq)]
enum Item {
    Apps,
    Notebook,
    Terminal,
    Games,
}

const ITEMS: [Item; 4] = [Item::Apps, Item::Notebook, Item::Terminal, Item::Games];

impl Item {
    // From the back to the front. Every piece has one of the theme's own colours.
    fn drawing(self) -> Vec<(&'static str, Rgba)> {
        let (colours, hues) = (colours(), sheet());
        let (pale, dark) = if light(colours.ink) > light(colours.plate) { (colours.ink, colours.plate) } else { (colours.plate, colours.ink) };
        match self {
            Item::Apps => vec![("dock-apps", pale), ("dock-apps-one", colours.accent)],
            Item::Notebook => {
                vec![("dock-book", hues.red), ("dock-book-page", pale), ("dock-book-lines", dark), ("dock-book-rings", hues.yellow)]
            }
            Item::Terminal => {
                vec![("dock-shell-frame", colours.ink_soft), ("dock-shell", dark), ("dock-shell-sign", hues.green), ("dock-shell-line", pale)]
            }
            Item::Games => vec![("dock-pad", hues.magenta), ("dock-pad-cross", pale), ("dock-pad-one", hues.yellow), ("dock-pad-two", hues.red)],
        }
    }
}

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

pub(super) struct Dock {
    out: Spring,
    // What is on it comes just behind it.
    follows: Spring,
    grows: [Fade; SPOTS],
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
            grows: [(); SPOTS].map(|_| Fade::still(false, GROWS)),
            is_near: false,
            called: false,
            lingers: None,
        }
    }
}

impl Dock {
    pub(super) fn is_moving(&self) -> bool {
        self.out.is_moving() || self.follows.is_moving() || self.grows.iter().any(Fade::is_moving)
    }

    // For the words that would lie under it.
    pub(super) fn takes(&self) -> f32 {
        self.out.now().clamp(0.0, 1.0)
    }
}

impl Desk {
    // Over a game the bottom is the game's. While Home is arranged, its tools are where the bar would be.
    fn has_dock(&self) -> bool {
        !matches!(self.stage, Stage::Leaving(_) | Stage::Game) && !(self.view == View::Home && self.is_arranging())
    }

    pub(super) fn keep_dock(&mut self) {
        let is_here = self.has_dock();
        let dock = &mut self.dock;
        if !is_here {
            (dock.is_near, dock.called, dock.lingers) = (false, false, None);
        }
        let on = dock.is_near || dock.called;
        dock.out.go(on, if on { COMES } else { LEAVES });
        dock.follows.go(on, if on { FOLLOWS } else { LEAVES });
        if !on {
            dock.grows.iter_mut().for_each(|grows| grows.go(false));
        }
    }

    pub(super) fn is_dock_key(press: &KeyDownEvent) -> bool {
        let keys = press.keystroke.modifiers;
        keys.alt && !keys.control && !keys.shift && !keys.platform && press.keystroke.key == KEY
    }

    pub(super) fn call_dock(&mut self, on: bool, cx: &mut Context<Self>) {
        (self.dock.called, self.dock.is_near, self.dock.lingers) = (on, false, None);
        cx.notify();
    }

    pub(super) fn dock_is_called(&self) -> bool {
        self.dock.called
    }

    fn dock_is_on(&self) -> bool {
        self.dock.is_near || self.dock.called
    }

    pub(super) fn mouse_near_dock(&mut self, (x, y): (f32, f32), cx: &mut Context<Self>) {
        let touches = y >= self.space.1 + RIM - TOUCH;
        if self.has_dock() && (touches || (self.dock_is_on() && self.dock_at().has(x, y))) {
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
        let many = ITEMS.len() as f32;
        let sky = if self.in_3d() { LINE + WEATHER + 4.0 + ICON } else { 0.0 };
        let (w, h) = (ICON * many + APART * (many - 1.0) + AIR * 2.0 + sky, ICON + AIR * 2.0);
        Rect { x: (self.space.0 - w) / 2.0, y: self.space.1 - BAR_LIES - h, w, h }
    }

    // How far from its left side that one begins.
    fn along_dock(nth: usize) -> f32 {
        let items = AIR + (ICON + APART) * nth.min(ITEMS.len()) as f32;
        match nth.checked_sub(ITEMS.len()) {
            None => items,
            Some(0) => items - APART + LINE,
            Some(_) => items - APART + LINE + WEATHER + 4.0,
        }
    }

    fn press_dock(&mut self, item: Item, cx: &mut Context<Self>) {
        self.dock.called = false;
        match item {
            // What there is to open, in a pane. The apps menu takes its place.
            Item::Apps => self.go_to(None, cx),
            Item::Notebook => self.go_to(Some(Screen::Notebook), cx),
            Item::Terminal => self.go_to(Some(Screen::Terminal), cx),
            Item::Games => self.press_for(Do::new("game"), cx),
        }
    }

    // The pane that has it already, or else a new one.
    fn go_to(&mut self, screen: Option<Screen>, cx: &mut Context<Self>) {
        let there = self.panes.iter().find(|pane| pane.closed.is_none() && pane.screen == screen).map(|pane| pane.id);
        let Some(id) = there else {
            let what = Do::new(OPEN);
            return self.press_for(if let Some(screen) = screen { what.with(screen.id()) } else { what }, cx);
        };
        if self.expanded.is_some_and(|expanded| expanded != id) {
            self.expanded = None;
            self.arrange(false);
        }
        self.use_pane(id, cx);
        self.look_at(View::Panes);
    }

    fn is_open(&self, item: Item) -> bool {
        let screen = match item {
            Item::Apps => return false,
            Item::Notebook => Screen::Notebook,
            Item::Terminal => Screen::Terminal,
            Item::Games => return self.game_is_open,
        };
        self.panes.iter().any(|pane| pane.closed.is_none() && pane.screen == Some(screen))
    }

    pub(super) fn draw_dock(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (out, follows) = (self.dock.out.now(), self.dock.follows.now());
        if out == 0.0 && !self.dock.is_moving() {
            return None;
        }
        let at = self.dock_at();
        // Its shadow goes too.
        let far = at.h + BAR_LIES + SHADOW_REACHES;
        let at = Rect { y: at.y + far * (1.0 - out), ..at };
        // What is on it stays inside it.
        let behind = ((out - follows) * far * 0.4).clamp(-AIR, AIR);
        let icons = ITEMS.into_iter().enumerate().map(|(nth, item)| {
            let size = ICON * (1.0 + GROWN * self.dock.grows[nth].now());
            // From the edge, and to both sides.
            let left = Self::along_dock(nth) - (size - ICON) / 2.0;
            let pieces = item.drawing().into_iter().map(|(name, colour)| svg().path(name).absolute().inset_0().size_full().text_color(colour));
            div()
                .id(("dock", nth))
                .absolute()
                .left(px(left))
                .bottom(px(AIR - behind))
                .size(px(size))
                .cursor_pointer()
                .children(pieces)
                .when(self.is_open(item), |icon| {
                    icon.child(row().absolute().left_0().right_0().bottom(px(-6.0)).justify_center().child(dot(0.28, colours().accent)))
                })
                .on_hover(cx.listener(move |desk, is_over: &bool, _, cx| {
                    desk.dock.grows[nth].go(*is_over);
                    cx.notify();
                }))
                .on_click(cx.listener(move |desk, _, _, cx| desk.press_dock(item, cx)))
        });
        let icons: Vec<_> = icons.collect();
        let dock = at_rect(div(), at).occlude().child(surface(false).absolute().inset_0().shadow(shadow())).children(icons);
        let dock = if self.in_3d() { dock.children(self.draw_sky_keys(behind, cx)) } else { dock };
        Some(dock.into_any_element())
    }

    // The weather there is now, where a press goes to the next, and the wind, which goes with any of them.
    fn draw_sky_keys(&self, behind: f32, cx: &mut Context<Self>) -> [AnyElement; 3] {
        let key = |nth: usize, w: f32, is_on: bool| {
            row()
                .id(("dock", nth))
                .absolute()
                .left(px(Self::along_dock(nth)))
                .bottom(px(AIR - behind))
                .w(px(w))
                .h(px(ICON))
                .justify_center()
                .gap(em(0.5))
                .rounded(corners(AIR))
                .cursor_pointer()
                .text_color(colours().ink)
                .when(is_on, |key| key.bg(colours().on))
                .hover(|key| key.bg(colours().on))
        };
        let (sign, name) = self.weather_says();
        let line = div()
            .absolute()
            .left(px(Self::along_dock(ITEMS.len()) - LINE / 2.0 - 0.5))
            .top(px(AIR + 6.0))
            .bottom(px(AIR + 6.0))
            .w(px(1.0))
            .bg(faint(colours().ink, 0.25));
        let weather = key(ITEMS.len(), WEATHER, false)
            .child(icon(sign, 1.3, colours().ink))
            .child(strong(name, 0.86))
            .on_click(cx.listener(|desk, _, _, cx| desk.next_weather(cx)));
        let wind = key(ITEMS.len() + 1, ICON, self.town.stands.wind)
            .child(icon("wind", 1.3, colours().ink))
            .on_click(cx.listener(|desk, _, _, cx| desk.change_town(cx, |stands| stands.wind = !stands.wind)));
        [line.into_any_element(), weather.into_any_element(), wind.into_any_element()]
    }

    // ---- for the self-check ----

    pub fn dock_is_out(&self) -> bool {
        self.dock_is_on() && !self.dock.out.is_moving()
    }

    pub fn dock_is_away(&self) -> bool {
        !self.dock_is_on() && !self.dock.out.is_moving()
    }

    // The middle of one of them, in the window.
    pub fn dock_spot(&self, nth: usize) -> (f32, f32) {
        let at = self.dock_at();
        let wide = if nth == ITEMS.len() { WEATHER } else { ICON };
        (at.x + RIM + Self::along_dock(nth) + wide / 2.0, at.y + RIM + at.h / 2.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
