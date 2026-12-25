// The music, which Bombers plays by itself, so it goes on without this window. Here is what the player on the screen does with it. How
// the full one looks is in screens/music.rs; the small one, beside the bar at the bottom, is here.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use bombers_shared::Ask;
use bombers_shared::see::{Music, Repeat, See, Seen, Songs, Stations, Track, Tune};
use gpui::{FocusHandle, KeyDownEvent, PathPromptOptions, ScrollStrategy, UniformListScrollHandle};
use jiff::Timestamp;

use super::*;
use crate::field::Field;

pub const MUSIC: &str = "music";
const LONGEST: usize = 300;
const RESTS: Duration = Duration::from_millis(450);
// A step of the arrow keys, in seconds.
const STEP: f64 = 5.0;
const LOUDER: f32 = 5.0;
// Above it in a song, the marks over the bars sink this much from one picture to the next.
const SINKS: f32 = 0.012;
pub const SPEEDS: [f32; 6] = [0.5, 0.75, 1.0, 1.25, 1.5, 2.0];
// Kinds of stations to begin with. The first is there without looking.
pub const KINDS: [&str; 8] = ["lofi", "synthwave", "chiptune", "ambient", "jazz", "piano", "classical", "house"];
// How far a band goes, up and down.
pub const BAND: f32 = 12.0;
// The small player: how wide, and what is between it and the bar.
pub(super) const SMALL: f32 = 268.0;
const COMES: Duration = Duration::from_millis(300);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    List,
    Stations,
    Kept,
}

// What can be dragged.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Slide {
    Seek,
    Volume,
    Band(usize),
}

pub struct Player {
    pub tab: Tab,
    pub search: Entity<Field>,
    pub typed: String,
    // What is typed goes to the search, and not to the player's own keys.
    pub is_typing: bool,
    rests: Option<Task<()>>,
    // What was looked for last among the stations.
    pub asked: Option<String>,
    pub nth: usize,
    pub scroll: UniformListScrollHandle,
    // Where the mouse holds it, until it lets go.
    pub holds: Option<(Slide, f32)>,
    spots: Rc<RefCell<HashMap<Slide, Rect>>>,
    // Over each bar of the spectrum, how high it was a moment ago.
    pub peaks: Vec<f32>,
    pub(super) small: Fade,
}

impl Player {
    pub(super) fn new(cx: &mut Context<Desk>) -> Player {
        let search = cx.new(|cx| Field::new(LONGEST, cx));
        cx.observe(&search, |desk, search, cx| {
            let typed = search.read(cx).text().trim().to_owned();
            if desk.player.typed != typed {
                (desk.player.typed, desk.player.nth) = (typed.clone(), 0);
                desk.player.rests = (desk.player.tab == Tab::Stations && !typed.is_empty()).then(|| {
                    cx.spawn(async move |desk, cx| {
                        cx.background_executor().timer(RESTS).await;
                        _ = desk.update(cx, |desk, cx| desk.find_stations(&typed, cx));
                    })
                });
            }
            cx.notify();
        })
        .detach();
        Player {
            tab: Tab::List,
            search,
            typed: String::new(),
            is_typing: false,
            rests: None,
            asked: None,
            nth: 0,
            scroll: UniformListScrollHandle::new(),
            holds: None,
            spots: Rc::default(),
            peaks: Vec::new(),
            small: Fade::still(false, COMES),
        }
    }

    // Says where that one is drawn.
    pub fn mark(&self, slide: Slide) -> impl IntoElement + use<> {
        let spots = self.spots.clone();
        canvas(
            move |bounds, _, _| {
                let ((x, y), size) = (inside(bounds.origin), bounds.size);
                spots.borrow_mut().insert(slide, Rect { x, y, w: size.width.into(), h: size.height.into() });
            },
            |_, _, _, _| (),
        )
        .absolute()
        .inset_0()
    }

    pub(super) fn focus(&self, cx: &App) -> FocusHandle {
        self.search.read(cx).focus.clone()
    }

    pub(super) fn see(&self) -> Vec<See> {
        vec![See::Music, See::Songs, See::Stations, See::Spectrum]
    }
}

// Which of them have those words in them, and where each is on the whole list.
fn matching(all: &[Track], typed: &str) -> Vec<usize> {
    let typed = typed.to_lowercase();
    let has = |track: &Track| {
        let song = &track.song;
        [&song.title, &song.by].into_iter().chain(&track.album).any(|says| says.to_lowercase().contains(&typed))
    };
    all.iter().enumerate().filter(|(_, track)| typed.is_empty() || has(track)).map(|(nth, _)| nth).collect()
}

