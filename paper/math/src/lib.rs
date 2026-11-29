//! The notebook's math: a formula set by KaTeX (in Rust: katex-rs, and
//! katex-native for where each mark goes), and handed over as marks
//! (paper/marks) for the paper to put on a page. A module of its own: a
//! page without a formula never loads it, and the paper can change without
//! this being built again.

use infinity_paper_marks::{encode, Drawing, Ink, Mark, Step};
use wasm_bindgen::prelude::*;

fn ink(color: Option<katex_native::Color>) -> Ink {
    // (the page's ink, unless the formula names a colour)
    color.map_or(Ink::Ink, |color| Ink::Rgb(color.r, color.g, color.b))
}

/// The formula `source` (LaTeX), on lines of its own (`display`) or in a
/// line of writing: its marks, for writing of size 1, from the left end of
/// the line it stands on. Or why it cannot be set.
pub fn set(source: &str, display: bool) -> Result<Drawing, String> {
    thread_local! {
        // (KaTeX's tables: made once)
        static KATEX: katex_native::katex::KatexContext = katex_native::katex::KatexContext::default();
    }
    let layout = KATEX.with(|katex| katex_native::layout(katex, source, display)).map_err(|problem| format!("{problem}"))?;
    let marks = layout
        .items
        .iter()
        .filter_map(|item| match item {
            katex_native::Item::Text { x, y, text, font, size, color } => {
                let files = katex_native::FONTS;
                let file = files.iter().find(|file| file.font == *font).or_else(|| files.iter().find(|file| file.font.family == font.family)).unwrap_or(&files[0]);
                Some(Mark::Writing { x: *x, y: *y, font: file.postscript_name(), size: *size, ink: ink(*color), bold: false, text: text.clone() })
            }
            katex_native::Item::Rect { x, y, width, height, color } => Some(Mark::Fill { x: *x, y: *y, width: *width, height: *height, ink: ink(*color) }),
            katex_native::Item::Line { from, to, thickness, color } => Some(Mark::Line { x1: from.0, y1: from.1, x2: to.0, y2: to.1, width: *thickness, ink: ink(*color) }),
            katex_native::Item::Path { commands, clip, color } => Some(Mark::Shape {
                steps: commands
                    .iter()
                    .map(|command| match command {
                        katex_native::PathCommand::MoveTo(x, y) => Step::Move(*x, *y),
                        katex_native::PathCommand::LineTo(x, y) => Step::Line(*x, *y),
                        katex_native::PathCommand::CubicTo(x1, y1, x2, y2, x, y) => Step::Curve(*x1, *y1, *x2, *y2, *x, *y),
                        katex_native::PathCommand::Close => Step::Close,
                    })
                    .collect(),
                clip: Some([clip.x, clip.y, clip.width, clip.height]),
                ink: ink(*color),
            }),
            _ => None,
        })
        .collect();
    Ok(Drawing { width: layout.width, height: layout.height, depth: layout.depth, marks })
}

/// The same, for the page's script: the marks as bytes (for the paper's
/// `give_formula`), or an error that says why the formula cannot be set.
#[wasm_bindgen]
pub fn formula(source: &str, display: bool) -> Result<Vec<u8>, JsError> {
    set(source, display).map(|drawing| encode(&drawing)).map_err(|problem| JsError::new(&problem))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fraction_is_set() {
        let drawing = set(r"\frac{a}{b}", true).expect("a formula KaTeX knows");
        assert!(drawing.width > 0.0 && drawing.height > 0.0 && drawing.depth > 0.0);
        // (its letters, and the line between them)
        assert!(drawing.marks.iter().any(|mark| matches!(mark, Mark::Writing { text, .. } if text == "a")));
        assert!(drawing.marks.iter().any(|mark| !matches!(mark, Mark::Writing { .. })));
    }

    #[test]
    fn the_same_formula_is_the_same_bytes() {
        let once = encode(&set(r"\int_0^1 x^2\,dx", true).unwrap());
        assert_eq!(once, encode(&set(r"\int_0^1 x^2\,dx", true).unwrap()));
    }

    #[test]
    fn what_cannot_be_set_says_why() {
        assert!(set(r"\frac{a}{", false).is_err());
    }
}
