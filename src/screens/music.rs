// The music player, after the one in Omarchy: the song, the moving bars, the line to move in it, the list beside the sound, and the keys.

use bombers_shared::see::{Music, Repeat, Track};
use gpui::{
    AnyElement, Context, Div, InteractiveElement, IntoElement, MouseButton, MouseDownEvent, ParentElement, Rgba, Stateful, StatefulInteractiveElement,
    Styled, canvas, div, fill, point, prelude::FluentBuilder, px, relative, size, uniform_list,
};

use crate::desk::player::{BAND, KINDS, Slide, Tab, by_whom, is_link};
use crate::desk::{Desk, inside};
use crate::field;
use crate::look::{column, corners, em, icon, one_line, row, sheet, strong, wearing, words};
use crate::screens::Screen;
use crate::theme::{blend, ink_on};

const NARROW: f32 = 640.0;
const LOW: f32 = 400.0;
// The bars are made of small lights, one over the other.
const LIGHT: (f32, f32) = (3.0, 1.5);
const LINE: f32 = 2.7;
const KEYS: [(&str, &str); 9] =
    [("Space", "play"), ("N", "next"), ("P", "previous"), ("← →", "move"), ("S", "shuffle"), ("R", "repeat"), ("K", "keep"), ("/", "search"), ("Tab", "stations")];

pub fn time(seconds: f64) -> String {
    let whole = seconds.max(0.0) as u64;
    let (hours, minutes, seconds) = (whole / 3600, whole / 60 % 60, whole % 60);
    if hours > 0 { format!("{hours}:{minutes:02}:{seconds:02}") } else { format!("{minutes}:{seconds:02}") }
}

fn key(id: &'static str, sign: &'static str, is_on: bool) -> Stateful<Div> {
    row()
        .id(id)
        .justify_center()
        .size(em(2.5))
        .flex_none()
        .rounded(corners(4.0))
        .cursor_pointer()
        .when(is_on, |key| key.bg(sheet().tint_on))
        .hover(|key| key.bg(sheet().tint))
        .child(icon(sign, 1.2, sheet().ink))
}

fn head(desk: &Desk, music: &Music, track: &Track, cx: &mut Context<Desk>) -> Div {
    let position = match (desk.player.holds, track.length) {
        (Some((Slide::Seek, along)), Some(length)) => length * f64::from(along),
        _ => desk.position(music),
    };
    let when = match track.length.filter(|_| !music.is_live) {
        Some(length) => format!("{} / {}", time(position), time(length)),
        None if music.is_live => format!("Live {}", time(position)),
        None => time(position),
    };
    // Why it is silent comes first.
    let under = music.trouble.clone().or_else(|| music.is_loading.then(|| "Coming".into())).or_else(|| by_whom(track)).unwrap_or_default();
    let is_kept = desk.is_on_kept();
    row()
        .flex_none()
        .gap(em(1.0))
        .child(desk.draw_cover(track, f32::from(em(4.0))))
        .child(column().flex_1().min_w_0().child(one_line(strong(track.song.title.clone(), 1.5))).child(one_line(words(under, 1.0).text_color(sheet().soft))))
        .child(words(when, 1.05).flex_none())
        .child(key("keep it", if is_kept { "heart-full" } else { "heart" }, false).on_click(cx.listener(|desk, _, _, cx| desk.keep_what_is_on(cx))))
}

