// What a piece of a page says and how it is meant to look. A page is kept as Markdown, so `tatl` shows the same, and
// nobody has to see the marks here unless they are typing between them.

use std::ops::Range;

use unicode_segmentation::UnicodeSegmentation;

use crate::area::Looks;

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Words,
    Title(u8),
    Dot,
    Number(u32),
    Task(bool),
    Quote,
    // Something to notice, of the kind it says, as Obsidian writes it.
    Callout(String),
    // In the language it says, if any.
    Code(String),
    Rule,
    Picture { file: String },
    Table(Table),
}

// How far a list can go in.
const DEEPEST: usize = 6;
// Spaces for each step in.
const STEP: usize = 2;

#[derive(Clone, Debug, PartialEq)]
pub struct Written {
    pub kind: Kind,
    // How far in it is, for what is in a list.
    pub depth: usize,
    // Without the marks that say what it is.
    pub words: String,
}

impl Written {
    pub fn new(kind: Kind, words: impl Into<String>) -> Written {
        Written { kind, depth: 0, words: words.into() }
    }

    pub fn read(text: &str) -> Written {
        if let Some(table) = Table::read(text) {
            return Written::new(Kind::Table(table), "");
        }
        if let Some(rest) = text.strip_prefix("```") {
            let (language, code) = rest.split_once('\n').unwrap_or((rest, ""));
            let code = code.strip_suffix("```").unwrap_or(code);
            return Written::new(Kind::Code(language.trim().into()), code.strip_suffix('\n').unwrap_or(code));
        }
        let inside = text.trim_start_matches([' ', '\t']);
        let room: usize = text[..text.len() - inside.len()].chars().map(|space| if space == '\t' { STEP } else { 1 }).sum();
        let depth = (room / STEP).min(DEEPEST);
        let deep = |kind, words: &str| Written { kind, depth, words: words.into() };
        for (mark, kind) in [("- [ ] ", Kind::Task(false)), ("- [x] ", Kind::Task(true)), ("- [X] ", Kind::Task(true)), ("- ", Kind::Dot), ("* ", Kind::Dot), ("+ ", Kind::Dot)] {
            // Without words the space at its end is often gone.
            if let Some(words) = inside.strip_prefix(mark).or_else(|| (inside == mark.trim_end()).then_some("")) {
                return deep(kind, words);
            }
        }
        if matches!(text.trim(), "---" | "***" | "___") {
            return Written::new(Kind::Rule, "");
        }
        let digits = inside.bytes().take_while(u8::is_ascii_digit).count();
        if (1..=6).contains(&digits)
            && let Some(words) = inside[digits..].strip_prefix(". ").or_else(|| inside[digits..].strip_prefix(") "))
        {
            return deep(Kind::Number(inside[..digits].parse().unwrap_or(1)), words);
        }
        let hashes = text.bytes().take_while(|letter| *letter == b'#').count();
        if (1..=6).contains(&hashes)
            && let Some(words) = text[hashes..].strip_prefix(' ')
        {
            return Written::new(Kind::Title(hashes.min(3) as u8), words);
        }
        if text.starts_with('>') {
            let words: Vec<_> = text.lines().map(|line| line.strip_prefix("> ").or(line.strip_prefix('>')).unwrap_or(line)).collect();
            let words = words.join("\n");
            if let Some((kind, words)) = words.strip_prefix("[!").and_then(|rest| rest.split_once(']')) {
                return Written::new(Kind::Callout(kind.into()), words.strip_prefix([' ', '\n']).unwrap_or(words));
            }
            return Written::new(Kind::Quote, words);
        }
        if let Some((_, file)) = text.strip_prefix("![").and_then(|rest| rest.strip_suffix(')')).and_then(|rest| rest.split_once("](")) {
            return Written::new(Kind::Picture { file: file.trim_matches(['<', '>']).into() }, picture_words(text));
        }
        Written::new(Kind::Words, text)
    }

