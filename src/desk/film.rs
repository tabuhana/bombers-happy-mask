// The 2D Home's wallpaper while it moves (see `crate::film`), and how one comes in: a video or a GIF of the user's own, or one they
// have from Wallpaper Engine. Under it lies its still picture, which is what is seen until it plays and whenever it doesn't.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

use gpui::RenderImage;

use super::*;
use crate::board::Source;
use crate::engine::{self, Found, Paper};
use crate::film::{News, Order as Tell};

const COMES: Duration = Duration::from_millis(500);
// A page draws a while before it looks like itself.
const PAGE_SETTLES: Duration = Duration::from_millis(2500);

pub(super) struct Films {
    pub(super) shows: Fade,
    // The one it was told to play, and whether that is on the screen.
    wears: Option<Source>,
    drew: bool,
    // It was told that somebody sees it.
    asked: bool,
    // They stopped, so for now they stay still.
    broken: HashSet<Source>,
    // Kept already, but there is no still of them yet, by the name of the file.
    comes: HashMap<String, (Source, PathBuf)>,
    pub(super) engine: Option<Engine>,
    // The pages whose own picture was taken since Bombers was started.
    pictured: HashSet<Source>,
}

// What was found of Wallpaper Engine. Nothing in it is ours, and nothing there is changed.
pub(super) struct Engine {
    pub(super) found: Found,
    pub(super) previews: HashMap<PathBuf, Arc<RenderImage>>,
}

impl Films {
    pub(super) fn new() -> Films {
        Films {
            shows: Fade::still(false, COMES),
            wears: None,
            drew: false,
            asked: false,
            broken: HashSet::new(),
            comes: HashMap::new(),
            engine: None,
            pictured: HashSet::new(),
        }
    }
}

impl Desk {
    // Whether wallpapers that could move stand still.
    pub(super) fn films_are_still(&self) -> bool {
        self.home.keeps_still().unwrap_or_else(crate::calm::is_on)
    }

    // Before each frame.
    pub(super) fn keep_film(&mut self) {
        let is = self.home.wallpaper().clone();
        let wanted = (self.home.studio().moves(&is) && !self.films.broken.contains(&is) && !self.films_are_still()).then_some(is);
        // The room is made when it can't be seen: under a pane, behind a game or the cards, with the window away.
        let is_free = self.table.shows.now() == 0.0 && !self.walls.round.out.on && !self.saver.has_window();
        let is_seen = self.flat_is_seen() && is_free && wanted.is_some() && self.wears_its_own() && self.pages_are_covered();
        if wanted != self.films.wears && self.films.shows.now() == 0.0 && self.films.comes.is_empty() {
            match &wanted {
                // There it waits until somebody sees it.
                Some(source) if is_seen => {
                    if let Some(film) = self.home.studio().film(source) {
                        play::order(Order::Film(Tell::Wear(film)));
                        (self.films.wears, self.films.drew) = (wanted.clone(), false);
                    }
                }
                Some(_) => {}
                None => {
                    play::order(Order::Film(Tell::Close));
                    (self.films.wears, self.films.drew, self.films.asked) = (None, false, false);
                }
            }
        }
        let is_seen = is_seen && self.films.wears == wanted;
        if is_seen && !self.films.asked {
            self.films.asked = true;
            play::order(Order::Film(Tell::Show(true)));
        }
        self.films.shows.go(is_seen && self.films.drew);
        if !is_seen && self.films.asked && self.films.shows.now() == 0.0 {
            self.films.asked = false;
            play::order(Order::Film(Tell::Show(false)));
        }
    }

