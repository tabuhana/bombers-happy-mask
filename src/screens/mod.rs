// The screens a pane can hold, each with a small face for Home. What they say is made up, from the sketch.

pub mod choose;
mod food;
mod moods;
mod notes;
mod weather;

use gpui::{AnyElement, Background, Context, linear_color_stop, linear_gradient, rgb};

use crate::desk::Desk;
use moods::Mood;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Screen {
    Gifts,
    Piranesi,
    Food,
    Weather,
    Moods,
}

// What the user has changed on the screens. Two panes on the same screen show the same thing.
pub struct Said {
    ticked: [bool; 6],
    mood: Mood,
}

impl Default for Said {
    fn default() -> Said {
        Said { ticked: [true, true, false, false, false, false], mood: Mood::Great }
    }
}

impl Screen {
    pub const ALL: [Screen; 5] = [Screen::Gifts, Screen::Piranesi, Screen::Food, Screen::Weather, Screen::Moods];

    pub fn name(self) -> &'static str {
        match self {
            Screen::Gifts => "Gift ideas",
            Screen::Piranesi => "Piranesi, reading notes",
            Screen::Food => "Food calendar",
            Screen::Weather => "Weather",
            Screen::Moods => "Moods",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Screen::Gifts | Screen::Piranesi => "note",
            Screen::Food => "food",
            Screen::Weather => "rain",
            Screen::Moods => "smile",
        }
    }

    pub fn paper(self) -> Background {
        match self {
            Screen::Gifts | Screen::Piranesi => rgb(0xFBF8F2).into(),
            Screen::Food => rgb(0xF2F4EC).into(),
            Screen::Moods => rgb(0xF6F2FB).into(),
            Screen::Weather => {
                linear_gradient(165.0, linear_color_stop(rgb(0x1F3760), 0.0), linear_color_stop(rgb(0x2D5784), 1.0))
            }
        }
    }

    pub fn ink(self) -> u32 {
        match self {
            Screen::Gifts | Screen::Piranesi => 0x2B2522,
            Screen::Food => 0x27321F,
            Screen::Weather => 0xF3F7FC,
            Screen::Moods => 0x342B48,
        }
    }

    pub fn face(self, said: &Said) -> AnyElement {
        match self {
            Screen::Gifts => notes::gifts_face(said),
            Screen::Piranesi => notes::piranesi_face(),
            Screen::Food => food::face(),
            Screen::Weather => weather::face(),
            Screen::Moods => moods::face(said),
        }
    }

    // The whole screen, laid out for the size of its pane.
    pub fn full(self, pane: u32, w: f32, h: f32, said: &Said, cx: &mut Context<Desk>) -> AnyElement {
        match self {
            Screen::Gifts => notes::gifts(pane, w, said, cx),
            Screen::Piranesi => notes::piranesi(w),
            Screen::Food => food::full(w),
            Screen::Weather => weather::full(w, h),
            Screen::Moods => moods::full(pane, w, h, said, cx),
        }
    }
}
