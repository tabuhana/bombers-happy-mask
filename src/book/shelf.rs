// Every page there is, as the list at the side, the links and the graph need them.

use std::collections::{BTreeSet, HashMap};

use bombers_shared::parts::{PageLine, Pages};
use jiff::Zoned;
use jiff::civil::Date;

use crate::region::region;

#[derive(Default)]
pub struct Shelf {
    pub lines: Vec<PageLine>,
    by_id: HashMap<String, usize>,
}

pub struct Row<'a> {
    pub line: &'a PageLine,
    pub depth: usize,
    // More pages are in it, and whether those are shown.
    pub folds: Option<bool>,
}

fn same(name: &str) -> String {
    name.trim().to_lowercase()
}

// A day is written as Bombers keeps it, and read as anybody would say it.
pub fn shown(name: &str) -> String {
    match name.parse::<Date>() {
        Ok(day) if name.len() == 10 => says_day(day),
        _ => name.into(),
    }
}

pub fn says_day(day: Date) -> String {
    let this_year = Zoned::now().date().year() == day.year();
    let year = if this_year { String::new() } else { format!(" {}", day.year()) };
    format!("{}{year}", region().day_and_month(day, false))
}

// What a page can be called. These signs would end a link to it too soon.
pub fn page_name(typed: &str) -> String {
    let typed: String = typed
        .chars()
        .map(|letter| match letter {
            '[' => '(',
            ']' => ')',
            '|' => '/',
            '\n' => ' ',
            _ => letter,
        })
        .filter(|letter| *letter != '#')
        .collect();
    typed.trim().into()
}

impl Shelf {
    // Where the parts keep their things has a look of its own, and isn't one of the user's pages.
    pub fn new(pages: &Pages) -> Shelf {
        let lines: Vec<PageLine> = pages.pages.iter().filter(|line| line.part.is_none() && !line.path.is_empty()).cloned().collect();
        let mut by_id = HashMap::new();
        for (nth, line) in lines.iter().enumerate() {
            by_id.entry(line.id.clone()).or_insert(nth);
        }
        Shelf { lines, by_id }
    }

    pub fn page(&self, id: &str) -> Option<&PageLine> {
        self.by_id.get(id).map(|nth| &self.lines[*nth])
    }

    pub fn name(line: &PageLine) -> String {
        shown(line.path.last().map_or("", String::as_str))
    }

    // As a link says it: a name, or some names down to it, with or without a heading of it.
    pub fn find(&self, link: &str) -> Option<&PageLine> {
        let link = link.split('#').next().unwrap_or(link);
        let names: Vec<String> = link.split('/').map(same).collect();
        let fits = |line: &&PageLine| line.path.len() >= names.len() && line.path[line.path.len() - names.len()..].iter().map(|name| same(name)).eq(names.iter().cloned());
        let whole = same(link);
        self.lines.iter().find(fits).or_else(|| self.lines.iter().find(|line| line.path.last().is_some_and(|name| same(name) == whole)))
    }

    pub fn is_person(line: &PageLine) -> bool {
        line.path.len() > 1 && same(&line.path[0]) == "people"
    }

    // For the list: those whose pages above them are all unfolded.
    pub fn rows(&self, unfolded: &BTreeSet<String>) -> Vec<Row<'_>> {
        let mut rows = Vec::new();
        // Everything in this one is folded away.
        let mut folded: Option<&[String]> = None;
        for (nth, line) in self.lines.iter().enumerate() {
            if folded.is_some_and(|path| line.path.starts_with(path)) {
                continue;
            }
            let has_more = self.lines.get(nth + 1).is_some_and(|next| next.path.len() > line.path.len() && next.path.starts_with(&line.path));
            let is_open = unfolded.contains(&line.id);
            folded = (has_more && !is_open).then_some(line.path.as_slice());
            rows.push(Row { line, depth: line.path.len() - 1, folds: has_more.then_some(is_open) });
        }
        rows
    }

    // For something that is typed: the names that begin with it, then those with a word that does, then those that have it anywhere.
    pub fn named(&self, typed: &str, most: usize) -> Vec<&PageLine> {
        let typed = same(typed);
        let mut found: Vec<(u8, usize, &PageLine)> = Vec::new();
        for line in &self.lines {
            if found.iter().any(|(.., one)| one.id == line.id) {
                continue;
            }
            let name = same(&Shelf::name(line));
            let own = line.path.last().map(|name| same(name)).unwrap_or_default();
            if let Some(how) = fits(&name, &typed).or_else(|| fits(&own, &typed)) {
                found.push((how, name.len(), line));
            }
        }
        found.sort_by_key(|(how, long, _)| (*how, *long));
        found.into_iter().take(most).map(|(.., line)| line).collect()
    }

    // The name, or the first free one with a number behind it.
    pub fn free_name(&self, name: &str, above: &[String]) -> String {
        let is_there = |name: &str| self.lines.iter().any(|line| line.path.len() == above.len() + 1 && line.path.starts_with(above) && same(&line.path[above.len()]) == same(name));
        if !is_there(name) {
            return name.into();
        }
        (2..).map(|nth| format!("{name} {nth}")).find(|name| !is_there(name)).unwrap_or_default()
    }
}