    pub fn text(&self) -> String {
        let (words, room) = (&self.words, " ".repeat(self.depth * STEP));
        match &self.kind {
            Kind::Words => words.clone(),
            Kind::Title(size) => format!("{} {words}", "#".repeat(*size as usize)),
            Kind::Dot => format!("{room}- {words}"),
            Kind::Number(number) => format!("{room}{number}. {words}"),
            Kind::Task(done) => format!("{room}- [{}] {words}", if *done { 'x' } else { ' ' }),
            Kind::Quote => words.split('\n').map(|line| format!("> {line}")).collect::<Vec<_>>().join("\n"),
            Kind::Callout(kind) => Written::new(Kind::Quote, format!("[!{kind}] {words}")).text(),
            Kind::Code(language) => format!("```{language}\n{words}\n```"),
            Kind::Rule => "---".into(),
            // A name with spaces in it would end too soon.
            Kind::Picture { file } if file.contains([' ', '(', ')']) => format!("![{words}](<{file}>)"),
            Kind::Picture { file } => format!("![{words}]({file})"),
            Kind::Table(table) => table.text(),
        }
    }

    pub fn is_in_a_list(&self) -> bool {
        matches!(self.kind, Kind::Dot | Kind::Number(_) | Kind::Task(_))
    }

    // What Enter makes after it: the list goes on, and everything else is followed by plain words.
    pub fn next(&self, words: &str) -> Written {
        let kind = match self.kind {
            Kind::Dot => Kind::Dot,
            Kind::Number(number) => Kind::Number(number.saturating_add(1)),
            Kind::Task(_) => Kind::Task(false),
            _ => return Written::new(Kind::Words, words),
        };
        Written { kind, depth: self.depth, words: words.into() }
    }

    pub fn deeper(&mut self, by: i32) {
        if self.is_in_a_list() {
            self.depth = self.depth.saturating_add_signed(by as isize).min(DEEPEST);
        }
    }

    // What was typed at the beginning turns the block into something: `# `, `- `, `1. `, `[] `, `> `, three dashes, three ticks.
    pub fn turned(&self) -> Option<Written> {
        // The dash before it has made it a dot already.
        if self.kind == Kind::Dot {
            let boxes = [("[ ] ", false), ("[] ", false), ("[x] ", true), ("[X] ", true)];
            let (words, done) = boxes.into_iter().find_map(|(mark, done)| Some((self.words.strip_prefix(mark)?, done)))?;
            return Some(Written { kind: Kind::Task(done), depth: self.depth, words: words.into() });
        }
        if self.kind != Kind::Words {
            return None;
        }
        if let Some(words) = self.words.strip_prefix("[] ").or_else(|| self.words.strip_prefix("[ ] ")) {
            return Some(Written::new(Kind::Task(false), words));
        }
        // One that only looks like it has no space behind it yet, and may still become a word.
        let is_done = ["---", "```"].contains(&self.words.as_str());
        let begins = self.words.split_once(' ').is_some_and(|(mark, _)| {
            matches!(mark, "#" | "##" | "###" | "-" | "*" | "+" | ">") || mark.strip_suffix('.').is_some_and(|number| number.parse::<u32>().is_ok())
        });
        let read = Written::read(&self.words);
        (is_done || begins).then_some(read).filter(|read| read.kind != Kind::Words)
    }
}

// Many lines, as they come from somewhere else, as the blocks they make. Lines that belong together stay in one.
pub fn blocks(text: &str) -> Vec<String> {
    let mut blocks: Vec<String> = Vec::new();
    let (mut open, mut is_code) = (String::new(), false);
    let mut close = |open: &mut String| {
        let block = std::mem::take(open);
        if !block.trim().is_empty() {
            blocks.push(block);
        }
    };
    for line in text.lines() {
        let line = line.trim_end();
        if is_code {
            open.push('\n');
            open.push_str(line);
            if line == "```" {
                is_code = false;
                close(&mut open);
            }
            continue;
        }
        let is_table = |text: &str| text.trim_start().starts_with('|');
        let goes_on = match (Written::read(line).kind, Written::read(open.lines().next().unwrap_or("")).kind) {
            _ if open.is_empty() || line.is_empty() => false,
            _ if is_table(line) => is_table(&open),
            (Kind::Quote, Kind::Quote | Kind::Callout(_)) => true,
            (Kind::Words, Kind::Words) => !is_table(&open),
            _ => false,
        };
        if goes_on {
            open.push('\n');
        } else {
            close(&mut open);
        }
        open.push_str(line);
        is_code = line.starts_with("```");
    }
    close(&mut open);
    blocks
}

