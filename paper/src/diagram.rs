//! What other modules have drawn, put on a page. A formula is set by
//! paper/math and a diagram drawn by paper/diagrams (each large, built by
//! itself, and fetched only by a page that needs it); either comes here as
//! a `Drawing` (paper/marks), whose marks become the page's own.

use crate::draw::{Ink, Item};
use crate::font::{Font, Fonts};
use infinity_paper_marks::{Drawing, Mark};

/// The page's own marks for a drawing, as it is: from its origin, at its own size.
pub fn items(drawing: &Drawing, fonts: &Fonts) -> Vec<Item> {
    drawing
        .marks
        .iter()
        .map(|mark| match mark {
            Mark::Writing { x, y, font, size, ink, bold, text } => {
                // (a font the page does not have: the hand, so that the words are at least there)
                let font = Font::named(font).unwrap_or(Font::Hand);
                let glyphs: Vec<u16> = text.chars().map(|character| fonts.pick(&[font], character).1).collect();
                let width = glyphs.iter().map(|glyph| fonts.advance(font, *glyph) * size).sum();
                Item::Glyphs { x: *x, y: *y, font, size: *size, ink: *ink, bold: *bold, slant: false, pitch: None, glyphs, text: text.clone(), width, kerns: Vec::new() }
            }
            Mark::Fill { x, y, width, height, ink } => Item::Fill { x: *x, y: *y, width: *width, height: *height, ink: *ink },
            Mark::Line { x1, y1, x2, y2, width, ink } => Item::Line { x1: *x1, y1: *y1, x2: *x2, y2: *y2, width: *width, ink: *ink },
            Mark::Shape { steps, clip, ink } => Item::Shape { steps: steps.clone(), clip: clip.map(|[x, y, width, height]| (x, y, width, height)), ink: *ink },
            Mark::Stroke { steps, width, ink, dashed } => Item::Stroke { steps: steps.clone(), width: *width, ink: *ink, dashed: *dashed },
            Mark::Picture { x, y, width, height, name } => Item::Picture { x: *x, y: *y, width: *width, height: *height, name: name.clone() },
        })
        .collect()
}

/// The same, with what is in the page's ink written in `ink` instead (a formula in a heading, in a link).
pub fn inked(items: Vec<Item>, ink: Ink) -> Vec<Item> {
    let swap = |given: Ink| if given == Ink::Ink { ink } else { given };
    items
        .into_iter()
        .map(|item| match item {
            Item::Glyphs { x, y, font, size, ink, bold, slant, pitch, glyphs, text, width, kerns } => Item::Glyphs { x, y, font, size, ink: swap(ink), bold, slant, pitch, glyphs, text, width, kerns },
            Item::Fill { x, y, width, height, ink } => Item::Fill { x, y, width, height, ink: swap(ink) },
            Item::Line { x1, y1, x2, y2, width, ink } => Item::Line { x1, y1, x2, y2, width, ink: swap(ink) },
            Item::Shape { steps, clip, ink } => Item::Shape { steps, clip, ink: swap(ink) },
            Item::Stroke { steps, width, ink, dashed } => Item::Stroke { steps, width, ink: swap(ink), dashed },
            other => other,
        })
        .collect()
}
