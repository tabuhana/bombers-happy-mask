// The built-in parts a pane can hold, each with a small face for Home.

pub mod calendar;
pub mod choose;
pub mod clock;
pub mod fitness;
pub mod habits;
pub mod money;
mod monitor;
pub mod moods;
mod music;
pub mod scenes;
pub mod weather;

use serde::{Deserialize, Serialize};

use gpui::{AnyElement, App, ClickEvent, Context, SharedString, Window, rgb, rgba};

use crate::board::{Face, Size};
use crate::desk::Desk;
use crate::theme::Sheet;

// Boards from before these were real still open: what was on them is now the part that does it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Screen {
    #[serde(alias = "Gifts", alias = "Piranesi")]
    Notebook,
    Calendar,
    Habits,
    Moods,
    Clock,
    Money,
    #[serde(alias = "Food")]
    Fitness,
    Weather,
    Music,
    Terminal,
    Monitor,
}

// What a press does. Whatever it lies on may take presses too, and doesn't get this one.
pub fn listens<F: Fn(&mut Desk, &mut Context<Desk>) + 'static>(cx: &Context<Desk>, does: F) -> impl Fn(&ClickEvent, &mut Window, &mut App) + use<F> {
    let desk = cx.weak_entity();
    move |_, _, cx| {
        cx.stop_propagation();
        let _ = desk.update(cx, |desk, cx| does(desk, cx));
    }
}

fn id_of(what: &str, id: &str) -> SharedString {
    format!("{what} {id}").into()
}

impl Screen {
    pub const ALL: [Screen; 11] = [
        Screen::Notebook,
        Screen::Calendar,
        Screen::Habits,
        Screen::Moods,
        Screen::Clock,
        Screen::Money,
        Screen::Fitness,
        Screen::Weather,
        Screen::Music,
        Screen::Terminal,
        Screen::Monitor,
    ];

    // The rest are only opened.
    pub fn has_widget(self) -> bool {
        self != Screen::Terminal
    }

