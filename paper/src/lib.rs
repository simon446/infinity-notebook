//! The paper of the Infinity Notebook: a page's Markdown laid out on ruled
//! sheets, drawn on a screen and written as a PDF, the same bytes wherever
//! and whenever.
//!
//! The paper does the layout and the PDF. Three things on a page are made
//! elsewhere and handed to it:
//!
//!   - its formulas are set by paper/math, and
//!   - its diagrams drawn by paper/diagrams: modules of their own, large,
//!     built by themselves, fetched only by a page that needs them. What
//!     they make crosses as marks (paper/marks), written out as bytes;
//!   - its program (Python that runs) is run by the page's script, where it
//!     can reach nothing; what it answers crosses as JSON (program.rs).
//!
//! A `Page` is a page being read: it says what it needs made, takes what is
//! handed back, and can then be laid out for a screen or written as a PDF.

pub mod colour;
pub mod diagram;
pub mod doc;
pub mod draw;
pub mod emoji;
pub mod font;
pub mod layout;
pub mod pdf;
pub mod program;
pub mod rough;
pub mod screen;
pub mod sketch;

pub use infinity_paper_marks as marks;

use std::collections::BTreeMap;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct Page {
    markdown: String,
    page: doc::Page,
    fonts: font::Fonts,
    handed: layout::Handed,
    pictures: BTreeMap<String, Vec<u8>>,
}

/// As the page is to anyone who has it in Rust.
impl Page {
    pub fn read(markdown: &str) -> Page {
        let page = doc::read(markdown);
        let handed = layout::Handed { drawings: vec![None; doc::diagrams(&page).len()], ..Default::default() };
        Page { markdown: markdown.to_string(), page, fonts: font::Fonts::new(), handed, pictures: BTreeMap::new() }
    }

    /// The diagram at `index` (of `diagrams`), drawn.
    pub fn take_diagram(&mut self, index: usize, bytes: &[u8]) -> Result<(), marks::Refused> {
        let drawing = marks::decode(bytes)?;
        if let Some(place) = self.handed.drawings.get_mut(index) {
            *place = Some(drawing);
        }
        Ok(())
    }

    /// The formula `key` (one of `formulas`), set.
    pub fn take_formula(&mut self, key: &str, bytes: &[u8]) -> Result<(), marks::Refused> {
        self.handed.formulas.insert(key.to_string(), marks::decode(bytes)?);
        Ok(())
    }

    /// What the page's program answered, as JSON (program.rs).
    pub fn take_answer(&mut self, json: &str) -> Result<(), serde_json::Error> {
        self.handed.answer = serde_json::from_str(json)?;
        Ok(())
    }

    /// The page laid out `width` wide, as a screen has it: its sections that fold away open or not, as was said (`unfold`).
    pub fn rows(&self, width: f64) -> Vec<layout::Row> {
        layout::lay(&self.page, &self.fonts, width, &self.handed)
    }

    /// The page laid out for paper: everything on it open.
    fn rows_for_paper(&self) -> Vec<layout::Row> {
        let handed = layout::Handed { drawings: self.handed.drawings.clone(), formulas: self.handed.formulas.clone(), answer: self.handed.answer.clone(), open: None };
        layout::lay(&self.page, &self.fonts, pdf::COLUMN, &handed)
    }
}

/// As the page is to the page's script.
#[wasm_bindgen]
impl Page {
    #[wasm_bindgen(constructor)]
    pub fn new(markdown: &str) -> Page {
        Page::read(markdown)
    }

    /// The page's diagrams, as the Mermaid they are written in, in order.
    /// Each is drawn by paper/diagrams and handed back with `give_diagram`.
    pub fn diagrams(&self) -> Vec<String> {
        doc::diagrams(&self.page).into_iter().map(str::to_string).collect()
    }

