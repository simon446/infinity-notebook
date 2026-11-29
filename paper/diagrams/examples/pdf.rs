//! cargo run --release --example pdf -- page.md page.pdf [the folder of emoji pictures]
//! A whole page as a PDF, with its diagrams drawn and its formulas set.
use infinity_paper::BETWEEN;

fn main() {
    let arguments: Vec<String> = std::env::args().collect();
    let markdown = std::fs::read_to_string(&arguments[1]).expect("a page of Markdown");
    let folder = arguments.get(3).cloned().unwrap_or_else(|| concat!(env!("CARGO_MANIFEST_DIR"), "/../../www/emoji").to_string());
    let between = BETWEEN.to_string();
    let drawings: Vec<String> = infinity_paper::diagrams(&markdown).split(BETWEEN).filter(|source| !source.is_empty()).map(infinity_paper_diagrams::diagram).collect();
    let formulas: std::collections::BTreeMap<String, String> = infinity_paper::doc::formulas(&markdown).into_iter().map(|key| { let written = infinity_paper_math::formula(&key[1..], key.starts_with('d')); (key, written) }).collect();
    let maths = formulas.values().cloned().collect::<Vec<_>>().join(&between);
    let mut pictures = std::collections::BTreeMap::new();
    for name in infinity_paper::pictures(&markdown, &drawings.join(&between), &maths).split(',').filter(|name| !name.is_empty()) {
        if let Ok(file) = std::fs::read(format!("{folder}/{name}.png")) {
            pictures.insert(name.to_string(), file);
        }
    }
    std::fs::write(&arguments[2], infinity_paper::pdf_of(&markdown, "A page", &drawings, &formulas, &pictures)).expect("somewhere to write");
}