    // The looks its widget comes in, and the sizes of each.
    pub fn faces(self) -> &'static [Face] {
        match self {
            Screen::Moods | Screen::Terminal | Screen::Monitor => &[Face::Plain],
            _ => &[Face::Plain, Face::Scene],
        }
    }

    pub fn sizes(self, face: Face) -> &'static [Size] {
        match (face, self) {
            (Face::Scene, Screen::Money | Screen::Fitness) => &[Size::Small, Size::Wide],
            (Face::Scene, Screen::Notebook) => &[Size::Small, Size::Big],
            _ => &Size::ALL,
        }
    }

    // What Bombers knows it by. It is also what is locked.
    pub fn id(self) -> &'static str {
        match self {
            Screen::Notebook => "notebook",
            Screen::Calendar => "calendar",
            Screen::Habits => "habits",
            Screen::Moods => "moods",
            Screen::Clock => "clock",
            Screen::Money => "money",
            Screen::Fitness => "fitness",
            Screen::Weather => "weather",
            Screen::Music => "music",
            Screen::Terminal => "terminal",
            Screen::Monitor => "monitor",
        }
    }

    pub fn of(id: &str) -> Option<Screen> {
        // A theme of its own was once given to the food calendar.
        let id = if id == "food" { "fitness" } else { id };
        Screen::ALL.into_iter().find(|screen| screen.id() == id)
    }

    pub fn name(self) -> &'static str {
        match self {
            Screen::Notebook => "Notebook",
            Screen::Calendar => "Calendar",
            Screen::Habits => "Habits",
            Screen::Moods => "Moods",
            Screen::Clock => "Clock",
            Screen::Money => "Money",
            Screen::Fitness => "Fitness",
            Screen::Weather => "Weather",
            Screen::Music => "Music",
            Screen::Terminal => "Terminal",
            Screen::Monitor => "Monitor",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Screen::Notebook => "book",
            Screen::Calendar => "calendar",
            Screen::Habits => "flame",
            Screen::Moods => "smile",
            Screen::Clock => "time",
            Screen::Money => "wallet",
            Screen::Fitness => "dumbbell",
            Screen::Weather => "rain",
            Screen::Music => "music",
            Screen::Terminal => "terminal",
            Screen::Monitor => "monitor",
        }
    }

    // Its own paper and inks, for the look that lets every app have them. The rest always have the theme's.
    pub fn sheet(self) -> Option<Sheet> {
        let note = Sheet {
            top: rgb(0xFBF8F2),
            end: rgb(0xFBF8F2),
            ink: rgb(0x2B2522),
            soft: rgb(0x7F7166),
            edge: rgb(0xB5A89C),
            card: rgb(0xFFFFFF),
            tint: rgb(0xF2EADF),
            tint_on: rgb(0xE5D9C8),
            mark: rgb(0xB5643C),
            red: rgb(0xB9504A),
            orange: rgb(0xD9A27C),
            yellow: rgb(0xF2BE57),
            green: rgb(0x4F7A5B),
            blue: rgb(0x4C7391),
            magenta: rgb(0x74588F),
        };
        Some(match self {
            Screen::Terminal | Screen::Monitor | Screen::Music | Screen::Clock => return None,
            Screen::Notebook => note,
            Screen::Calendar => Sheet {
                top: rgb(0xFBF3EC),
                end: rgb(0xFBF3EC),
                soft: rgb(0x7C6F68),
                edge: rgb(0xEADFD6),
                mark: rgb(0xB9603F),
                orange: rgb(0xB9603F),
                ..note
            },
            Screen::Habits | Screen::Fitness => Sheet {
                top: rgb(0xF2F4EC),
                end: rgb(0xF2F4EC),
                ink: rgb(0x27321F),
                soft: rgb(0x6B7660),
                edge: rgb(0xE2E7D8),
                tint_on: rgb(0xDDE8CC),
                mark: rgb(0x5E8A3C),
                ..note
            },
            Screen::Money => Sheet {
                top: rgb(0xF4F2EA),
                end: rgb(0xF4F2EA),
                ink: rgb(0x26302E),
                soft: rgb(0x68736E),
                edge: rgb(0xE0DED0),
                tint: rgb(0xE9E7DA),
                tint_on: rgb(0xDAD9C6),
                mark: rgb(0x2F7468),
                ..note
            },
            Screen::Moods => Sheet {
                top: rgb(0xF6F2FB),
                end: rgb(0xF6F2FB),
                ink: rgb(0x342B48),
                soft: rgb(0x7C7193),
                edge: rgb(0xE6DEF1),
                tint: rgb(0xEAE4F2),
                mark: rgb(0x7A5CC2),
                yellow: rgb(0xF2BE57),
                green: rgb(0x9FCB8C),
                blue: rgb(0x93B6DC),
                magenta: rgb(0xB9A3DD),
                red: rgb(0xE39191),
                ..note
            },
            Screen::Weather => Sheet {
                top: rgb(0x1F3760),
                end: rgb(0x2D5784),
                ink: rgb(0xF3F7FC),
                soft: rgb(0xC9D8EA),
                edge: rgba(0xD6E4F538),
                card: rgb(0x1A2F54),
                tint: rgba(0x05122859),
                tint_on: rgb(0x46709E),
                blue: rgb(0x8EC5F2),
                yellow: rgb(0xF6C677),
                ..note
            },
        })
    }

    // A page of the notebook and a terminal are drawn by the widget or the pane they are in.
    pub fn face(self, desk: &Desk, room: (f32, f32), cx: &mut Context<Desk>) -> Option<AnyElement> {
        match self {
            Screen::Calendar => Some(calendar::face(desk, room, cx)),
            Screen::Habits => Some(habits::face(desk, room, cx)),
            Screen::Moods => Some(moods::face(desk, room, cx)),
            Screen::Clock => Some(clock::face(desk, room, cx)),
            Screen::Money => Some(money::face(desk, room, cx)),
            Screen::Fitness => Some(fitness::face(desk, room, cx)),
            Screen::Weather => Some(weather::face(desk, room, cx)),
            Screen::Monitor => Some(monitor::face(desk, room.1)),
            Screen::Music => Some(music::face(desk, room.1, cx)),
            Screen::Notebook | Screen::Terminal => None,
        }
    }

    // The whole part, laid out for the size of its pane.
    pub fn full(self, pane: u32, (w, h): (f32, f32), desk: &Desk, cx: &mut Context<Desk>) -> Option<AnyElement> {
        match self {
            Screen::Calendar => Some(calendar::full(pane, (w, h), desk, cx)),
            Screen::Habits => Some(habits::full(pane, (w, h), desk, cx)),
            Screen::Moods => Some(moods::full((w, h), desk, cx)),
            Screen::Clock => Some(clock::full((w, h), desk, cx)),
            Screen::Money => Some(money::full((w, h), desk, cx)),
            Screen::Fitness => Some(fitness::full((w, h), desk, cx)),
            Screen::Weather => Some(weather::full((w, h), desk, cx)),
            Screen::Monitor => Some(monitor::full(w, h, desk)),
            Screen::Music => Some(music::full(w, h, desk, cx)),
            Screen::Notebook | Screen::Terminal => None,
        }
    }
}
