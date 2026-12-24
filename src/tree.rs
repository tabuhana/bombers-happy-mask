// Which panes are open and how they share the space.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn toward(self, to: Rect, along: f32) -> Rect {
        let mix = |a: f32, b: f32| a + (b - a) * along;
        Rect { x: mix(self.x, to.x), y: mix(self.y, to.y), w: mix(self.w, to.w), h: mix(self.h, to.h) }
    }

    pub fn grown(self, x: f32, y: f32) -> Rect {
        Rect { x: self.x - x, y: self.y - y, w: self.w + x * 2.0, h: self.h + y * 2.0 }
    }

    pub fn has(self, x: f32, y: f32) -> bool {
        (self.x..=self.x + self.w).contains(&x) && (self.y..=self.y + self.h).contains(&y)
    }

    pub fn shrunk(self, by: f32) -> Rect {
        let (w, h) = (self.w * by, self.h * by);
        Rect { x: self.x + (self.w - w) / 2.0, y: self.y + (self.h - h) / 2.0, w, h }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Along {
    Row,
    Column,
}

const MIN_W: f32 = 260.0;
const MIN_H: f32 = 180.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

// Where a carried pane would land.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Aim {
    Beside(u32, Side),
    Swap(u32),
}

// The line between two sides of a split. The pane right after it names it: no other line comes just before that pane.
#[derive(Clone, Copy, Debug)]
pub struct Line {
    pub after: u32,
    pub along: Along,
    pub at: Rect,
    gap: f32,
    from: f32,
    total: f32,
    least: (f32, f32),
}

impl Line {
    pub fn middle(&self) -> f32 {
        match self.along {
            Along::Row => self.at.x + self.gap / 2.0,
            Along::Column => self.at.y + self.gap / 2.0,
        }
    }

