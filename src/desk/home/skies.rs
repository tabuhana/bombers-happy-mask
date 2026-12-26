// The hour and the weather over the 2D Home's wallpaper: it gets darker and bluer towards the night, warm at both ends of the day, and
// rain or snow falls in front of it. Off until somebody wants it.

use gpui::{linear_color_stop, linear_gradient};
use jiff::Zoned;

use super::*;
use crate::board::Shows;

const CHANGES: Duration = Duration::from_millis(900);
// It isn't a game, and softer to the eye than a jump sixty times a second is to the PC.
const FALLS_EVERY: Duration = Duration::from_millis(33);
// The hour of a day that begins at half past six and ends at half past six, the colour the light has then, and how much of it there is.
const LIGHT: [(f32, u32, f32); 11] = [
    (0.0, 0x070B22, 0.60),
    (4.5, 0x0B1130, 0.56),
    (6.0, 0x5B4078, 0.36),
    (7.0, 0xF0A070, 0.24),
    (9.0, 0xF0A070, 0.0),
    (15.5, 0xE88A48, 0.0),
    (17.5, 0xE88A48, 0.24),
    (18.7, 0x9A4468, 0.34),
    (20.0, 0x1C1A46, 0.50),
    (21.5, 0x0B1130, 0.56),
    (24.0, 0x070B22, 0.60),
];
const DAY: (f32, f32) = (6.5, 18.5);
const HOURS: [(&str, Shows<f32>); 6] = [
    ("Off", Shows::Off),
    ("Live", Shows::Live),
    ("Morning", Shows::At(7.0)),
    ("Noon", Shows::At(12.0)),
    ("Evening", Shows::At(18.0)),
    ("Night", Shows::At(22.5)),
];
const SKIES: [(&str, &str, Shows<Falls>); 4] = [
    ("x", "Off", Shows::Off),
    ("cloud", "Live", Shows::Live),
    ("rain", "Rain", Shows::At(Falls::Rain)),
    ("snow", "Snow", Shows::At(Falls::Snow)),
];
const DROPS: usize = 150;
const FLAKES: usize = 110;

// What lies over the wallpaper, from the top of the window to its foot.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Veil {
    top: Rgba,
    end: Rgba,
}

// One see-through colour over another.
fn onto(under: Rgba, over: Rgba) -> Rgba {
    let a = 1.0 - (1.0 - under.a) * (1.0 - over.a);
    let part = |under_is: f32, over_is: f32| if a > 0.0 { (over_is * over.a + under_is * under.a * (1.0 - over.a)) / a } else { 0.0 };
    Rgba { r: part(under.r, over.r), g: part(under.g, over.g), b: part(under.b, over.b), a }
}

fn tone(colour: u32, much: f32) -> Rgba {
    Rgba { a: much, ..rgb(colour) }
}

impl Veil {
    // What a colour of the wallpaper is under it.
    pub(super) fn over(&self, [r, g, b]: [f32; 3], down: f32) -> Rgba {
        onto(Rgba { r, g, b, a: 1.0 }, blend(self.top, self.end, down.clamp(0.0, 1.0)))
    }

    fn toward(self, to: Veil, along: f32) -> Veil {
        // What comes out of nothing has its colour from the start.
        let mix = |from: Rgba, to: Rgba| match (from.a == 0.0, to.a == 0.0) {
            (true, false) => Rgba { a: to.a * along, ..to },
            (false, true) => Rgba { a: from.a * (1.0 - along), ..from },
            _ => blend(from, to, along),
        };
        Veil { top: mix(self.top, to.top), end: mix(self.end, to.end) }
    }
}

// The hour as it would be if the sun rose and set as in `LIGHT`.
fn by_the_sun(hour: f32, (rises, sets): (f32, f32)) -> f32 {
    let along = |from: f32, to: f32, onto: (f32, f32)| onto.0 + (hour - from) / (to - from).max(0.1) * (onto.1 - onto.0);
    if hour < rises {
        along(0.0, rises, (0.0, DAY.0))
    } else if hour < sets {
        along(rises, sets, DAY)
    } else {
        along(sets, 24.0, (DAY.1, 24.0))
    }
}

