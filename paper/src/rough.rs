//! Lines as a hand draws them: not quite straight, and gone over twice.
//! (After rough.js, which the notebook's drawings were made with before:
//! the same bow and wander, from numbers that are the same every time.)

use crate::draw::Step;

/// Numbers that look like chance, and are the same for the same seed.
pub struct Chance(u32);

impl Chance {
    pub fn new(seed: u32) -> Chance {
        Chance(seed.wrapping_mul(2654435761).wrapping_add(0x9e3779b9) | 1)
    }

    /// From 0 up to 1.
    pub fn next(&mut self) -> f64 {
        // (xorshift)
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f64 / 16_777_216.0
    }

    fn within(&mut self, most: f64) -> f64 {
        most * (self.next() * 2.0 - 1.0)
    }
}

/// How unsteady the hand is: 0 not at all.
pub const ROUGH: f64 = 0.7;
const WANDER: f64 = 2.0;
const BOW: f64 = 1.0;

/// One stroke of a straight line: a curve that bows a little and misses its ends a little.
fn stroke(from: (f64, f64), to: (f64, f64), again: bool, chance: &mut Chance, rough: f64, steps: &mut Vec<Step>) {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let long = (dx * dx + dy * dy).sqrt();
    let gain = if long < 200.0 { 1.0 } else if long > 500.0 { 0.4 } else { -0.0016668 * long + 1.233334 };
    let mut wander = WANDER;
    if wander * wander * 100.0 > long * long {
        wander = long / 10.0;
    }
    let most = if again { wander / 2.0 } else { wander } * rough * gain;
    let diverge = 0.2 + chance.next() * 0.2;
    let bow_x = chance.within(BOW * WANDER * dy / 200.0 * rough * gain);
    let bow_y = chance.within(BOW * WANDER * -dx / 200.0 * rough * gain);
    steps.push(Step::Move(from.0 + chance.within(most), from.1 + chance.within(most)));
    steps.push(Step::Curve(
        bow_x + from.0 + dx * diverge + chance.within(most),
        bow_y + from.1 + dy * diverge + chance.within(most),
        bow_x + from.0 + 2.0 * dx * diverge + chance.within(most),
        bow_y + from.1 + 2.0 * dy * diverge + chance.within(most),
        to.0 + chance.within(most),
        to.1 + chance.within(most),
    ));
}

/// An outline as drawn by hand: each of its lines twice, each curve twice.
pub fn drawn(outline: &[Step], seed: u32, rough: f64) -> Vec<Step> {
    let mut chance = Chance::new(seed);
    let mut steps = Vec::new();
    let (mut at, mut start) = ((0.0, 0.0), (0.0, 0.0));
    for step in outline {
        match *step {
            Step::Move(x, y) => {
                at = (x, y);
                start = at;
            }
            Step::Line(x, y) => {
                stroke(at, (x, y), false, &mut chance, rough, &mut steps);
                stroke(at, (x, y), true, &mut chance, rough, &mut steps);
                at = (x, y);
            }
            Step::Curve(x1, y1, x2, y2, x, y) => {
                for most in [1.0 * rough, 0.5 * rough] {
                    steps.push(Step::Move(at.0 + chance.within(most), at.1 + chance.within(most)));
                    steps.push(Step::Curve(x1 + chance.within(most), y1 + chance.within(most), x2 + chance.within(most), y2 + chance.within(most), x + chance.within(most), y + chance.within(most)));
                }
                at = (x, y);
            }
            Step::Close => {
                if (at.0 - start.0).abs() + (at.1 - start.1).abs() > 0.01 {
                    stroke(at, start, false, &mut chance, rough, &mut steps);
                    stroke(at, start, true, &mut chance, rough, &mut steps);
                }
                at = start;
            }
        }
    }
    steps
}