    pub(super) fn hear_film(&mut self, news: News, cx: &mut Context<Self>) {
        match news {
            News::Drew => {
                self.films.drew = true;
                self.picture_page(cx);
            }
            News::Still { name, jpeg } => {
                let Some((source, from)) = self.films.comes.remove(&name) else { return };
                match self.home.studio().keep_still(&source, &jpeg) {
                    Ok(()) => self.hang(source, from, cx),
                    Err(error) => {
                        eprintln!("a still can't be kept: {error:#}");
                        self.say("There is no room for that one");
                    }
                }
                // The one that was on was put away for it.
                (self.films.wears, self.films.drew) = (None, false);
            }
            News::Broke { name, why } => {
                eprintln!("a moving wallpaper stopped: {name}: {why}");
                if let Some((source, _)) = self.films.comes.remove(&name) {
                    self.home.studio().let_go(&source);
                    self.say("That video can’t be played here");
                    (self.films.wears, self.films.drew) = (None, false);
                } else if let Some(source) = self.films.wears.take() {
                    self.films.broken.insert(source);
                    self.films.drew = false;
                    self.films.shows = Fade::still(false, COMES);
                    self.films.asked = false;
                    play::order(Order::Film(Tell::Close));
                    self.say("That wallpaper can’t move here, so it stands still");
                }
            }
            News::Now(film) => self.film_is_now(film),
            News::Pictured(file) => {
                let wears = self.home.wallpaper().clone();
                if self.home.studio().still_of(&wears).is_some_and(|still| still == file) {
                    self.wear_again(cx);
                }
            }
        }
        cx.notify();
    }

    // Wallpaper Engine's small preview is what stands for a page until Bombers has a picture of the page itself.
    fn picture_page(&mut self, cx: &mut Context<Self>) {
        let Some(source) = self.films.wears.clone().filter(|source| self.home.studio().is_page(source)) else { return };
        let Some(still) = self.home.studio().still_of(&source).filter(|_| self.films.pictured.insert(source.clone())) else { return };
        cx.spawn(async move |desk, cx| {
            cx.background_executor().timer(PAGE_SETTLES).await;
            let _ = desk.update(cx, |desk, _| {
                let films = &mut desk.films;
                if films.shows.now() == 1.0 && films.wears.as_ref() == Some(&source) {
                    play::order(Order::Film(Tell::Picture(still)));
                } else {
                    films.pictured.remove(&source);
                }
            });
        })
        .detach();
    }

    // ---- new ones ----

    pub(super) fn take_films(&mut self, files: Vec<PathBuf>, cx: &mut Context<Self>) {
        for file in files {
            let studio = self.home.studio().clone();
            let from = file.clone();
            self.keep_in_background(from, cx, move || studio.keep_film(&file));
        }
    }

    // One from Wallpaper Engine. Bombers keeps its own copy, as it does of everything.
    pub(super) fn take_paper(&mut self, paper: &Paper, cx: &mut Context<Self>) {
        let studio = self.home.studio().clone();
        let of = paper.clone();
        // It is called what it is called there.
        let title: String = paper.name.chars().map(|letter| if letter.is_control() || "<>:\"/\\|?*".contains(letter) { ' ' } else { letter }).collect();
        let from = paper.folder.join(format!("{title}.{}", paper.file.extension().unwrap_or_default().to_string_lossy()));
        self.keep_in_background(from, cx, move || studio.keep_paper(&of));
    }