fn light_at(hour: f32) -> Veil {
    let hour = hour.rem_euclid(24.0);
    let nth = LIGHT.iter().rposition(|(from, ..)| *from <= hour).unwrap_or(0).min(LIGHT.len() - 2);
    let ((from, was, much), (to, is, more)) = (LIGHT[nth], LIGHT[nth + 1]);
    let along = (hour - from) / (to - from);
    let lit = blend(tone(was, much), tone(is, more), along);
    // The ground is a little lighter at night, and warmer than the sky at both ends of the day.
    Veil { top: lit, end: Rgba { a: lit.a * 0.78, ..lit } }
}

// From 0 to 1, always the same for the same drop.
fn chance(nth: usize, which: u32) -> f32 {
    let mut is = (nth as u32).wrapping_mul(0x9E37_79B1) ^ which.wrapping_mul(0x85EB_CA77);
    is = (is ^ (is >> 15)).wrapping_mul(0x2C1B_3C6D);
    is = (is ^ (is >> 12)).wrapping_mul(0x297A_2D39);
    ((is ^ (is >> 15)) >> 8) as f32 / (1 << 24) as f32
}

pub(super) struct Skies {
    was: Veil,
    is: Veil,
    since: Instant,
    // What falls, or fell last, how much of it, and how hard it blows.
    falls: (Falls, f32, f32),
    pours: Fade,
    // How long it has been falling while somebody saw it.
    at: f32,
    ticks: Option<Task<()>>,
}

impl Skies {
    pub(super) fn new() -> Skies {
        Skies {
            was: Veil::default(),
            is: Veil::default(),
            since: Instant::now() - CHANGES,
            falls: (Falls::Clear, 0.0, 0.0),
            pours: Fade::still(false, CHANGES),
            at: 0.0,
            ticks: None,
        }
    }

    pub(super) fn is_moving(&self) -> bool {
        self.since.elapsed() < CHANGES || self.pours.is_moving()
    }

    pub(super) fn veil(&self) -> Veil {
        self.was.toward(self.is, ease(share(self.since, CHANGES)))
    }

    pub(super) fn draw(&self) -> Option<Div> {
        let (veil, pours) = (self.veil(), self.pours.now());
        if veil.top.a + veil.end.a == 0.0 && pours == 0.0 {
            return None;
        }
        let ((falls, much, blows), at) = (self.falls, self.at);
        let paint = move |bounds: gpui::Bounds<gpui::Pixels>, window: &mut Window| {
            let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
            let there = |x: f32, y: f32| bounds.origin + point(px(x), px(y));
            if falls == Falls::Snow {
                for nth in 0..(FLAKES as f32 * much) as usize {
                    let near = chance(nth, 3);
                    let size = 2.2 + near * 3.6;
                    let y = (chance(nth, 2) * (h + 20.0) + at * (26.0 + near * 38.0)).rem_euclid(h + 20.0) - 10.0;
                    let sway = (at * (0.5 + chance(nth, 4) * 0.6) + chance(nth, 5) * 6.3).sin() * 14.0;
                    let x = (chance(nth, 1) * w + sway + at * blows * 60.0 * (0.5 + near)).rem_euclid(w + 20.0) - 10.0;
                    let flake = gpui::Bounds::new(there(x, y), size_of(size));
                    window.paint_quad(fill(flake, tone(0xFFFFFF, (0.45 + near * 0.45) * pours)).corner_radii(px(size / 2.0)));
                }
                return;
            }
            // Far ones and near ones, each in one shape.
            for (is_near, strong) in [(false, 0.22), (true, 0.40)] {
                let mut all = PathBuilder::fill();
                for nth in (0..(DROPS as f32 * much) as usize).filter(|nth| (nth % 3 == 0) == is_near) {
                    let near = chance(nth, 3) * 0.4 + if is_near { 0.6 } else { 0.0 };
                    let (long, thick) = (12.0 + near * 16.0, 0.8 + near * 0.8);
                    let slant = 0.06 + blows * 0.45;
                    let y = (chance(nth, 2) * (h + long) + at * (620.0 + near * 520.0)).rem_euclid(h + long) - long;
                    let x = chance(nth, 1) * (w + h * slant) - h * slant + y * slant;
                    all.move_to(there(x, y));
                    all.line_to(there(x + thick, y));
                    all.line_to(there(x + thick + long * slant, y + long));
                    all.line_to(there(x + long * slant, y + long));
                    all.close();
                }
                if let Ok(all) = all.build() {
                    window.paint_path(all, tone(0xDCE8F6, strong * pours));
                }
            }
        };
        let lit = linear_gradient(180.0, linear_color_stop(veil.top, 0.0), linear_color_stop(veil.end, 1.0));
        Some(
            div()
                .absolute()
                .inset_0()
                .child(div().absolute().inset_0().bg(lit))
                .when(pours > 0.0 && falls != Falls::Clear, |sky| sky.child(canvas(|_, _, _| (), move |bounds, _, window, _| paint(bounds, window)).absolute().size_full())),
        )
    }
}

