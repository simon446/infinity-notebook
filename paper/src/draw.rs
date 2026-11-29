//! What a page is, once laid out: marks, each at its place.

use crate::font::Font;
pub use infinity_paper_marks::{Ink, Step};

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Color(pub u8, pub u8, pub u8);

/// The colours of a page where it is shown. A mark is drawn in an `Ink`:
/// one of these by what it is for, or a colour of its own. On a screen the
/// page's script has the colours (they follow light and dark); here are
/// those of paper, which a PDF is written in.
#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub ink: Color,
    pub faded: Color,
    pub rule: Color,
    pub accent: Color,
    pub paper: Color,
    pub worked: Color,
    pub wrong: Color,
    pub green: Color,
    pub brown: Color,
}

impl Theme {
    pub const PAPER: Theme = Theme {
        ink: Color(0, 0, 0),
        faded: Color(0x44, 0x44, 0x44),
        rule: Color(0xb9, 0xc3, 0xd2),
        accent: Color(0, 0, 0),
        paper: Color(255, 255, 255),
        worked: Color(0x1c, 0x4a, 0x6e),
        wrong: Color(0x8f, 0x23, 0x14),
        green: Color(0x2f, 0x5a, 0x22),
        brown: Color(0x6b, 0x43, 0x0f),
    };

    pub fn colour(&self, ink: Ink) -> Color {
        match ink {
            Ink::Ink => self.ink,
            Ink::Faded => self.faded,
            Ink::Rule => self.rule,
            Ink::Accent => self.accent,
            Ink::Paper => self.paper,
            Ink::Worked => self.worked,
            Ink::Wrong => self.wrong,
            Ink::Green => self.green,
            Ink::Brown => self.brown,
            Ink::Rgb(red, green, blue) => Color(red, green, blue),
        }
    }
}

#[derive(Clone, Debug)]
pub enum Item {
    /// Glyphs of one font written from (x, y), y being the line they stand on.
    Glyphs {
        x: f64,
        y: f64,
        font: Font,
        size: f64,
        ink: Ink,
        bold: bool,
        slant: bool,
        /// each glyph this far after the one before, whatever its own width (code, on its squares)
        pitch: Option<f64>,
        glyphs: Vec<u16>,
        text: String,
        width: f64,
        /// how much further on (or, less than nothing, closer) each glyph's follower stands than the glyph's own width says; empty if none does
        kerns: Vec<f64>,
    },
    Line { x1: f64, y1: f64, x2: f64, y2: f64, width: f64, ink: Ink },
    Fill { x: f64, y: f64, width: f64, height: f64, ink: Ink },
    /// An outline, filled; what of it is outside `clip` (x, y, width, height) is not drawn.
    Shape { steps: Vec<Step>, clip: Option<(f64, f64, f64, f64)>, ink: Ink },
    /// A line drawn along an outline.
    Stroke { steps: Vec<Step>, width: f64, ink: Ink, dashed: bool },
    Link { x: f64, y: f64, width: f64, height: f64, to: String },
    /// Where a control of the page's program is (a slider, a field, a box
    /// to tick): on a screen a real one is laid over it.
    Control { x: f64, y: f64, width: f64, height: f64, control: crate::program::Control },
    /// The heading of a section that folds away: on a screen, pressing here
    /// opens or closes it. `key` is what the section is known by.
    Fold { x: f64, y: f64, width: f64, height: f64, key: String, open: bool },
    /// A picture (an emoji), by its name.
    Picture { x: f64, y: f64, width: f64, height: f64, name: String },
}

/// A step of an outline, made `scale` times as large and then moved.
pub fn placed_step(step: Step, scale: f64, by_x: f64, by_y: f64) -> Step {
    let at = |x: f64, y: f64| (x * scale + by_x, y * scale + by_y);
    match step {
        Step::Move(x, y) => {
            let (x, y) = at(x, y);
            Step::Move(x, y)
        }
        Step::Line(x, y) => {
            let (x, y) = at(x, y);
            Step::Line(x, y)
        }
        Step::Curve(x1, y1, x2, y2, x, y) => {
            let ((x1, y1), (x2, y2), (x, y)) = (at(x1, y1), at(x2, y2), at(x, y));
            Step::Curve(x1, y1, x2, y2, x, y)
        }
        Step::Close => Step::Close,
    }
}

impl Item {
    /// The item made `scale` times as large (about the top left) and then moved.
    pub fn placed(self, scale: f64, by_x: f64, by_y: f64) -> Item {
        let at = |x: f64, y: f64| (x * scale + by_x, y * scale + by_y);
        let steps = |steps: Vec<Step>| steps.into_iter().map(|step| placed_step(step, scale, by_x, by_y)).collect::<Vec<_>>();
        match self {
            Item::Glyphs { x, y, font, size, ink, bold, slant, pitch, glyphs, text, width, kerns } => {
                let (x, y) = at(x, y);
                Item::Glyphs { x, y, font, size: size * scale, ink, bold, slant, pitch: pitch.map(|pitch| pitch * scale), glyphs, text, width: width * scale, kerns: kerns.into_iter().map(|kern| kern * scale).collect() }
            }
            Item::Line { x1, y1, x2, y2, width, ink } => {
                let ((x1, y1), (x2, y2)) = (at(x1, y1), at(x2, y2));
                Item::Line { x1, y1, x2, y2, width: width * scale, ink }
            }
            Item::Fill { x, y, width, height, ink } => {
                let (x, y) = at(x, y);
                Item::Fill { x, y, width: width * scale, height: height * scale, ink }
            }
            Item::Shape { steps: outline, clip, ink } => Item::Shape {
                steps: steps(outline),
                clip: clip.map(|(x, y, width, height)| {
                    let (x, y) = at(x, y);
                    (x, y, width * scale, height * scale)
                }),
                ink,
            },
            Item::Stroke { steps: outline, width, ink, dashed } => Item::Stroke { steps: steps(outline), width: width * scale, ink, dashed },
            Item::Link { x, y, width, height, to } => {
                let (x, y) = at(x, y);
                Item::Link { x, y, width: width * scale, height: height * scale, to }
            }
            Item::Control { x, y, width, height, control } => {
                let (x, y) = at(x, y);
                Item::Control { x, y, width: width * scale, height: height * scale, control }
            }
            Item::Picture { x, y, width, height, name } => {
                let (x, y) = at(x, y);
                Item::Picture { x, y, width: width * scale, height: height * scale, name }
            }
            Item::Fold { x, y, width, height, key, open } => {
                let (x, y) = at(x, y);
                Item::Fold { x, y, width: width * scale, height: height * scale, key, open }
            }
        }
    }

    pub fn moved(self, by_x: f64, by_y: f64) -> Item {
        self.placed(1.0, by_x, by_y)
    }
}
