// What a press or a key on the 2D Home opens: every widget its part, and any picture, sticker or words what they were given.
// Several things put together are one here.

use super::*;

const LIFT_TAKES: Duration = Duration::from_millis(160);
// Things less than this far apart up and down are in one line, for Tab.
const LINE: f32 = 90.0;

// Where the keys go from one thing: the nearest one that way. What lies beside the way counts as further off.
fn toward(key: &str, from: (f32, f32), all: &[(u32, (f32, f32))]) -> Option<u32> {
    let far = |(x, y): (f32, f32)| {
        let (dx, dy) = (x - from.0, y - from.1);
        let (along, beside) = match key {
            "left" => (-dx, dy),
            "right" => (dx, dy),
            "up" => (-dy, dx),
            _ => (dy, dx),
        };
        (along > 1.0).then(|| along + beside.abs() * 2.0)
    };
    all.iter().filter_map(|(id, at)| Some((*id, far(*at)?))).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(id, _)| id)
}

impl Desk {
    // The first of what it was put together with speaks for all of it.
    pub(super) fn leads(&self, id: u32) -> u32 {
        self.home.ready.board.with(id).first().copied().unwrap_or(id)
    }

    fn lift_a_little(&mut self, lead: Option<u32>, on: bool) {
        for id in lead.map(|lead| self.home.ready.board.with(lead)).unwrap_or_default() {
            self.home.lifted.entry(id).or_insert_with(|| Fade::still(false, LIFT_TAKES)).go(on);
        }
    }

    pub(super) fn lift_under_mouse(&mut self, id: u32, is_over: bool, cx: &mut Context<Self>) {
        let (lead, was) = (self.leads(id), self.home.under_mouse);
        if is_over == (was == Some(lead)) {
            return;
        }
        self.lift_a_little(was, false);
        self.home.under_mouse = is_over.then_some(lead);
        self.lift_a_little(self.home.under_mouse, true);
        if is_over {
            self.lift_with_keys(None);
        }
        cx.notify();
    }

    pub(in crate::desk) fn lift_with_keys(&mut self, to: Option<u32>) {
        if self.home.under_keys != self.home.under_mouse {
            self.lift_a_little(self.home.under_keys, false);
        }
        self.home.under_keys = to;
        self.lift_a_little(to, true);
    }

    // Everything there is to open, each once, as it is read: line by line.
    fn opening(&self) -> Vec<(u32, (f32, f32))> {
        let (board, page) = (&self.home.ready.board, self.page());
        let mut all: Vec<(u32, (f32, f32))> = Vec::new();
        for thing in &board.things {
            let is_one = match thing.what {
                What::Widget(_) => true,
                What::Picture(_) => thing.opens.is_some() && self.leads(thing.id) == thing.id,
                What::Icon(_) => false,
            };
            if is_one {
                let spot = thing.spot(page);
                all.push((thing.id, (spot.x, spot.y)));
            }
        }
        all.sort_by(|(_, a), (_, b)| ((a.1 / LINE) as i32).cmp(&((b.1 / LINE) as i32)).then(a.0.total_cmp(&b.0)));
        all
    }

    // The keys on Home while nothing is being arranged.
    pub(super) fn go_by_key(&mut self, key: &str, keys: Modifiers, cx: &mut Context<Self>) {
        if keys.control || keys.alt || keys.platform {
            return;
        }
        let all = self.opening();
        let is = self.home.under_keys.and_then(|id| all.iter().position(|(known, _)| *known == id));
        let to = match key {
            _ if all.is_empty() => return,
            "enter" | "space" => {
                if let Some(nth) = is {
                    self.open_thing(all[nth].0, cx);
                }
                return;
            }
            "tab" => {
                let step = if keys.shift { all.len() - 1 } else { 1 };
                Some(all[is.map_or(if keys.shift { all.len() - 1 } else { 0 }, |nth| (nth + step) % all.len())].0)
            }
            "left" | "right" | "up" | "down" => match is {
                Some(nth) => toward(key, all[nth].1, &all).or(Some(all[nth].0)),
                None => Some(all[0].0),
            },
            _ => return,
        };
        self.lift_with_keys(to);
        cx.notify();
    }