fn picture_words(text: &str) -> &str {
    text.strip_prefix("![").and_then(|rest| rest.split_once("](")).map_or("", |(words, _)| words)
}

// ---- in a line ----

#[derive(Clone, Debug, PartialEq)]
pub enum Leads {
    Page(String),
    Web(String),
    Tag(String),
}

// A stretch of a line. All of them after each other are the whole of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Bit {
    pub range: Range<usize>,
    pub looks: Looks,
    pub leads: Option<Leads>,
}

pub fn bits(text: &str) -> Vec<Bit> {
    let mut bits = Vec::new();
    read_line(text, 0, Looks::default(), &mut bits);
    bits
}

// The marks there are, and what is between them. The longer ones come first.
const PAIRS: [(&str, Looks); 6] = {
    const NONE: Looks = Looks { bold: false, slanted: false, struck: false, under: false, code: false, is_mark: false, is_link: false, is_chip: false, is_lit: false };
    [
        ("**", Looks { bold: true, ..NONE }),
        ("__", Looks { bold: true, ..NONE }),
        ("~~", Looks { struck: true, ..NONE }),
        ("*", Looks { slanted: true, ..NONE }),
        ("_", Looks { slanted: true, ..NONE }),
        ("`", Looks { code: true, ..NONE }),
    ]
};

fn read_line(text: &str, from: usize, looks: Looks, bits: &mut Vec<Bit>) {
    let mut plain = 0;
    let mut at = 0;
    let push = |bits: &mut Vec<Bit>, range: Range<usize>, looks: Looks, leads: Option<Leads>| {
        if !range.is_empty() {
            bits.push(Bit { range: range.start + from..range.end + from, looks, leads });
        }
    };
    let mark = Looks { is_mark: true, ..looks };
    let link = Looks { is_link: true, ..looks };
    while at < text.len() {
        let rest = &text[at..];
        let letter = rest.chars().next().unwrap_or(' ');
        // Behind a backslash a mark is only itself.
        if letter == '\\' && rest[1..].starts_with(|next: char| next.is_ascii_punctuation()) {
            push(bits, plain..at, looks, None);
            push(bits, at..at + 1, mark, None);
            plain = at + 1;
            at += 2;
            continue;
        }
        if let Some((name, long)) = rest.strip_prefix("[[").and_then(|rest| rest.find("]]").map(|end| (&rest[..end], end + 4)))
            && !name.trim().is_empty()
            && !name.contains('\n')
        {
            push(bits, plain..at, looks, None);
            let (page, shown) = name.split_once('|').map_or((name, 0), |(page, _)| (page, page.len() + 1));
            push(bits, at..at + 2 + shown, mark, None);
            push(bits, at + 2 + shown..at + long - 2, link, Some(Leads::Page(page.trim().into())));
            push(bits, at + long - 2..at + long, mark, None);
            at += long;
            plain = at;
            continue;
        }
        if letter == '['
            && let Some(middle) = rest.find("](")
            && let Some(end) = rest[middle..].find(')').map(|end| end + middle)
            && !rest[1..middle].contains(['[', '\n'])
            && middle > 1
        {
            push(bits, plain..at, looks, None);
            push(bits, at..at + 1, mark, None);
            push(bits, at + 1..at + middle, link, Some(Leads::Web(rest[middle + 2..end].into())));
            push(bits, at + middle..at + end + 1, mark, None);
            at += end + 1;
            plain = at;
            continue;
        }
        let begins_word = !text[..at].ends_with(|before: char| before.is_alphanumeric());
        if begins_word && (rest.starts_with("https://") || rest.starts_with("http://")) {
            let long = rest.find(char::is_whitespace).unwrap_or(rest.len());
            // What ends the sentence isn't part of it.
            let long = rest[..long].trim_end_matches(['.', ',', ';', ':', '!', '?', ')', '"', '\'']).len();
            push(bits, plain..at, looks, None);
            push(bits, at..at + long, link, Some(Leads::Web(rest[..long].into())));
            at += long;
            plain = at;
            continue;
        }
        if letter == '#' && begins_word {
            let long = rest[1..].find(|next: char| !next.is_alphanumeric() && !"-_/".contains(next)).unwrap_or(rest.len() - 1);
            if rest[1..].starts_with(char::is_alphabetic) {
                push(bits, plain..at, looks, None);
                push(bits, at..at + 1 + long, link, Some(Leads::Tag(rest[1..1 + long].into())));
                at += 1 + long;
                plain = at;
                continue;
            }
        }
        if let Some((sign, adds, end)) = PAIRS.into_iter().find_map(|(sign, adds)| Some((sign, adds, closes(text, at, sign)?))) {
            push(bits, plain..at, looks, None);
            let inside = at + sign.len()..end;
            push(bits, at..inside.start, mark, None);
            let both = Looks { bold: looks.bold || adds.bold, slanted: looks.slanted || adds.slanted, struck: looks.struck || adds.struck, code: adds.code, ..looks };
            // Between ticks everything is only itself.
            if adds.code {
                push(bits, inside, both, None);
            } else {
                read_line(&text[inside.clone()], from + inside.start, both, bits);
            }
            push(bits, end..end + sign.len(), mark, None);
            at = end + sign.len();
            plain = at;
            continue;
        }
        at += letter.len_utf8();
    }
    push(bits, plain..text.len(), looks, None);
}

