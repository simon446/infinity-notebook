//! Sketches: a drawing written as a few lines of text (```sketch), in units
//! of 5 pixels, a line for each thing drawn:
//!
//!   r x y w h      a box              e cx cy rx ry   a round
//!   l x1 y1 x2 y2  a line             t x y words     writing
//!   p x,y dx,dy …  a line by corners  s x,y dx,dy …   a stroke, as the pen went
//!
//! (after its start, a point is how far it is from the one before). Shapes
//! are drawn as a hand draws them (rough.rs), each the same way every time.

use crate::draw::{Ink, Item, Step};
use crate::font::{Fonts, WRITING};
use crate::rough;

pub const UNIT: f64 = 5.0;

enum Thing {
    Shape(char, [f64; 4]),
    Points(char, Vec<(f64, f64)>),
    Words(f64, f64, String),
}

fn read(text: &str) -> Vec<Thing> {
    let mut things = Vec::new();
    for line in text.lines() {
        let mut words = line.split_whitespace();
        let Some(kind) = words.next() else { continue };
        let num = |word: &str| word.parse::<f64>().ok().filter(|v| v.is_finite());
        match kind {
            "t" => {
                let (Some(x), Some(y)) = (words.next().and_then(num), words.next().and_then(num)) else { continue };
                let written: Vec<&str> = words.collect();
                if !written.is_empty() {
                    things.push(Thing::Words(x, y, written.join(" ")));
                }
            }
            "s" | "p" | "c" => {
                let mut points: Vec<(f64, f64)> = Vec::new();
                for pair in words {
                    let mut parts = pair.split(',');
                    let (Some(x), Some(y), None) = (parts.next().and_then(num), parts.next().and_then(num), parts.next()) else { break };
                    match points.last() {
                        Some(last) => points.push((last.0 + x, last.1 + y)),
                        None => points.push((x, y)),
                    }
                }
                if !points.is_empty() {
                    things.push(Thing::Points(kind.chars().next().unwrap(), points));
                }
            }
            "r" | "e" | "l" | "d" => {
                let numbers: Vec<f64> = words.take(4).filter_map(num).collect();
                if numbers.len() == 4 {
                    things.push(Thing::Shape(kind.chars().next().unwrap(), [numbers[0], numbers[1], numbers[2], numbers[3]]));
                }
            }
            _ => {}
        }
    }
    things
}

