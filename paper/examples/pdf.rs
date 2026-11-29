//! cargo run --release --example pdf -- page.md page.pdf [the folder of emoji pictures]
fn main() {
    let arguments: Vec<String> = std::env::args().collect();
    let markdown = std::fs::read_to_string(&arguments[1]).expect("a page of Markdown");
    let folder = arguments.get(3).cloned().unwrap_or_else(|| concat!(env!("CARGO_MANIFEST_DIR"), "/../www/emoji").to_string());
    let mut pictures = std::collections::BTreeMap::new();
    for name in infinity_paper::pictures(&markdown).split(',').filter(|name| !name.is_empty()) {
        if let Ok(file) = std::fs::read(format!("{folder}/{name}.png")) {
            pictures.insert(name.to_string(), file);
        }
    }
    std::fs::write(&arguments[2], infinity_paper::pdf_of(&markdown, "A page", &pictures)).expect("somewhere to write");
}
