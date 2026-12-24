// What a program in the terminal is sent for a key, or for the mouse. It is what xterm sends, which they all know.

use alacritty_terminal::term::TermMode;
use gpui::{Keystroke, Modifiers};

// Nothing for a letter: that comes as text, once Windows knows which one it is.
pub fn key(key: &Keystroke, mode: TermMode) -> Option<Vec<u8>> {
    let Modifiers { control, alt, shift, platform, .. } = key.modifiers;
    if platform {
        return None;
    }
    let held = 1 + u8::from(shift) + 2 * u8::from(alt) + 4 * u8::from(control);
    let ends = |end: char, plain: &str| if held > 1 { format!("\x1b[1;{held}{end}") } else { format!("\x1b{plain}{end}") };
    let moves = |end: char| Some(ends(end, if mode.contains(TermMode::APP_CURSOR) { "O" } else { "[" }));
    let numbered = |nth: u8| Some(if held > 1 { format!("\x1b[{nth};{held}~") } else { format!("\x1b[{nth}~") });
    let after_alt = |plain: &str| Some(format!("{}{plain}", if alt { "\x1b" } else { "" }));
    let said = match key.key.as_str() {
        "enter" => after_alt("\r"),
        "tab" if shift => Some("\x1b[Z".into()),
        "tab" => after_alt("\t"),
        "escape" => after_alt("\x1b"),
        "backspace" => after_alt(if control { "\x08" } else { "\x7f" }),
        "up" => moves('A'),
        "down" => moves('B'),
        "right" => moves('C'),
        "left" => moves('D'),
        "home" => moves('H'),
        "end" => moves('F'),
        "insert" => numbered(2),
        "delete" => numbered(3),
        "pageup" => numbered(5),
        "pagedown" => numbered(6),
        "f1" => Some(ends('P', "O")),
        "f2" => Some(ends('Q', "O")),
        "f3" => Some(ends('R', "O")),
        // Alt+F4 is Windows'.
        "f4" if alt => None,
        "f4" => Some(ends('S', "O")),
        "f5" => numbered(15),
        "f6" => numbered(17),
        "f7" => numbered(18),
        "f8" => numbered(19),
        "f9" => numbered(20),
        "f10" => numbered(21),
        "f11" => numbered(23),
        "f12" => numbered(24),
        "space" if control => after_alt("\0"),
        "space" if alt => after_alt(" "),
        letter if control => after_alt(&with_control(letter)?.to_string()),
        letter if alt && letter.chars().count() == 1 => after_alt(&if shift { letter.to_uppercase() } else { letter.into() }),
        _ => None,
    };
    said.map(String::into_bytes)
}

fn with_control(letter: &str) -> Option<char> {
    let mut letters = letter.chars();
    let (letter, None) = (letters.next()?, letters.next()) else { return None };
    let code = match letter.to_ascii_lowercase() {
        letter @ 'a'..='z' => letter as u8 & 0x1f,
        '@' | '2' => 0x00,
        '[' | '3' => 0x1b,
        '\\' | '4' => 0x1c,
        ']' | '5' => 0x1d,
        '^' | '6' => 0x1e,
        '_' | '7' | '/' => 0x1f,
        '?' | '8' => 0x7f,
        _ => return None,
    };
    Some(code.into())
}

// As Windows' own console is told of a key. Nothing does anything with this one.
pub const SHIFT_LET_GO: &[u8] = b"\x1b[16;42;0;0;0;1_";

pub const WHEEL_UP: u8 = 64;
pub const WHEEL_DOWN: u8 = 65;
// The mouse went over there with a button down, or with none.
pub const MOVED: u8 = 32;
pub const NONE: u8 = 3;

pub fn mouse(button: u8, is_down: bool, held: Modifiers, (column, line): (usize, usize), mode: TermMode) -> Vec<u8> {
    let held = 4 * u8::from(held.shift) + 8 * u8::from(held.alt) + 16 * u8::from(held.control);
    if mode.contains(TermMode::SGR_MOUSE) {
        let end = if is_down { 'M' } else { 'm' };
        return format!("\x1b[<{};{};{}{end}", button + held, column + 1, line + 1).into_bytes();
    }
    let button = if is_down { button } else { NONE };
    // The old way has no numbers past these.
    let place = |at: usize| 33 + at.min(222) as u8;
    vec![0x1b, b'[', b'M', 32 + button + held, place(column), place(line)]
}

// Several lines pasted into a shell that knows of pasting aren't run one by one.
pub fn pasted(text: &str, mode: TermMode) -> Vec<u8> {
    let text = text.replace("\r\n", "\r").replace('\n', "\r");
    if !mode.contains(TermMode::BRACKETED_PASTE) {
        return text.into_bytes();
    }
    // Nothing in it can end the paste early.
    format!("\x1b[200~{}\x1b[201~", text.replace('\x1b', "")).into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(name: &'static str, mode: TermMode) -> Option<String> {
        key(&Keystroke::parse(name).unwrap(), mode).map(|bytes| String::from_utf8(bytes).unwrap())
    }

    #[test]
    fn keys_say_what_xterm_says() {
        let keys = [
            ("enter", "\r"),
            ("alt-enter", "\x1b\r"),
            ("shift-tab", "\x1b[Z"),
            ("backspace", "\x7f"),
            ("escape", "\x1b"),
            ("up", "\x1b[A"),
            ("ctrl-left", "\x1b[1;5D"),
            ("shift-f5", "\x1b[15;2~"),
            ("f1", "\x1bOP"),
            ("delete", "\x1b[3~"),
            ("ctrl-c", "\x03"),
            ("ctrl-space", "\0"),
            ("ctrl-[", "\x1b"),
            ("alt-b", "\x1bb"),
            ("alt-shift-b", "\x1bB"),
        ];
        for (name, wanted) in keys {
            assert_eq!(said(name, TermMode::NONE).as_deref(), Some(wanted), "{name}");
        }
        assert_eq!(said("up", TermMode::APP_CURSOR).as_deref(), Some("\x1bOA"));
        for name in ["a", "shift-a", "alt-f4"] {
            assert_eq!(said(name, TermMode::NONE), None, "{name}");
        }
    }

    #[test]
    fn the_mouse_is_told_the_new_way_and_the_old() {
        let none = Modifiers::default();
        assert_eq!(mouse(0, true, none, (9, 4), TermMode::SGR_MOUSE), b"\x1b[<0;10;5M");
        assert_eq!(mouse(0, false, none, (9, 4), TermMode::SGR_MOUSE), b"\x1b[<0;10;5m");
        assert_eq!(mouse(2, false, none, (0, 0), TermMode::NONE), [0x1b, b'[', b'M', 35, 33, 33]);
    }

    #[test]
    fn a_paste_cannot_end_itself() {
        assert_eq!(pasted("a\r\nb\n", TermMode::NONE), b"a\rb\r");
        assert_eq!(pasted("a\x1b[201~b", TermMode::BRACKETED_PASTE), b"\x1b[200~a[201~b\x1b[201~");
    }
}
