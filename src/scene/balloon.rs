// Clock: a timer is a balloon on its way down to the field by your house. How high it is, is how much time is left. It touches
// down as the timer rings, and lies there until that is put away. The burner is out while it's paused. With no timer it waits on the
// ground, tied down.

use bombers_shared::see::Sky;

use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Flight {
    // How far it is on its way, from 0 to 1.
    Comes(f32),
    Hangs(f32),
    Landed,
    Tied,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Spec {
    pub hour: f32,
    pub sun: Sun,
    pub flights: Vec<Flight>,
}

pub fn look(spec: &Spec, hues: Hues) -> (Look, Inks) {
    let mut look = Look::new(hues, spec.hour, spec.sun, Sky::Partly);
    let words = look.words_on(S0);
    look.settle_sky();
    (look, words)
}

// Where everything stands. The words beside a balloon need it before it is drawn.
#[derive(Clone, Copy)]
pub struct Field {
    w: i32,
    is_big: bool,
    ground: i32,
    hills: i32,
    pub r: i32,
    // From the middle of the envelope to its foot, and to the basket.
    foot: i32,
    basket: i32,
    basket_high: i32,
    // The middle of the field.
    lands: i32,
}

pub struct Balloon {
    pub x: i32,
    pub y: i32,
    // How near the ground it is, from 0 to 1.
    low: f32,
}

impl Field {
    pub fn new(grid: Grid) -> Field {
        let is_big = grid.is_big();
        let r = if is_big { 10 } else { 7 };
        let ground = grid.h - if is_big { 12 } else { 8 };
        let foot = near(r as f32 * 1.3);
        Field {
            w: grid.w,
            is_big,
            ground,
            hills: ground - if is_big { 18 } else { 13 },
            r,
            foot,
            basket: foot + if is_big { 6 } else { 4 },
            basket_high: if is_big { 5 } else { 4 },
            lands: near(grid.w as f32 * if grid.is_wide() { 0.6 } else { 0.72 }),
        }
    }

    pub fn at(&self, flights: &[Flight], nth: usize) -> Balloon {
        let w = self.w as f32;
        let own = |other: f32| if flights.len() > 1 { w * (0.42 + 0.19 * nth as f32) } else { other };
        let (from, to) = (own(w * 0.84), own(self.lands as f32));
        let lands = self.ground - self.basket_high - self.basket;
        match flights[nth] {
            Flight::Landed | Flight::Tied => Balloon { x: near(to), y: lands, low: 1.0 },
            Flight::Comes(gone) | Flight::Hangs(gone) => {
                let gone = gone.clamp(0.0, 1.0);
                let low = gone.powf(0.9);
                let top = (self.r + 3) as f32;
                Balloon { x: near(from + (to - from) * gone + (gone * std::f32::consts::TAU).sin() * 2.0), y: near(top + (lands as f32 - top) * low), low }
            }
        }
    }

    fn balloon(&self, dots: &mut Dots, (bx, by): (i32, i32), burns: Option<i32>) {
        let r = self.r as f32;
        for y in -self.r..=self.foot {
            let wide = if y <= 0 { (r * r - (y * y) as f32).sqrt() } else { r * (1.0 - (y as f32 / (self.foot + 1) as f32).powf(1.6)) };
            for x in (-wide).ceil() as i32..=wide.floor() as i32 {
                let across = x as f32 / wide.max(0.8);
                let gore = ((across.clamp(-1.0, 1.0).asin() / std::f32::consts::FRAC_PI_2 + 1.0) * 3.0).floor() as i32;
                let dot = bayer(bx + x, by + y) as f32;
                let tone = match gore % 2 {
                    _ if across > 0.4 && dot < (across - 0.4) * 22.0 => DEEP,
                    0 if across < -0.45 && (y as f32) < -r * 0.2 && dot < 4.0 => LIGHT,
                    0 => ACC,
                    _ => LIGHT,
                };
                dots.put(bx + x, by + y, tone);
            }
        }
        for x in bx - 2..=bx + 2 {
            dots.put(x, by + self.foot + 1, DEEP);
        }
        let half = if self.is_big { 3 } else { 2 };
        for side in [-1, 1] {
            let (from, to) = ((bx + 3 * side, by + self.foot), (bx + half * side, by + self.basket - 1));
            dots.line((from.0 as f32, from.1 as f32), (to.0 as f32, to.1 as f32), DEEP, true);
        }
        for j in 0..self.basket_high {
            for i in -half..=half {
                let tone = match j {
                    0 => ACC,
                    _ if (i + j) % 2 != 0 => DEEP,
                    _ => FRAME,
                };
                dots.put(bx + i, by + self.basket + j, tone);
            }
        }
        if let Some(step) = burns.filter(|step| step % 6 != 5) {
            dots.put(bx, by + self.foot + 2, WARM);
            dots.put(bx, by + self.foot + 3, WARM);
            if step % 3 != 0 {
                dots.put(bx + 1, by + self.foot + 3, WARM);
            }
        }
    }

    // It is down, and the envelope lies in the grass.
    fn lies(&self, dots: &mut Dots, x: i32) {
        let ground = self.ground;
        for j in 0..self.basket_high {
            for i in -2..=2 {
                dots.put(x + i, ground - self.basket_high + 1 + j, if j == 0 { ACC } else { DEEP });
            }
        }
        let long = near(self.r as f32 * 2.6);
        // On a small one it falls to the side that has room.
        let side = if x + 4 + long > self.w { -1 } else { 1 };
        for i in 0..long {
            let high = near((std::f32::consts::PI * (i + 1) as f32 / (long + 1) as f32).sin() * self.r as f32 * 0.7);
            for y in 0..=high {
                dots.put(x + (4 + i) * side, ground - y, if i / 3 % 2 != 0 { LIGHT } else { ACC });
            }
        }
        dots.line(((x + 2 * side) as f32, (ground - 2) as f32), ((x + 4 * side) as f32, (ground - 1) as f32), DEEP, true);
    }
}

pub fn scene(spec: &Spec, hues: Hues, grid: Grid, rests: &[Calm]) -> Scene {
    let (look, _) = look(spec, hues);
    let (w, h, is_big) = (grid.w, grid.h, grid.is_big());
    let mut dice = Dice::new(5);
    let is_night = look.when == Moment::Night;
    let field = Field::new(grid);
    let (ground, lands) = (field.ground, field.lands);
    let mut dots = Dots::new(grid, rests);
    // The hills lie low enough for the sky to be one colour behind every word.
    let hills = field.hills.max(dots.calm_to + 6).min(ground - 8);
    dots.fill_sky((hills - 5) as f32, (hills + 1) as f32);
    let mut stars = Vec::new();
    if is_night {
        for _ in 0..near((w * hills) as f32 / 50.0) {
            stars.push(Star { x: dice.below(w), y: 2 + dice.below(hills - 8), phase: dice.below(40) });
        }
    }
    // Hills far off, then the nearer fields with their hedges and trees.
    let ridge = |x: i32| near((hills + if is_big { 8 } else { 6 }) as f32 + (x as f32 * 0.045 + 3.1).sin() * 2.0);
    for x in 0..w {
        let at = x as f32;
        let far = near(hills as f32 + (at * 0.06 + 1.2).sin() * 2.6 + (at * 0.17).sin());
        dots.rect(x, far, 1, h - far, FAR);
        for y in ridge(x)..h {
            let row = y - ridge(x);
            let is_hedge = row % 5 == 4 || (x + row * 2) % 31 == 0;
            dots.set(x, y, if is_hedge && bayer(x, y) < 10 { NEAR } else { MID });
        }
    }
    let mut x = 3;
    while x < w - 3 {
        let y = ridge(x);
        if dice.roll() < 0.6 {
            tree(&mut dots, x, y, if is_big { 3.4 } else { 2.4 } + dice.roll() * 1.2);
        } else {
            let high = if is_big { 11 } else { 8 };
            for j in 0..high {
                let half = if j < 1 || j > high - 2 { 0 } else { 1 };
                for i in -half..=half {
                    dots.set(x + i, y - 1 - j, if i > 0 { DEEP } else { NEAR });
                }
            }
        }
        x += 7 + dice.below(9);
    }
    // The ground, and the field it comes down in.
    for y in ground..h {
        for x in 0..w {
            dots.mix(x, y, NEAR, DEEP, if y == ground { 0.0 } else { 0.18 });
        }
    }
    let far = if is_big { 15 } else { 11 };
    for y in -2..=3 {
        for x in -far..=far {
            if (x * x) as f32 / (far * far) as f32 + (y as f32 - 0.5).powi(2) / 7.0 <= 1.0 {
                dots.mix(lands + x, ground + 1 + y, MID, FAR, 0.5);
            }
        }
    }
    dots.rect(lands - 2, ground + 1, 5, 1, ACC);
    dots.rect(lands, ground, 1, 3, ACC);
    if is_big || grid.is_wide() {
        house(&mut dots, if grid.is_wide() { lands - far } else { lands + far }, ground, is_big, grid.is_wide(), is_night);
    }
    let flights = spec.flights.clone();
    let moves = !stars.is_empty() || flights.iter().any(|flight| matches!(flight, Flight::Comes(_)));
    let draw = move |time: f32| {
        let mut dots = dots.clone();
        let step = time.floor() as i32;
        for star in &stars {
            star.draw(&mut dots, step);
        }
        for (nth, flight) in flights.iter().enumerate() {
            let at = field.at(&flights, nth);
            match flight {
                Flight::Landed => field.lies(&mut dots, at.x),
                Flight::Tied => {
                    field.balloon(&mut dots, (at.x, at.y), None);
                    dots.line(((at.x - 3) as f32, ground as f32), ((at.x - 8) as f32, (ground + 2) as f32), DEEP, true);
                    dots.put(at.x - 8, ground + 2, FRAME);
                }
                Flight::Comes(_) | Flight::Hangs(_) => {
                    let burns = matches!(flight, Flight::Comes(_));
                    let bobs = if burns { near((time * 0.18 + nth as f32).sin() * 0.6) } else { 0 };
                    // Its shadow gets sharper as it comes down.
                    let shadow = 2.0 + at.low * 4.0;
                    for x in (at.x - shadow as i32..=at.x + shadow as i32).filter(|x| (bayer(*x, ground + 1) as f32) < (0.25 + at.low * 0.5) * 16.0) {
                        dots.put(x, ground + 1, DEEP);
                    }
                    field.balloon(&mut dots, (at.x, at.y + bobs), burns.then_some(step));
                }
            }
        }
        Frame { dots, is_flash: false }
    };
    Scene { look, lit: None, moves, draw: Box::new(draw) }
}

fn tree(dots: &mut Dots, x: i32, y: i32, r: f32) {
    let middle = near(y as f32 - r - 1.0);
    for j in -5..=5 {
        for i in -5..=5 {
            let (is, js) = (i as f32, j as f32);
            if is * is / (r * r) + js * js / (r * r * 0.85) > 1.0 {
                continue;
            }
            let dot = bayer(x + i, y + j);
            let tone = match () {
                () if is > r * 0.2 && dot < 9 => DEEP,
                () if is < -r * 0.4 && j < 0 && dot < 5 => LEAF,
                () => NEAR,
            };
            dots.set(x + i, middle + j, tone);
        }
    }
    dots.rect(x, y - 1, 1, 2, DEEP);
}

fn house(dots: &mut Dots, beside: i32, ground: i32, is_big: bool, is_left: bool, is_night: bool) {
    let (w, h) = if is_big { (14, 9) } else { (12, 7) };
    let x = if is_left { beside - w - 4 } else { beside + 3 };
    let top = ground - h;
    dots.rect(x, top, w, h + 1, LIGHT);
    dots.rect(x, top, 1, h + 1, SILL);
    for row in 0..(w as f32 / 2.4).ceil() as i32 {
        dots.rect(x - 1 + row, top - 1 - row, w + 2 - row * 2, 1, if row == 0 { DEEP } else { ACC });
    }
    dots.rect(x + w - 4, ground - 4, 2, 5, DEEP);
    dots.rect(x + 3, ground - 5, 3, 3, if is_night { WARM } else { GLASS });
    dots.rect(x + w - 4, top - 5, 2, 3, FRAME);
}
