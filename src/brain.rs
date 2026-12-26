// Bombers' brain is a program of its own. It keeps the settings, the themes and the keys, and has the one list of what can be
// done. This is the line to it, and what it last said.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

use bombers_shared::parts::Notice;
use bombers_shared::see::{See, Seen};
use bombers_shared::{Ask, Choice, Do, Heard, Home, Key, Lock, Look, Mixer, OPEN, Press, Sound, State, Takes, Talk, Tell};
use futures::channel::mpsc::{UnboundedReceiver, unbounded};
use futures::future::{Either, select};
use futures::{FutureExt, StreamExt};
use gpui::{BackgroundExecutor, Keystroke, Task};
use serde_json::Value;

use crate::screens::Screen;
use crate::settings::write;

// The first frame already looks the way it was chosen. With a copy of that it doesn't wait long.
const WAITS: Duration = Duration::from_secs(1);
const WAITS_LONGEST: Duration = Duration::from_secs(6);
const COPIED_AFTER: Duration = Duration::from_millis(500);

// What is over once.
const DOES: [&str; 21] = [
    "home", "apps", "game", "panes", "close", "split", "expand", "arrange", "widgets", "pictures", "wallpaper", "undo", "redo", "bottom-bar", "keys",
    "screensaver", "locks", "minimize", "maximize", "close-window", "start",
];

pub struct Brain {
    talk: Option<Talk>,
    pub state: State,
    pub is_here: bool,
    last: u64,
    // Said, with no answer yet. Only the newest for each thing: an older one has nothing left to say.
    unanswered: Vec<(u64, Do)>,
    // Asked of the window before it was there.
    pub early: Vec<(u64, Do)>,
    // What it was told can be heard here.
    sounds: Vec<Sound>,
    // What it was told is looked at here, and what it last said of each.
    sees: Vec<See>,
    seen: BTreeMap<See, Seen>,
    copying: Option<Task<()>>,
}

#[derive(Debug, PartialEq)]
pub enum News {
    Changed,
    Nothing,
    Do(u64, Do),
    Done(u64, Option<String>),
    // A reminder, or a timer that ended.
    Notice(Notice),
    // What was new in what was written has these ids now, in turn.
    Wrote(u64, Vec<Option<String>>),
    // What the game had saved in the Bombers from before, by its files' names. `Done` comes after it.
    OldSaves(u64, BTreeMap<String, Value>),
    Mixed,
    Seen(See),
    // The play key, and the ones beside it, for a sound of ours.
    Press(String, Press),
    Lost(String),
    // Come to the front.
    Show,
    Quit,
}

// The last thing it said, for when it can't start.
fn copy() -> PathBuf {
    crate::saves().join("bombers.json")
}

fn look() -> Look {
    let mut look = Look::default();
    for id in DOES {
        look.can.insert(id.into(), Vec::new());
    }
    look.can.insert(OPEN.into(), Screen::ALL.map(|screen| Choice::new(screen.id(), screen.name(), "")).into());
    let games = crate::games();
    look.can.insert("play".into(), games.iter().map(|game| Choice::new(&game.id, &game.name, "")).collect());
    look.games = games.into_iter().filter(|game| game.is_ours()).map(|game| game.id).collect();
    look
}

// The self-check has a brain of its own, new every time.
pub fn home() -> anyhow::Result<Home> {
    if !crate::is_checking() {
        return Home::find();
    }
    Home::new(crate::saves().join(format!("bombers-{}", std::process::id())))
}

// It lies beside this program.
pub fn program() -> PathBuf {
    if crate::check::asked() == "--check-alone" { "no-such-program".into() } else { bombers_shared::program() }
}

// A press the way the brain writes a key. With the Windows key held it is none of ours.
pub fn written(press: &Keystroke) -> Option<String> {
    let held = press.modifiers;
    let names = [(held.control, "ctrl-"), (held.alt, "alt-"), (held.shift, "shift-")];
    let names: String = names.iter().filter(|(held, _)| *held).map(|(_, name)| *name).collect();
    (!held.platform).then(|| format!("{names}{}", press.key))
}

// Before the brain is asked, what it said last time.
pub fn remembered() -> State {
    saved().unwrap_or_else(nothing)
}