fn spectrum(desk: &Desk) -> impl IntoElement + use<> {
    let (bars, peaks) = (desk.spectrum().to_vec(), desk.player.peaks.clone());
    let (low, middle, high, peak) = (sheet().green, sheet().yellow, sheet().red, sheet().ink);
    let colour = move |at: f32| if at < 0.55 { blend(low, middle, at / 0.55) } else { blend(middle, high, (at - 0.55) / 0.45) };
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            if bars.is_empty() {
                return;
            }
            let (left, bottom) = (f32::from(bounds.left()), f32::from(bounds.bottom()));
            let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
            let step = w / bars.len() as f32;
            let wide = (step * 0.72).max(1.0);
            let lights = (h / (LIGHT.0 + LIGHT.1)) as usize;
            let mut light = |bar: usize, nth: usize, colour: Rgba| {
                let y = bottom - (nth as f32 + 1.0) * (LIGHT.0 + LIGHT.1) + LIGHT.1;
                let at = gpui::Bounds::new(point(px(left + step * bar as f32), px(y)), size(px(wide), px(LIGHT.0)));
                window.paint_quad(fill(at, colour));
            };
            for (bar, level) in bars.iter().enumerate() {
                for nth in 0..(level * lights as f32).round() as usize {
                    light(bar, nth, colour(nth as f32 / lights as f32));
                }
                let top = (peaks.get(bar).copied().unwrap_or(0.0) * lights as f32).round() as usize;
                if top > 0 {
                    light(bar, top.min(lights.saturating_sub(1)), peak);
                }
            }
        },
    )
    .size_full()
}

// A line with a knob, to be dragged along.
fn slider(desk: &Desk, slide: Slide, along: f32, colour: Rgba, cx: &mut Context<Desk>) -> Stateful<Div> {
    let along = along.clamp(0.0, 1.0);
    div()
        .id(if slide == Slide::Seek { "seek" } else { "how loud" })
        .relative()
        .flex_1()
        .min_w_0()
        .h(em(1.3))
        .cursor_pointer()
        .child(desk.player.mark(slide))
        .child(
            div().absolute().left_0().right_0().top(em(0.45)).h(em(0.4)).rounded_full().bg(sheet().tint).child(div().h_full().w(relative(along)).rounded_full().bg(colour)),
        )
        .child(div().absolute().left(relative(along)).top(em(0.15)).ml(em(-0.5)).size(em(1.0)).rounded_full().bg(sheet().ink))
        .on_mouse_down(MouseButton::Left, cx.listener(move |desk, press: &MouseDownEvent, _, cx| desk.take_slide(slide, inside(press.position), cx)))
}

fn controls(desk: &Desk, music: &Music, cx: &mut Context<Desk>) -> Div {
    let plays = if music.is_playing { "pause" } else { "play" };
    let accent = sheet().mark;
    let play = row()
        .id("play-pause")
        .justify_center()
        .size(em(3.1))
        .flex_none()
        .rounded_full()
        .cursor_pointer()
        .bg(accent)
        .child(icon(plays, 1.35, ink_on(accent)))
        .on_click(cx.listener(|desk, _, _, cx| desk.press_music("play-pause", cx)));
    let volume = desk.music_volume();
    let sign = if volume == 0.0 { "sound-off" } else if volume < 50.0 { "sound-low" } else { "sound" };
    row()
        .flex_none()
        .gap(em(0.5))
        .child(key("shuffle", "shuffle", music.shuffle).on_click(cx.listener(|desk, _, _, cx| desk.shuffle(cx))))
        .child(key("previous", "previous", false).on_click(cx.listener(|desk, _, _, cx| desk.press_music("previous", cx))))
        .child(play)
        .child(key("next", "next", false).on_click(cx.listener(|desk, _, _, cx| desk.press_music("next", cx))))
        .child(
            key("repeat", if music.repeat == Repeat::One { "repeat-one" } else { "repeat" }, music.repeat != Repeat::Off)
                .on_click(cx.listener(|desk, _, _, cx| desk.repeat(cx))),
        )
        .child(div().flex_1())
        .child(row().w(em(12.0)).gap(em(0.7)).child(icon(sign, 1.2, sheet().ink)).child(slider(desk, Slide::Volume, volume / 100.0, sheet().ink, cx)))
}

fn tabs(desk: &Desk, cx: &mut Context<Desk>) -> Div {
    let tab = |name: &'static str, tab: Tab| {
        let is_on = desk.player.tab == tab;
        row()
            .id(name)
            .h(em(2.2))
            .px(em(0.9))
            .flex_none()
            .rounded(corners(4.0))
            .cursor_pointer()
            .when(is_on, |key| key.bg(sheet().tint_on))
            .hover(|key| key.bg(if is_on { sheet().tint_on } else { sheet().tint }))
            .child(strong(name, 0.95))
            .on_click(cx.listener(move |desk, _, _, cx| desk.show_tracks(tab, cx)))
    };
    row().flex_none().gap(em(0.3)).child(tab("List", Tab::List)).child(tab("Stations", Tab::Stations)).child(tab("Kept", Tab::Kept))
}

