//! What a page is, once laid out: marks, each at its place.

use crate::font::Font;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Color(pub u8, pub u8, pub u8);

/// The colours a page is written in (those of paper, or of a screen light or dark).
#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub ink: Color,
    pub faded: Color,
    pub rule: Color,
    pub accent: Color,
    pub paper: Color,
}

impl Theme {
    pub const PAPER: Theme = Theme { ink: Color(0, 0, 0), faded: Color(0x44, 0x44, 0x44), rule: Color(0xb9, 0xc3, 0xd2), accent: Color(0, 0, 0), paper: Color(255, 255, 255) };
}

#[derive(Clone, Copy, Debug)]
pub enum Step {
    Move(f64, f64),
    Line(f64, f64),
    Curve(f64, f64, f64, f64, f64, f64),
    Close,
}

impl Step {
    pub fn shift(&mut self, by_x: f64, by_y: f64) {
        match self {
            Step::Move(x, y) | Step::Line(x, y) => {
                *x += by_x;
                *y += by_y;
            }
            Step::Curve(x1, y1, x2, y2, x, y) => {
                *x1 += by_x;
                *x2 += by_x;
                *x += by_x;
                *y1 += by_y;
                *y2 += by_y;
                *y += by_y;
            }
            Step::Close => {}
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
        color: Color,
        bold: bool,
        slant: bool,
        /// each glyph this far after the one before, whatever its own width (code, on its squares)
        pitch: Option<f64>,
        glyphs: Vec<u16>,
        text: String,
        width: f64,
    },
    Line { x1: f64, y1: f64, x2: f64, y2: f64, width: f64, color: Color },
    Fill { x: f64, y: f64, width: f64, height: f64, color: Color },
    /// An outline, filled; what of it is outside `clip` (x, y, width, height) is not drawn.
    Shape { steps: Vec<Step>, clip: Option<(f64, f64, f64, f64)>, color: Color },
    /// A line drawn along an outline.
    Stroke { steps: Vec<Step>, width: f64, color: Color, dashed: bool },
    Link { x: f64, y: f64, width: f64, height: f64, to: String },
    /// Where a control of the page's program is (a slider, a field, a box
    /// to tick): on a screen a real one is laid over it. `index` is which of
    /// the program's controls it is; what else a screen needs is in `spec`
    /// (kind, low, high, step and value, with tabs between).
    Control { x: f64, y: f64, width: f64, height: f64, index: usize, spec: String },
    /// A picture (an emoji), by its name.
    Picture { x: f64, y: f64, width: f64, height: f64, name: String },
}

impl Item {
    pub fn moved(mut self, by_x: f64, by_y: f64) -> Item {
        match &mut self {
            Item::Glyphs { x, y, .. } | Item::Fill { x, y, .. } | Item::Link { x, y, .. } | Item::Picture { x, y, .. } | Item::Control { x, y, .. } => {
                *x += by_x;
                *y += by_y;
            }
            Item::Stroke { steps, .. } => {
                for step in steps.iter_mut() {
                    step.shift(by_x, by_y);
                }
            }
            Item::Shape { steps, clip, .. } => {
                for step in steps.iter_mut() {
                    match step {
                        Step::Move(x, y) | Step::Line(x, y) => {
                            *x += by_x;
                            *y += by_y;
                        }
                        Step::Curve(x1, y1, x2, y2, x, y) => {
                            *x1 += by_x;
                            *x2 += by_x;
                            *x += by_x;
                            *y1 += by_y;
                            *y2 += by_y;
                            *y += by_y;
                        }
                        Step::Close => {}
                    }
                }
                if let Some((x, y, _, _)) = clip {
                    *x += by_x;
                    *y += by_y;
                }
            }
            Item::Line { x1, y1, x2, y2, .. } => {
                *x1 += by_x;
                *x2 += by_x;
                *y1 += by_y;
                *y2 += by_y;
            }
        }
        self
    }
}
