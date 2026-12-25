// Every page and the links between them. Where each dot goes is worked out once, away from the window, and then it settles there.

use std::collections::{HashMap, HashSet, VecDeque};
use std::f32::consts::TAU;
use std::time::{Duration, Instant};

use gpui::prelude::*;
use gpui::{Bounds, PathBuilder, Pixels, Rgba, Window, canvas, fill, point, px, size};

use super::shelf::Shelf;
use crate::look::{ease, mix};

pub const SETTLES: Duration = Duration::from_millis(600);
// Whether a dot has its name without the mouse on it.
const NAMED: f32 = 6.5;
const SMALLEST: f32 = 3.6;
const BIGGEST: f32 = 10.0;
// Of the folders. All the others, and the days, are soft.
pub const HUES: usize = 4;
// "Near" is this many links away.
const NEAR: usize = 2;

#[derive(Clone, Debug, PartialEq)]
pub struct Dot {
    pub id: String,
    pub name: String,
    // The nth of the folders, if it is one of the first.
    pub hue: Option<usize>,
    pub half: f32,
    pub at: (f32, f32),
    was: (f32, f32),
}

#[derive(Clone, Debug, Default)]
pub struct Graph {
    pub dots: Vec<Dot>,
    pub lines: Vec<(usize, usize)>,
    // The folders that have a hue, in turn.
    pub folders: Vec<String>,
    settles: Option<Instant>,
}

impl Dot {
    pub fn is_named(&self) -> bool {
        self.half >= NAMED
    }
}

// The folders with a hue: those with the most in them, in the order of the list.
fn folders(shelf: &Shelf) -> Vec<String> {
    let mut many: Vec<(String, usize)> = Vec::new();
    for line in &shelf.lines {
        match many.iter_mut().find(|(name, _)| *name == line.path[0]) {
            Some((_, many)) => *many += 1,
            None => many.push((line.path[0].clone(), 1)),
        }
    }
    let has_hue = |name: &str| !name.eq_ignore_ascii_case("days");
    let mut most: Vec<usize> = many.iter().filter(|(name, many)| *many > 1 && has_hue(name)).map(|(_, many)| *many).collect();
    most.sort_unstable_by(|a, b| b.cmp(a));
    let least = most.get(HUES - 1).copied().unwrap_or(2);
    many.into_iter().filter(|(name, many)| *many >= least && has_hue(name)).map(|(name, _)| name).take(HUES).collect()
}

impl Graph {
    // Near one page, or all of them.
    pub fn of(shelf: &Shelf, near: Option<&str>) -> Graph {
        let folders = folders(shelf);
        let mut nth: HashMap<&str, usize> = HashMap::new();
        let mut lines: Vec<(usize, usize)> = Vec::new();
        let mut all = Vec::new();
        for line in &shelf.lines {
            nth.entry(&line.id).or_insert_with(|| {
                all.push(line);
                all.len() - 1
            });
        }
        let mut seen = HashSet::new();
        for (from, line) in all.iter().enumerate() {
            for to in line.leads_to.iter().filter_map(|id| nth.get(id.as_str()).copied()) {
                if to != from && seen.insert((from.min(to), from.max(to))) {
                    lines.push((from, to));
                }
            }
        }
        let stays: Vec<usize> = match near.and_then(|id| nth.get(id).copied()) {
            Some(me) => around(me, all.len(), &lines, NEAR),
            None => (0..all.len()).collect(),
        };
        let place: HashMap<usize, usize> = stays.iter().enumerate().map(|(new, old)| (*old, new)).collect();
        let lines: Vec<(usize, usize)> = lines.into_iter().filter_map(|(a, b)| Some((*place.get(&a)?, *place.get(&b)?))).collect();
        let mut linked = vec![0_usize; stays.len()];
        for (a, b) in &lines {
            linked[*a] += 1;
            linked[*b] += 1;
        }
        let dots = stays.iter().enumerate().map(|(nth, old)| {
            let line = all[*old];
            Dot {
                id: line.id.clone(),
                name: Shelf::name(line),
                hue: folders.iter().position(|name| *name == line.path[0]),
                half: (SMALLEST + (linked[nth] as f32).sqrt() * 1.7).min(BIGGEST),
                at: (0.0, 0.0),
                was: (0.0, 0.0),
            }
        });
        let mut graph = Graph { dots: dots.collect(), lines, folders, settles: None };
        graph.lay();
        graph
    }