fn search(desk: &Desk, cx: &mut Context<Desk>) -> Stateful<Div> {
    let hint = if desk.player.tab == Tab::Stations { "Search for stations" } else { "Search, or paste a link" };
    let caret = desk.player.is_typing.then(|| sheet().ink);
    row()
        .id("search the music")
        .flex_1()
        .min_w_0()
        .h(em(2.2))
        .px(em(0.7))
        .gap(em(0.6))
        .rounded(corners(4.0))
        .bg(sheet().tint)
        .child(icon("search", 1.0, sheet().ink))
        .child(field::line(&desk.player.search, Some(hint), 0.95, sheet().soft, caret, cx))
        .on_mouse_down(MouseButton::Left, cx.listener(|desk, _, _, cx| desk.type_in_music(true, cx)))
}

// The kinds to begin with among the stations, and the ways to put music on the list.
fn more(desk: &Desk, cx: &mut Context<Desk>) -> Option<Div> {
    let chip = |name: &'static str, is_on: bool| {
        row()
            .id(name)
            .h(em(1.9))
            .px(em(0.75))
            .flex_none()
            .rounded(corners(4.0))
            .cursor_pointer()
            .border_1()
            .border_color(sheet().edge)
            .when(is_on, |chip| chip.bg(sheet().tint_on))
            .hover(|chip| chip.bg(sheet().tint))
            .child(words(name, 0.88))
    };
    let line = div().flex().flex_none().flex_wrap().gap(em(0.4));
    match desk.player.tab {
        Tab::List => Some(
            line.child(chip("Add songs", false).on_click(cx.listener(|desk, _, _, cx| desk.choose_music(false, cx))))
                .child(chip("Add a folder", false).on_click(cx.listener(|desk, _, _, cx| desk.choose_music(true, cx)))),
        ),
        Tab::Stations => Some(line.children(KINDS.map(|kind| {
            chip(kind, desk.player.asked.as_deref() == Some(kind)).on_click(cx.listener(move |desk, _, _, cx| {
                desk.type_in_music(false, cx);
                desk.find_stations(kind, cx);
            }))
        }))),
        Tab::Kept => None,
    }
}

fn track_line(desk: &Desk, nth: usize, index: usize, cx: &mut Context<Desk>) -> Option<AnyElement> {
    let track = desk.tracks().get(index)?;
    let on = desk.music().and_then(|music| if desk.player.tab == Tab::List { Some(music.index == Some(index)) } else { Some(music.now.as_ref()?.from == track.from) });
    let is_on = on.unwrap_or(false);
    let is_picked = nth == desk.player.nth;
    let is_kept = desk.is_kept_track(&track.from);
    let small = |id: &'static str, sign: &'static str| {
        row()
            .id((id, nth))
            .justify_center()
            .size(em(1.9))
            .flex_none()
            .rounded(corners(4.0))
            .cursor_pointer()
            .hover(|key| key.bg(sheet().tint_on))
            .child(icon(sign, 0.95, sheet().ink))
    };
    let keeps = track.clone();
    let line = row()
        .id(("track", nth))
        .h(em(LINE))
        .w_full()
        .px(em(0.7))
        .gap(em(0.6))
        .rounded(corners(4.0))
        .cursor_pointer()
        .when(is_picked, |line| line.bg(sheet().tint))
        .hover(|line| line.bg(sheet().tint))
        .child(div().w(em(1.0)).flex_none().when(is_on, |mark| mark.child(icon("play", 0.85, sheet().mark))))
        .child(
            column()
                .flex_1()
                .min_w_0()
                .child(one_line(strong(track.song.title.clone(), 0.94)))
                .children(by_whom(track).map(|by| one_line(words(by, 0.82).text_color(sheet().soft)))),
        )
        .children(track.length.map(|length| words(time(length), 0.88).flex_none()))
        .child(small("keep", if is_kept { "heart-full" } else { "heart" }).on_click(cx.listener(move |desk, _, _, cx| {
            cx.stop_propagation();
            desk.keep_track(keeps.clone(), cx);
        })))
        .when(desk.player.tab == Tab::List, |line| {
            line.child(small("take off", "x").on_click(cx.listener(move |desk, _, _, cx| {
                cx.stop_propagation();
                desk.drop_track(index, cx);
            })))
        })
        .on_click(cx.listener(move |desk, _, _, cx| desk.play_track(nth, cx)));
    Some(line.into_any_element())
}

