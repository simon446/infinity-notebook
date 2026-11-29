//! A page laid out, written out for a screen: its rows and the marks on
//! each, as JSON, which the page's script (www/paperview.mjs) draws. The
//! same marks its PDF is written from.

use crate::draw::{Ink, Item, Step};
use crate::font::Fonts;
use crate::layout::Row;
use serde::Serialize;
use std::fmt::Write as _;

#[derive(Serialize)]
struct Line {
    /// how many lines of the paper the row is tall
    lines: u32,
    marks: Vec<Mark>,
}

#[derive(Serialize)]
#[serde(tag = "is", rename_all = "lowercase")]
enum Mark {
    /// writing: the glyphs of `text`, each at its place in `at` (from x), on the line y
    Glyphs { x: f64, y: f64, font: usize, size: f64, ink: String, bold: bool, slant: bool, text: String, at: Vec<f64> },
    Line { x1: f64, y1: f64, x2: f64, y2: f64, width: f64, ink: String },
    Fill { x: f64, y: f64, width: f64, height: f64, ink: String },
    /// an outline (as an SVG path), filled; shown only inside `clip` if there is one
    Shape { path: String, clip: Option<[f64; 4]>, ink: String },
    Stroke { path: String, width: f64, ink: String, dashed: bool },
    Link { x: f64, y: f64, width: f64, height: f64, to: String },
    Control { x: f64, y: f64, width: f64, height: f64, control: crate::program::Control },
    Picture { x: f64, y: f64, width: f64, height: f64, name: String },
    /// the heading of a section that folds away: pressing it opens or closes the section known by `key`
    Fold { x: f64, y: f64, width: f64, height: f64, key: String, open: bool },
}

/// (hundredths of a pixel: finer than a screen shows)
fn n(value: f64) -> f64 {
    let rounded = (value * 100.0).round() / 100.0;
    if rounded == 0.0 { 0.0 } else { rounded }
}

/// An ink as the script knows it: one of the page's own by name, or a colour.
fn ink(ink: Ink) -> String {
    match ink {
        Ink::Ink => "ink".into(),
        Ink::Faded => "faded".into(),
        Ink::Rule => "rule".into(),
        Ink::Accent => "accent".into(),
        Ink::Paper => "paper".into(),
        Ink::Worked => "worked".into(),
        Ink::Wrong => "wrong".into(),
        Ink::Green => "green".into(),
        Ink::Brown => "brown".into(),
        Ink::Rgb(red, green, blue) => format!("#{red:02x}{green:02x}{blue:02x}"),
    }
}

fn path(steps: &[Step]) -> String {
    let mut out = String::new();
    for step in steps {
        match step {
            Step::Move(x, y) => write!(out, "M{} {}", n(*x), n(*y)).unwrap(),
            Step::Line(x, y) => write!(out, "L{} {}", n(*x), n(*y)).unwrap(),
            Step::Curve(x1, y1, x2, y2, x, y) => write!(out, "C{} {} {} {} {} {}", n(*x1), n(*y1), n(*x2), n(*y2), n(*x), n(*y)).unwrap(),
            Step::Close => out.push('Z'),
        }
    }
    out
}

pub fn write(rows: &[Row], fonts: &Fonts) -> String {
    let lines: Vec<Line> = rows
        .iter()
        .map(|row| Line {
            lines: row.lines,
            marks: row
                .items
                .iter()
                .map(|item| match item {
                    Item::Glyphs { x, y, font, size, ink: colour, bold, slant, pitch, glyphs, text, kerns, .. } => {
                        let mut place = 0.0;
                        let at = glyphs
                            .iter()
                            .enumerate()
                            .map(|(index, glyph)| {
                                let here = n(place);
                                place += pitch.unwrap_or_else(|| fonts.advance(*font, *glyph) * size) + kerns.get(index).copied().unwrap_or(0.0);
                                here
                            })
                            .collect();
                        Mark::Glyphs { x: n(*x), y: n(*y), font: font.index(), size: n(*size), ink: ink(*colour), bold: *bold, slant: *slant, text: text.clone(), at }
                    }
                    Item::Line { x1, y1, x2, y2, width, ink: colour } => Mark::Line { x1: n(*x1), y1: n(*y1), x2: n(*x2), y2: n(*y2), width: n(*width), ink: ink(*colour) },
                    Item::Fill { x, y, width, height, ink: colour } => Mark::Fill { x: n(*x), y: n(*y), width: n(*width), height: n(*height), ink: ink(*colour) },
                    Item::Shape { steps, clip, ink: colour } => Mark::Shape { path: path(steps), clip: clip.map(|(x, y, width, height)| [n(x), n(y), n(width), n(height)]), ink: ink(*colour) },
                    Item::Stroke { steps, width, ink: colour, dashed } => Mark::Stroke { path: path(steps), width: n(*width), ink: ink(*colour), dashed: *dashed },
                    Item::Link { x, y, width, height, to } => Mark::Link { x: n(*x), y: n(*y), width: n(*width), height: n(*height), to: to.clone() },
                    Item::Control { x, y, width, height, control } => Mark::Control { x: n(*x), y: n(*y), width: n(*width), height: n(*height), control: control.clone() },
                    Item::Fold { x, y, width, height, key, open } => Mark::Fold { x: n(*x), y: n(*y), width: n(*width), height: n(*height), key: key.clone(), open: *open },
                    Item::Picture { x, y, width, height, name } => Mark::Picture { x: n(*x), y: n(*y), width: n(*width), height: n(*height), name: name.clone() },
                })
                .collect(),
        })
        .collect();
    serde_json::to_string(&lines).expect("marks can always be written out")
}
