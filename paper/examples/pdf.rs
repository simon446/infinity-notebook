//! cargo run --release --example pdf -- page.md page.pdf
fn main() {
    let arguments: Vec<String> = std::env::args().collect();
    let markdown = std::fs::read_to_string(&arguments[1]).expect("a page of Markdown");
    std::fs::write(&arguments[2], infinity_paper::pdf(&markdown, "A page")).expect("somewhere to write");
}