fn list(desk: &Desk, cx: &mut Context<Desk>) -> Div {
    let many = desk.tracks_shown().len();
    let nothing = match desk.player.tab {
        _ if is_link(&desk.player.typed) => "Return puts that link on the list",
        Tab::List if desk.player.typed.is_empty() => "Drop songs or a folder here, or pick a station",
        Tab::Kept if desk.player.typed.is_empty() => "Songs and stations with a heart are here",
        _ => "",
    };
    let lines = uniform_list("tracks", many, cx.processor(|desk, range: std::ops::Range<usize>, _, cx| {
        // This runs after the pane was drawn, so it has to put on the pane's colours again.
        wearing(desk.worn_by(Screen::Music), || {
            let shown = desk.tracks_shown();
            range.filter_map(|nth| track_line(desk, nth, *shown.get(nth)?, cx)).collect::<Vec<_>>()
        })
    }))
    .track_scroll(&desk.player.scroll)
    .size_full();
    column()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .gap(em(0.6))
        .child(row().flex_none().gap(em(0.6)).child(tabs(desk, cx)).child(search(desk, cx)))
        .children(more(desk, cx))
        // Whose list it is.
        .when(desk.player.tab == Tab::Stations, |list| list.child(words("Stations from Radio Browser", 0.76).flex_none().text_color(sheet().soft)))
        .child(div().flex_1().min_h_0().map(|part| if many == 0 { part.child(words(nothing, 0.95)) } else { part.child(lines) }))
}

// Ten bands, how fast, and what comes next.
fn sound(desk: &Desk, music: &Music, cx: &mut Context<Desk>) -> Div {
    let names = ["31", "62", "125", "250", "500", "1k", "2k", "4k", "8k", "16k"];
    let is_flat = music.bands.iter().all(|band| *band == 0.0);
    let bands = music.bands.iter().enumerate().map(|(nth, band)| {
        let is = match desk.player.holds {
            Some((Slide::Band(held), along)) if held == nth => along,
            _ => (band + BAND) / (2.0 * BAND),
        };
        column()
            .flex_1()
            .items_center()
            .gap(em(0.3))
            .child(
                div()
                    .id(("band", nth))
                    .relative()
                    .w_full()
                    .h(em(7.0))
                    .cursor_pointer()
                    .child(desk.player.mark(Slide::Band(nth)))
                    .child(row().absolute().inset_0().justify_center().child(div().h_full().w(em(0.32)).rounded_full().bg(sheet().tint)))
                    .child(row().absolute().left_0().right_0().bottom(relative(is)).mb(em(-0.35)).justify_center().child(div().w(em(1.2)).h(em(0.7)).rounded(px(3.0)).bg(sheet().mark)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |desk, press: &MouseDownEvent, _, cx| desk.take_slide(Slide::Band(nth), inside(press.position), cx)),
                    ),
            )
            .child(words(names.get(nth).copied().unwrap_or_default(), 0.74))
    });
    let press = |id: &'static str, says: String| {
        row().id(id).h(em(1.9)).px(em(0.75)).flex_none().rounded(corners(4.0)).cursor_pointer().bg(sheet().tint).hover(|key| key.bg(sheet().tint_on)).child(words(says, 0.9))
    };
    column()
        .w(em(19.0))
        .flex_none()
        .gap(em(0.9))
        .child(
            row()
                .h(em(2.2))
                .child(strong("Equaliser", 0.95).flex_1())
                .when(!is_flat, |line| line.child(press("flat", "Flat".into()).on_click(cx.listener(|desk, _, _, cx| desk.flatten(cx))))),
        )
        .child(row().w_full().children(bands))
        .child(
            row()
                .child(strong("Speed", 0.95).flex_1())
                .child(press("speed", format!("{}×", music.speed)).on_click(cx.listener(|desk, _, _, cx| desk.change_speed(cx)))),
        )
        .children(music.next.as_ref().map(|next| {
            column().gap(em(0.2)).child(strong("Next", 0.95)).child(one_line(words(next.song.title.clone(), 0.95))).children(by_whom(next).map(|by| one_line(words(by, 0.85).text_color(sheet().soft))))
        }))
}