    /// The page's formulas, each once: a letter (d: on lines of its own,
    /// i: in a line) and then the formula as written. Each is set by
    /// paper/math and handed back with `give_formula`.
    ///
    /// What the page's program showed can have formulas too: once it has
    /// answered (`give_answer`), they are here as well, after the page's own.
    pub fn formulas(&self) -> Vec<String> {
        let mut all = doc::formulas(&self.markdown);
        for cell in &self.handed.answer.cells {
            for out in &cell.out {
                if let program::Out::Markdown { text } = out {
                    for key in doc::formulas(text) {
                        if !all.contains(&key) {
                            all.push(key);
                        }
                    }
                }
            }
        }
        all
    }

    /// The page's program, as JSON ({cells, exprs}: the code of its blocks,
    /// and the values in its writing), or nothing if it has none. It is run
    /// by the page's script, and what it answers handed back with `give_answer`.
    pub fn program(&self) -> String {
        if !self.page.computing {
            return String::new();
        }
        let program = program::Program {
            cells: doc::cells(&self.page).into_iter().map(str::to_string).collect(),
            math: doc::cell_math(&self.page),
            exprs: doc::values(&self.markdown).1,
        };
        serde_json::to_string(&program).expect("a program can always be written out")
    }

    pub fn give_diagram(&mut self, index: usize, bytes: &[u8]) -> Result<(), JsError> {
        self.take_diagram(index, bytes).map_err(|refused| JsError::new(&refused.to_string()))
    }

    pub fn give_formula(&mut self, key: &str, bytes: &[u8]) -> Result<(), JsError> {
        self.take_formula(key, bytes).map_err(|refused| JsError::new(&refused.to_string()))
    }

    pub fn give_answer(&mut self, json: &str) -> Result<(), JsError> {
        self.take_answer(json).map_err(|wrong| JsError::new(&format!("what the page's program answered cannot be read: {wrong}")))
    }

    /// The names of the pictures (emoji) the page has: the files
    /// www/emoji/<name>.png, which a PDF needs handed over (`give_picture`).
    pub fn pictures(&self) -> Vec<String> {
        let mut names = std::collections::BTreeSet::new();
        for row in self.rows_for_paper() {
            for item in row.items {
                if let draw::Item::Picture { name, .. } = item {
                    names.insert(name);
                }
            }
        }
        names.into_iter().collect()
    }

    /// A picture, as the PNG file it is.
    pub fn give_picture(&mut self, name: &str, file: &[u8]) {
        self.pictures.insert(name.to_string(), file.to_vec());
    }

    /// Which of the page's sections that fold away are open on the screen:
    /// their keys (as the marks of their headings give them). Until this is
    /// said, all are open.
    pub fn unfold(&mut self, keys: Vec<String>) {
        self.handed.open = Some(keys.into_iter().collect());
    }

    /// The page in sheets, as it is printed: for each sheet its marks at
    /// their places on it, as JSON (screen.rs). A sheet is `pdf::SHEET_WIDE`
    /// by `pdf::SHEET_TALL`, the same as a sheet of the PDF.
    pub fn sheets(&self) -> String {
        let sheets: Vec<layout::Row> = pdf::sheet_items(&self.rows_for_paper()).into_iter().map(|items| layout::Row { lines: 0, items, blank: false, keep: false }).collect();
        screen::write(&sheets, &self.fonts)
    }

    /// The page laid out for a screen `width` wide, as JSON (screen.rs).
    pub fn lay(&self, width: f64) -> String {
        screen::write(&self.rows(width), &self.fonts)
    }

    /// The page as a PDF.
    pub fn pdf(&self, title: &str) -> Vec<u8> {
        pdf::write(&self.rows_for_paper(), &self.fonts, draw::Theme::PAPER, title, &self.pictures)
    }
}

/// The fonts a page may be written in, in the order its marks number them:
/// each is the file www/type/<name>.ttf.
#[wasm_bindgen]
pub fn fonts() -> Vec<String> {
    font::Font::all().iter().map(|font| font.name()).collect()
}
