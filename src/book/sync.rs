// What is on a page here, and what Bombers keeps of it. Whatever was done to a page is found by comparing the two, so typing, dragging and
// joining never have to say what they did. What changed there meanwhile, on another PC or in `tatl`, is put in without losing what is typed.

use std::collections::{HashMap, HashSet};

use bombers_shared::parts::{Block, BlockIs, Note, Order, Spot, Write};

#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    // Its name here. It stays the same when the piece is kept for the first time.
    pub key: u32,
    // Bombers' own name for it, once it is kept.
    pub id: Option<String>,
    pub is: BlockIs,
}

// Nothing is kept of a line with nothing on it.
pub fn is_kept(piece: &Piece) -> bool {
    !matches!(&piece.is, BlockIs::Text(text) if text.trim().is_empty())
}

pub struct Changes {
    pub writes: Vec<Write>,
    // Which write makes which piece.
    pub new: Vec<(usize, u32)>,
}

// Those that can stay where they are while the others move: the longest row of them that is in the same order as before.
fn stay(places: &[usize]) -> HashSet<usize> {
    let mut best: Vec<(usize, Option<usize>)> = Vec::new();
    for (nth, place) in places.iter().enumerate() {
        let before = (0..nth).filter(|before| places[*before] < *place).max_by_key(|before| best[*before].0);
        best.push((before.map_or(1, |before| best[before].0 + 1), before));
    }
    let mut at = (0..best.len()).max_by_key(|nth| best[*nth].0);
    let mut stay = HashSet::new();
    while let Some(nth) = at {
        stay.insert(places[nth]);
        at = best[nth].1;
    }
    stay
}

pub fn changes(page: &str, base: &[Block], now: &[Piece]) -> Changes {
    let mut changes = Changes { writes: Vec::new(), new: Vec::new() };
    let was: HashMap<&str, usize> = base.iter().enumerate().map(|(nth, block)| (block.id.as_str(), nth)).collect();
    let now: Vec<&Piece> = now.iter().filter(|piece| is_kept(piece)).collect();
    let place = |piece: &Piece| piece.id.as_deref().and_then(|id| was.get(id).copied());
    let there: HashSet<usize> = now.iter().filter_map(|piece| place(piece)).collect();
    let gone = base.iter().enumerate().filter(|(nth, _)| !there.contains(nth));
    changes.writes.extend(gone.map(|(_, block)| Write::Remove { id: block.id.clone() }));
    let stay = stay(&now.iter().filter_map(|piece| place(piece)).collect::<Vec<_>>());
    let mut before: Option<String> = None;
    for piece in now {
        let at = Spot { page: Some(page.into()), order: before.take().map_or(Order::First, Order::After) };
        let nth = changes.writes.len();
        before = Some(match (place(piece), &piece.id, &piece.is) {
            (Some(place), Some(id), is) => {
                if !stay.contains(&place) {
                    changes.writes.push(Write::Note(Note::Move { id: id.clone(), from: Some(page.into()), to: at }));
                }
                if let (BlockIs::Text(text), true) = (is, *is != base[place].is) {
                    changes.writes.push(Write::Note(Note::Say { block: id.clone(), text: text.clone() }));
                }
                id.clone()
            }
            (_, _, BlockIs::Text(text)) => {
                changes.writes.push(Write::Note(Note::Block { at, text: text.clone() }));
                changes.new.push((nth, piece.key));
                format!("#{nth}")
            }
            // Pages and details are made by themselves, so one that is gone there is gone.
            _ => continue,
        });
    }
    changes
}