    // It may be large, so it says that it is on its way.
    fn keep_in_background(&mut self, from: PathBuf, cx: &mut Context<Self>, keep: impl FnOnce() -> anyhow::Result<Source> + Send + 'static) {
        self.say("Getting it ready…");
        cx.spawn(async move |desk, cx| {
            let kept = cx.background_spawn(async move { keep() }).await;
            let _ = desk.update(cx, |desk, cx| {
                match kept {
                    Ok(source) => desk.has_come(source, from, cx),
                    Err(error) => {
                        eprintln!("a wallpaper can't be kept: {error:#}");
                        desk.say("That one couldn’t be read");
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn has_come(&mut self, source: Source, from: PathBuf, cx: &mut Context<Self>) {
        let studio = self.home.studio();
        if studio.still_of(&source).is_some_and(|still| still.is_file()) {
            return self.hang(source, from, cx);
        }
        // Whoever plays it also knows how it looks.
        if let Source::File(name) = &source {
            let name = name.clone();
            self.films.shows = Fade::still(false, COMES);
            self.films.comes.insert(name.clone(), (source, from));
            play::order(Order::Film(Tell::Still(name)));
        }
    }

    // It goes on the list and up.
    fn hang(&mut self, source: Source, from: PathBuf, cx: &mut Context<Self>) {
        self.films.broken.remove(&source);
        self.home.hush();
        self.hang_wall(source, &from, cx);
    }

    // ---- Wallpaper Engine ----

    // Looked for each time its page of the shelf comes out, because there may be new ones.
    pub(super) fn look_for_papers(&mut self, cx: &mut Context<Self>) {
        let studio = self.home.studio().clone();
        cx.spawn(async move |desk, cx| {
            let found = cx.background_spawn(async { engine::find(&engine::steam()) }).await;
            let papers = found.papers.clone();
            let known = desk.update(cx, |desk, cx| {
                let previews = desk.films.engine.take().map(|engine| engine.previews).unwrap_or_default();
                let known: HashSet<PathBuf> = previews.keys().cloned().collect();
                desk.films.engine = (!found.papers.is_empty() || found.others > 0).then_some(Engine { found, previews });
                cx.notify();
                known
            });
            let Ok(known) = known else { return };
            for paper in papers.into_iter().filter(|paper| !known.contains(&paper.folder)) {
                let Some(preview) = paper.preview.map(|preview| paper.folder.join(preview)) else { continue };
                let studio = studio.clone();
                let small = cx.background_spawn(async move { studio.sign(&std::fs::read(preview)?, 260) }).await;
                let went = desk.update(cx, |desk, cx| {
                    if let (Ok(small), Some(engine)) = (small, &mut desk.films.engine) {
                        engine.previews.insert(paper.folder, small);
                        cx.notify();
                    }
                });
                if went.is_err() {
                    return;
                }
            }
        })
        .detach();
    }

    // ---- for the self-check ----

    // The wallpaper moves and is all there.
    pub fn film_is_there(&self) -> bool {
        self.films.shows.on && self.films.shows.now() == 1.0
    }

    // What of it keeps it from being there.
    pub fn film_waits_for(&self) -> String {
        let is = self.home.wallpaper();
        format!(
            "{is:?}: can move {}, broke {}, are still {}, is worn {}, drew {}, asked {}, {} come, Home is seen {}, no cards {}, the desk is away {}, its own {}, pages covered {}",
            self.home.studio().moves(is),
            self.films.broken.contains(is),
            self.films_are_still(),
            self.films.wears.as_ref() == Some(is),
            self.films.drew,
            self.films.asked,
            self.films.comes.len(),
            self.flat_is_seen(),
            !self.walls.round.out.on,
            self.table.shows.now() == 0.0,
            self.wears_its_own(),
            self.pages_are_covered(),
        )
    }

    pub fn film_is_away(&self) -> bool {
        !self.films.shows.on && self.films.shows.now() == 0.0 && !self.films.asked
    }

    pub fn papers(&self) -> (Vec<String>, usize) {
        self.films.engine.as_ref().map_or_else(Default::default, |engine| (engine.found.papers.iter().map(|paper| paper.name.clone()).collect(), engine.found.others))
    }

    pub fn take_paper_called(&mut self, name: &str, cx: &mut Context<Self>) {
        let paper = self.films.engine.as_ref().and_then(|engine| engine.found.papers.iter().find(|paper| paper.name == name)).cloned();
        if let Some(paper) = paper {
            self.take_paper(&paper, cx);
        }
    }

    pub fn keep_films_still(&mut self, still: Option<bool>, cx: &mut Context<Self>) {
        self.set_still(still, cx);
    }
}
