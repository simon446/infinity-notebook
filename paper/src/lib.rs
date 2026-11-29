#![recursion_limit = "512"]
//! The paper of the Infinity Notebook: a page's Markdown laid out on ruled
//! sheets and written as a PDF, the same bytes wherever and whenever.

pub mod diagram;
pub mod doc;
pub mod emoji;
pub mod draw;
pub mod font;
pub mod layout;
pub mod pdf;
pub mod rough;

use wasm_bindgen::prelude::*;

/// The page as a PDF, without its emoji (see `pdf_with`).
#[wasm_bindgen]
pub fn pdf(markdown: &str, title: &str) -> Vec<u8> {
    pdf_of(markdown, title, &std::collections::BTreeMap::new())
}

/// The names of the pictures (emoji) a page has, with commas between: the
/// files www/emoji/<name>.png, which `pdf_with` is to be given.
#[wasm_bindgen]
pub fn pictures(markdown: &str) -> String {
    let fonts = font::Fonts::new();
    let page = doc::read(markdown);
    let rows = layout::lay(&page, &fonts, draw::Theme::PAPER, pdf::COLUMN);
    let mut names = std::collections::BTreeSet::new();
    for row in &rows {
        for item in &row.items {
            if let draw::Item::Picture { name, .. } = item {
                names.insert(name.clone());
            }
        }
    }
    names.into_iter().collect::<Vec<_>>().join(",")
}

/// The page as a PDF, with its pictures: their `names` (with commas
/// between), and their files one after another in `data`, each as long as
/// `lengths` says.
#[wasm_bindgen]
pub fn pdf_with(markdown: &str, title: &str, names: &str, lengths: &[u32], data: &[u8]) -> Vec<u8> {
    let mut pictures = std::collections::BTreeMap::new();
    let mut from = 0;
    for (name, length) in names.split(',').zip(lengths) {
        let to = (from + *length as usize).min(data.len());
        pictures.insert(name.to_string(), data[from..to].to_vec());
        from = to;
    }
    pdf_of(markdown, title, &pictures)
}

pub fn pdf_of(markdown: &str, title: &str, pictures: &std::collections::BTreeMap<String, Vec<u8>>) -> Vec<u8> {
    let fonts = font::Fonts::new();
    let page = doc::read(markdown);
    let theme = draw::Theme::PAPER;
    let rows = layout::lay(&page, &fonts, theme, pdf::COLUMN);
    pdf::write(&rows, &fonts, theme, title, pictures)
}

/// The page laid out for a screen `width` wide: its rows, and the marks on
/// each, as JSON (www/paperview.mjs draws them). Colours are named by what
/// they are for (0 ink, 1 faded, 2 rule, 3 accent): the screen has its own.
#[wasm_bindgen]
pub fn lay(markdown: &str, width: f64) -> String {
    use draw::{Color, Item};
    use std::fmt::Write as _;
    let fonts = font::Fonts::new();
    let page = doc::read(markdown);
    let theme = draw::Theme { ink: Color(0, 0, 0), faded: Color(1, 1, 1), rule: Color(2, 2, 2), accent: Color(3, 3, 3), paper: Color(4, 4, 4) };
    let rows = layout::lay(&page, &fonts, theme, width);
    let n = |value: f64| -> String {
        let hundredths = (value * 100.0).round() / 100.0;
        format!("{hundredths}")
    };
    let quoted = |text: &str| -> String {
        let mut out = String::from("\"");
        for character in text.chars() {
            match character {
                '"' => out.push_str("\\\""),
                '\\' => out.push_str("\\\\"),
                character if (character as u32) < 0x20 => write!(out, "\\u{:04x}", character as u32).unwrap(),
                character => out.push(character),
            }
        }
        out.push('"');
        out
    };
    let mut out = String::from("[");
    for (index, row) in rows.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        write!(out, "[{},[", row.lines).unwrap();
        for (index, item) in row.items.iter().enumerate() {
            if index > 0 {
                out.push(',');
            }
            match item {
                Item::Glyphs { x, y, font, size, color, bold, slant, pitch, glyphs, text, .. } => {
                    write!(out, "[\"g\",{},{},{},{},{},{},{},{},[", n(*x), n(*y), font.index(), n(*size), color.0, *bold as u8, *slant as u8, quoted(text)).unwrap();
                    let mut at = 0.0;
                    for (index, glyph) in glyphs.iter().enumerate() {
                        if index > 0 {
                            out.push(',');
                        }
                        out.push_str(&n(at));
                        at += pitch.unwrap_or_else(|| fonts.advance(*font, *glyph) * size);
                    }
                    out.push_str("]]");
                }
                Item::Stroke { steps, width, color, dashed } => {
                    let mut path = String::new();
                    for step in steps {
                        match step {
                            draw::Step::Move(x, y) => write!(path, "M{} {}", n(*x), n(*y)).unwrap(),
                            draw::Step::Line(x, y) => write!(path, "L{} {}", n(*x), n(*y)).unwrap(),
                            draw::Step::Curve(x1, y1, x2, y2, x, y) => write!(path, "C{} {} {} {} {} {}", n(*x1), n(*y1), n(*x2), n(*y2), n(*x), n(*y)).unwrap(),
                            draw::Step::Close => path.push('Z'),
                        }
                    }
                    write!(out, "[\"s\",{},{},{},{}]", quoted(&path), n(*width), color.0, *dashed as u8).unwrap();
                }
                Item::Shape { steps, clip, color } => {
                    let mut path = String::new();
                    for step in steps {
                        match step {
                            draw::Step::Move(x, y) => write!(path, "M{} {}", n(*x), n(*y)).unwrap(),
                            draw::Step::Line(x, y) => write!(path, "L{} {}", n(*x), n(*y)).unwrap(),
                            draw::Step::Curve(x1, y1, x2, y2, x, y) => write!(path, "C{} {} {} {} {} {}", n(*x1), n(*y1), n(*x2), n(*y2), n(*x), n(*y)).unwrap(),
                            draw::Step::Close => path.push('Z'),
                        }
                    }
                    let clip = clip.map_or("null".to_string(), |(x, y, width, height)| format!("[{},{},{},{}]", n(x), n(y), n(width), n(height)));
                    write!(out, "[\"p\",{},{},{}]", quoted(&path), clip, color.0).unwrap();
                }
                Item::Line { x1, y1, x2, y2, width, color } => write!(out, "[\"l\",{},{},{},{},{},{}]", n(*x1), n(*y1), n(*x2), n(*y2), n(*width), color.0).unwrap(),
                Item::Fill { x, y, width, height, color } => write!(out, "[\"f\",{},{},{},{},{}]", n(*x), n(*y), n(*width), n(*height), color.0).unwrap(),
                Item::Picture { x, y, width, height, name } => write!(out, "[\"i\",{},{},{},{},{}]", n(*x), n(*y), n(*width), n(*height), quoted(name)).unwrap(),
                Item::Link { x, y, width, height, to } => write!(out, "[\"a\",{},{},{},{},{}]", n(*x), n(*y), n(*width), n(*height), quoted(to)).unwrap(),
            }
        }
        out.push_str("]]");
    }
    out.push(']');
    out
}

/// The fonts a page may be written in, in the order its marks number them:
/// each is the file www/type/<name>.ttf.
#[wasm_bindgen]
pub fn fonts() -> String {
    font::Font::all().iter().map(|font| font.name()).collect::<Vec<_>>().join(",")
}
