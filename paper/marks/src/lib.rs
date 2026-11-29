//! What the notebook's modules hand each other.
//!
//! The paper (the layout and the PDF), its math and its diagrams are
//! modules of their own, each built by itself and fetched only by a page
//! that needs it. A formula or a diagram is made in one module and placed
//! by another, so it crosses between them: as a `Drawing`, a list of marks,
//! written out as bytes (`encode`) and read again (`decode`). The marks are
//! defined here, once, for all of them.
//!
//! The first byte says which way of writing them out it is (`VERSION`). A
//! module built before the marks last changed is so found out, rather than
//! misread: its bytes are refused.

use serde::{Deserialize, Serialize};

/// Which way of writing marks out this is. Changed whenever a type below is.
pub const VERSION: u8 = 1;

/// What a mark is drawn in: one of the page's own colours, whatever they
/// are where the page is shown (paper, a light screen, a dark one), or a
/// colour of its own.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub enum Ink {
    Ink,
    Faded,
    Rule,
    Accent,
    Paper,
    /// what the page's program has worked out
    Worked,
    /// what has gone wrong
    Wrong,
    Rgb(u8, u8, u8),
    // (new inks go here, at the end: the ones above are then written out as they were, and a module built before still reads)
    /// in code: a string, what was added
    Green,
    /// in code: a name being given, a kind of thing
    Brown,
}

/// A step of an outline.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub enum Step {
    Move(f64, f64),
    Line(f64, f64),
    /// a curve by two handles to a point
    Curve(f64, f64, f64, f64, f64, f64),
    Close,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub enum Mark {
    /// Writing in one font from (x, y), y being the line it stands on. The
    /// font is named as the paper names it (the name inside the font file).
    Writing { x: f64, y: f64, font: String, size: f64, ink: Ink, bold: bool, text: String },
    /// A box, filled; y is its top.
    Fill { x: f64, y: f64, width: f64, height: f64, ink: Ink },
    /// A straight line.
    Line { x1: f64, y1: f64, x2: f64, y2: f64, width: f64, ink: Ink },
    /// An outline, filled; with `clip` (x, y, width, height), shown only inside that box.
    Shape { steps: Vec<Step>, clip: Option<[f64; 4]>, ink: Ink },
    /// A line drawn along an outline.
    Stroke { steps: Vec<Step>, width: f64, ink: Ink, dashed: bool },
    /// A picture (an emoji), by the name of its file.
    Picture { x: f64, y: f64, width: f64, height: f64, name: String },
}

/// Something drawn: a diagram, from its top left, in pixels; or a formula,
/// from the left end of the line it stands on, for writing of size 1 (it
/// reaches `height` above that line and `depth` below).
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
pub struct Drawing {
    pub width: f64,
    pub height: f64,
    pub depth: f64,
    pub marks: Vec<Mark>,
}

#[derive(Debug, PartialEq)]
pub enum Refused {
    /// nothing was handed over
    Empty,
    /// written out by a module built for another version of the marks
    Version { found: u8, wanted: u8 },
    /// not marks at all, or cut short
    Garbled,
}

impl std::fmt::Display for Refused {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refused::Empty => write!(out, "nothing was handed over"),
            Refused::Version { found, wanted } => write!(out, "marks of version {found}, where version {wanted} is read: a module of the notebook has to be built again (tools/build-modules.sh)"),
            Refused::Garbled => write!(out, "what was handed over cannot be read as marks"),
        }
    }
}

impl std::error::Error for Refused {}

/// A drawing as bytes.
pub fn encode(drawing: &Drawing) -> Vec<u8> {
    let mut bytes = vec![VERSION];
    bytes.extend(postcard::to_allocvec(drawing).expect("marks can always be written out"));
    bytes
}

/// A drawing from its bytes.
pub fn decode(bytes: &[u8]) -> Result<Drawing, Refused> {
    match bytes.split_first() {
        None => Err(Refused::Empty),
        Some((&found, _)) if found != VERSION => Err(Refused::Version { found, wanted: VERSION }),
        Some((_, rest)) => postcard::from_bytes(rest).map_err(|_| Refused::Garbled),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drawing() -> Drawing {
        Drawing {
            width: 120.5,
            height: 30.0,
            depth: 0.25,
            marks: vec![
                Mark::Writing { x: 1.0, y: 2.0, font: "Handlee-Regular".into(), size: 19.0, ink: Ink::Ink, bold: false, text: "a\tb\n🍕".into() },
                Mark::Shape { steps: vec![Step::Move(0.0, 0.0), Step::Curve(1.0, 2.0, 3.0, 4.0, 5.0, 6.0), Step::Close], clip: Some([0.0, 0.0, 9.0, 9.0]), ink: Ink::Rgb(1, 2, 3) },
                Mark::Stroke { steps: vec![Step::Line(1.5, -2.5)], width: 1.3, ink: Ink::Faded, dashed: true },
            ],
        }
    }

    #[test]
    fn comes_back_as_it_went() {
        // (any text: tabs, new lines and emoji are just text here)
        assert_eq!(decode(&encode(&drawing())), Ok(drawing()));
    }

    #[test]
    fn the_same_marks_are_the_same_bytes() {
        assert_eq!(encode(&drawing()), encode(&drawing()));
    }

    #[test]
    fn another_version_is_refused() {
        let mut bytes = encode(&drawing());
        bytes[0] = VERSION + 1;
        assert_eq!(decode(&bytes), Err(Refused::Version { found: VERSION + 1, wanted: VERSION }));
        assert_eq!(decode(&[]), Err(Refused::Empty));
        assert_eq!(decode(&[VERSION, 0xff, 0xff, 0xff]), Err(Refused::Garbled));
    }
}