// Where the stretch that this sign begins ends, if it begins one.
fn closes(text: &str, at: usize, sign: &str) -> Option<usize> {
    let inside = text[at..].strip_prefix(sign)?;
    let from = at + sign.len();
    if inside.starts_with(char::is_whitespace) || inside.is_empty() {
        return None;
    }
    // In the middle of a word an underscore is one of its letters.
    let is_letter = |text: Option<char>| text.is_some_and(char::is_alphanumeric);
    if sign.starts_with('_') && is_letter(text[..at].chars().next_back()) {
        return None;
    }
    let mut look = from;
    while let Some(found) = text[look..].find(sign).map(|found| found + look) {
        let after = &text[found + sign.len()..];
        let is_longer = sign.len() == 1 && sign != "`" && (after.starts_with(sign) || text[..found].ends_with(sign));
        let is_good = found > from
            && !text[..found].ends_with(char::is_whitespace)
            && !text[..found].ends_with('\\')
            && !is_longer
            && !(sign.starts_with('_') && is_letter(after.chars().next()))
            && !text[from..found].contains('\n');
        if is_good {
            return Some(found);
        }
        look = found + sign.len();
    }
    None
}

// The words without their marks, as they are read.
pub struct Plain {
    pub text: String,
    pub looks: Vec<(Range<usize>, Looks)>,
    pub leads: Vec<(Range<usize>, Leads)>,
    // For each stretch where it begins here, and where in what was written.
    from: Vec<(usize, usize)>,
}

impl Plain {
    pub fn of(written: &str) -> Plain {
        let mut plain = Plain { text: String::new(), looks: Vec::new(), leads: Vec::new(), from: Vec::new() };
        for bit in bits(written).into_iter().filter(|bit| !bit.looks.is_mark) {
            let start = plain.text.len();
            plain.from.push((start, bit.range.start));
            plain.text.push_str(&written[bit.range]);
            let range = start..plain.text.len();
            if bit.looks != Looks::default() {
                plain.looks.push((range.clone(), bit.looks));
            }
            if let Some(leads) = bit.leads {
                plain.leads.push((range, leads));
            }
        }
        plain
    }

