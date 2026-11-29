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
pub mod sketch;

use wasm_bindgen::prelude::*;

/// What separates one diagram from the next where several are handed over in one string.
pub const BETWEEN: char = '\u{1}';

fn drawings(written: &str) -> Vec<String> {
    if written.is_empty() { Vec::new() } else { written.split(BETWEEN).map(str::to_string).collect() }
}

/// The page's diagrams, as the Mermaid they are written in, with `BETWEEN`
/// between them. They are drawn by the notebook's diagrams (paper/diagrams,
/// a module of its own), and what that writes for each is handed back, in
/// the same order and with the same sign between, as `drawings` below.
#[wasm_bindgen]
pub fn diagrams(markdown: &str) -> String {
    let page = doc::read(markdown);
    doc::diagrams(&page).join(&BETWEEN.to_string())
}

/// The page's formulas, each once, with `BETWEEN` between them: a letter
/// (d: on lines of its own, i: in a line) and then the formula as written.
/// They are set by the notebook's math (paper/math, a module of its own),
/// and what that writes for each is handed back, in the same order and
/// with the same sign between, as `maths` below.
#[wasm_bindgen]
pub fn formulas(markdown: &str) -> String {
    doc::formulas(markdown).join(&BETWEEN.to_string())
}

/// What separates the two halves of a program, or of its answer, where they are handed over in one string.
pub const HALVES: char = '\u{3}';

/// The page's program: the code of its blocks, `BETWEEN` between them,
/// then `HALVES`, then the values in its writing (what each is written as)
/// with `BETWEEN` between them. Empty if the page has no program. It is run
/// by the page (compute.mjs, in MicroPython), and what it answers is handed
/// back as `answer` below: for each block what `layout::Layout::program`
/// reads, `BETWEEN` between them, then `HALVES`, then each value as it
/// came out (one that could not be worked out starts with \u{2}).
#[wasm_bindgen]
pub fn program(markdown: &str) -> String {
    if !doc::computing(markdown) {
        return String::new();
    }
    let page = doc::read(markdown);
    let between = BETWEEN.to_string();
    format!("{}{HALVES}{}", doc::cells(&page).join(&between), doc::values(markdown).1.join(&between))
}

fn handed(markdown: &str, drawings: &str, maths: &str, answer: &str) -> layout::Handed {
    let (cells, values) = answer.split_once(HALVES).unwrap_or((answer, ""));
    let list = |written: &str| if written.is_empty() { Vec::new() } else { written.split(BETWEEN).map(str::to_string).collect::<Vec<_>>() };
    layout::Handed { drawings: self::drawings(drawings), formulas: self::maths(markdown, maths), cells: list(cells), values: list(values) }
}

fn maths(markdown: &str, written: &str) -> std::collections::BTreeMap<String, String> {
    if written.is_empty() {
        return std::collections::BTreeMap::new();
    }
    doc::formulas(markdown).into_iter().zip(written.split(BETWEEN).map(str::to_string)).collect()
}

/// The page as a PDF, without its emoji, diagrams and formulas (see `pdf_with`).
#[wasm_bindgen]
pub fn pdf(markdown: &str, title: &str) -> Vec<u8> {
    pdf_of(markdown, title, &layout::Handed::default(), &std::collections::BTreeMap::new())
}

/// The names of the pictures (emoji) a page has, with commas between: the
/// files www/emoji/<name>.png, which `pdf_with` is to be given.
#[wasm_bindgen]
pub fn pictures(markdown: &str, drawings: &str, maths: &str, answer: &str) -> String {
    let fonts = font::Fonts::new();
    let page = doc::read(markdown);
    let rows = layout::lay(&page, &fonts, draw::Theme::PAPER, pdf::COLUMN, &handed(markdown, drawings, maths, answer));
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

/// The page as a PDF, with its diagrams (`drawings`), its formulas (`maths`) and its pictures:
/// their `names` (with commas between), and their files one after another
/// in `data`, each as long as `lengths` says.
#[wasm_bindgen]
pub fn pdf_with(markdown: &str, title: &str, drawings: &str, maths: &str, answer: &str, names: &str, lengths: &[u32], data: &[u8]) -> Vec<u8> {
    let mut pictures = std::collections::BTreeMap::new();
    let mut from = 0;
    for (name, length) in names.split(',').zip(lengths) {
        let to = (from + *length as usize).min(data.len());
        pictures.insert(name.to_string(), data[from..to].to_vec());
        from = to;
    }
    pdf_of(markdown, title, &handed(markdown, drawings, maths, answer), &pictures)
}

pub fn pdf_of(markdown: &str, title: &str, handed: &layout::Handed, pictures: &std::collections::BTreeMap<String, Vec<u8>>) -> Vec<u8> {
    let fonts = font::Fonts::new();
    let page = doc::read(markdown);
    let theme = draw::Theme::PAPER;
    let rows = layout::lay(&page, &fonts, theme, pdf::COLUMN, handed);
    pdf::write(&rows, &fonts, theme, title, pictures)
}

/// The page laid out for a screen `width` wide: its rows, and the marks on
/// each, as JSON (www/paperview.mjs draws them). Colours are named by what
/// they are for (0 ink, 1 faded, 2 rule, 3 accent): the screen has its own.
#[wasm_bindgen]
pub fn lay(markdown: &str, width: f64, drawings: &str, maths: &str, answer: &str) -> String {
    use draw::{Color, Item};
    use std::fmt::Write as _;
    let fonts = font::Fonts::new();
    let page = doc::read(markdown);
    // (the page's own colours stand as these, which nothing else is: see `shade`)
    let theme = draw::Theme { ink: Color(1, 0, 254), faded: Color(2, 0, 254), rule: Color(3, 0, 254), accent: Color(4, 0, 254), paper: Color(5, 0, 254) };
    let shade = |color: &Color| if color.1 == 0 && color.2 == 254 && (1..=5).contains(&color.0) { format!("{}", color.0 - 1) } else { format!("\"#{:02x}{:02x}{:02x}\"", color.0, color.1, color.2) };
    let rows = layout::lay(&page, &fonts, theme, width, &handed(markdown, drawings, maths, answer));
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
                    write!(out, "[\"g\",{},{},{},{},{},{},{},{},[", n(*x), n(*y), font.index(), n(*size), shade(color), *bold as u8, *slant as u8, quoted(text)).unwrap();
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
                    write!(out, "[\"s\",{},{},{},{}]", quoted(&path), n(*width), shade(color), *dashed as u8).unwrap();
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
                    write!(out, "[\"p\",{},{},{}]", quoted(&path), clip, shade(color)).unwrap();
                }
                Item::Line { x1, y1, x2, y2, width, color } => write!(out, "[\"l\",{},{},{},{},{},{}]", n(*x1), n(*y1), n(*x2), n(*y2), n(*width), shade(color)).unwrap(),
                Item::Fill { x, y, width, height, color } => write!(out, "[\"f\",{},{},{},{},{}]", n(*x), n(*y), n(*width), n(*height), shade(color)).unwrap(),
                Item::Control { x, y, width, height, index, spec } => write!(out, "[\"c\",{},{},{},{},{},{}]", n(*x), n(*y), n(*width), n(*height), index, quoted(spec)).unwrap(),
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