fn size_of(side: f32) -> gpui::Size<gpui::Pixels> {
    size(px(side), px(side))
}

impl Desk {
    // Whether anybody can see the 2D Home, with nothing over it.
    pub(in crate::desk) fn flat_is_seen(&self) -> bool {
        self.view == View::Home && self.stage == Stage::Bombers && !self.in_3d() && !self.is_at_games() && !self.is_all_hidden() && !play::is_away()
    }

    // Whether the forecast is needed for it.
    pub(in crate::desk) fn flat_wants_weather(&self) -> bool {
        let outside = self.home.ready.board.outside;
        self.flat_is_seen() && (outside.weather == Shows::Live || outside.hour == Shows::Live)
    }

    pub(super) fn veil(&self) -> Veil {
        self.home.skies.veil()
    }

    fn sun_today(&self) -> (f32, f32) {
        let hour = |time: jiff::civil::Time| f32::from(time.hour()) + f32::from(time.minute()) / 60.0;
        let today = self.forecast().and_then(|weather| weather.days.first());
        today.and_then(|day| Some((hour(day.sunrise?), hour(day.sunset?)))).filter(|(rises, sets)| rises < sets).unwrap_or(DAY)
    }

    // Before each frame.
    pub(in crate::desk) fn keep_skies(&mut self, cx: &mut Context<Self>) {
        let outside = self.home.ready.board.outside;
        let light = match outside.hour {
            Shows::Off => Veil::default(),
            Shows::At(hour) => light_at(hour),
            Shows::Live => {
                let now = Zoned::now();
                light_at(by_the_sun(f32::from(now.hour()) + f32::from(now.minute()) / 60.0, self.sun_today()))
            }
        };
        let (falls, much, blows) = match outside.weather {
            Shows::Off => (Falls::Clear, 0.0, 0.0),
            Shows::At(falls) => (falls, 1.0, 0.15),
            Shows::Live => self.falls_now(),
        };
        let grey = match falls {
            Falls::Clear if outside.weather == Shows::Live => tone(0x6A7480, self.cloudy_now()),
            Falls::Clear => tone(0, 0.0),
            Falls::Rain => tone(0x3E4A5C, 0.14 + 0.20 * much),
            Falls::Snow => tone(0xB4C4D8, 0.20),
        };
        let wanted = Veil { top: onto(light.top, grey), end: onto(light.end, grey) };
        let is_seen = self.flat_is_seen();
        let skies = &mut self.home.skies;
        if skies.is != wanted {
            (skies.was, skies.is, skies.since) = (skies.veil(), wanted, Instant::now());
        }
        if falls != Falls::Clear {
            skies.falls = (falls, much, blows);
        }
        // Standing still in the air, drops would look like a fault.
        let falls = falls != Falls::Clear && !crate::calm::is_on();
        skies.pours.go(falls);
        if !(falls && is_seen) {
            skies.ticks = None;
        } else if skies.ticks.is_none() {
            skies.ticks = Some(cx.spawn(async move |desk, cx| {
                loop {
                    cx.background_executor().timer(FALLS_EVERY).await;
                    let goes_on = desk.update(cx, |desk, cx| {
                        desk.home.skies.at += FALLS_EVERY.as_secs_f32();
                        cx.notify();
                    });
                    if goes_on.is_err() {
                        return;
                    }
                }
            }));
        }
    }

