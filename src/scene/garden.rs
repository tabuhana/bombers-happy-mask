// Habits: each is a plant in its own colour. It grows with every day ever kept, so a missed day never takes it away, and it flowers
// with the run: a blossom for every two days in a row. At the top a flower once today is kept, a coloured bud while it is under way,
// and a green one while nothing is said about today. Nothing sways.

use bombers_shared::see::Sky;

use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Today {
    Met,
    Partly,
    Nothing,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plant {
    pub colour: Rgba,
    pub kept: u32,
    pub run: u32,
    pub today: Today,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Spec {
    pub hour: f32,
    pub sun: Sun,
    pub plants: Vec<Plant>,
}

pub struct Words {
    pub top: Inks,
    // In the earth, where the names lie.
    pub earth: Inks,
}

pub fn look(spec: &Spec, hues: Hues) -> (Look, Words) {
    let mut look = Look::new(hues, spec.hour, spec.sun, Sky::Partly);
    let words = Words { top: look.words_on(S0), earth: look.words_on(DEEP) };
    look.settle_sky();
    (look, words)
}

pub fn scene(spec: &Spec, hues: Hues, grid: Grid, rests: &[Calm]) -> Scene {
    let (mut look, _) = look(spec, hues);
    let (w, h, is_big) = (grid.w, grid.h, grid.is_big());
    let ground = h - if is_big { 24 } else { 20 };
    let hedge = ground - if is_big { 15 } else { 11 };
    let mut dots = Dots::new(grid, rests);
    dots.fill_sky((dots.calm_to + 1).min(hedge - 6).max(2) as f32, (hedge + 1) as f32);
    // A hedge, a fence in front of it, and then the bed: a board along it, a little gravel, and earth.
    for x in 0..w {
        let at = x as f32;
        let top = near((hedge + 1) as f32 + (at * 0.33).sin() * 0.9 + (at * 0.1 + 2.0).sin() * 1.4);
        for y in top..ground {
            dots.set(x, y, if bayer(x, y) < 3 || y > ground - 3 { NEAR } else { MID });
        }
    }
    let fence = ground - if is_big { 13 } else { 10 };
    for (y, tone) in [(fence + 2, WALL), (fence + 3, FRAME), (ground - 4, WALL), (ground - 3, FRAME)] {
        dots.rect(0, y, w, 1, tone);
    }
    for x in (3..w).step_by(10) {
        dots.rect(x, fence, 2, ground - fence, WALL);
        dots.rect(x + 2, fence + 1, 1, ground - fence - 1, FRAME);
        dots.set(x, fence - 1, WALL);
    }
    for y in ground..h {
        for x in 0..w {
            let tone = match y - ground {
                0 => WALL,
                1 => FRAME,
                row if row < 4 && bayer(x, y) < 5 => ACC,
                _ => DEEP,
            };
            dots.set(x, y, tone);
        }
    }
    let least = if is_big { 10 } else { 7 };
    for (nth, plant) in spec.plants.iter().enumerate() {
        let x = near((nth as f32 + 0.5) / spec.plants.len() as f32 * w as f32);
        // Each has the room that is under the words over it.
        let room = ground - dots.calm_under(x - 5, x + 5) - if is_big { 9 } else { 7 };
        let grown = (plant.kept.min(365) as f32 / 365.0).sqrt();
        let tall = least + near(grown * (room - least).max(0) as f32);
        let own = look.add(plant.colour);
        plant.draw(&mut dots, x, ground, tall, own, is_big);
    }
    let draw = move |_: f32| Frame { dots: dots.clone(), is_flash: false };
    Scene { look, lit: None, moves: false, draw: Box::new(draw) }
}

impl Plant {
    fn draw(&self, dots: &mut Dots, x: i32, ground: i32, tall: i32, own: u8, is_big: bool) {
        let top = ground - 1 - tall;
        dots.rect(x, top + 1, 1, tall, LEAF);
        let long = if is_big { 4 } else { 3 };
        let mut leaves = Vec::new();
        for (nth, y) in (top + 3..=ground - 3).rev().step_by(3).enumerate() {
            let side = if nth % 2 == 1 { 1 } else { -1 };
            for j in 1..=long {
                let lift = (j - 1) / 2;
                dots.set(x + side * j, y - lift, LEAF);
                if j < long {
                    dots.set(x + side * j, y - lift - 1, LEAF);
                }
                if j > 1 && j < long {
                    dots.set(x + side * j, y - lift + 1, NEAR);
                }
            }
            leaves.push((y, side));
        }
        // From the top down.
        for (y, side) in leaves.iter().rev().take((self.run.div_ceil(2) as usize).min(6)) {
            let x = x - side * 2;
            for (i, j) in [(-1, -1), (1, -1), (0, -2), (0, 0)] {
                dots.set(x + i, y + j, own);
            }
            dots.set(x, y - 1, WARM);
        }
        match self.today {
            Today::Met => {
                let r = if is_big { 3 } else { 2 };
                for j in -r - 1..=r + 1 {
                    for i in -r - 1..=r + 1 {
                        let far = ((i * i + j * j) as f32).sqrt();
                        let is_petal = ((j as f32).atan2(i as f32) * 2.5).sin().abs() > 0.35;
                        if far <= r as f32 + 0.6 && (far < r as f32 - 0.4 || is_petal) {
                            dots.set(x + i, top - r + j, own);
                        }
                    }
                }
                dots.set(x, top - r, WARM);
                if is_big {
                    dots.rect(x, top - r, 2, 2, WARM);
                }
            }
            Today::Partly => {
                dots.rect(x - 1, top - 2, 3, 3, own);
                dots.set(x, top - 3, own);
                for (i, j) in [(-1, 0), (1, 0), (-2, -1), (2, -1)] {
                    dots.set(x + i, top + j, LEAF);
                }
            }
            Today::Nothing => {
                dots.rect(x - 1, top - 1, 3, 2, LEAF);
                dots.set(x, top - 2, LEAF);
            }
        }
    }
}