    // Dots push each other away, links pull, and a folder keeps its own together. The same pages always end up in the same places.
    fn lay(&mut self) {
        let many = self.dots.len();
        if many == 0 {
            return;
        }
        let room = (many as f32).sqrt() * 46.0;
        let groups = self.folders.len() + 1;
        let home = |hue: Option<usize>| {
            let turn = hue.unwrap_or(groups - 1) as f32 / groups as f32 * TAU;
            if groups == 1 { (0.0, 0.0) } else { (turn.cos() * room * 0.62, turn.sin() * room * 0.42) }
        };
        for (nth, dot) in self.dots.iter_mut().enumerate() {
            // Sunflower seeds: never two in one place, and nothing by chance.
            let (out, turn) = ((nth as f32 + 0.5).sqrt() * 14.0, nth as f32 * 2.399_963);
            let (x, y) = home(dot.hue);
            dot.at = (x + out * turn.cos(), y + out * turn.sin());
        }
        // With very many pages it is done a little less well instead of taking long.
        let rounds = (90_000_000 / (many * many)).clamp(40, 320);
        for round in 0..rounds {
            let heat = (1.0 - round as f32 / rounds as f32) * 14.0 + 0.4;
            let mut pushes = vec![(0.0_f32, 0.0_f32); many];
            for a in 0..many {
                for b in a + 1..many {
                    let (x, y) = (self.dots[a].at.0 - self.dots[b].at.0, self.dots[a].at.1 - self.dots[b].at.1);
                    let far = (x * x + y * y).max(1.0);
                    if far > 90_000.0 {
                        continue;
                    }
                    let push = 1500.0 / far;
                    pushes[a] = (pushes[a].0 + x * push, pushes[a].1 + y * push);
                    pushes[b] = (pushes[b].0 - x * push, pushes[b].1 - y * push);
                }
            }
            for (a, b) in &self.lines {
                let (x, y) = (self.dots[*b].at.0 - self.dots[*a].at.0, self.dots[*b].at.1 - self.dots[*a].at.1);
                let far = x.hypot(y).max(1.0);
                let pull = (far - 62.0) * 0.06 / far;
                pushes[*a] = (pushes[*a].0 + x * pull, pushes[*a].1 + y * pull);
                pushes[*b] = (pushes[*b].0 - x * pull, pushes[*b].1 - y * pull);
            }
            for (dot, push) in self.dots.iter_mut().zip(pushes) {
                let (x, y) = home(dot.hue);
                let push = (push.0 + (x - dot.at.0) * 0.035, push.1 + (y - dot.at.1) * 0.05);
                let long = push.0.hypot(push.1).max(0.001);
                let step = long.min(heat) / long;
                dot.at = (dot.at.0 + push.0 * step, dot.at.1 + push.1 * step);
            }
        }
    }

    // One page in the middle, and what is linked with it round it.
    pub fn round(shelf: &Shelf, me: &str, most: usize) -> Graph {
        let mut near = Graph::of(shelf, Some(me));
        let beside = near.beside(0);
        let keeps: Vec<usize> = std::iter::once(0).chain((1..near.dots.len()).filter(|nth| beside.contains(nth)).take(most)).collect();
        near.lines = (near.lines.iter()).filter_map(|(a, b)| Some((keeps.iter().position(|nth| nth == a)?, keeps.iter().position(|nth| nth == b)?))).collect();
        near.dots = keeps.iter().map(|nth| near.dots[*nth].clone()).collect();
        let many = near.dots.len() - 1;
        for (nth, dot) in near.dots.iter_mut().enumerate() {
            let turn = (nth as f32 - 0.5) / many.max(1) as f32 * TAU - TAU / 4.0;
            (dot.at, dot.half) = if nth == 0 { ((0.0, 0.0), 6.5) } else { ((turn.cos() * 74.0, turn.sin() * 48.0), 5.0) };
        }
        near
    }

    // It begins where the one before was, and new dots come out of the middle.
    pub fn instead_of(mut self, before: &Graph) -> Graph {
        let middle = before.now(0).unwrap_or_default();
        for dot in &mut self.dots {
            dot.was = before.dots.iter().position(|one| one.id == dot.id).and_then(|nth| before.now(nth)).unwrap_or(middle);
        }
        self.settles = Some(Instant::now());
        self
    }

    pub fn settles(&mut self) {
        self.dots.iter_mut().for_each(|dot| dot.was = (dot.at.0 * 0.2, dot.at.1 * 0.2));
        self.settles = Some(Instant::now());
    }

    fn along(&self) -> f32 {
        self.settles.map_or(1.0, |since| ease(since.elapsed().as_secs_f32() / SETTLES.as_secs_f32()))
    }