// The list with another one put on it to play, and which that is. A station that was only tried makes way for it.
fn with_one(songs: &[Track], track: Track, tried: Option<usize>) -> (Vec<Track>, usize) {
    if let Some(there) = songs.iter().position(|song| song.from == track.from) {
        return (songs.to_vec(), there);
    }
    let mut list = songs.to_vec();
    match tried.filter(|tried| *tried < list.len()) {
        Some(tried) => {
            list[tried] = track;
            (list, tried)
        }
        None => {
            list.push(track);
            let last = list.len() - 1;
            (list, last)
        }
    }
}

pub fn is_link(typed: &str) -> bool {
    ["http://", "https://"].iter().any(|begins| typed.to_lowercase().starts_with(begins))
}

impl Desk {
    // ---- what is known of it ----

    pub fn music(&self) -> Option<&Music> {
        match self.brain.seen(&See::Music)? {
            Seen::Music(music) => Some(music),
            _ => None,
        }
    }

    pub fn no_music(&self) -> Option<&str> {
        match self.brain.seen(&See::Music)? {
            Seen::Trouble(why) => Some(why),
            Seen::Locked => Some("The music is locked"),
            _ => None,
        }
    }

    fn songs(&self) -> &[Track] {
        match self.brain.seen(&See::Songs) {
            Some(Seen::Songs(Songs { list })) => list,
            _ => &[],
        }
    }

    fn stations(&self) -> (&[Track], &[Track]) {
        match self.brain.seen(&See::Stations) {
            Some(Seen::Stations(Stations { found, kept })) => (found, kept),
            _ => (&[], &[]),
        }
    }

    pub fn spectrum(&self) -> &[f32] {
        match self.brain.seen(&See::Spectrum) {
            Some(Seen::Spectrum(bars)) => bars,
            _ => &[],
        }
    }

    // All that the tab has.
    pub fn tracks(&self) -> &[Track] {
        match self.player.tab {
            Tab::List => self.songs(),
            Tab::Stations => self.stations().0,
            Tab::Kept => self.stations().1,
        }
    }

    // The ones that are shown. The stations were already looked for with the same words.
    pub fn tracks_shown(&self) -> Vec<usize> {
        let typed = if self.player.tab == Tab::Stations || is_link(&self.player.typed) { "" } else { &self.player.typed };
        matching(self.tracks(), typed)
    }

    pub fn is_kept_track(&self, from: &str) -> bool {
        self.stations().1.iter().any(|track| track.from == from)
    }

    // How far it is, in seconds.
    pub fn position(&self, music: &Music) -> f64 {
        let since = music.at.filter(|_| music.is_playing && !music.is_loading).map_or(0.0, |at| Timestamp::now().duration_since(at).as_secs_f64());
        // A station can't be played faster than it comes.
        let speed = if music.is_live { 1.0 } else { f64::from(music.speed) };
        let is = music.position + since.max(0.0) * speed;
        music.now.as_ref().and_then(|track| track.length).map_or(is, |length| is.min(length))
    }

    pub(super) fn hear_spectrum(&mut self) {
        let Some(Seen::Spectrum(bars)) = self.brain.seen(&See::Spectrum) else { return };
        let bars = bars.clone();
        self.player.peaks.resize(bars.len(), 0.0);
        for (peak, bar) in self.player.peaks.iter_mut().zip(bars) {
            *peak = (*peak - SINKS).max(bar);
        }
    }

    // ---- what it does ----

    fn tune(&mut self, to: Tune) {
        if !self.brain.ask(|n| Ask::Tune { n, to }) {
            self.say("Bombers isn’t on. Try again in a moment");
        }
    }

    pub fn press_music(&mut self, what: &str, cx: &mut Context<Self>) {
        self.choose_it(Do::new(what), cx);
    }

    pub fn shuffle(&mut self, cx: &mut Context<Self>) {
        if let Some(is_on) = self.music().map(|music| music.shuffle) {
            self.tune(Tune::Shuffle(!is_on));
        }
        cx.notify();
    }

    pub fn repeat(&mut self, cx: &mut Context<Self>) {
        let next = self.music().map(|music| match music.repeat {
            Repeat::Off => Repeat::All,
            Repeat::All => Repeat::One,
            Repeat::One => Repeat::Off,
        });
        if let Some(next) = next {
            self.tune(Tune::Repeat(next));
        }
        cx.notify();
    }

    pub fn change_speed(&mut self, cx: &mut Context<Self>) {
        let Some(speed) = self.music().map(|music| music.speed) else { return };
        let next = SPEEDS.into_iter().find(|one| *one > speed + 0.01).unwrap_or(SPEEDS[0]);
        self.tune(Tune::Speed(next));
        cx.notify();
    }