/// A sketch's marks from its top left, and how far it reaches right and down.
pub fn draw(text: &str, fonts: &Fonts, ink: Ink) -> (Vec<Item>, f64, f64) {
    const TEXT: f64 = 19.0;
    let mut items = Vec::new();
    let (mut right, mut bottom) = (0.0f64, 0.0f64);
    let mut reach = |x: f64, y: f64| {
        right = right.max(x);
        bottom = bottom.max(y);
    };
    for (index, thing) in read(text).into_iter().enumerate() {
        let seed = index as u32 + 1;
        let hand = |outline: &[Step]| Item::Stroke { steps: rough::drawn(outline, seed, 0.9), width: 1.3, ink, dashed: false };
        match thing {
            Thing::Shape('r', [x, y, wide, tall]) => {
                let (x, y, wide, tall) = (x * UNIT, y * UNIT, wide * UNIT, tall * UNIT);
                reach(x + wide, y + tall);
                items.push(hand(&[Step::Move(x, y), Step::Line(x + wide, y), Step::Line(x + wide, y + tall), Step::Line(x, y + tall), Step::Close]));
            }
            Thing::Shape('e', [x, y, across, down]) => {
                let (x, y, rx, ry) = (x * UNIT, y * UNIT, across * UNIT, down * UNIT);
                reach(x + rx, y + ry);
                let (kx, ky) = (rx * 0.5523, ry * 0.5523);
                items.push(hand(&[
                    Step::Move(x + rx, y),
                    Step::Curve(x + rx, y + ky, x + kx, y + ry, x, y + ry),
                    Step::Curve(x - kx, y + ry, x - rx, y + ky, x - rx, y),
                    Step::Curve(x - rx, y - ky, x - kx, y - ry, x, y - ry),
                    Step::Curve(x + kx, y - ry, x + rx, y - ky, x + rx, y),
                ]));
            }
            Thing::Shape('d', [x1, y1, x2, y2]) => {
                reach(x1.max(x2) * UNIT, y1.max(y2) * UNIT);
                items.push(Item::Stroke { steps: vec![Step::Move(x1 * UNIT, y1 * UNIT), Step::Line(x2 * UNIT, y2 * UNIT)], width: 1.0, ink: Ink::Faded, dashed: true });
            }
            Thing::Shape(_, [x1, y1, x2, y2]) => {
                reach(x1.max(x2) * UNIT, y1.max(y2) * UNIT);
                items.push(hand(&[Step::Move(x1 * UNIT, y1 * UNIT), Step::Line(x2 * UNIT, y2 * UNIT)]));
            }
            Thing::Points(kind, points) => {
                let points: Vec<(f64, f64)> = points.iter().map(|(x, y)| (x * UNIT, y * UNIT)).collect();
                for (x, y) in &points {
                    reach(*x, *y);
                }
                if kind == 'p' {
                    let mut outline = vec![Step::Move(points[0].0, points[0].1)];
                    outline.extend(points[1..].iter().map(|(x, y)| Step::Line(*x, *y)));
                    items.push(hand(&outline));
                } else if kind == 'c' {
                    items.push(Item::Stroke { steps: stroke(&points), width: 2.0, ink: Ink::Worked, dashed: false });
                } else {
                    items.push(Item::Stroke { steps: stroke(&points), width: 1.6, ink, dashed: false });
                }
            }
            Thing::Words(x, y, words) => {
                let (mut at, foot) = (x * UNIT, y * UNIT - 1.0);
                // (runs of one font)
                let picked: Vec<(crate::font::Font, u16, char)> = words.chars().map(|character| { let (font, glyph) = fonts.pick(&WRITING, character); (font, glyph, character) }).collect();
                let mut from = 0;
                while from < picked.len() {
                    let font = picked[from].0;
                    let mut to = from;
                    while to < picked.len() && picked[to].0 == font {
                        to += 1;
                    }
                    let wide: f64 = picked[from..to].iter().map(|(_, glyph, _)| fonts.advance(font, *glyph) * TEXT).sum();
                    items.push(Item::Glyphs { x: at, y: foot, font, size: TEXT, ink, bold: false, slant: false, pitch: None, glyphs: picked[from..to].iter().map(|sign| sign.1).collect(), text: picked[from..to].iter().map(|sign| sign.2).collect(), width: wide, kerns: Vec::new() });
                    at += wide;
                    from = to;
                }
                reach(at, y * UNIT + UNIT);
            }
        }
    }
    (items, right, bottom)
}

/// A stroke as a line through its points: rounded where it bends gently, as
/// a pen goes, and with a corner where it turns sharply, as the hand meant.
fn stroke(points: &[(f64, f64)]) -> Vec<Step> {
    let mut steps = vec![Step::Move(points[0].0, points[0].1)];
    if points.len() == 1 {
        steps.push(Step::Line(points[0].0 + 0.01, points[0].1));
        return steps;
    }
    let mut at = points[0];
    for index in 1..points.len() - 1 {
        let (before, here, next) = (points[index - 1], points[index], points[index + 1]);
        let (in_x, in_y, out_x, out_y) = (here.0 - before.0, here.1 - before.1, next.0 - here.0, next.1 - here.1);
        let long = (in_x * in_x + in_y * in_y).sqrt() * (out_x * out_x + out_y * out_y).sqrt();
        let straight = (in_x * out_x + in_y * out_y) / if long == 0.0 { 1.0 } else { long };
        let middle = ((here.0 + next.0) / 2.0, (here.1 + next.1) / 2.0);
        // (a turn of more than about 50 degrees is a corner)
        if straight < 0.64 {
            steps.push(Step::Line(here.0, here.1));
            steps.push(Step::Line(middle.0, middle.1));
        } else {
            // (a curve with one handle, written as one with two)
            steps.push(Step::Curve(at.0 + 2.0 / 3.0 * (here.0 - at.0), at.1 + 2.0 / 3.0 * (here.1 - at.1), middle.0 + 2.0 / 3.0 * (here.0 - middle.0), middle.1 + 2.0 / 3.0 * (here.1 - middle.1), middle.0, middle.1));
        }
        at = middle;
    }
    let end = points[points.len() - 1];
    steps.push(Step::Line(end.0, end.1));
    steps
}