    pub fn is_moving(&self) -> bool {
        self.settles.is_some_and(|since| since.elapsed() < SETTLES)
    }

    pub fn now(&self, nth: usize) -> Option<(f32, f32)> {
        let (dot, along) = (self.dots.get(nth)?, self.along());
        Some((mix(dot.was.0, dot.at.0, along), mix(dot.was.1, dot.at.1, along)))
    }

    // How big it has to be drawn, and where its middle goes, to be seen as a whole.
    pub fn view(&self, wide: f32, high: f32, most: f32) -> View {
        let edge = |of: fn((f32, f32)) -> f32, pick: fn(f32, f32) -> f32, from: f32| self.dots.iter().map(|dot| of(dot.at)).fold(from, pick);
        let (left, right) = (edge(|at| at.0, f32::min, f32::MAX), edge(|at| at.0, f32::max, f32::MIN));
        let (top, bottom) = (edge(|at| at.1, f32::min, f32::MAX), edge(|at| at.1, f32::max, f32::MIN));
        if self.dots.is_empty() {
            return View { zoom: 1.0, x: wide / 2.0, y: high / 2.0 };
        }
        // Names stick out at the sides.
        let zoom = (wide / (right - left + 150.0)).min(high / (bottom - top + 80.0)).min(most);
        View { zoom, x: wide / 2.0 - (left + right) / 2.0 * zoom, y: high / 2.0 - (top + bottom) / 2.0 * zoom }
    }

    pub fn at(&self, view: View, at: (f32, f32)) -> Option<usize> {
        let far = |nth: &usize| {
            let (x, y) = view.on(self.now(*nth).unwrap_or_default());
            (x - at.0).hypot(y - at.1)
        };
        let near = (0..self.dots.len()).filter(|nth| far(nth) <= view.half(&self.dots[*nth]) + 5.0);
        near.min_by(|a, b| far(a).total_cmp(&far(b)))
    }

    pub fn beside(&self, nth: usize) -> HashSet<usize> {
        self.lines.iter().filter_map(|(a, b)| if *a == nth { Some(*b) } else if *b == nth { Some(*a) } else { None }).collect()
    }
}