// Nothing in it is unlocked any more.
fn saved() -> Option<State> {
    let state: State = serde_json::from_slice(&std::fs::read(copy()).ok()?).ok()?;
    Some(State { lock: state.lock.closed(), ..state })
}

pub fn nothing() -> State {
    State { list: Vec::new(), chosen: Default::default(), themes: Vec::new(), mixer: Mixer::default(), lock: Lock::default() }
}

impl Brain {
    fn new(state: State) -> Brain {
        Brain { talk: None, state, is_here: false, last: 0, unanswered: Vec::new(), early: Vec::new(), sounds: Vec::new(), sees: Vec::new(), seen: BTreeMap::new(), copying: None }
    }

    // Comes back once it is known what everything looks like, or that it takes too long.
    pub async fn open(executor: BackgroundExecutor) -> (Brain, UnboundedReceiver<Heard>) {
        let saved = saved();
        let longest = if saved.is_some() { WAITS } else { WAITS_LONGEST };
        let mut brain = Brain::new(saved.unwrap_or_else(nothing));
        let (tell, mut heard) = unbounded();
        let hears = move |heard| drop(tell.unbounded_send(heard));
        match home().and_then(|home| Talk::open(home, &program(), Some(look()), hears)) {
            Ok(talk) => brain.talk = Some(talk),
            Err(why) => eprintln!("Bombers can't be reached: {why:#}"),
        }
        let began = std::time::Instant::now();
        let mut late = executor.timer(longest).fuse();
        while !brain.is_here {
            match select(heard.next(), &mut late).await {
                Either::Left((Some(said), _)) => match brain.hear(said) {
                    News::Do(n, what) => brain.early.push((n, what)),
                    News::Done(_, Some(trouble)) => eprintln!("{trouble}"),
                    News::Lost(why) => {
                        eprintln!("{why}");
                        break;
                    }
                    // There is no window yet to close.
                    News::Quit => std::process::exit(0),
                    News::Changed | News::Nothing | News::Done(_, None) | News::Notice(_) | News::Wrote(..) | News::OldSaves(..) | News::Mixed | News::Seen(_) | News::Press(..) | News::Show => {}
                },
                _ => break,
            }
        }
        if crate::is_checking() {
            eprintln!("[test] the brain answered after {} ms", began.elapsed().as_millis());
        }
        (brain, heard)
    }

    pub fn hear(&mut self, heard: Heard) -> News {
        let tell = match heard {
            Heard::Lost(why) => {
                self.is_here = false;
                // Nobody is there to say what is still open, or what plays.
                self.state.lock = std::mem::take(&mut self.state.lock).closed();
                self.hide_locked();
                self.seen.retain(|see, _| *see == See::Weather);
                return News::Lost(why);
            }
            Heard::Tell(tell) => tell,
        };
        match tell {
            Tell::State(state) => {
                self.state = state;
                self.is_here = true;
                // What was chosen while it was away.
                for (n, what) in &self.unanswered {
                    self.send(Ask::Do { n: *n, what: what.clone() });
                }
                self.send(Ask::Sounds(self.sounds.clone()));
                self.send(Ask::Sees(self.sees.clone()));
                self.hide_locked();
            }
            Tell::Lock(lock) => {
                self.state.lock = lock;
                self.hide_locked();
            }
            Tell::Seen { see, seen } => {
                // The last words of something nobody looks at any more.
                if !self.sees.contains(&see) {
                    return News::Nothing;
                }
                self.seen.insert(see.clone(), *seen);
                return News::Seen(see);
            }
            Tell::List(list) => self.state.list = list,
            Tell::Themes(themes) => self.state.themes = themes,
            Tell::Chosen(chosen) => self.state.chosen = chosen,
            Tell::Mixer(mixer) => {
                self.state.mixer = mixer;
                return News::Mixed;
            }
            Tell::Press { id, press } => return News::Press(id, press),
            Tell::Do { n, what } => return News::Do(n, what),
            Tell::Done { n, trouble } => {
                self.unanswered.retain(|(asked, _)| *asked != n);
                return News::Done(n, trouble);
            }
            // An AI's answer. There is no pane for it yet.
            Tell::Words { .. } => return News::Nothing,
            Tell::Wrote { n, ids } => return News::Wrote(n, ids),
            Tell::OldSaves { n, saves } => return News::OldSaves(n, saves),
            // It has rung already.
            Tell::Notice(notice) => return News::Notice(notice),
            Tell::Show => return News::Show,
            Tell::Quit => return News::Quit,
            Tell::Refused(why) => return News::Lost(why),
        }
        News::Changed
    }