    // The share that puts the line's middle there, as far as the panes on both sides stay usable.
    pub fn share_at(&self, middle: f32) -> f32 {
        let (low, high) = (self.least.0 / self.total, 1.0 - self.least.1 / self.total);
        if low > high { 0.5 } else { ((middle - self.gap / 2.0 - self.from) / self.total).clamp(low, high) }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Tree {
    Pane(u32),
    Split { along: Along, share: f32, a: Box<Tree>, b: Box<Tree> },
}

impl Tree {
    pub fn place(&self, all: Rect, gap: f32) -> (Vec<(u32, Rect)>, Vec<Line>) {
        let (mut panes, mut lines) = (Vec::new(), Vec::new());
        self.walk(all, gap, &mut panes, &mut lines);
        (panes, lines)
    }

    fn walk(&self, r: Rect, gap: f32, panes: &mut Vec<(u32, Rect)>, lines: &mut Vec<Line>) {
        let (along, share, a, b) = match self {
            Tree::Pane(id) => return panes.push((*id, r)),
            Tree::Split { along, share, a, b } => (*along, *share, a, b),
        };
        let (from, total) = match along {
            Along::Row => (r.x, r.w - gap),
            Along::Column => (r.y, r.h - gap),
        };
        let first = total * share;
        let (one, between, two) = match along {
            Along::Row => (
                Rect { w: first, ..r },
                Rect { x: r.x + first, w: gap, ..r },
                Rect { x: r.x + first + gap, w: total - first, ..r },
            ),
            Along::Column => (
                Rect { h: first, ..r },
                Rect { y: r.y + first, h: gap, ..r },
                Rect { y: r.y + first + gap, h: total - first, ..r },
            ),
        };
        a.walk(one, gap, panes, lines);
        b.walk(two, gap, panes, lines);
        lines.push(Line { after: b.first(), along, at: between, gap, from, total, least: (a.least(along, gap), b.least(along, gap)) });
    }

    fn least(&self, way: Along, gap: f32) -> f32 {
        match self {
            Tree::Pane(_) if way == Along::Row => MIN_W,
            Tree::Pane(_) => MIN_H,
            Tree::Split { along, a, b, .. } if *along == way => a.least(way, gap) + gap + b.least(way, gap),
            Tree::Split { a, b, .. } => a.least(way, gap).max(b.least(way, gap)),
        }
    }

    pub fn set_share(&mut self, line: u32, to: f32) {
        if let Tree::Split { share, a, b, .. } = self {
            if b.first() == line {
                *share = to;
            } else {
                a.set_share(line, to);
                b.set_share(line, to);
            }
        }
    }

    pub fn split(&mut self, host: u32, side: Side, fresh: u32) {
        match self {
            Tree::Pane(id) if *id == host => {
                let (a, b) = if matches!(side, Side::Left | Side::Top) { (fresh, host) } else { (host, fresh) };
                *self = Tree::Split {
                    along: if matches!(side, Side::Left | Side::Right) { Along::Row } else { Along::Column },
                    share: 0.5,
                    a: Box::new(Tree::Pane(a)),
                    b: Box::new(Tree::Pane(b)),
                };
            }
            Tree::Pane(_) => {}
            Tree::Split { a, b, .. } => {
                a.split(host, side, fresh);
                b.split(host, side, fresh);
            }
        }
    }

    fn trade(&mut self, one: u32, two: u32) {
        match self {
            Tree::Pane(id) if *id == one => *id = two,
            Tree::Pane(id) if *id == two => *id = one,
            Tree::Pane(_) => {}
            Tree::Split { a, b, .. } => {
                a.trade(one, two);
                b.trade(one, two);
            }
        }
    }

    pub fn moved(&self, id: u32, aim: Aim) -> Tree {
        match aim {
            Aim::Swap(other) => {
                let mut tree = self.clone();
                tree.trade(id, other);
                tree
            }
            Aim::Beside(host, side) => {
                let mut tree = self.clone().without(id).0.unwrap_or_else(|| self.clone());
                tree.split(host, side, id);
                tree
            }
        }
    }

    // Where a pane carried to that point would land, and the part of the pane there to light up.
    pub fn aim(&self, all: Rect, gap: f32, carried: u32, x: f32, y: f32) -> Option<(Aim, Rect)> {
        let (host, r) = self.place(all, gap).0.into_iter().find(|(id, r)| *id != carried && r.has(x, y))?;
        let (across, down) = ((x - r.x) / r.w, (y - r.y) / r.h);
        let edges = [(Side::Left, across), (Side::Right, 1.0 - across), (Side::Top, down), (Side::Bottom, 1.0 - down)];
        let (side, near) = edges.into_iter().min_by(|a, b| a.1.total_cmp(&b.1))?;
        let beside = Aim::Beside(host, side);
        if near >= 0.3 || !self.moved(carried, beside).is_usable(all, gap) {
            return Some((Aim::Swap(host), r.grown(-6.0, -6.0)));
        }
        let (w, h) = ((r.w - gap) / 2.0, (r.h - gap) / 2.0);
        let part = match side {
            Side::Left => Rect { w, ..r },
            Side::Right => Rect { x: r.x + w + gap, w, ..r },
            Side::Top => Rect { h, ..r },
            Side::Bottom => Rect { y: r.y + h + gap, h, ..r },
        };
        Some((beside, part))
    }

    fn is_usable(&self, all: Rect, gap: f32) -> bool {
        self.place(all, gap).0.iter().all(|(_, r)| r.w >= MIN_W && r.h >= MIN_H)
    }

    // What is left without that pane, and the pane that takes its place as the one in use.
    pub fn without(self, gone: u32) -> (Option<Tree>, Option<u32>) {
        match self {
            Tree::Pane(id) if id == gone => (None, None),
            Tree::Pane(_) => (Some(self), None),
            Tree::Split { along, share, a, b } => {
                let (a, next) = a.without(gone);
                let Some(a) = a else {
                    let next = b.first();
                    return (Some(*b), Some(next));
                };
                if next.is_some() {
                    return (Some(Tree::Split { along, share, a: Box::new(a), b }), next);
                }
                match b.without(gone) {
                    (None, _) => {
                        let next = a.first();
                        (Some(a), Some(next))
                    }
                    (Some(b), next) => (Some(Tree::Split { along, share, a: Box::new(a), b: Box::new(b) }), next),
                }
            }
        }
    }

    fn first(&self) -> u32 {
        match self {
            Tree::Pane(id) => *id,
            Tree::Split { a, .. } => a.first(),
        }
    }
}

// The way a pane of this size splits: along its longer side, if both halves stay usable.
pub fn way_to_split(r: Rect, gap: f32) -> Option<Side> {
    if r.w >= r.h {
        ((r.w - gap) / 2.0 >= MIN_W).then_some(Side::Right)
    } else {
        ((r.h - gap) / 2.0 >= MIN_H).then_some(Side::Bottom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: Rect = Rect { x: 0.0, y: 0.0, w: 1000.0, h: 600.0 };

    fn placed(tree: &Tree) -> Vec<(u32, Rect)> {
        tree.place(ALL, 8.0).0
    }

    // 1 on the left, 2 over 3 on the right.
    fn three() -> Tree {
        let mut tree = Tree::Pane(1);
        tree.split(1, Side::Right, 2);
        tree.split(2, Side::Bottom, 3);
        tree
    }

    #[test]
    fn a_split_shares_the_space_with_a_gap() {
        let mut tree = Tree::Pane(1);
        tree.split(1, Side::Right, 2);
        let out = placed(&tree);
        assert_eq!(out[0], (1, Rect { w: 496.0, ..ALL }));
        assert_eq!(out[1], (2, Rect { x: 504.0, w: 496.0, ..ALL }));
    }

    #[test]
    fn a_line_follows_the_mouse_and_stops_where_a_pane_gets_too_small() {
        let mut tree = three();
        let line = *tree.place(ALL, 8.0).1.iter().find(|line| line.after == 2).unwrap();
        assert_eq!((line.along, line.middle()), (Along::Row, 500.0));
        tree.set_share(2, line.share_at(600.0));
        assert_eq!(placed(&tree)[0].1.w, 596.0);
        assert_eq!(placed(&tree)[2].1.h, 296.0);
        tree.set_share(2, line.share_at(-50.0));
        assert_eq!(placed(&tree)[0].1.w, MIN_W);
        tree.set_share(2, line.share_at(5000.0));
        assert_eq!(placed(&tree)[1].1.w, MIN_W);
    }

    #[test]
    fn a_carried_pane_lands_beside_or_trades_places() {
        let tree = three();
        assert_eq!(tree.aim(ALL, 8.0, 3, 250.0, 10.0).unwrap().0, Aim::Beside(1, Side::Top));
        assert_eq!(tree.aim(ALL, 8.0, 3, 250.0, 300.0).unwrap().0, Aim::Swap(1));
        assert_eq!(tree.aim(ALL, 8.0, 3, 750.0, 450.0), None);
        let beside = placed(&tree.moved(3, Aim::Beside(1, Side::Top)));
        assert_eq!(beside.iter().map(|(id, _)| *id).collect::<Vec<_>>(), [3, 1, 2]);
        let traded = placed(&tree.moved(3, Aim::Swap(1)));
        assert_eq!(traded[0], (3, Rect { w: 496.0, ..ALL }));
    }

    #[test]
    fn a_carried_pane_cannot_land_where_it_gets_too_small() {
        let tree = three().moved(3, Aim::Beside(1, Side::Bottom));
        // The right side is 496 wide, so a half of it is under the least width.
        assert_eq!(tree.aim(ALL, 8.0, 3, 510.0, 300.0).unwrap().0, Aim::Swap(2));
    }

    #[test]
    fn closing_gives_the_space_back_and_names_the_neighbour() {
        let mut tree = Tree::Pane(1);
        tree.split(1, Side::Right, 2);
        tree.split(2, Side::Bottom, 3);
        let (tree, next) = tree.without(3);
        assert_eq!(next, Some(2));
        let (tree, next) = tree.unwrap().without(1);
        assert_eq!(next, Some(2));
        assert_eq!(placed(tree.as_ref().unwrap()), vec![(2, ALL)]);
        assert_eq!(tree.unwrap().without(2), (None, None));
    }

    #[test]
    fn a_pane_too_small_to_halve_says_so() {
        assert_eq!(way_to_split(ALL, 8.0), Some(Side::Right));
        assert_eq!(way_to_split(Rect { w: 520.0, h: 300.0, ..ALL }, 8.0), None);
        assert_eq!(way_to_split(Rect { w: 300.0, h: 400.0, ..ALL }, 8.0), Some(Side::Bottom));
    }
}
