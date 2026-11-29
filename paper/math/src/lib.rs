//! The notebook's math: a formula set by KaTeX (in Rust: katex-rs, and
//! katex-native for where each mark goes) and written out as marks, a line
//! each, for the paper to put on a page (paper/src/diagram.rs says how
//! they are written). A module of its own: a page without a formula never
//! loads it, and the paper can change without this being built again.

use std::fmt::Write as _;
use wasm_bindgen::prelude::*;

fn number(value: f64) -> String {
    // (ten-thousandths of the writing's size: finer than can be seen, and the same digits everywhere)
    let rounded = (value * 10000.0).round() / 10000.0;
    format!("{}", if rounded == 0.0 { 0.0 } else { rounded })
}

fn colour(color: Option<katex_native::Color>) -> String {
    color.map_or("ink".to_string(), |color| format!("#{:02x}{:02x}{:02x}", color.r, color.g, color.b))
}

/// The formula `source` (LaTeX), on lines of its own (`display`) or in a
/// line of writing, as marks; nothing if it cannot be set.
#[wasm_bindgen]
pub fn formula(source: &str, display: bool) -> String {
    thread_local! {
        static KATEX: katex_native::katex::KatexContext = katex_native::katex::KatexContext::default();
    }
    let Ok(layout) = KATEX.with(|katex| katex_native::layout(katex, source, display)) else {
        return String::new();
    };
    let mut out = format!("M\t{}\t{}\t{}\n", number(layout.width), number(layout.height), number(layout.depth));
    for item in &layout.items {
        match item {
            katex_native::Item::Text { x, y, text, font, size, color } => {
                let files = katex_native::FONTS;
                let file = files.iter().find(|file| file.font == *font).or_else(|| files.iter().find(|file| file.font.family == font.family)).unwrap_or(&files[0]);
                let text: String = text.chars().filter(|character| *character != '\t' && *character != '\n').collect();
                writeln!(out, "G\t{}\t{}\t{}\t{}\t{}\t0\t{}", number(*x), number(*y), file.postscript_name(), number(*size), colour(*color), text).unwrap();
            }
            katex_native::Item::Rect { x, y, width, height, color } => writeln!(out, "R\t{}\t{}\t{}\t{}\t{}", number(*x), number(*y), number(*width), number(*height), colour(*color)).unwrap(),
            katex_native::Item::Line { from, to, thickness, color } => writeln!(out, "L\t{}\t{}\t{}\t{}\t{}\t{}", number(from.0), number(from.1), number(to.0), number(to.1), number(*thickness), colour(*color)).unwrap(),
            katex_native::Item::Path { commands, clip, color } => {
                let mut path = String::new();
                for command in commands {
                    if !path.is_empty() {
                        path.push(' ');
                    }
                    match command {
                        katex_native::PathCommand::MoveTo(x, y) => write!(path, "M {} {}", number(*x), number(*y)).unwrap(),
                        katex_native::PathCommand::LineTo(x, y) => write!(path, "L {} {}", number(*x), number(*y)).unwrap(),
                        katex_native::PathCommand::CubicTo(x1, y1, x2, y2, x, y) => write!(path, "C {} {} {} {} {} {}", number(*x1), number(*y1), number(*x2), number(*y2), number(*x), number(*y)).unwrap(),
                        katex_native::PathCommand::Close => path.push('Z'),
                    }
                }
                writeln!(out, "K\t{}\t{}\t{}\t{}\t{}\t{}", number(clip.x), number(clip.y), number(clip.width), number(clip.height), colour(*color), path).unwrap();
            }
            _ => {}
        }
    }
    out
}