    pub fn flatten(&mut self, cx: &mut Context<Self>) {
        let many = self.music().map_or(0, |music| music.bands.len());
        self.tune(Tune::Bands(vec![0.0; many]));
        cx.notify();
    }

    fn seek_by(&mut self, by: f64) {
        let to = self.music().filter(|music| !music.is_live && music.now.is_some()).map(|music| (self.position(music) + by).max(0.0));
        if let Some(seconds) = to {
            self.tune(Tune::Seek { seconds });
        }
    }

    pub fn show_tracks(&mut self, tab: Tab, cx: &mut Context<Self>) {
        (self.player.tab, self.player.nth, self.player.is_typing, self.player.rests) = (tab, 0, false, None);
        self.player.typed.clear();
        self.player.search.update(cx, |search, _| search.start_on(""));
        self.player.scroll.scroll_to_item(0, ScrollStrategy::Top);
        if tab == Tab::Stations && self.stations().0.is_empty() {
            self.find_stations(KINDS[0], cx);
        }
        cx.notify();
    }

    pub fn find_stations(&mut self, words: &str, cx: &mut Context<Self>) {
        self.player.asked = Some(words.into());
        self.player.nth = 0;
        self.player.scroll.scroll_to_item(0, ScrollStrategy::Top);
        self.tune(Tune::Find { words: words.into() });
        cx.notify();
    }

    pub fn type_in_music(&mut self, on: bool, cx: &mut Context<Self>) {
        self.player.is_typing = on;
        if !on {
            self.player.typed.clear();
            self.player.search.update(cx, |search, _| search.start_on(""));
        }
        cx.notify();
    }

    // The `nth` of those that are shown.
    pub fn play_track(&mut self, nth: usize, cx: &mut Context<Self>) {
        self.player.nth = nth;
        let Some(index) = self.tracks_shown().get(nth).copied() else { return };
        if self.player.tab == Tab::List {
            self.tune(Tune::Jump { index });
        } else if let Some(track) = self.tracks().get(index).cloned() {
            let tried = self.music().filter(|music| music.is_live).and_then(|music| music.index);
            let tried = tried.filter(|tried| self.songs().get(*tried).is_some_and(|song| !self.is_kept_track(&song.from)));
            let (list, from) = with_one(self.songs(), track, tried);
            self.tune(Tune::Play { list, from });
        }
        cx.notify();
    }

    pub fn drop_track(&mut self, index: usize, cx: &mut Context<Self>) {
        match self.player.tab {
            Tab::List => self.tune(Tune::Drop { index }),
            Tab::Kept => {
                if let Some(from) = self.tracks().get(index).map(|track| track.from.clone()) {
                    self.tune(Tune::Forget { from });
                }
            }
            Tab::Stations => {}
        }
        cx.notify();
    }

    pub fn keep_track(&mut self, track: Track, cx: &mut Context<Self>) {
        self.tune(if self.is_kept_track(&track.from) { Tune::Forget { from: track.from } } else { Tune::Keep(track) });
        cx.notify();
    }

    // The one that is on. What a station says it plays isn't what is kept, but the station.
    pub fn keep_what_is_on(&mut self, cx: &mut Context<Self>) {
        let on = self.music().and_then(|music| music.index);
        if let Some(track) = on.and_then(|index| self.songs().get(index)).cloned() {
            self.keep_track(track, cx);
        }
    }

    pub fn is_on_kept(&self) -> bool {
        self.music().and_then(|music| music.now.as_ref()).is_some_and(|track| self.is_kept_track(&track.from))
    }

    pub fn choose_music(&mut self, folders: bool, cx: &mut Context<Self>) {
        let chosen = cx.prompt_for_paths(PathPromptOptions { files: !folders, directories: folders, multiple: true, prompt: None });
        cx.spawn(async move |desk, cx| {
            if let Ok(Ok(Some(paths))) = chosen.await {
                _ = desk.update(cx, |desk, cx| desk.add_music(paths.into_iter().map(|path| path.to_string_lossy().into_owned()).collect(), cx));
            }
        })
        .detach();
    }

    pub fn add_music(&mut self, from: Vec<String>, cx: &mut Context<Self>) {
        if !from.is_empty() {
            self.tune(Tune::Add(from));
            if self.player.tab != Tab::List {
                self.show_tracks(Tab::List, cx);
            }
        }
        cx.notify();
    }

    pub fn music_volume(&self) -> f32 {
        if let Some((Slide::Volume, to)) = self.player.holds { to * 100.0 } else { self.volume_of(Some(MUSIC)) }
    }

