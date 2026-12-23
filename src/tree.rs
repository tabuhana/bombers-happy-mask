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

pub const GAP: f32 = 8.0;
const MIN_W: f32 = 260.0;
const MIN_H: f32 = 180.0;

#[derive(Debug, PartialEq)]
pub enum Tree {
    Pane(u32),
    Split { along: Along, share: f32, a: Box<Tree>, b: Box<Tree> },
}

impl Tree {
    pub fn place(&self, r: Rect, out: &mut Vec<(u32, Rect)>) {
        match self {
            Tree::Pane(id) => out.push((*id, r)),
            Tree::Split { along: Along::Row, share, a, b } => {
                let first = (r.w - GAP) * share;
                a.place(Rect { w: first, ..r }, out);
                b.place(Rect { x: r.x + first + GAP, w: r.w - GAP - first, ..r }, out);
            }
            Tree::Split { along: Along::Column, share, a, b } => {
                let first = (r.h - GAP) * share;
                a.place(Rect { h: first, ..r }, out);
                b.place(Rect { y: r.y + first + GAP, h: r.h - GAP - first, ..r }, out);
            }
        }
    }

    pub fn split(&mut self, host: u32, along: Along, fresh: u32) -> bool {
        match self {
            Tree::Pane(id) if *id == host => {
                *self = Tree::Split {
                    along,
                    share: 0.5,
                    a: Box::new(Tree::Pane(host)),
                    b: Box::new(Tree::Pane(fresh)),
                };
                true
            }
            Tree::Pane(_) => false,
            Tree::Split { a, b, .. } => a.split(host, along, fresh) || b.split(host, along, fresh),
        }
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
pub fn way_to_split(r: Rect) -> Option<Along> {
    if r.w >= r.h {
        ((r.w - GAP) / 2.0 >= MIN_W).then_some(Along::Row)
    } else {
        ((r.h - GAP) / 2.0 >= MIN_H).then_some(Along::Column)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: Rect = Rect { x: 0.0, y: 0.0, w: 1000.0, h: 600.0 };

    fn placed(tree: &Tree) -> Vec<(u32, Rect)> {
        let mut out = Vec::new();
        tree.place(ALL, &mut out);
        out
    }

    #[test]
    fn a_split_shares_the_space_with_a_gap() {
        let mut tree = Tree::Pane(1);
        assert!(tree.split(1, Along::Row, 2));
        let out = placed(&tree);
        assert_eq!(out[0], (1, Rect { w: 496.0, ..ALL }));
        assert_eq!(out[1], (2, Rect { x: 504.0, w: 496.0, ..ALL }));
    }

    #[test]
    fn closing_gives_the_space_back_and_names_the_neighbour() {
        let mut tree = Tree::Pane(1);
        tree.split(1, Along::Row, 2);
        tree.split(2, Along::Column, 3);
        let (tree, next) = tree.without(3);
        assert_eq!(next, Some(2));
        let (tree, next) = tree.unwrap().without(1);
        assert_eq!(next, Some(2));
        assert_eq!(placed(tree.as_ref().unwrap()), vec![(2, ALL)]);
        assert_eq!(tree.unwrap().without(2), (None, None));
    }

    #[test]
    fn a_pane_too_small_to_halve_says_so() {
        assert_eq!(way_to_split(ALL), Some(Along::Row));
        assert_eq!(way_to_split(Rect { w: 520.0, h: 300.0, ..ALL }), None);
        assert_eq!(way_to_split(Rect { w: 300.0, h: 400.0, ..ALL }), Some(Along::Column));
    }
}