    fn send(&self, ask: Ask) {
        if let Some(talk) = &self.talk {
            talk.say(ask);
        }
    }

    // It is kept until the brain is there.
    pub fn choose(&mut self, what: Do) {
        self.unanswered.retain(|(_, was)| was.id != what.id || was.for_app != what.for_app);
        self.last += 1;
        self.unanswered.push((self.last, what.clone()));
        if self.is_here {
            self.send(Ask::Do { n: self.last, what });
        }
    }

    // Something that can't wait for it: whether the brain is there to hear it. What is wrong with it comes back like the rest.
    pub fn ask(&mut self, ask: impl FnOnce(u64) -> Ask) -> bool {
        self.ask_for(ask).is_some()
    }

    // The same, with the number its answer will have.
    pub fn ask_for(&mut self, ask: impl FnOnce(u64) -> Ask) -> Option<u64> {
        self.is_here.then(|| {
            self.last += 1;
            self.send(ask(self.last));
            self.last
        })
    }

    // Link may have added some since. When it did, the list comes again.
    pub fn look_for_apps(&self) {
        if self.is_here {
            self.send(Ask::Apps);
        }
    }

    // All that is on the screen now of what it knows. Said only when that is something else than before.
    pub fn see(&mut self, mut sees: Vec<See>) {
        sees.retain(|see| self.state.lock.shows(see.section()));
        sees.sort();
        if self.sees != sees {
            self.sees = sees;
            // These two are still worth showing until they are said again.
            self.seen.retain(|see, _| self.sees.contains(see) || matches!(see, See::Weather | See::Music));
            if self.is_here {
                self.send(Ask::Sees(self.sees.clone()));
            }
        }
    }

    pub fn seen(&self, see: &See) -> Option<&Seen> {
        self.seen.get(see)
    }

    pub fn forget(&mut self, see: &See) {
        self.seen.remove(see);
    }

    fn hide_locked(&mut self) {
        let lock = &self.state.lock;
        self.seen.retain(|see, _| lock.shows(see.section()));
    }

    pub fn say_sounds(&mut self, sounds: Vec<Sound>) {
        if self.sounds != sounds {
            self.sounds = sounds;
            self.send(Ask::Sounds(self.sounds.clone()));
        }
    }

    // How loud to play it, from 0 to 1. None is not known yet: the brain is there, and hasn't heard of it.
    pub fn level(&self, id: &str) -> Option<f64> {
        let mixer = &self.state.mixer;
        (!self.is_here || mixer.level(id).is_some()).then(|| mixer.plays_at(id))
    }

    pub fn answer(&self, n: u64, trouble: Option<String>) {
        self.send(Ask::Done { n, trouble });
    }

    // What was last chosen for that, while the brain hasn't said so back.
    pub fn waits(&self, id: &str, for_app: Option<&str>) -> Option<&str> {
        self.unanswered.iter().find(|(_, what)| what.id == id && what.for_app.as_deref() == for_app)?.1.with.as_deref()
    }

    // While something is unanswered, what it says is chosen can be a step behind the hand.
    pub fn is_settled(&self) -> bool {
        self.unanswered.is_empty()
    }

    pub fn does(&self, key: &Keystroke) -> Option<&Do> {
        let key: Key = written(key)?.parse().ok()?;
        self.state.chosen.keys.get(&key)
    }

    // How far a setting goes. Only the brain knows.
    pub fn range(&self, id: &str) -> Option<(f32, f32)> {
        match self.state.list.iter().find(|thing| thing.id == id)?.takes {
            Takes::Number { least, most } => Some((least as f32, most as f32)),
            _ => None,
        }
    }

