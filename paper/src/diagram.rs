//! Diagrams on a page. They are drawn elsewhere (paper/diagrams, which has
//! Mermaid in Rust and is large: a page without a diagram never loads it),
//! and come here as marks written out, a line each:
//!
//!   D  width  height                        a diagram, from its top left
//!   M  width  height  depth                 a formula, from the left end of the line it
//!                                           stands on (it reaches `height` above that
//!                                           line and `depth` below), for writing of size 1
//!   F  colour  path                         an outline, filled
//!   S  width  colour  dashed(0/1)  path     a line along an outline
//!   K  x  y  width  height  colour  path    an outline, filled, shown only inside a box
//!   R  x  y  width  height  colour          a box, filled
//!   L  x1  y1  x2  y2  width  colour        a straight line
//!   G  x  y  font  size  colour  bold(0/1)  text
//!   P  x  y  width  height  name            a picture (an emoji)
//!
//! with tabs between; a font is its name (font.rs); a colour is ink, faded, rule, accent or paper (the
//! page's own, whatever they are where it is shown) or #rrggbb; a path is
//! M x y, L x y, C x1 y1 x2 y2 x y and Z, with spaces between.

use crate::draw::{Color, Item, Step, Theme};
use crate::font::{Font, Fonts};

pub struct Drawing {
    pub items: Vec<Item>,
    pub width: f64,
    pub height: f64,
    /// (of a formula: how far it reaches below the line it stands on)
    pub depth: f64,
}

fn colour(name: &str, theme: Theme) -> Color {
    match name {
        "ink" => theme.ink,
        "faded" => theme.faded,
        "rule" => theme.rule,
        "accent" => theme.accent,
        "paper" => theme.paper,
        hex => {
            let part = |from: usize| u8::from_str_radix(hex.get(from..from + 2).unwrap_or("00"), 16).unwrap_or(0);
            Color(part(1), part(3), part(5))
        }
    }
}

fn path(written: &str) -> Vec<Step> {
    let mut steps = Vec::new();
    let mut words = written.split(' ');
    let number = |words: &mut std::str::Split<'_, char>| words.next().and_then(|word| word.parse::<f64>().ok()).unwrap_or(0.0);
    while let Some(word) = words.next() {
        match word {
            "M" => steps.push(Step::Move(number(&mut words), number(&mut words))),
            "L" => steps.push(Step::Line(number(&mut words), number(&mut words))),
            "C" => steps.push(Step::Curve(number(&mut words), number(&mut words), number(&mut words), number(&mut words), number(&mut words), number(&mut words))),
            "Z" => steps.push(Step::Close),
            _ => {}
        }
    }
    steps
}

