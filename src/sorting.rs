// Things in a row that are put in another order by dragging one. The others make room for it, and it slides into place.
// Down or across is the same: a place is where it begins, and how long it is.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{IntoElement, Styled, canvas};

use crate::look::{ease, mix};

const SLIDES: Duration = Duration::from_millis(200);
// The mouse has to go this far before it is a drag, so a press stays a press.
const DRAGS: f32 = 4.0;

pub fn carry<T>(all: &mut Vec<T>, from: usize, to: usize) {
    if from < all.len() && from != to {
        let one = all.remove(from);
        all.insert(to.min(all.len()), one);
    }
}

#[derive(Clone, Copy)]
struct Slide {
    from: f32,
    to: f32,
    since: Instant,
}

impl Slide {
    fn is(&self) -> f32 {
        mix(self.from, self.to, ease(self.since.elapsed().as_secs_f32() / SLIDES.as_secs_f32()))
    }

    fn is_moving(&self) -> bool {
        self.from != self.to && self.since.elapsed() < SLIDES
    }

    fn go(&mut self, to: f32) {
        if self.to != to {
            *self = Slide { from: self.is(), to, since: Instant::now() };
        }
    }
}

struct Held {
    nth: usize,
    // Where it was taken hold of, and where the mouse is.
    pressed: f32,
    at: f32,
    drags: bool,
}

pub struct Sorting {
    // As they were last drawn, without what moves them: where each begins, and how long it is.
    places: Rc<RefCell<Vec<(f32, f32)>>>,
    held: Option<Held>,
    slides: Vec<Slide>,
}

impl Default for Sorting {
    fn default() -> Sorting {
        Sorting { places: Rc::default(), held: None, slides: Vec::new() }
    }
}

impl Sorting {
    // Each one says where it is when it is drawn, through this.
    pub fn places(&self) -> Rc<RefCell<Vec<(f32, f32)>>> {
        self.places.clone()
    }

    pub fn put_place(places: &RefCell<Vec<(f32, f32)>>, nth: usize, place: (f32, f32)) {
        let mut places = places.borrow_mut();
        if places.len() <= nth {
            places.resize(nth + 1, (0.0, 0.0));
        }
        places[nth] = place;
    }

    // Before they are drawn: how many there are.
    pub fn has(&mut self, many: usize) {
        self.places.borrow_mut().truncate(many);
        self.slides.resize(many, Slide { from: 0.0, to: 0.0, since: Instant::now() });
        if self.held.as_ref().is_some_and(|held| held.nth >= many) {
            self.held = None;
        }
    }

    pub fn press(&mut self, nth: usize, at: f32) {
        self.held = Some(Held { nth, pressed: at, at, drags: false });
    }

    // Whether something changed.
    pub fn drag(&mut self, at: f32) -> bool {
        let Some(held) = &mut self.held else { return false };
        held.at = at;
        held.drags |= (at - held.pressed).abs() >= DRAGS;
        if !held.drags {
            return false;
        }
        let (from, to) = (held.nth, self.lands());
        let room = self.room(from);
        for (nth, slide) in self.slides.iter_mut().enumerate() {
            let makes_room = if nth == from { 0.0 } else if (from + 1..=to).contains(&nth) { -room } else if (to..from).contains(&nth) { room } else { 0.0 };
            slide.go(makes_room);
        }
        true
    }

    // How much the others have to move for it: itself, and the room between two.
    fn room(&self, nth: usize) -> f32 {
        let places = self.places.borrow();
        let Some((begins, long)) = places.get(nth).copied() else { return 0.0 };
        let gap = match (places.get(nth + 1), nth.checked_sub(1).and_then(|before| places.get(before))) {
            (Some(next), _) => next.0 - begins - long,
            (None, Some(before)) => begins - before.0 - before.1,
            _ => 0.0,
        };
        long + gap.max(0.0)
    }

    // Where the one in the hand would go now.
    fn lands(&self) -> usize {
        let Some(held) = &self.held else { return 0 };
        let places = self.places.borrow();
        let Some((begins, long)) = places.get(held.nth).copied() else { return held.nth };
        let moved = held.at - held.pressed;
        let (start, end) = (begins + moved, begins + long + moved);
        // It changes places with one once it is over the middle of it.
        let before = places[..held.nth].iter().filter(|(at, long)| start < at + long / 2.0).count();
        let after = places[held.nth + 1..].iter().filter(|(at, long)| end > at + long / 2.0).count();
        held.nth - before + after
    }

    // Which one is in the hand.
    pub fn held(&self) -> Option<usize> {
        self.held.as_ref().filter(|held| held.drags).map(|held| held.nth)
    }