    // Where a letter of it is in what was written, so the caret goes where the words were pressed.
    pub fn in_written(&self, at: usize) -> usize {
        self.from.iter().rev().find(|(here, _)| *here <= at).map_or(0, |(here, there)| there + at - here)
    }
}

// For typing between the marks: they are there, only softer.
pub fn dress(text: &str) -> Vec<(Range<usize>, Looks)> {
    bits(text).into_iter().filter(|bit| bit.looks != Looks::default()).map(|bit| (bit.range, bit.looks)).collect()
}

// What is being looked for behind a sign that the caret stands behind: `/` for something to add, `[[` for a page.
pub fn asks_behind<'a>(text: &'a str, caret: usize, sign: &str) -> Option<(usize, &'a str)> {
    let at = text[..caret].rfind(sign)?;
    let asked = &text[at + sign.len()..caret];
    let begins = sign.len() > 1 || text[..at].chars().next_back().is_none_or(char::is_whitespace);
    (begins && !asked.contains(['\n', ']']) && asked.graphemes(true).count() <= 40).then_some((at, asked))
}

// ---- tables ----

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Lies {
    #[default]
    Left,
    Middle,
    Right,
}

// The first row is its head. Every row is as long as the others.
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub rows: Vec<Vec<String>>,
    pub lies: Vec<Lies>,
}

fn cells(line: &str) -> Option<Vec<String>> {
    let line = line.trim();
    if !line.contains('|') {
        return None;
    }
    let line = line.strip_prefix('|').unwrap_or(line);
    let mut cells = vec![String::new()];
    let mut letters = line.chars().peekable();
    while let Some(letter) = letters.next() {
        match letter {
            '\\' if letters.peek() == Some(&'|') => cells.last_mut()?.push(letters.next()?),
            '|' => cells.push(String::new()),
            _ => cells.last_mut()?.push(letter),
        }
    }
    // The bar at the end of a line begins nothing.
    if cells.len() > 1 && cells.last().is_some_and(|last| last.trim().is_empty()) && line.ends_with('|') {
        cells.pop();
    }
    Some(cells.into_iter().map(|cell| cell.trim().replace("<br>", "\n")).collect())
}

impl Table {
    pub fn empty(across: usize, down: usize) -> Table {
        Table { rows: vec![vec![String::new(); across.max(1)]; down.max(1)], lies: vec![Lies::Left; across.max(1)] }
    }

    pub fn read(text: &str) -> Option<Table> {
        let mut lines = text.trim().lines();
        let (head, rule) = (cells(lines.next()?)?, cells(lines.next()?)?);
        let lies = rule.iter().map(|cell| {
            let is_rule = cell.contains('-') && cell.chars().all(|letter| "-: ".contains(letter));
            is_rule.then_some(match (cell.starts_with(':'), cell.ends_with(':')) {
                (true, true) => Lies::Middle,
                (false, true) => Lies::Right,
                _ => Lies::Left,
            })
        });
        let mut lies: Vec<Lies> = lies.collect::<Option<_>>()?;
        let mut rows = vec![head];
        for line in lines {
            rows.push(cells(line)?);
        }
        let across = rows.iter().map(Vec::len).max()?;
        rows.iter_mut().for_each(|row| row.resize(across, String::new()));
        lies.resize(across, Lies::Left);
        Some(Table { rows, lies })
    }

    pub fn across(&self) -> usize {
        self.lies.len()
    }