/// A drawing, read from what it was written out as; nothing if that is empty or not a drawing.
pub fn read(written: &str, fonts: &Fonts, theme: Theme) -> Option<Drawing> {
    let mut drawing: Option<Drawing> = None;
    for line in written.lines() {
        let fields: Vec<&str> = line.split('\t').collect();
        let number = |index: usize| fields.get(index).and_then(|field| field.parse::<f64>().ok()).unwrap_or(0.0);
        match fields.first().copied() {
            Some("D") => drawing = Some(Drawing { items: Vec::new(), width: number(1), height: number(2), depth: 0.0 }),
            Some("M") => drawing = Some(Drawing { items: Vec::new(), width: number(1), height: number(2), depth: number(3) }),
            Some(kind) => {
                let Some(drawing) = drawing.as_mut() else { continue };
                match kind {
                    "F" if fields.len() >= 3 => drawing.items.push(Item::Shape { steps: path(fields[2]), clip: None, color: colour(fields[1], theme) }),
                    "S" if fields.len() >= 5 => drawing.items.push(Item::Stroke { steps: path(fields[4]), width: number(1), color: colour(fields[2], theme), dashed: fields[3] == "1" }),
                    "K" if fields.len() >= 7 => drawing.items.push(Item::Shape { steps: path(fields[6]), clip: Some((number(1), number(2), number(3), number(4))), color: colour(fields[5], theme) }),
                    "R" if fields.len() >= 6 => drawing.items.push(Item::Fill { x: number(1), y: number(2), width: number(3), height: number(4), color: colour(fields[5], theme) }),
                    "L" if fields.len() >= 7 => drawing.items.push(Item::Line { x1: number(1), y1: number(2), x2: number(3), y2: number(4), width: number(5), color: colour(fields[6], theme) }),
                    "G" if fields.len() >= 8 => {
                        let font = Font::named(fields[3]).unwrap_or(Font::Hand);
                        let size = number(4);
                        let glyphs: Vec<u16> = fields[7].chars().map(|character| fonts.pick(&[font], character).1).collect();
                        let width = glyphs.iter().map(|glyph| fonts.advance(font, *glyph) * size).sum();
                        drawing.items.push(Item::Glyphs { x: number(1), y: number(2), font, size, color: colour(fields[5], theme), bold: fields[6] == "1", slant: false, pitch: None, glyphs, text: fields[7].to_string(), width });
                    }
                    "P" if fields.len() >= 6 => drawing.items.push(Item::Picture { x: number(1), y: number(2), width: number(3), height: number(4), name: fields[5].to_string() }),
                    _ => {}
                }
            }
            None => {}
        }
    }
    drawing.filter(|drawing| drawing.width > 0.0 && drawing.height + drawing.depth > 0.0)
}

impl Drawing {
    /// The drawing made `scale` times as large, and moved.
    pub fn placed(self, scale: f64, by_x: f64, by_y: f64) -> Vec<Item> {
        let at = |x: f64, y: f64| (x * scale + by_x, y * scale + by_y);
        let step = |step: Step| match step {
            Step::Move(x, y) => { let (x, y) = at(x, y); Step::Move(x, y) }
            Step::Line(x, y) => { let (x, y) = at(x, y); Step::Line(x, y) }
            Step::Curve(x1, y1, x2, y2, x, y) => { let ((x1, y1), (x2, y2), (x, y)) = (at(x1, y1), at(x2, y2), at(x, y)); Step::Curve(x1, y1, x2, y2, x, y) }
            Step::Close => Step::Close,
        };
        self.items
            .into_iter()
            .map(|item| match item {
                Item::Glyphs { x, y, font, size, color, bold, slant, pitch, glyphs, text, width } => { let (x, y) = at(x, y); Item::Glyphs { x, y, font, size: size * scale, color, bold, slant, pitch, glyphs, text, width: width * scale } }
                Item::Line { x1, y1, x2, y2, width, color } => { let ((x1, y1), (x2, y2)) = (at(x1, y1), at(x2, y2)); Item::Line { x1, y1, x2, y2, width: width * scale, color } }
                Item::Fill { x, y, width, height, color } => { let (x, y) = at(x, y); Item::Fill { x, y, width: width * scale, height: height * scale, color } }
                Item::Shape { steps, clip, color } => Item::Shape { steps: steps.into_iter().map(step).collect(), clip: clip.map(|(x, y, width, height)| { let (x, y) = at(x, y); (x, y, width * scale, height * scale) }), color },
                Item::Stroke { steps, width, color, dashed } => Item::Stroke { steps: steps.into_iter().map(step).collect(), width: width * scale, color, dashed },
                Item::Link { x, y, width, height, to } => { let (x, y) = at(x, y); Item::Link { x, y, width: width * scale, height: height * scale, to } }
                Item::Picture { x, y, width, height, name } => { let (x, y) = at(x, y); Item::Picture { x, y, width: width * scale, height: height * scale, name } }
                Item::Control { x, y, width, height, index, spec } => { let (x, y) = at(x, y); Item::Control { x, y, width: width * scale, height: height * scale, index, spec } }
            })
            .collect()
    }
}
