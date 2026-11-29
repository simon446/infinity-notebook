//! cargo run --example pdf -- page.md page.pdf [answer.json]
//! A whole page as a PDF: its diagrams drawn, its formulas set, and what its
//! program answered read from a file of JSON, if one is given.
fn main() {
    let arguments: Vec<String> = std::env::args().collect();
    let markdown = std::fs::read_to_string(&arguments[1]).expect("a page of Markdown");
    let mut page = infinity_paper::Page::read(&markdown);
    for (index, source) in page.diagrams().iter().enumerate() {
        match infinity_paper_diagrams::draw(source) {
            Ok(drawing) => page.take_diagram(index, &infinity_paper::marks::encode(&drawing)).expect("marks of this version"),
            Err(problem) => eprintln!("a diagram was not drawn: {problem}"),
        }
    }
    for key in page.formulas() {
        match infinity_paper_math::set(&key[1..], key.starts_with('d')) {
            Ok(drawing) => page.take_formula(&key, &infinity_paper::marks::encode(&drawing)).expect("marks of this version"),
            Err(problem) => eprintln!("a formula was not set: {problem}"),
        }
    }
    if let Some(answer) = arguments.get(3).and_then(|file| std::fs::read_to_string(file).ok()) {
        page.take_answer(&answer).expect("an answer that can be read");
    }
    for name in page.pictures() {
        if let Ok(file) = std::fs::read(format!("{}/../../www/emoji/{name}.png", env!("CARGO_MANIFEST_DIR"))) {
            page.give_picture(&name, &file);
        }
    }
    std::fs::write(&arguments[2], page.pdf("A page")).expect("somewhere to write");
}