    // ---- dragging ----

    pub fn take_slide(&mut self, slide: Slide, at: (f32, f32), cx: &mut Context<Self>) {
        self.hand = Some(Hand::Music(slide));
        self.drag_slide(slide, at, cx);
    }

    pub(super) fn drag_slide(&mut self, slide: Slide, (x, y): (f32, f32), cx: &mut Context<Self>) {
        let Some(track) = self.player.spots.borrow().get(&slide).copied() else { return };
        let along = if let Slide::Band(_) = slide { 1.0 - (y - track.y) / track.h } else { (x - track.x) / track.w };
        let along = along.clamp(0.0, 1.0);
        self.player.holds = Some((slide, along));
        match slide {
            // It goes there once it is let go: every step would begin the song anew.
            Slide::Seek => {}
            Slide::Volume => self.turn_volume(Some(MUSIC), along * 100.0, cx),
            Slide::Band(nth) => {
                let to = (along * 2.0 * BAND - BAND).round();
                let bands = self.music().map(|music| music.bands.clone()).unwrap_or_default();
                if bands.get(nth).is_some_and(|is| *is != to) {
                    let bands = bands.into_iter().enumerate().map(|(at, is)| if at == nth { to } else { is }).collect();
                    self.tune(Tune::Bands(bands));
                }
            }
        }
        cx.notify();
    }

    pub(super) fn drop_slide(&mut self, lands: bool, cx: &mut Context<Self>) {
        let held = self.player.holds.take();
        let length = self.music().and_then(|music| music.now.as_ref()?.length);
        if let (Some((Slide::Seek, along)), Some(length), true) = (held, length, lands) {
            self.tune(Tune::Seek { seconds: length * f64::from(along) });
        }
        cx.notify();
    }

    // ---- keys ----

    fn music_in_use(&self) -> bool {
        let in_use = self.panes.iter().find(|pane| Some(pane.id) == self.in_use && pane.closed.is_none());
        self.is_in_panes() && self.shows_screen(Screen::Music) && in_use.is_some_and(|pane| pane.screen == Some(Screen::Music))
    }

    pub(super) fn types_in_music(&self) -> bool {
        self.player.is_typing && self.music_in_use()
    }

    pub(super) fn press_in_music(&mut self, press: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        let held = press.keystroke.modifiers;
        if !self.music_in_use() || held.alt || held.control || held.platform {
            return false;
        }
        let key = press.keystroke.key.as_str();
        let shown = self.tracks_shown();
        match key {
            "down" | "up" => {
                let nth = if key == "down" { self.player.nth + 1 } else { self.player.nth.saturating_sub(1) };
                self.player.nth = nth.min(shown.len().saturating_sub(1));
                self.player.scroll.scroll_to_item(self.player.nth, ScrollStrategy::Center);
            }
            "enter" if self.player.is_typing && is_link(&self.player.typed) => {
                self.add_music(vec![self.player.typed.clone()], cx);
                self.type_in_music(false, cx);
            }
            "enter" => {
                self.play_track(self.player.nth, cx);
                self.player.is_typing = false;
            }
            _ if self.player.is_typing => return false,
            "space" => self.press_music("play-pause", cx),
            "n" => self.press_music("next", cx),
            "p" => self.press_music("previous", cx),
            "left" => self.seek_by(-STEP),
            "right" => self.seek_by(STEP),
            "-" => self.turn_volume(Some(MUSIC), self.volume_of(Some(MUSIC)) - LOUDER, cx),
            "=" | "+" => self.turn_volume(Some(MUSIC), self.volume_of(Some(MUSIC)) + LOUDER, cx),
            "s" => self.shuffle(cx),
            "r" => self.repeat(cx),
            "k" => self.keep_what_is_on(cx),
            "/" => self.type_in_music(true, cx),
            "tab" => self.show_tracks(
                match self.player.tab {
                    Tab::List => Tab::Stations,
                    Tab::Stations => Tab::Kept,
                    Tab::Kept => Tab::List,
                },
                cx,
            ),
            "delete" => {
                if let Some(index) = shown.get(self.player.nth).copied() {
                    self.drop_track(index, cx);
                    self.player.nth = self.player.nth.min(shown.len().saturating_sub(2));
                }
            }
            _ => return false,
        }
        cx.notify();
        true
    }

    // ---- the small one ----

    // There is something to play or go on with, and it isn't on the screen already.
    pub(super) fn keep_small_player(&mut self) {
        let is_full = self.view == View::Panes && self.panes.iter().any(|pane| pane.closed.is_none() && pane.screen == Some(Screen::Music));
        let has = self.music().is_some_and(|music| music.now.is_some());
        self.player.small.go(has && !is_full);
    }