// The one itself and what is at most that many links away, the nearest first.
fn around(me: usize, many: usize, lines: &[(usize, usize)], far: usize) -> Vec<usize> {
    let mut beside = vec![Vec::new(); many];
    for (a, b) in lines {
        beside[*a].push(*b);
        beside[*b].push(*a);
    }
    let (mut found, mut seen, mut open) = (vec![me], HashSet::from([me]), VecDeque::from([(me, 0)]));
    while let Some((at, away)) = open.pop_front() {
        for next in beside[at].iter().filter(|_| away < far) {
            if seen.insert(*next) {
                found.push(*next);
                open.push_back((*next, away + 1));
            }
        }
    }
    found
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct View {
    pub zoom: f32,
    pub x: f32,
    pub y: f32,
}

impl View {
    pub fn on(&self, (x, y): (f32, f32)) -> (f32, f32) {
        (x * self.zoom + self.x, y * self.zoom + self.y)
    }

    // A dot doesn't get as much bigger as the room between them.
    pub fn half(&self, dot: &Dot) -> f32 {
        dot.half * self.zoom.sqrt().clamp(0.7, 1.7)
    }

    // What is under the mouse stays there.
    pub fn zoomed(self, by: f32, at: (f32, f32)) -> View {
        let zoom = (self.zoom * by).clamp(0.15, 5.0);
        let by = zoom / self.zoom;
        View { zoom, x: at.0 - (at.0 - self.x) * by, y: at.1 - (at.1 - self.y) * by }
    }
}

pub struct Paint {
    pub view: View,
    // Drawn in mark, with its lines.
    pub me: Option<usize>,
    pub under: Option<usize>,
    pub hues: [Rgba; HUES],
    pub soft: Rgba,
    pub edge: Rgba,
    pub mark: Rgba,
}

// The dots and the lines. The names are words over it.
pub fn draw(graph: &Graph, paint: Paint) -> impl IntoElement + use<> {
    let Paint { view, me, under, hues, soft, edge, mark } = paint;
    let spots: Vec<(f32, f32)> = (0..graph.dots.len()).map(|nth| view.on(graph.now(nth).unwrap_or_default())).collect();
    let lit = me.map(|me| graph.beside(me)).unwrap_or_default();
    let dots: Vec<(f32, Rgba)> = graph
        .dots
        .iter()
        .enumerate()
        .map(|(nth, dot)| {
            let colour = if Some(nth) == me { mark } else { dot.hue.map_or(soft, |hue| hues[hue]) };
            let is_lit = Some(nth) == me || Some(nth) == under || lit.contains(&nth) || me.is_none();
            (view.half(dot) + if Some(nth) == under { 2.0 } else { 0.0 }, Rgba { a: colour.a * if is_lit { 1.0 } else { 0.78 }, ..colour })
        })
        .collect();
    let lines = graph.lines.clone();
    canvas(
        |_, _, _| {},
        move |at: Bounds<Pixels>, _, window: &mut Window, _| {
            let on = |(x, y): (f32, f32)| at.origin + point(px(x), px(y));
            let is_mine = |(a, b): &(usize, usize)| Some(*a) == me || Some(*b) == me;
            for mine in [false, true] {
                let mut path = PathBuilder::stroke(px(if mine { 1.6 } else { 1.0 }));
                let mut is_any = false;
                for (a, b) in lines.iter().filter(|line| is_mine(line) == mine) {
                    path.move_to(on(spots[*a]));
                    path.line_to(on(spots[*b]));
                    is_any = true;
                }
                if let Some(path) = is_any.then(|| path.build().ok()).flatten() {
                    window.paint_path(path, if mine { Rgba { a: mark.a * 0.7, ..mark } } else { edge });
                }
            }
            let mut round = |(x, y): (f32, f32), half: f32, colour: Rgba| {
                let place = Bounds::new(on((x - half, y - half)), size(px(half * 2.0), px(half * 2.0)));
                window.paint_quad(fill(place, colour).corner_radii(px(half)));
            };
            for (nth, (half, colour)) in dots.iter().enumerate() {
                if Some(nth) == me {
                    round(spots[nth], half * 1.9, Rgba { a: mark.a * 0.18, ..mark });
                }
                round(spots[nth], *half, *colour);
            }
        },
    )
    .absolute()
    .inset_0()
}

#[cfg(test)]
mod tests {
    use bombers_shared::parts::{PageLine, Pages};

    use super::*;

    fn shelf(pages: &[(&str, &[&str])]) -> Shelf {
        let line = |(path, leads): &(&str, &[&str])| PageLine {
            id: (*path).into(),
            path: path.split('/').map(String::from).collect(),
            icon: None,
            part: None,
            leads_to: leads.iter().map(|id| (*id).to_owned()).collect(),
        };
        Shelf::new(&Pages { pages: pages.iter().map(line).collect() })
    }

    #[test]
    fn dots_have_room_and_always_the_same_place() {
        let shelf = shelf(&[
            ("Home", &[]),
            ("Home/Garden", &["Home/Seeds", "People/Sam", "Nowhere"]),
            ("Home/Seeds", &["Home/Garden"]),
            ("People", &[]),
            ("People/Sam", &[]),
            ("Days", &[]),
            ("Days/2026-01-01", &["Home/Garden"]),
            ("Alone", &[]),
        ]);
        let graph = Graph::of(&shelf, None);
        assert_eq!(graph.folders, ["Home", "People"]);
        assert_eq!(graph.lines.len(), 3);
        for a in 0..graph.dots.len() {
            for b in 0..a {
                let (one, other) = (graph.dots[a].at, graph.dots[b].at);
                assert!((one.0 - other.0).hypot(one.1 - other.1) > 24.0, "{} {}", graph.dots[a].name, graph.dots[b].name);
            }
        }
        assert_eq!(graph.dots, Graph::of(&shelf, None).dots);
        // All of it is seen, and each dot is found where it is drawn.
        let view = graph.view(600.0, 400.0, 2.0);
        for (nth, dot) in graph.dots.iter().enumerate() {
            let (x, y) = view.on(dot.at);
            assert!((0.0..600.0).contains(&x) && (0.0..400.0).contains(&y));
            assert_eq!(graph.at(view, (x, y)), Some(nth));
        }
    }

    #[test]
    fn near_a_page_is_what_is_linked_with_it() {
        let shelf = shelf(&[("a", &["b"]), ("b", &["c"]), ("c", &["d"]), ("d", &["e"]), ("e", &[]), ("f", &[])]);
        let round = Graph::round(&shelf, "b", 6);
        assert_eq!((round.dots.len(), round.lines.len(), round.dots[0].at), (3, 2, (0.0, 0.0)));
        let near: Vec<String> = Graph::of(&shelf, Some("b")).dots.into_iter().map(|dot| dot.id).collect();
        assert_eq!(near, ["b", "a", "c", "d"]);
    }
}