// How well what is typed fits, the lower the better.
pub fn fits(name: &str, typed: &str) -> Option<u8> {
    if name.starts_with(typed) {
        return Some(0);
    }
    if name.split(|letter: char| !letter.is_alphanumeric()).any(|word| word.starts_with(typed)) {
        return Some(1);
    }
    if name.contains(typed) {
        return Some(2);
    }
    let mut letters = name.chars();
    typed.chars().all(|wanted| letters.any(|letter| letter == wanted)).then_some(3)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shelf(paths: &[&str]) -> Shelf {
        let line = |path: &&str| PageLine {
            id: (*path).into(),
            path: path.split('/').map(String::from).collect(),
            icon: None,
            part: path.starts_with("Moods").then(|| "moods".into()),
            leads_to: Vec::new(),
        };
        Shelf::new(&Pages { pages: paths.iter().map(line).collect() })
    }

    #[test]
    fn a_link_finds_its_page() {
        let shelf = shelf(&["Home", "Home/Seed list", "Home/Garden", "Reading", "Reading/Garden", "Moods", "Moods/Kinds", "Up/down"]);
        let find = |link: &str| shelf.find(link).map(|line| line.id.as_str());
        assert_eq!(find("seed LIST"), Some("Home/Seed list"));
        assert_eq!((find("Garden"), find("Reading/Garden#Beds")), (Some("Home/Garden"), Some("Reading/Garden")));
        assert_eq!((find("Kinds"), find("Nothing")), (None, None));
    }

    #[test]
    fn what_is_folded_isnt_in_the_list() {
        let shelf = shelf(&["Home", "Home/Garden", "Home/Garden/Beds", "Homework", "Reading"]);
        let rows = |open: &[&str]| shelf.rows(&open.iter().map(|id| (*id).to_owned()).collect()).iter().map(|row| (row.line.id.clone(), row.depth, row.folds)).collect::<Vec<_>>();
        assert_eq!(rows(&[]), [("Home".into(), 0, Some(false)), ("Homework".into(), 0, None), ("Reading".into(), 0, None)]);
        let open = rows(&["Home"]);
        assert_eq!(open[1], ("Home/Garden".into(), 1, Some(false)));
        assert_eq!(open.len(), 4);
        // Unfolded in a folded one, it stays away.
        assert_eq!(rows(&["Home/Garden"]).len(), 3);
    }

    #[test]
    fn typing_finds_names_and_new_ones_are_free() {
        let shelf = shelf(&["Seed list", "Seeing like a state", "2026-09-03", "The see", "Home", "Untitled", "Untitled 2"]);
        let named = |typed: &str| shelf.named(typed, 9).iter().map(|line| line.id.as_str()).collect::<Vec<_>>();
        assert_eq!(named("se")[..2], ["Seed list", "Seeing like a state"]);
        assert_eq!(named("se").len(), 4);
        assert!(named("september").contains(&"2026-09-03") && named("2026-09").contains(&"2026-09-03"));
        assert_eq!((shelf.free_name("Untitled", &[]), shelf.free_name("New", &[])), ("Untitled 3".into(), "New".into()));
        assert_eq!(page_name(" a [b] | c #d\n"), "a (b) / c d");
    }
}
