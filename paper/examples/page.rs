//! cargo run --release --example page -- page.md page.pdf [answer.txt]
//! A page as a PDF by the paper alone (no diagrams drawn, no formulas set),
//! with what its program answered read from a file, if one is given: a line
//! for each part, an empty line between blocks, then "====" and a value a line.
fn main() {
    let arguments: Vec<String> = std::env::args().collect();
    let markdown = std::fs::read_to_string(&arguments[1]).expect("a page of Markdown");
    let mut handed = infinity_paper::layout::Handed::default();
    if let Some(answer) = arguments.get(3).and_then(|file| std::fs::read_to_string(file).ok()) {
        let (cells, values) = answer.split_once("====\n").unwrap_or((&answer, ""));
        handed.cells = cells.split("\n\n").map(str::to_string).collect();
        handed.values = values.lines().map(str::to_string).collect();
    }
    let mut pictures = std::collections::BTreeMap::new();
    let fonts = infinity_paper::font::Fonts::new();
    let page = infinity_paper::doc::read(&markdown);
    for row in infinity_paper::layout::lay(&page, &fonts, infinity_paper::draw::Theme::PAPER, infinity_paper::pdf::COLUMN, &handed) {
        for item in row.items {
            if let infinity_paper::draw::Item::Picture { name, .. } = item {
                if let Ok(file) = std::fs::read(format!("{}/../www/emoji/{name}.png", env!("CARGO_MANIFEST_DIR"))) {
                    pictures.insert(name, file);
                }
            }
        }
    }
    std::fs::write(&arguments[2], infinity_paper::pdf_of(&markdown, "A page", &handed, &pictures)).expect("somewhere to write");
}
