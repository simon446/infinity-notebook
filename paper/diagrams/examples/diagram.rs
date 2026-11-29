//! cargo run --release --example diagram -- diagram.mmd out.svg
//! A diagram as the paper draws it, as an SVG of its own marks: to lay over
//! what Mermaid draws in a browser and see where the two differ.
use infinity_paper::draw::{Ink, Item, Step, Theme};
use std::fmt::Write as _;

fn main() {
    let arguments: Vec<String> = std::env::args().collect();
    let source = std::fs::read_to_string(&arguments[1]).expect("a diagram");
    let fonts = infinity_paper::font::Fonts::new();
    let drawing = infinity_paper_diagrams::draw(&source).expect("a diagram that can be drawn");
    let items = infinity_paper::diagram::items(&drawing, &fonts);
    let hex = |ink: &Ink| { let colour = Theme::PAPER.colour(*ink); format!("#{:02x}{:02x}{:02x}", colour.0, colour.1, colour.2) };
    let path = |steps: &[Step]| {
        let mut d = String::new();
        for step in steps {
            match step {
                Step::Move(x, y) => write!(d, "M{x:.2} {y:.2}").unwrap(),
                Step::Line(x, y) => write!(d, "L{x:.2} {y:.2}").unwrap(),
                Step::Curve(a, b, c, e, x, y) => write!(d, "C{a:.2} {b:.2} {c:.2} {e:.2} {x:.2} {y:.2}").unwrap(),
                Step::Close => d.push('Z'),
            }
        }
        d
    };
    let mut out = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{0}\" height=\"{1}\" viewBox=\"0 0 {0} {1}\">", drawing.width, drawing.height);
    for item in &items {
        match item {
            Item::Shape { steps, ink, .. } => write!(out, "<path d=\"{}\" fill=\"{}\"/>", path(steps), hex(ink)).unwrap(),
            Item::Stroke { steps, width, ink, dashed } => write!(out, "<path d=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{width}\"{}/>", path(steps), hex(ink), if *dashed { " stroke-dasharray=\"3 4\"" } else { "" }).unwrap(),
            Item::Glyphs { x, y, size, ink, text, glyphs, font, .. } => {
                let mut at = 0.0;
                let places: Vec<String> = glyphs.iter().map(|glyph| { let place = format!("{:.2}", x + at); at += fonts.advance(*font, *glyph) * size; place }).collect();
                let text = text.replace('&', "&amp;").replace('<', "&lt;");
                write!(out, "<text x=\"{}\" y=\"{y:.2}\" font-size=\"{size}\" font-family=\"Handlee\" fill=\"{}\" xml:space=\"preserve\">{text}</text>", places.join(" "), hex(ink)).unwrap();
            }
            Item::Picture { x, y, width, height, name } => write!(out, "<image x=\"{x:.2}\" y=\"{y:.2}\" width=\"{width:.2}\" height=\"{height:.2}\" href=\"file://{}/../../www/emoji/{name}.png\"/>", env!("CARGO_MANIFEST_DIR")).unwrap(),
            Item::Line { x1, y1, x2, y2, width, ink } => write!(out, "<path d=\"M{x1} {y1}L{x2} {y2}\" stroke=\"{}\" stroke-width=\"{width}\"/>", hex(ink)).unwrap(),
            Item::Fill { x, y, width, height, ink } => write!(out, "<rect x=\"{x}\" y=\"{y}\" width=\"{width}\" height=\"{height}\" fill=\"{}\"/>", hex(ink)).unwrap(),
            Item::Link { .. } | Item::Control { .. } | Item::Fold { .. } => {}
        }
    }
    out.push_str("</svg>");
    std::fs::write(&arguments[2], out).expect("somewhere to write");
}
