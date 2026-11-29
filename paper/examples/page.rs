//! cargo run --release --example page -- page.md page.pdf [answer.json]
//! A page as a PDF by the paper alone (no diagrams drawn, no formulas set),
//! with what its program answered read from a file of JSON, if one is given.
fn main() {
    let arguments: Vec<String> = std::env::args().collect();
    let markdown = std::fs::read_to_string(&arguments[1]).expect("a page of Markdown");
    let mut page = infinity_paper::Page::read(&markdown);
    if let Some(answer) = arguments.get(3).and_then(|file| std::fs::read_to_string(file).ok()) {
        page.take_answer(&answer).expect("an answer that can be read");
    }
    for name in page.pictures() {
        if let Ok(file) = std::fs::read(format!("{}/../www/emoji/{name}.png", env!("CARGO_MANIFEST_DIR"))) {
            page.give_picture(&name, &file);
        }
    }
    std::fs::write(&arguments[2], page.pdf("A page")).expect("somewhere to write");
}