// Both had the same page. Since then `now` was changed here and `new` is what Bombers has. What was done here counts, where both did something.
pub fn merge(base: &[Block], now: Vec<Piece>, new: &[Block], mut key: impl FnMut() -> u32) -> Vec<Piece> {
    let was: HashMap<&str, &BlockIs> = base.iter().map(|block| (block.id.as_str(), &block.is)).collect();
    let is: HashMap<&str, &BlockIs> = new.iter().map(|block| (block.id.as_str(), &block.is)).collect();
    let mut have: HashSet<String> = now.iter().filter_map(|piece| piece.id.clone()).collect();
    let is_moved = {
        let order = |ids: Vec<&str>| ids.into_iter().filter(|id| have.contains(*id) && was.contains_key(id) && is.contains_key(id)).map(String::from).collect::<Vec<_>>();
        order(now.iter().filter_map(|piece| piece.id.as_deref()).collect()) != order(base.iter().map(|block| block.id.as_str()).collect())
    };
    let mut all: Vec<Piece> = Vec::new();
    for mut piece in now {
        if let Some(id) = piece.id.clone() {
            let is_mine = was.get(id.as_str()).is_none_or(|was| **was != piece.is);
            match is.get(id.as_str()) {
                Some(new) if !is_mine => piece.is = (*new).clone(),
                Some(_) => {}
                // Taken away there, but typed in here: it is made again.
                None if is_mine && matches!(piece.is, BlockIs::Text(_)) => {
                    have.remove(&id);
                    piece.id = None;
                }
                None => continue,
            }
        }
        all.push(piece);
    }
    // In their order, with those that only are here behind what they stood behind.
    if !is_moved {
        let mut groups: Vec<(Option<String>, Vec<Piece>)> = vec![(None, Vec::new())];
        for piece in all {
            match &piece.id {
                Some(id) => groups.push((Some(id.clone()), vec![piece])),
                None => groups.last_mut().expect("the first is always there").1.push(piece),
            }
        }
        let place = |id: &Option<String>| id.as_ref().and_then(|id| new.iter().position(|block| block.id == *id));
        groups.sort_by_key(|(id, _)| place(id));
        all = groups.into_iter().flat_map(|(_, pieces)| pieces).collect();
    }
    // What was made there goes behind what it is behind there. What was taken away here stays away.
    let mut before: Option<&str> = None;
    for block in new {
        if !have.contains(&block.id) && !was.contains_key(block.id.as_str()) {
            let at = before.and_then(|before| all.iter().position(|piece| piece.id.as_deref() == Some(before))).map_or(0, |at| at + 1);
            all.insert(at, Piece { key: key(), id: Some(block.id.clone()), is: block.is.clone() });
        }
        if all.iter().any(|piece| piece.id.as_deref() == Some(&block.id)) {
            before = Some(&block.id);
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(text: &str) -> BlockIs {
        BlockIs::Text(text.into())
    }

    // `a:one` is kept as a, and `one` isn't yet.
    fn pieces(all: &[&str]) -> Vec<Piece> {
        let piece = |(nth, said): (usize, &&str)| {
            let (id, words) = said.split_once(':').map_or((None, *said), |(id, words)| (Some(id.to_owned()), words));
            Piece { key: nth as u32, id, is: text(words) }
        };
        all.iter().enumerate().map(piece).collect()
    }

    fn blocks(all: &[&str]) -> Vec<Block> {
        pieces(all).into_iter().map(|piece| Block { id: piece.id.unwrap(), is: piece.is }).collect()
    }

    // As Bombers does it.
    fn done(base: &[Block], writes: &[Write]) -> Vec<Block> {
        let (mut all, mut made) = (base.to_vec(), Vec::new());
        let own = |made: &Vec<Option<String>>, id: &str| id.strip_prefix('#').map_or(id.to_owned(), |nth| made[nth.parse::<usize>().unwrap()].clone().unwrap());
        for write in writes {
            let mut put = |all: &mut Vec<Block>, block: Block, order: &Order, made: &Vec<Option<String>>| {
                let at = match order {
                    Order::First => 0,
                    Order::After(id) => all.iter().position(|one| one.id == own(made, id)).unwrap() + 1,
                    _ => unreachable!(),
                };
                all.insert(at, block);
            };
            let new = match write {
                Write::Remove { id } => {
                    all.retain(|block| block.id != *id);
                    None
                }
                Write::Note(Note::Say { block, text: said }) => {
                    all.iter_mut().find(|one| one.id == *block).unwrap().is = text(said);
                    None
                }
                Write::Note(Note::Move { id, to, .. }) => {
                    let at = all.iter().position(|one| one.id == *id).unwrap();
                    let block = all.remove(at);
                    put(&mut all, block, &to.order, &made);
                    None
                }
                Write::Note(Note::Block { at, text: said }) => {
                    let id = format!("n{}", made.len());
                    put(&mut all, Block { id: id.clone(), is: text(said) }, &at.order, &made);
                    Some(id)
                }
                _ => unreachable!(),
            };
            made.push(new);
        }
        all
    }

    fn words(all: &[Block]) -> String {
        all.iter().map(|block| if let BlockIs::Text(text) = &block.is { text.as_str() } else { "-" }).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn bombers_ends_up_with_what_is_here() {
        let base = blocks(&["a:one", "b:two", "c:three", "d:four"]);
        for (now, many) in [
            (vec!["a:one", "b:two", "c:three", "d:four"], 0),
            (vec!["a:one", "b:zwei", "c:three", "d:four"], 1),
            // One goes down past all the others, and only that one moves.
            (vec!["b:two", "c:three", "d:four", "a:one"], 1),
            (vec!["d:four", "a:one", "b:two", "c:three"], 1),
            (vec!["a:one", "new", "newer", "c:three", "d:vier"], 4),
            (vec!["new", "d:four", "c:three", "b:two", "a:one", "last"], 5),
            // An empty line is only here, and one that got empty isn't there any more.
            (vec!["a:one", "", "b: ", "c:three", "d:four"], 1),
            (vec![], 4),
        ] {
            let now = pieces(&now);
            let changes = changes("page", &base, &now);
            let kept: Vec<Block> = now.iter().filter(|piece| is_kept(piece)).map(|piece| Block { id: String::new(), is: piece.is.clone() }).collect();
            let done = done(&base, &changes.writes);
            assert_eq!(words(&done), words(&kept));
            assert_eq!(changes.writes.len(), many, "{now:?}");
            // Whoever asked knows which one is which.
            for (nth, key) in changes.new {
                let one = done.iter().find(|block| block.id == format!("n{nth}")).unwrap();
                assert_eq!(one.is, now.iter().find(|piece| piece.key == key).unwrap().is);
            }
        }
    }

    #[test]
    fn what_changed_there_comes_in_and_what_is_typed_stays() {
        let base = blocks(&["a:one", "b:two", "c:three"]);
        let merged = |now: &[&str], new: &[&str]| {
            let mut key = 100;
            let all = merge(&base, pieces(now), &blocks(new), || {
                key += 1;
                key
            });
            all.iter().map(|piece| format!("{}:{}", piece.id.as_deref().unwrap_or(""), if let BlockIs::Text(text) = &piece.is { text } else { "" })).collect::<Vec<_>>().join(" ")
        };
        assert_eq!(merged(&["a:one", "b:two", "c:three"], &["c:three", "a:uno", "x:new"]), "c:three a:uno x:new");
        // Typed in here, taken away there.
        assert_eq!(merged(&["a:one", "b:zwei", "c:three"], &["a:one", "c:tres"]), "a:one :zwei c:tres");
        // Both changed the same: what is in the hand counts.
        assert_eq!(merged(&["a:eins", "", "b:two", "c:three"], &["a:uno", "b:dos", "c:three"]), "a:eins : b:dos c:three");
        // Moved here, more there.
        assert_eq!(merged(&["c:three", "a:one", "b:two"], &["a:one", "x:new", "b:two", "c:three"]), "c:three a:one x:new b:two");
        // Taken away here.
        assert_eq!(merged(&["a:one", "c:three"], &["a:one", "b:two", "c:drei"]), "a:one c:drei");
    }
}