    // ---- the shelf ----

    pub(super) fn shelf_hours(&self, cx: &mut Context<Self>) -> Div {
        let is = self.home.ready.board.outside.hour;
        let hours = HOURS.into_iter().enumerate().map(|(nth, (name, hour))| {
            pick(("hour", nth), hour == is)
                .child(strong(name, 0.86))
                .on_click(cx.listener(move |desk, _, _, cx| desk.change(cx, |board, _| board.outside.hour = hour)))
        });
        let hours: Vec<_> = hours.collect();
        div().flex().flex_wrap().w(px(TILE * 2.0 + 8.0)).gap(px(8.0)).children(hours)
    }

    pub(super) fn shelf_skies(&self, cx: &mut Context<Self>) -> Div {
        let is = self.home.ready.board.outside.weather;
        let skies = SKIES.into_iter().enumerate().map(|(nth, (sign, name, weather))| {
            // Without a forecast there is nothing to be live.
            let name = if weather == Shows::Live && is == weather && self.no_forecast().is_some() { "No forecast" } else { name };
            pick(("sky", nth), weather == is)
                .child(icon(sign, 1.3, colours().ink))
                .child(strong(name, 0.86))
                .on_click(cx.listener(move |desk, _, _, cx| desk.change(cx, |board, _| board.outside.weather = weather)))
        });
        let skies: Vec<_> = skies.collect();
        let credit = (is == Shows::Live).then(|| crate::screens::weather::credit("who made this weather", 0.8, colours().ink));
        div().flex().flex_wrap().w(px(TILE * 2.0 + 8.0)).gap(px(8.0)).children(skies).children(credit)
    }

    // ---- for the self-check ----

    pub fn put_outside(&mut self, outside: crate::board::Outside, cx: &mut Context<Self>) {
        self.change(cx, |board, _| board.outside = outside);
    }

    // How dark it is over the wallpaper, and how long it has been falling.
    pub fn sky_is(&self) -> (f32, f32) {
        (self.home.skies.veil().top.a, self.home.skies.at)
    }
}

fn pick(id: (&'static str, usize), is_on: bool) -> Stateful<Div> {
    tile(id, 44.0).flex_row().gap(em(0.6)).when(is_on, |tile| tile.border_color(colours().accent))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_light_goes_with_the_sun() {
        // A short winter day has its evening at four.
        let winter = (8.1, 15.9);
        assert!((by_the_sun(8.1, winter) - DAY.0).abs() < 0.01 && (by_the_sun(15.9, winter) - DAY.1).abs() < 0.01);
        assert!((by_the_sun(0.0, winter), by_the_sun(24.0, winter)) == (0.0, 24.0));
        assert_eq!((light_at(12.0).top.a, light_at(24.0).top.a), (0.0, light_at(0.0).top.a));
        assert!(light_at(23.0).top.a > light_at(18.0).top.a && light_at(18.0).top.a > 0.2);
        let steps: Vec<f32> = (0..=240).map(|step| light_at(step as f32 / 10.0).top.a).collect();
        assert!(steps.windows(2).all(|pair| (pair[1] - pair[0]).abs() < 0.06));
    }

    #[test]
    fn under_a_veil_a_colour_is_what_is_seen() {
        let night = Veil { top: tone(0, 0.5), end: tone(0, 0.5) };
        assert_eq!(night.over([1.0, 1.0, 1.0], 0.3), Rgba { r: 0.5, g: 0.5, b: 0.5, a: 1.0 });
        assert_eq!(Veil::default().over([0.2, 0.4, 0.6], 0.9), Rgba { r: 0.2, g: 0.4, b: 0.6, a: 1.0 });
    }
}