    pub fn keep_copy(&mut self, executor: &BackgroundExecutor) {
        if !self.is_here {
            return;
        }
        let (state, wait) = (self.state.clone(), executor.timer(COPIED_AFTER));
        // One that is still waiting is dropped with its task.
        self.copying = Some(executor.spawn(async move {
            wait.await;
            if let Err(error) = write(&copy(), &state) {
                eprintln!("what Bombers said could not be kept: {error}");
            }
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bombers_shared::Chosen;

    fn chosen(theme: &str) -> Chosen {
        let mut chosen = Chosen::default();
        chosen.values.insert("theme".into(), bombers_shared::Value::Word(theme.into()));
        chosen
    }

    fn brain() -> Brain {
        Brain::new(State { list: Vec::new(), chosen: chosen("happy-mask"), themes: Vec::new(), mixer: Mixer::default(), lock: Lock::default() })
    }

    #[test]
    fn a_slider_waits_for_its_own_last_answer() {
        let mut brain = brain();
        for corners in ["3", "4", "5"] {
            brain.choose(Do::new("corners").with(corners));
        }
        brain.choose(Do::new("theme").with("nord"));
        for n in [1, 2, 4] {
            brain.hear(Heard::Tell(Tell::Done { n, trouble: None }));
            assert!(!brain.is_settled());
        }
        brain.hear(Heard::Tell(Tell::Done { n: 3, trouble: None }));
        assert!(brain.is_settled());
    }

    #[test]
    fn what_is_locked_is_forgotten_and_not_asked_for() {
        let mut brain = brain();
        let monitor = || Tell::Seen { see: See::Monitor, seen: Box::new(Seen::Trouble("a word".into())) };
        brain.see(vec![See::Weather, See::Monitor]);
        assert_eq!(brain.hear(Heard::Tell(monitor())), News::Seen(See::Monitor));
        assert!(brain.seen(&See::Monitor).is_some());

        let lock = Lock { is_made: true, locked: ["monitor".to_owned()].into(), ..Lock::default() };
        brain.hear(Heard::Tell(Tell::Lock(lock)));
        assert!(brain.seen(&See::Monitor).is_none());
        brain.see(vec![See::Weather, See::Monitor]);
        assert_eq!(brain.sees, [See::Weather]);
        // One that was on its way.
        assert_eq!(brain.hear(Heard::Tell(monitor())), News::Nothing);
        assert!(brain.seen(&See::Monitor).is_none());
    }

    #[test]
    fn a_theme_for_one_app_is_not_the_theme_for_everything() {
        let mut brain = brain();
        brain.choose(Do::new("theme").with("nord"));
        brain.choose(Do::new("theme").with("white").for_app("food"));
        assert_eq!(brain.unanswered.len(), 2);
        assert_eq!((brain.waits("theme", None), brain.waits("theme", Some("food"))), (Some("nord"), Some("white")));
        assert_eq!(brain.waits("theme", Some("moods")), None);
    }

    #[test]
    fn what_was_chosen_stays_when_it_is_lost() {
        let mut brain = brain();
        brain.is_here = true;
        assert_eq!(brain.hear(Heard::Lost("gone".into())), News::Lost("gone".into()));
        assert_eq!((brain.is_here, brain.state.chosen.word("theme")), (false, Some("happy-mask")));
        brain.choose(Do::new("theme").with("nord"));
        assert!(!brain.is_settled());
    }

    #[test]
    fn a_game_is_never_louder_than_the_user_wants() {
        let mut brain = brain();
        assert_eq!(brain.level("game"), Some(1.0));
        brain.state.mixer.main = 0.0;
        assert_eq!(brain.level("game"), Some(0.0));
        brain.is_here = true;
        assert_eq!(brain.level("game"), None);
        let sound = Sound {
            id: "game".into(),
            name: "Game".into(),
            kind: bombers_shared::SoundKind::Game,
            section: None,
            is_playing: false,
            has_music: false,
            song: None,
            can: Vec::new(),
        };
        brain.state.mixer.sounds.push(bombers_shared::Level { sound, volume: 50.0, is_muted: false, level: 0.25 });
        assert_eq!(brain.level("game"), Some(0.25));
        brain.is_here = false;
        assert_eq!(brain.level("game"), Some(0.25));
    }

    #[test]
    fn a_key_is_found_however_it_was_written() {
        let mut brain = brain();
        brain.state.chosen.keys.insert("Alt+Shift+Left".parse().unwrap(), Do::new("home"));
        let pressed = |key: &'static str| Keystroke::parse(key).unwrap();
        assert_eq!(brain.does(&pressed("alt-shift-left")), Some(&Do::new("home")));
        for other in ["left", "alt-left", "a", "shift-a"] {
            assert_eq!(brain.does(&pressed(other)), None, "{other}");
        }
    }
}