    // The same as a press on it.
    pub(super) fn open_thing(&mut self, id: u32, cx: &mut Context<Self>) {
        let Some(thing) = self.home.ready.board.thing(id).cloned() else { return };
        self.lift_with_keys(None);
        match (&thing.what, thing.opens) {
            (What::Widget(widget), _) => {
                let spot = thing.what.spot(thing.at, self.page());
                let from = self.from_home(Rect { x: spot.x - spot.w / 2.0, y: spot.y - spot.h / 2.0, w: spot.w, h: spot.h });
                if widget.screen == Screen::Notebook && self.shows_screen(widget.screen) {
                    self.open_pin(id, from, cx);
                } else {
                    self.open(widget.screen, Some(from), cx);
                }
            }
            (_, Some(does)) => self.go_or_do(does, cx),
            _ => {}
        }
    }

    // ---- several as one ----

    pub(super) fn put_picked_together(&mut self, on: bool, cx: &mut Context<Self>) {
        let ids = self.home.picked.clone();
        if on && ids.len() < 2 {
            return;
        }
        self.change(cx, |board, _| if on { board.put_together(&ids) } else { board.take_apart(&ids) });
    }

    // For the tools: put together or taken apart, and what a press on it opens. One press more chooses something else, and the
    // cross takes that away.
    pub(super) fn opens_keys(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let (board, picked) = (&self.home.ready.board, &self.home.picked);
        let mut keys: Vec<AnyElement> = Vec::new();
        if picked.len() > 1 {
            let is_one = board.is_one(picked);
            let key = tool(if is_one { "apart" } else { "together" });
            keys.push(key.on_click(cx.listener(move |desk, _, _, cx| desk.put_picked_together(!is_one, cx))).into_any_element());
        }
        // A widget opens its part, whatever it lies with.
        let pictures = picked.iter().filter_map(|id| board.thing(*id)).filter(|thing| matches!(thing.what, What::Picture(_)));
        let mut opens = pictures.map(|thing| &thing.opens);
        let Some(first) = opens.next() else { return keys };
        let same = first.as_ref().filter(|first| opens.all(|other| other.as_ref() == Some(first)));
        let (choosing, leaving) = (picked.clone(), picked.clone());
        let choose = bare_tool("opens").on_click(cx.listener(move |desk, _, _, cx| desk.choose_what_it_opens(choosing.clone(), cx)));
        keys.push(line().into_any_element());
        match same {
            None => keys.push(choose.child(icon("opens", 1.15, colours().ink)).into_any_element()),
            Some(does) => {
                keys.push(choose.bg(colours().on).child(self.draw_sign(does, 21.0)).into_any_element());
                keys.push(tool("x").on_click(cx.listener(move |desk, _, _, cx| desk.make_it_open(&leaving, None, cx))).into_any_element());
            }
        }
        keys.push(line().into_any_element());
        keys
    }

    // ---- for the self-check ----

    // What the keys are on, and how far what is under the mouse or the keys has come up.
    pub fn under_keys(&self) -> Option<u32> {
        self.home.under_keys
    }

    pub fn is_lifted(&self, id: u32) -> bool {
        self.home.lifted.get(&id).is_some_and(|lift| lift.on)
    }

    pub fn pick_things(&mut self, ids: Vec<u32>, cx: &mut Context<Self>) {
        self.pick(ids, cx);
    }

    pub fn opens_what(&self, id: u32) -> Option<Do> {
        self.home.ready.board.thing(id)?.opens.clone()
    }
}

// A line round something turned, in the accent.
pub(super) fn around_it(spot: Spot) -> AnyElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let at = |(x, y): (f32, f32)| bounds.origin + point(px(x), px(y));
            let out = |side: f32| 1.0 + 12.0 / side.max(1.0);
            let (w, h) = (out(spot.w), out(spot.h));
            let mut line = PathBuilder::stroke(px(2.5));
            line.move_to(at(spot.point(-w, -h)));
            for (x, y) in [(w, -h), (w, h), (-w, h)] {
                line.line_to(at(spot.point(x, y)));
            }
            line.close();
            if let Ok(line) = line.build() {
                window.paint_path(line, colours().accent);
            }
        },
    )
    .absolute()
    .inset_0()
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_arrow_goes_to_the_nearest_that_way() {
        let all = [(1, (100.0, 100.0)), (2, (400.0, 120.0)), (3, (250.0, 400.0)), (4, (900.0, 90.0))];
        assert_eq!(["right", "left", "down", "up"].map(|key| toward(key, all[0].1, &all)), [Some(2), None, Some(3), Some(4)]);
        assert_eq!(["right", "left", "up"].map(|key| toward(key, all[2].1, &all)), [Some(2), Some(1), Some(2)]);
    }
}