    // How far from its place it is drawn.
    pub fn off(&self, nth: usize) -> f32 {
        match &self.held {
            Some(held) if held.drags && held.nth == nth => held.at - held.pressed,
            _ => self.slides.get(nth).map_or(0.0, Slide::is),
        }
    }

    // Let go: from where to where it went. Whoever has them puts them in that order at once, and here all of them slide
    // from where they were seen. None when it was only pressed, or is back where it was.
    pub fn drop(&mut self) -> Option<(usize, usize)> {
        let (from, to) = (self.held()?, self.lands());
        let places = self.places.borrow().clone();
        let mut seen: Vec<(usize, f32, f32)> = (0..places.len()).map(|nth| (nth, places[nth].0 + self.off(nth), places[nth].1)).collect();
        self.held = None;
        // Where each will be in the new order.
        let gap = |nth: usize| places.get(nth + 1).map_or(0.0, |next| next.0 - places[nth].0 - places[nth].1);
        let gaps: Vec<f32> = (0..places.len()).map(gap).collect();
        carry(&mut seen, from, to);
        let mut begins = places.first().map_or(0.0, |first| first.0);
        self.slides = seen
            .iter()
            .enumerate()
            .map(|(nth, (_, was, long))| {
                let slide = Slide { from: was - begins, to: 0.0, since: Instant::now() };
                self.places.borrow_mut()[nth] = (begins, *long);
                begins += long + gaps[nth];
                slide
            })
            .collect();
        (from != to).then_some((from, to))
    }

    // Everything goes back.
    pub fn let_go(&mut self) {
        if let Some(held) = self.held.take().filter(|held| held.drags)
            && let Some(slide) = self.slides.get_mut(held.nth)
        {
            *slide = Slide { from: held.at - held.pressed, to: 0.0, since: Instant::now() };
        }
        self.slides.iter_mut().for_each(|slide| slide.go(0.0));
    }

    pub fn is_moving(&self) -> bool {
        self.slides.iter().any(Slide::is_moving)
    }
}

// Lies in one of them and says where that is, without what moves it.
pub fn says_place(places: Rc<RefCell<Vec<(f32, f32)>>>, nth: usize, off: f32, is_across: bool) -> impl IntoElement {
    let says = canvas(
        move |at, _, _| {
            let (begins, long) = if is_across { (at.origin.x, at.size.width) } else { (at.origin.y, at.size.height) };
            Sorting::put_place(&places, nth, (f32::from(begins) - off, f32::from(long)));
        },
        |_, _, _, _| {},
    );
    says.absolute().inset_0()
}

#[cfg(test)]
mod tests {
    use super::*;

    // Four of them, the second twice as long, ten between two.
    fn four() -> Sorting {
        let mut sorting = Sorting::default();
        for (nth, place) in [(0.0, 20.0), (30.0, 40.0), (80.0, 20.0), (110.0, 20.0)].into_iter().enumerate() {
            Sorting::put_place(&sorting.places(), nth, place);
        }
        sorting.has(4);
        sorting
    }

    #[test]
    fn it_goes_where_it_is_dragged() {
        let mut sorting = four();
        sorting.press(0, 10.0);
        assert!(!sorting.drag(12.0), "a press isn't a drag");
        assert_eq!(sorting.drop(), None);
        sorting.press(0, 10.0);
        // Its end is over the middle of the second, not yet of the third.
        assert!(sorting.drag(45.0));
        assert_eq!((sorting.held(), sorting.off(0)), (Some(0), 35.0));
        assert_eq!(sorting.drop(), Some((0, 1)));
        // The long one is first now, and the gaps are where they were.
        assert_eq!(*sorting.places().borrow(), [(0.0, 40.0), (50.0, 20.0), (80.0, 20.0), (110.0, 20.0)]);
        // It is still seen where it was let go of.
        assert!((sorting.off(1) + 15.0).abs() < 2.0, "{}", sorting.off(1));
    }

    #[test]
    fn it_goes_up_too_and_can_go_back() {
        let mut sorting = four();
        sorting.press(3, 115.0);
        sorting.drag(-50.0);
        assert_eq!(sorting.drop(), Some((3, 0)));
        let mut sorting = four();
        sorting.press(2, 85.0);
        sorting.drag(300.0);
        sorting.let_go();
        assert_eq!((sorting.held(), sorting.drop()), (None, None));
        let mut all = vec![1, 2, 3, 4];
        carry(&mut all, 3, 0);
        carry(&mut all, 1, 9);
        assert_eq!(all, [4, 2, 3, 1]);
    }
}