    // Each column as wide as its longest cell, so it can be read in a terminal too.
    pub fn text(&self) -> String {
        let written: Vec<Vec<String>> =
            self.rows.iter().map(|row| row.iter().map(|cell| cell.replace('|', "\\|").replace('\n', "<br>")).collect()).collect();
        let long = |text: &str| text.graphemes(true).count();
        let wide: Vec<usize> = (0..self.across()).map(|nth| written.iter().map(|row| long(&row[nth])).max().unwrap_or(0).max(3)).collect();
        let line = |cells: Vec<String>| format!("| {} |", cells.join(" | "));
        let row = |row: &Vec<String>| {
            line(row.iter().zip(&wide).map(|(cell, wide)| format!("{cell}{}", " ".repeat(wide - long(cell)))).collect())
        };
        let rule = self.lies.iter().zip(&wide).map(|(lies, wide)| match lies {
            Lies::Left => "-".repeat(*wide),
            Lies::Middle => format!(":{}:", "-".repeat(wide - 2)),
            Lies::Right => format!("{}:", "-".repeat(wide - 1)),
        });
        let mut lines = vec![row(&written[0]), line(rule.collect())];
        lines.extend(written[1..].iter().map(row));
        lines.join("\n")
    }

    pub fn add_row(&mut self, at: usize) {
        // Nothing goes above the head.
        let at = at.clamp(1, self.rows.len());
        self.rows.insert(at, vec![String::new(); self.across()]);
    }

    pub fn add_column(&mut self, at: usize) {
        let at = at.min(self.across());
        self.rows.iter_mut().for_each(|row| row.insert(at, String::new()));
        self.lies.insert(at, Lies::Left);
    }

    pub fn remove_row(&mut self, at: usize) {
        if self.rows.len() > 1 && at < self.rows.len() {
            self.rows.remove(at);
        }
    }

    pub fn remove_column(&mut self, at: usize) {
        if self.across() > 1 && at < self.across() {
            self.rows.iter_mut().for_each(|row| {
                row.remove(at);
            });
            self.lies.remove(at);
        }
    }

    pub fn move_row(&mut self, from: usize, to: usize) {
        crate::sorting::carry(&mut self.rows, from, to);
    }

