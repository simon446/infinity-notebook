//! How a page's Markdown is read, and what the paper makes of what it is handed.
use infinity_paper::doc::{self, Block, Inline};
use infinity_paper::draw::Item;

#[test]
fn values_are_taken_out_of_the_writing_only() {
    let page = "```python run\nn = 2\n```\n\nThere are {n * 2} and `{not this}` and $x^{2}$.\n\n```\n{nor this}\n```\n";
    let (_, values) = doc::values(page);
    assert_eq!(values, ["n * 2"]);
    // (stars in a value are not emphasis)
    let read = doc::read(page);
    let found = read.blocks.iter().any(|block| matches!(block, Block::Paragraph(inlines) if inlines.iter().any(|inline| matches!(inline, Inline::Value(0, written) if written == "n * 2"))));
    assert!(found, "the value is in the paragraph, whole");
}

#[test]
fn a_page_without_a_program_has_no_values() {
    assert!(doc::values("Braces {like these} are just braces.").1.is_empty());
    assert_eq!(infinity_paper::Page::read("Braces {like these}.").program(), "");
}

#[test]
fn the_program_is_its_blocks_in_order() {
    let page = infinity_paper::Page::read("```python run\na = 1\n```\n\n> ```python run hide\n> b = 2\n> ```\n\n{a + b}\n");
    assert_eq!(page.program(), r#"{"cells":["a = 1\n","b = 2\n"],"exprs":["a + b"]}"#);
}

#[test]
fn a_section_that_folds_is_read_with_its_heading() {
    let read = doc::read("<details>\n<summary>More</summary>\n\nInside.\n\n</details>\n\nAfter.\n");
    assert!(matches!(&read.blocks[0], Block::Details { summary, blocks } if summary == "More" && blocks.len() == 1));
    assert_eq!(read.blocks.len(), 2);
}

#[test]
fn footnotes_are_numbered_as_they_are_pointed_to() {
    let page = infinity_paper::Page::read("Second first.[^b] Then the first.[^a]\n\n[^a]: Alpha.\n[^b]: Beta.\n");
    let said: Vec<String> = page.rows(600.0).into_iter().flat_map(|row| row.items).filter_map(|item| if let Item::Glyphs { text, .. } = item { Some(text) } else { None }).collect();
    let all = said.join("|");
    // (Beta was pointed to first: it is note 1)
    assert!(all.find("Beta").unwrap() < all.find("Alpha").unwrap(), "{all}");
}

#[test]
fn an_answer_is_put_on_the_page() {
    let mut page = infinity_paper::Page::read("```python run hide\nn = slider(1, 9, 4)\nshow(n)\n```\n\nIt is {n}, not {missing}.\n");
    page.take_answer(r#"{"cells":[{"controls":[{"index":0,"kind":"slider","name":"n","low":1,"high":9,"step":1,"value":"4"}],"out":[{"kind":"text","text":"4\n"}]}],"values":[{"text":"4"},{"error":"NameError"}]}"#).unwrap();
    let items: Vec<Item> = page.rows(600.0).into_iter().flat_map(|row| row.items).collect();
    assert!(items.iter().any(|item| matches!(item, Item::Control { control, .. } if control.name == "n" && control.index == 0)));
    let said: String = items.iter().filter_map(|item| if let Item::Glyphs { text, .. } = item { Some(text.as_str()) } else { None }).collect();
    assert!(said.contains("It is ") && said.contains("{missing}"), "{said}");
    // (the code is put away)
    assert!(!said.contains("slider("), "{said}");
}

#[test]
fn an_answer_that_is_not_one_is_refused() {
    let mut page = infinity_paper::Page::read("```python run\nx = 1\n```\n");
    assert!(page.take_answer("not json").is_err());
    assert!(page.take_diagram(0, &[]).is_err());
}

#[test]
fn a_page_for_a_screen_is_json_with_named_marks() {
    let page = infinity_paper::Page::read("# Hi\n\n```\ncode\n```\n");
    let lay: serde_json::Value = serde_json::from_str(&page.lay(600.0)).unwrap();
    let first = &lay[0];
    assert_eq!(first["lines"], 2);
    assert_eq!(first["marks"][0]["is"], "glyphs");
    assert_eq!(first["marks"][0]["ink"], "ink");
}

#[test]
fn braces_in_a_formula_are_not_values() {
    let page = "```python run\nn = 2\n```\n\n$$\n\\begin{aligned} a &= {n} \\\\ b &= 2 \\end{aligned}\n$$\n\nAnd {n} is one.\n";
    assert_eq!(doc::values(page).1, ["n"]);
    let formulas = infinity_paper::Page::read(page).formulas();
    assert!(formulas.iter().any(|key| key.starts_with('d') && key.contains("\\begin{aligned}")), "{formulas:?}");
}

#[test]
fn a_section_folds_on_a_screen_and_is_open_on_paper() {
    let mut page = infinity_paper::Page::read("<details>\n<summary>More</summary>\n\nInside.\n\n</details>\n");
    let said = |rows: Vec<infinity_paper::layout::Row>| -> String { rows.into_iter().flat_map(|row| row.items).filter_map(|item| if let Item::Glyphs { text, .. } = item { Some(text) } else { None }).collect() };
    assert!(said(page.rows(600.0)).contains("Inside"), "open until something else is said");
    page.unfold(Vec::new());
    assert!(!said(page.rows(600.0)).contains("Inside"));
    assert!(page.sheets().contains("Inside"), "on paper it is open");
    page.unfold(vec!["0:More".to_string()]);
    assert!(said(page.rows(600.0)).contains("Inside"));
}

#[test]
fn formulas_in_what_a_program_showed_are_set_too() {
    use infinity_paper_marks::{encode, Drawing, Ink, Mark};
    let mut page = infinity_paper::Page::read("$x$\n\n```python run\nshow('$a^2$')\n```\n");
    assert_eq!(page.formulas(), ["ix"], "before the program has answered, only the page's own");
    page.take_answer(r#"{"cells": [{"out": [{"kind": "markdown", "text": "It is $a^2$ and $x$."}]}], "values": []}"#).unwrap();
    assert_eq!(page.formulas(), ["ix", "ia^2"], "each once, the page's own first");
    let set = Drawing { width: 20.0, height: 10.0, depth: 2.0, marks: vec![Mark::Fill { x: 0.0, y: -10.0, width: 20.0, height: 12.0, ink: Ink::Rgb(1, 2, 3) }] };
    page.take_formula("ia^2", &encode(&set)).unwrap();
    let rows = page.rows(661.0);
    let drawn = rows.iter().flat_map(|row| &row.items).any(|item| matches!(item, Item::Fill { ink: Ink::Rgb(1, 2, 3), .. }));
    assert!(drawn, "the formula is drawn where the program showed it");
}
