// Bombers' brain is a program of its own. It keeps the settings, the themes and the keys, and has the one list of what can be
// done. This is the line to it, and what it last said.

use std::path::PathBuf;
use std::time::Duration;

use bombers_shared::{Ask, Choice, Do, Heard, Home, Key, Look, OPEN, State, Takes, Talk, Tell};
use futures::channel::mpsc::{UnboundedReceiver, unbounded};
use futures::future::{Either, select};
use futures::{FutureExt, StreamExt};
use gpui::{BackgroundExecutor, Keystroke, Task};

use crate::desk::{GAME, GAME_NAME};
use crate::old;
use crate::screens::Screen;
use crate::settings::write;

// The first frame already looks the way it was chosen. With a copy of that it doesn't wait long.
const WAITS: Duration = Duration::from_secs(1);
const WAITS_LONGEST: Duration = Duration::from_secs(6);
const COPIED_AFTER: Duration = Duration::from_millis(500);

// What is over once.
const DOES: [&str; 15] = [
    "home", "game", "panes", "close", "split", "expand", "arrange", "widgets", "pictures", "wallpaper", "undo", "redo", "minimize", "maximize", "quit",
];

pub struct Brain {
    talk: Option<Talk>,
    pub state: State,
    pub is_here: bool,
    last: u64,
    // Said, with no answer yet. Only the newest for each thing: an older one has nothing left to say.
    unanswered: Vec<(u64, Ask)>,
    // Asked of the window before it was there.
    pub early: Vec<(u64, Do)>,
    copying: Option<Task<()>>,
}

#[derive(Debug, PartialEq)]
pub enum News {
    Changed,
    Do(u64, Do),
    Done(Option<String>),
    Lost(String),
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
    look.can.insert("play".into(), vec![Choice::new(GAME, GAME_NAME, "")]);
    look
}

// The self-check has a brain of its own, new every time.
pub fn home() -> anyhow::Result<Home> {
    if !crate::is_checking() {
        return Home::find();
    }
    Home::new(crate::saves().join(format!("bombers-{}", std::process::id())))
}

// It lies beside this program, or where a terminal finds it.
pub fn program() -> PathBuf {
    if crate::check::asked() == "--check-alone" { "no-such-program".into() } else { bombers_shared::program() }
}

impl Brain {
    fn new(state: State) -> Brain {
        Brain { talk: None, state, is_here: false, last: 0, unanswered: Vec::new(), early: Vec::new(), copying: None }
    }

    // Comes back once it is known what everything looks like, or that it takes too long.
    pub async fn open(executor: BackgroundExecutor) -> (Brain, UnboundedReceiver<Heard>) {
        let saved = std::fs::read(copy()).ok().and_then(|saved| serde_json::from_slice(&saved).ok());
        let longest = if saved.is_some() { WAITS } else { WAITS_LONGEST };
        let nothing = State { list: Vec::new(), chosen: Default::default(), themes: Vec::new() };
        let mut brain = Brain::new(saved.unwrap_or(nothing));
        let (tell, mut heard) = unbounded();
        let hears = move |heard| drop(tell.unbounded_send(heard));
        match home().and_then(|home| Talk::open(home, &program(), look(), hears)) {
            Ok(talk) => brain.talk = Some(talk),
            Err(why) => eprintln!("Bombers can't be reached: {why:#}"),
        }
        let began = std::time::Instant::now();
        let mut late = executor.timer(longest).fuse();
        while !(brain.is_here && brain.is_settled()) {
            match select(heard.next(), &mut late).await {
                Either::Left((Some(said), _)) => match brain.hear(said) {
                    News::Do(n, what) => brain.early.push((n, what)),
                    News::Done(Some(trouble)) => eprintln!("{trouble}"),
                    News::Lost(why) => {
                        eprintln!("{why}");
                        break;
                    }
                    News::Changed | News::Done(None) => {}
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
                return News::Lost(why);
            }
            Heard::Tell(tell) => tell,
        };
        match tell {
            Tell::State(state) => {
                self.state = state;
                self.is_here = true;
                if let Some(bring) = old::settings() {
                    self.say(|n| Ask::Bring { n, bring });
                }
                // What was chosen while it was away.
                for (_, ask) in &self.unanswered {
                    self.send(ask.clone());
                }
            }
            Tell::List(list) => self.state.list = list,
            Tell::Themes(themes) => self.state.themes = themes,
            Tell::Chosen(chosen) => self.state.chosen = chosen,
            Tell::Do { n, what } => return News::Do(n, what),
            Tell::Done { n, trouble } => {
                let answered = self.unanswered.extract_if(.., |(asked, _)| *asked == n).next();
                if let Some((_, Ask::Bring { .. })) = answered {
                    old::is_moved();
                }
                return News::Done(trouble);
            }
            Tell::Refused(why) => return News::Lost(why),
        }
        News::Changed
    }

    fn say(&mut self, ask: impl FnOnce(u64) -> Ask) {
        self.last += 1;
        self.unanswered.push((self.last, ask(self.last)));
    }

    fn send(&self, ask: Ask) {
        if let Some(talk) = &self.talk {
            talk.say(ask);
        }
    }

    // It is kept until the brain is there.
    pub fn choose(&mut self, what: Do) {
        let is_same = |ask: &Ask| matches!(ask, Ask::Do { what: was, .. } if was.id == what.id && was.for_app == what.for_app);
        self.unanswered.retain(|(_, ask)| !is_same(ask));
        self.say(|n| Ask::Do { n, what });
        if let Some((_, ask)) = self.unanswered.last().filter(|_| self.is_here) {
            self.send(ask.clone());
        }
    }

    pub fn answer(&self, n: u64, trouble: Option<String>) {
        self.send(Ask::Done { n, trouble });
    }

    // While something is unanswered, what it says is chosen can be a step behind the hand.
    pub fn is_settled(&self) -> bool {
        self.unanswered.is_empty()
    }

    pub fn does(&self, key: &Keystroke) -> Option<&Do> {
        let held = key.modifiers;
        if held.platform {
            return None;
        }
        let held = [(held.control, "ctrl-"), (held.alt, "alt-"), (held.shift, "shift-")];
        let held: String = held.iter().filter(|(held, _)| *held).map(|(_, name)| *name).collect();
        let key: Key = format!("{held}{}", key.key).parse().ok()?;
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
        Brain::new(State { list: Vec::new(), chosen: chosen("happy-mask"), themes: Vec::new() })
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
    fn a_theme_for_one_app_is_not_the_theme_for_everything() {
        let mut brain = brain();
        brain.choose(Do::new("theme").with("nord"));
        brain.choose(Do::new("theme").with("white").for_app("food"));
        assert_eq!(brain.unanswered.len(), 2);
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