fn keys() -> Div {
    div().flex().flex_none().flex_wrap().gap(em(0.9)).children(KEYS.map(|(key, does)| {
        row().gap(em(0.35)).child(strong(key, 0.8)).child(words(does, 0.8).text_color(sheet().soft))
    }))
}

pub fn full(w: f32, h: f32, desk: &Desk, cx: &mut Context<Desk>) -> AnyElement {
    let page = column().size_full().px(em(1.5)).pt(em(1.1)).pb(em(1.0)).gap(em(0.9));
    let Some(music) = desk.music() else {
        return page.child(words(desk.no_music().unwrap_or_default().to_owned(), 1.0)).into_any_element();
    };
    let (narrow, low) = (w < NARROW, h < LOW);
    let bars = (h * 0.2).clamp(f32::from(em(3.0)), f32::from(em(10.0)));
    let page = page.children(music.now.as_ref().map(|track| {
        let length = track.length.filter(|length| *length > 0.0 && !music.is_live);
        let along = length.map(|length| match desk.player.holds {
            Some((Slide::Seek, along)) => along,
            _ => (desk.position(music) / length) as f32,
        });
        column()
            .flex_none()
            .gap(em(0.8))
            .child(head(desk, music, track, cx))
            .child(div().h(px(bars)).child(spectrum(desk)))
            .children(along.map(|along| row().child(slider(desk, Slide::Seek, along, sheet().mark, cx))))
            .child(controls(desk, music, cx))
    }));
    if low && music.now.is_some() {
        return page.into_any_element();
    }
    page.child(div().flex().flex_1().min_h_0().gap(em(1.6)).child(list(desk, cx)).when(!narrow, |halves| halves.child(sound(desk, music, cx))))
        .when(!narrow && h >= 560.0, |page| page.child(keys()))
        .into_any_element()
}

pub fn face(desk: &Desk, h: f32, cx: &mut Context<Desk>) -> AnyElement {
    let page = column().size_full().px(em(1.0)).py(em(0.8)).justify_between();
    let Some((music, track)) = desk.music().and_then(|music| Some((music, music.now.as_ref()?))) else {
        let why = desk.no_music().unwrap_or(if desk.music().is_some() { "Pick a station" } else { "" });
        return page.child(words(why.to_owned(), 0.95)).into_any_element();
    };
    let press = |id: &'static str, sign: &'static str| {
        key(id, sign, false).on_click(cx.listener(move |desk, _, _, cx| {
            // The widget itself would open the player.
            cx.stop_propagation();
            desk.press_music(id, cx);
        }))
    };
    page.child(
        row()
            .gap(em(0.7))
            .when(h >= 130.0, |line| line.child(desk.draw_cover(track, f32::from(em(3.2)))))
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .child(one_line(strong(track.song.title.clone(), 0.98)))
                    .children(by_whom(track).map(|by| one_line(words(by, 0.86).text_color(sheet().soft)))),
            ),
    )
    .child(row().justify_center().gap(em(0.5)).child(press("previous", "previous")).child(press("play-pause", if music.is_playing { "pause" } else { "play" })).child(press("next", "next")))
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_are_as_on_a_clock() {
        assert_eq!([0.0, 65.4, 3725.0, -1.0].map(time), ["0:00", "1:05", "1:02:05", "0:00"]);
    }
}
