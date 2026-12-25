// The drawings of what can be opened, for the apps menu and the bar at the bottom. Every piece has one of the theme's own colours,
// so they change with it.

use gpui::svg;

use super::*;
use crate::theme::{blend, light};

pub(super) type Pieces = Vec<(&'static str, Rgba)>;

// By what it does, as it is typed. From the back to the front. None for what brings a picture of its own, or has none.
pub(super) fn drawing(does: &str) -> Option<Pieces> {
    let (colours, hues) = (colours(), sheet());
    let is_dark = light(colours.ink) > light(colours.plate);
    let (pale, dark) = if is_dark { (colours.ink, colours.plate) } else { (colours.plate, colours.ink) };
    // For what is pale and lies on nothing of its own: on a light ground it would not be seen.
    let body = if is_dark { pale } else { blend(pale, dark, 0.26) };
    let soft = colours.ink_soft;
    Some(match does {
        "apps" => vec![("dock-apps", colours.ink), ("dock-apps-one", colours.accent)],
        "game" => vec![("dock-pad", hues.magenta), ("dock-pad-cross", pale), ("dock-pad-one", hues.yellow), ("dock-pad-two", hues.red)],
        "open notebook" => {
            vec![("dock-book", hues.red), ("dock-book-page", pale), ("dock-book-lines", dark), ("dock-book-rings", hues.yellow)]
        }
        "open terminal" => vec![("dock-shell-frame", soft), ("dock-shell", dark), ("dock-shell-sign", hues.green), ("dock-shell-line", pale)],
        "open calendar" => vec![("dock-day", body), ("dock-day-top", hues.red), ("dock-day-days", dark), ("dock-day-one", colours.accent)],
        "open weather" => vec![("dock-sky-sun", hues.yellow), ("dock-sky-cloud", body), ("dock-sky-drops", hues.blue)],
        "open moods" => vec![
            ("dock-jar", body),
            ("dock-jar-lid", hues.magenta),
            ("dock-jar-one", hues.yellow),
            ("dock-jar-two", hues.green),
            ("dock-jar-three", hues.blue),
        ],
        "open fitness" | "open food" => vec![("dock-lift-bar", soft), ("dock-lift", hues.red), ("dock-lift-ends", hues.yellow)],
        "open habits" => vec![
            ("dock-shell-frame", soft),
            ("dock-shell", dark),
            ("dock-days-none", soft),
            ("dock-days-some", hues.blue),
            ("dock-days-full", hues.green),
        ],
        "open money" => vec![("dock-purse-note", body), ("dock-purse", hues.green), ("dock-purse-clasp", hues.yellow), ("dock-purse-coin", dark)],
        "open clock" => vec![("dock-clock", hues.blue), ("dock-clock-face", pale), ("dock-clock-hands", dark), ("dock-clock-dot", hues.red)],
        "open music" => vec![("dock-disc", soft), ("dock-disc-lines", dark), ("dock-disc-label", hues.magenta), ("dock-disc-arm", hues.yellow)],
        "open monitor" => vec![("dock-shell-frame", soft), ("dock-shell", dark), ("dock-graph", hues.blue), ("dock-graph-line", hues.green)],
        _ => return None,
    })
}

// For what was added and brings no picture.
pub(super) fn a_box() -> Pieces {
    let hues = sheet();
    vec![("dock-box-top", hues.yellow), ("dock-box-left", hues.green), ("dock-box-right", hues.blue)]
}

pub(super) fn draw_pieces(pieces: Pieces) -> Vec<gpui::Svg> {
    pieces.into_iter().map(|(name, colour)| svg().path(name).absolute().inset_0().size_full().text_color(colour)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_piece_is_in_the_program() {
        let state = serde_json::from_str(r#"{"list":[],"chosen":{"values":{},"themes":{},"keys":{},"troubles":[]},"themes":[]}"#).unwrap();
        wearing(super::dress::worn_by(&state), || {
            let all = ["apps", "game", "open notebook", "open terminal", "open calendar", "open weather", "open moods", "open fitness", "open habits"];
            let all = all.into_iter().chain(["open money", "open clock", "open music", "open monitor"]);
            for (name, _) in all.flat_map(|does| drawing(does).unwrap()).chain(a_box()) {
                assert!(crate::look::picture(name).is_some(), "{name}");
            }
        });
    }
}