    // Right of the bar, on the same line, as far as there is room.
    pub(super) fn small_player_at(&self, dock: Rect) -> Option<Rect> {
        let at = Rect { x: dock.x + dock.w + 10.0, w: SMALL, ..dock };
        (self.player.small.now() > 0.0 && at.x + at.w <= self.space.0 - INSET).then_some(at)
    }

    pub(super) fn draw_small_player(&self, at: Rect, cx: &mut Context<Self>) -> Option<AnyElement> {
        let music = self.music()?;
        let track = music.now.as_ref()?;
        let key = |id: &'static str, sign: &'static str| {
            row()
                .id(id)
                .justify_center()
                .size(px(32.0))
                .flex_none()
                .rounded(corners(border() + 6.0))
                .cursor_pointer()
                .hover(|key| key.bg(colours().hover))
                .child(icon(sign, 1.1, colours().ink))
                .on_click(cx.listener(move |desk, _, _, cx| desk.press_music(id, cx)))
        };
        let plays = if music.is_playing { "pause" } else { "play" };
        let song = row()
            .id("to the music")
            .flex_1()
            .min_w_0()
            .h_full()
            .gap(px(10.0))
            .cursor_pointer()
            .child(self.draw_cover(track, at.h - 16.0))
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .child(one_line(strong(track.song.title.clone(), 0.92)))
                    .children(by_whom(track).map(|by| one_line(words(by, 0.84).text_color(colours().ink_soft)))),
            )
            .on_click(cx.listener(|desk, _, _, cx| desk.go_or_do(Do::new("open").with(MUSIC), cx)));
        let player = at_rect(surface(false), at)
            .occlude()
            .shadow(shadow())
            .opacity(self.player.small.now())
            .flex()
            .items_center()
            .px(px(8.0))
            .gap(px(2.0))
            .child(song)
            .child(key("play-pause", plays))
            .child(key("next", "next"));
        Some(player.into_any_element())
    }

    pub fn draw_cover(&self, track: &Track, size: f32) -> Div {
        let cover = div().size(px(size)).flex_none().rounded(small_corners(size * 0.14)).overflow_hidden();
        match &track.cover {
            Some(file) => cover.child(img(std::path::PathBuf::from(file)).size_full().object_fit(ObjectFit::Cover)),
            None => cover.child(self.draw_sign(&Do::new("open").with(MUSIC), size)),
        }
    }
}

// Whose it is, or the station it comes from.
pub fn by_whom(track: &Track) -> Option<String> {
    let by = Some(track.song.by.clone()).filter(|by| !by.is_empty());
    match (by, track.album.clone().filter(|album| !album.is_empty())) {
        (Some(by), Some(album)) => Some(format!("{by}, {album}")),
        (by, album) => by.or(album),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bombers_shared::Song;

    fn track(name: &str) -> Track {
        Track { from: format!("https://{name}"), song: Song { title: name.into(), by: "Somebody".into() }, album: None, cover: None, length: None }
    }

    #[test]
    fn a_station_that_was_only_tried_makes_way() {
        let songs = [track("one"), track("two")];
        let (list, at) = with_one(&songs, track("lofi"), None);
        assert_eq!((list.len(), at, list[2].song.title.as_str()), (3, 2, "lofi"));
        let (list, at) = with_one(&list, track("jazz"), Some(2));
        assert_eq!((list.len(), at, list[2].song.title.as_str()), (3, 2, "jazz"));
        // One that is there already isn't put there twice.
        assert_eq!(with_one(&list, track("one"), Some(2)), (list.clone(), 0));
    }

    #[test]
    fn a_search_keeps_where_each_one_is() {
        let songs = [track("Rain"), track("Sun"), track("More rain")];
        assert_eq!(matching(&songs, "rain"), [0, 2]);
        assert_eq!(matching(&songs, ""), [0, 1, 2]);
        assert_eq!(matching(&songs, "somebody"), [0, 1, 2]);
        assert!(is_link("HTTPS://radio") && !is_link("http"));
    }

    #[test]
    fn whose_it_is_goes_before_what_it_is_from() {
        let mut one = track("Rain");
        assert_eq!(by_whom(&one).as_deref(), Some("Somebody"));
        one.album = Some("Weather".into());
        assert_eq!(by_whom(&one).as_deref(), Some("Somebody, Weather"));
        one.song.by.clear();
        assert_eq!(by_whom(&one).as_deref(), Some("Weather"));
    }
}
