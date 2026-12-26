// The games on this PC that can be played here: a folder each, with a page of its own.

use std::path::{Path, PathBuf};

// Best scores are kept by the web view under these, so they stay as they are.
pub const ADDRESS: &str = "games.bombers.example";
pub const OWN_ADDRESS: &str = "own-games.bombers.example";

const PAGE: &str = "index.html";
const OWN_PAGE: &str = "assets/game.html";
// Bombers' own games that start without Bombers round them. Only until a line in a game's manifest says so.
const START_ALONE: [&str; 22] = [
    "apex-burn", "battleship", "bomb-party", "candy-stack", "chess", "connect-four", "dead-mans-shell", "death-wish", "demons-hand", "dodge-trainer",
    "emberdeep", "mahjong-match", "mancala", "minesweeper", "monopoly", "neon-swarm", "pinball", "riichi", "solitaire", "songless", "stackfall", "word-sprint",
];

// The same game as another one, and only there where that isn't.
const OLDER: (&str, &str) = ("cards", "solitaire");

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Game {
    // Its folder's name.
    pub id: String,
    pub name: String,
    pub icon: Option<PathBuf>,
    pub runs: Runs,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Runs {
    // Where the web view finds it.
    Page(String),
    // A console's, which the program for those plays.
    OnConsole,
}

impl Game {
    // Bombers' own, from the folder where they are made. The others are the kit's, or a console's.
    pub fn is_ours(&self) -> bool {
        matches!(&self.runs, Runs::Page(page) if page.strip_prefix("https://").and_then(|page| page.strip_prefix(OWN_ADDRESS)).is_some_and(|page| page.starts_with('/')))
    }
}

impl Default for Runs {
    fn default() -> Runs {
        Runs::Page(String::new())
    }
}

// By name. One that is in both folders is played from the first, where its scores are.
pub fn all(folder: &Path, own: &Path) -> Vec<Game> {
    let found = std::fs::read_dir(folder).inspect_err(|error| eprintln!("no games in {}: {error}", folder.display()));
    let found = found.into_iter().flatten().flatten().filter_map(|entry| read(&entry.path(), PAGE, "icon.svg", ADDRESS));
    let mut games: Vec<Game> = found.collect();
    let known: Vec<String> = games.iter().map(|game| game.id.clone()).collect();
    let fresh = START_ALONE.iter().filter(|id| !known.iter().any(|known| known == *id));
    games.extend(fresh.filter_map(|id| read(&own.join(id), OWN_PAGE, "assets/icon.svg", OWN_ADDRESS)));
    if games.iter().any(|game| game.id == OLDER.1) {
        games.retain(|game| game.id != OLDER.0);
    }
    games.sort_by_key(|game| game.name.to_lowercase());
    games
}

fn read(folder: &Path, page: &str, icon: &str, address: &str) -> Option<Game> {
    let words = std::fs::read(folder.join(page)).ok()?;
    let id = folder.file_name()?.to_str()?.to_owned();
    let icon = Some(folder.join(icon)).filter(|icon| icon.is_file());
    let name = title(&String::from_utf8_lossy(&words)).unwrap_or_else(|| id.clone());
    Some(Game { name, icon, runs: Runs::Page(format!("https://{address}/{id}/{page}")), id })
}

// What the page calls itself.
fn title(page: &str) -> Option<String> {
    // Only ASCII changes, so what is found lies at the same place in both.
    let small = page.to_ascii_lowercase();
    let from = small.find("<title")?;
    let from = from + small[from..].find('>')? + 1;
    let to = from + small[from..].find("</title")?;
    let said = page[from..to].split_whitespace().collect::<Vec<_>>().join(" ");
    // `&amp;` last, or `&amp;lt;` would be read twice.
    let said = [("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&#39;", "'"), ("&amp;", "&")].iter().fold(said, |said, (is, means)| said.replace(is, means));
    Some(said).filter(|said| !said.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_says_what_it_is_called() {
        assert_eq!(title("<html><TITLE lang=\"en\">\n  Banner &amp; Stone </TITLE>"), Some("Banner & Stone".into()));
        assert_eq!(title("<title></title>"), None);
        assert_eq!(title("<p>É</p><title>É and &amp;lt;</title>"), Some("É and &lt;".into()));
        assert_eq!(title("no title"), None);
    }

    #[test]
    fn the_older_of_the_same_game_makes_way() {
        let both = std::env::temp_dir().join(format!("happy-mask-older-{}", std::process::id()));
        let (kit, own) = (both.join("kit"), both.join("own"));
        std::fs::create_dir_all(kit.join("cards")).unwrap();
        std::fs::create_dir_all(own.join("solitaire/assets")).unwrap();
        std::fs::write(kit.join("cards/index.html"), "<title>Cards</title>").unwrap();
        let ids = || all(&kit, &own).into_iter().map(|game| game.id).collect::<Vec<_>>();
        let alone = ids();
        std::fs::write(own.join("solitaire").join(OWN_PAGE), "<title>Solitaire</title>").unwrap();
        let with = ids();
        std::fs::remove_dir_all(&both).unwrap();
        assert_eq!((alone, with), (vec!["cards".to_owned()], vec!["solitaire".to_owned()]));
    }

    #[test]
    fn a_folder_without_a_page_is_no_game_and_none_is_there_twice() {
        let both = std::env::temp_dir().join(format!("happy-mask-games-{}", std::process::id()));
        let (kit, own) = (both.join("kit"), both.join("own"));
        for folder in [kit.join("zebra"), kit.join("pinball"), kit.join("nothing"), own.join("pinball/assets"), own.join("riichi/assets"), own.join("not-ready/assets")] {
            std::fs::create_dir_all(folder).unwrap();
        }
        std::fs::write(kit.join("zebra/index.html"), "<title>A zebra</title>").unwrap();
        std::fs::write(kit.join("pinball/index.html"), "<p>").unwrap();
        std::fs::write(kit.join("pinball/icon.svg"), "<svg/>").unwrap();
        for id in ["pinball", "riichi", "not-ready"] {
            std::fs::write(own.join(id).join(OWN_PAGE), "<title>Own</title>").unwrap();
        }
        let found = all(&kit, &own);
        std::fs::remove_dir_all(&both).unwrap();
        let said: Vec<_> = found.iter().map(|game| (game.name.as_str(), game.icon.is_some(), game.runs.clone())).collect();
        let page = |page: &str| Runs::Page(page.into());
        let expected = [
            ("A zebra", false, page("https://games.bombers.example/zebra/index.html")),
            ("Own", false, page("https://own-games.bombers.example/riichi/assets/game.html")),
            ("pinball", true, page("https://games.bombers.example/pinball/index.html")),
        ];
        assert_eq!(said, expected);
        let ours: Vec<_> = found.iter().filter(|game| game.is_ours()).map(|game| game.id.as_str()).collect();
        assert_eq!(ours, ["riichi"]);
        assert_eq!(all(&kit, &own), []);
    }
}