    pub fn move_column(&mut self, from: usize, to: usize) {
        self.rows.iter_mut().for_each(|row| crate::sorting::carry(row, from, to));
        crate::sorting::carry(&mut self.lies, from, to);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_block_reads_as_it_was_written() {
        for text in [
            "Only words, with a # in them", "# One", "## Two", "### Three", "- a", "    - far in", "12. twelfth", "- [ ] to do", "- [x] done", "> said\n> and more", "> [!tip] mind\n> this",
            "```rust\nlet a = 1;\n\nlet b = 2;\n```", "```\n\n```", "---", "![a lake](lake.jpg)", "![](<my lake (2).jpg>)", "",
        ] {
            assert_eq!(Written::read(text).text(), text);
        }
        assert_eq!(Written::read("- [ ]"), Written::new(Kind::Task(false), ""));
        assert_eq!(Written::read("#tag").kind, Kind::Words);
        assert_eq!(Written::read("2026. was a year").kind, Kind::Number(2026));
        assert_eq!(Written::read("1.5 litres").kind, Kind::Words);
    }

    #[test]
    fn many_lines_become_blocks() {
        let text = "# One\nTwo\nmore of two\n\n- a\n  - b\n1. c\n> d\n> e\n| f | g |\n|---|---|\n| h | i |\n```rust\nlet a;\n\nlet b;\n```\nlast";
        let all = ["# One", "Two\nmore of two", "- a", "  - b", "1. c", "> d\n> e", "| f | g |\n|---|---|\n| h | i |", "```rust\nlet a;\n\nlet b;\n```", "last"];
        assert_eq!(blocks(text), all);
        // Code that never ends.
        assert_eq!(blocks("```\na\n\nb"), ["```\na\n\nb"]);
        assert!(blocks("\n \n").is_empty());
    }

    #[test]
    fn typing_a_mark_turns_the_block() {
        let dot = |words: &str| Written { kind: Kind::Dot, depth: 1, words: words.into() };
        assert_eq!(dot("[ ] Matches").turned(), Some(Written { kind: Kind::Task(false), depth: 1, words: "Matches".into() }));
        assert_eq!(dot("[x] ").turned(), Some(Written { kind: Kind::Task(true), depth: 1, words: "".into() }));
        assert_eq!(dot("[ ").turned(), None);
        let turned = |words: &str| Written::new(Kind::Words, words).turned().map(|written| (written.kind, written.words));
        assert_eq!(turned("# "), Some((Kind::Title(1), String::new())));
        assert_eq!(turned("- milk"), Some((Kind::Dot, "milk".into())));
        assert_eq!(turned("[] milk"), Some((Kind::Task(false), "milk".into())));
        assert_eq!(turned("1. first"), Some((Kind::Number(1), "first".into())));
        assert_eq!(turned("---"), Some((Kind::Rule, String::new())));
        assert_eq!((turned("-milk"), turned("a - b"), turned("#")), (None, None, None));
        assert_eq!(Written::read("3. c").next("d").text(), "4. d");
        assert_eq!(Written::read("  - [x] c").next("").text(), "  - [ ] ");
        assert_eq!(Written::read("# c").next("d").text(), "d");
    }

    #[test]
    fn the_stretches_are_the_whole_line() {
        for text in ["a **b *c* d** e", "`**not**` and ~~gone~~", "[[Home|there]] and [us](https://a.b/c).", "é **ü** \\*no\\* #tag, x_y_z", "** a **", "*", "[[", "**"] {
            let bits = bits(text);
            assert_eq!(bits.iter().map(|bit| &text[bit.range.clone()]).collect::<String>(), text);
        }
    }

    #[test]
    fn it_is_read_without_its_marks() {
        let plain = Plain::of("a **b *c* d** e");
        assert_eq!(plain.text, "a b c d e");
        let c = plain.looks.iter().find(|(range, _)| &plain.text[range.clone()] == "c").unwrap().1;
        assert!(c.bold && c.slanted);
        // A press on `d` puts the caret before it, between the marks.
        assert_eq!(plain.in_written(6), "a **b *c* ".len());
        let plain = Plain::of("[[Lake day|the lake]], https://a.b/c. x_y_z \\*");
        assert_eq!(plain.text, "the lake, https://a.b/c. x_y_z *");
        assert_eq!(plain.leads.iter().map(|(_, leads)| leads.clone()).collect::<Vec<_>>(), [Leads::Page("Lake day".into()), Leads::Web("https://a.b/c".into())]);
    }

    #[test]
    fn what_is_asked_for_behind_a_sign() {
        assert_eq!(asks_behind("see /tab", 8, "/"), Some((4, "tab")));
        assert_eq!(asks_behind("and/or", 6, "/"), None);
        assert_eq!(asks_behind("see [[La", 8, "[["), Some((4, "La")));
        assert_eq!(asks_behind("see [[Lake]] x", 14, "[["), None);
    }

    #[test]
    fn a_table_can_be_changed() {
        let text = "| What | Cost |\n| ---- | ---: |\n| Tent | 80   |\n| a\\|b | é    |";
        let mut table = Table::read(text).unwrap();
        assert_eq!(table.text(), text);
        assert_eq!((table.rows[2][0].as_str(), table.lies[1]), ("a|b", Lies::Right));
        table.move_column(1, 0);
        table.add_row(9);
        table.add_column(1);
        assert_eq!((table.rows[1].join(","), table.rows.len(), table.across()), ("80,,Tent".into(), 4, 3));
        table.remove_column(1);
        table.remove_row(3);
        table.move_row(2, 1);
        table.move_column(0, 1);
        assert_eq!(table.rows[1], ["a|b", "é"]);
        // Two lines in a cell, a row that is too short, and what isn't one.
        assert_eq!(Table::read("a | b\n--|--\nc").map(|table| table.rows.len()), None);
        assert_eq!(Table::read("|a|b|\n|--|--|\n|c<br>d|").unwrap().rows[1], ["c\nd", ""]);
        assert!(Table::read("| only |").is_none() && Table::read("a | b\nc | d").is_none());
    }
}
