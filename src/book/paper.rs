// One page that is open here: what is on it, what Bombers keeps of it, and what is on its way between the two.

use bombers_shared::parts::{Block, BlockIs, Page, Write};

use super::sync::{Piece, changes, is_kept, merge};

struct Waits {
    // What was on it when it was sent.
    now: Vec<Piece>,
    new: Vec<(usize, u32)>,
}

pub struct Paper {
    pub id: String,
    // As Bombers said it last. What is on it is in `pieces`.
    pub page: Page,
    pub pieces: Vec<Piece>,
    base: Vec<Block>,
    // Said while something was still on its way.
    came: Option<Page>,
    waits: Option<Waits>,
    made: u32,
    pub is_heard: bool,
}

impl Paper {
    pub fn new(id: &str) -> Paper {
        Paper { id: id.into(), page: Page::default(), pieces: Vec::new(), base: Vec::new(), came: None, waits: None, made: 0, is_heard: false }
    }

    pub fn fresh(&mut self, text: impl Into<String>) -> Piece {
        self.made += 1;
        Piece { key: self.made, id: None, is: BlockIs::Text(text.into()) }
    }

    pub fn hear(&mut self, page: Page) {
        // It says what it wrote before it says that it did.
        if self.waits.is_some() {
            self.came = Some(page);
        } else {
            self.take(page);
        }
    }

    fn take(&mut self, page: Page) {
        let mut made = self.made;
        self.pieces = merge(&self.base, std::mem::take(&mut self.pieces), &page.blocks, || {
            made += 1;
            made
        });
        self.made = made;
        self.base.clone_from(&page.blocks);
        (self.page, self.is_heard) = (page, true);
    }

    // What has to be sent now. One thing at a time, so what is new has its id before it is changed again.
    pub fn sends(&mut self) -> Option<Vec<Write>> {
        if self.waits.is_some() || !self.is_heard {
            return None;
        }
        let found = changes(&self.id, &self.base, &self.pieces);
        if found.writes.is_empty() {
            return None;
        }
        self.waits = Some(Waits { now: self.pieces.clone(), new: found.new });
        Some(found.writes)
    }

    // Kept, with the ids of what is new. Without them it couldn't be.
    pub fn wrote(&mut self, ids: Option<Vec<Option<String>>>) {
        let Some(waits) = self.waits.take() else { return };
        if let Some(ids) = ids {
            let id_of = |key: u32| waits.new.iter().find(|(_, new)| *new == key).and_then(|(nth, _)| ids.get(*nth)?.clone());
            for piece in &mut self.pieces {
                if let Some(id) = id_of(piece.key) {
                    piece.id = Some(id);
                }
            }
            let kept = waits.now.into_iter().filter(is_kept);
            self.base = kept.filter_map(|piece| Some(Block { id: id_of(piece.key).or(piece.id)?, is: piece.is })).collect();
        }
        if let Some(page) = self.came.take() {
            self.take(page);
        }
    }

    pub fn is_kept(&self) -> bool {
        self.waits.is_none() && (!self.is_heard || changes(&self.id, &self.base, &self.pieces).writes.is_empty())
    }

    pub fn at(&self, key: u32) -> Option<usize> {
        self.pieces.iter().position(|piece| piece.key == key)
    }

    pub fn piece(&self, key: u32) -> Option<&Piece> {
        self.pieces.iter().find(|piece| piece.key == key)
    }

    pub fn text(&self, key: u32) -> Option<&str> {
        match &self.piece(key)?.is {
            BlockIs::Text(text) => Some(text),
            _ => None,
        }
    }

    pub fn say(&mut self, key: u32, text: String) {
        if let Some(piece) = self.pieces.iter_mut().find(|piece| piece.key == key) {
            piece.is = BlockIs::Text(text);
        }
    }

    pub fn put(&mut self, at: usize, piece: Piece) {
        self.pieces.insert(at.min(self.pieces.len()), piece);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(blocks: &[(&str, &str)]) -> Page {
        let blocks = blocks.iter().map(|(id, text)| Block { id: (*id).into(), is: BlockIs::Text((*text).into()) }).collect();
        Page { id: "p".into(), blocks, ..Page::default() }
    }

    #[test]
    fn typing_goes_on_while_something_is_sent() {
        let mut paper = Paper::new("p");
        paper.hear(page(&[("a", "one")]));
        let new = paper.fresh("two");
        let key = new.key;
        paper.put(1, new);
        assert_eq!(paper.sends().unwrap().len(), 1);
        // More is typed in it before it is known.
        paper.say(key, "two and more".into());
        assert!(paper.sends().is_none() && !paper.is_kept());
        paper.hear(page(&[("a", "one"), ("b", "two")]));
        paper.wrote(Some(vec![Some("b".into())]));
        assert_eq!((paper.pieces.len(), paper.text(key)), (2, Some("two and more")));
        assert_eq!(paper.piece(key).unwrap().id.as_deref(), Some("b"));
        // And that is only a change of it, not another one.
        assert!(matches!(paper.sends().unwrap().as_slice(), [Write::Note(bombers_shared::parts::Note::Say { block, .. })] if block == "b"));
    }

    #[test]
    fn a_line_that_is_emptied_and_typed_in_again_is_one_line() {
        let mut paper = Paper::new("p");
        paper.hear(page(&[("a", "one")]));
        let key = paper.pieces[0].key;
        paper.say(key, String::new());
        paper.sends().unwrap();
        paper.hear(page(&[]));
        paper.wrote(Some(vec![None]));
        paper.say(key, "uno".into());
        assert_eq!(paper.sends().unwrap().len(), 1);
        paper.hear(page(&[("b", "uno")]));
        paper.wrote(Some(vec![Some("b".into())]));
        assert_eq!((paper.pieces.len(), paper.text(key), paper.is_kept()), (1, Some("uno"), true));
    }
}
