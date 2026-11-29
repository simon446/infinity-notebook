//! A page's Markdown, read into what it says: blocks, and the writing in them.

use pulldown_cmark::{Alignment, BlockQuoteKind, CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Style {
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub code: bool,
    /// which of the page's links it is part of
    pub link: Option<usize>,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Inline {
    Text(String, Style),
    Math(String),
    /// a line ended on purpose
    Break,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Block {
    Heading(u8, Vec<Inline>),
    Paragraph(Vec<Inline>),
    List { first: Option<u64>, loose: bool, items: Vec<ListItem> },
    Quote { kind: Option<&'static str>, blocks: Vec<Block> },
    Code { language: String, text: String },
    Math(String),
    /// its columns (-1 left, 0 middle, 1 right), its head, and its rows: cells of writing
    Table { sides: Vec<i8>, head: Vec<Vec<Inline>>, rows: Vec<Vec<Vec<Inline>>> },
    Rule,
}

#[derive(Clone, PartialEq, Debug)]
pub struct ListItem {
    pub task: Option<bool>,
    pub blocks: Vec<Block>,
}

pub struct Page {
    pub blocks: Vec<Block>,
    pub links: Vec<String>,
}

enum Open {
    Blocks(Vec<Block>, Kind),
    Inlines(Vec<Inline>, u8),
    Code(String, String),
    Table { sides: Vec<i8>, head: Vec<Vec<Inline>>, rows: Vec<Vec<Vec<Inline>>>, row: Vec<Vec<Inline>>, in_head: bool },
}

enum Kind {
    Root,
    Quote(Option<&'static str>),
    List(Option<u64>, bool, Vec<ListItem>),
    Item(Option<bool>),
}

pub fn read(markdown: &str) -> Page {
    let options = Options::ENABLE_TABLES | Options::ENABLE_FOOTNOTES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS | Options::ENABLE_MATH | Options::ENABLE_GFM;
    let mut open: Vec<Open> = vec![Open::Blocks(Vec::new(), Kind::Root)];
    let mut style = Style::default();
    let mut links: Vec<String> = Vec::new();

    // Writing straight in a list item, with no paragraph around it (a tight list).
    fn inlines(open: &mut Vec<Open>) -> &mut Vec<Inline> {
        if !matches!(open.last(), Some(Open::Inlines(..))) {
            open.push(Open::Inlines(Vec::new(), 0));
        }
        match open.last_mut() {
            Some(Open::Inlines(inlines, _)) => inlines,
            _ => unreachable!(),
        }
    }
    fn close_loose(open: &mut Vec<Open>) {
        if let Some(Open::Inlines(_, 0)) = open.last() {
            if let Some(Open::Inlines(inlines, _)) = open.pop() {
                add(open, Block::Paragraph(inlines));
            }
        }
    }
    fn add(open: &mut Vec<Open>, block: Block) {
        close_loose(open);
        if let Some(Open::Blocks(blocks, _)) = open.last_mut() {
            blocks.push(block);
        }
    }

    for event in Parser::new_ext(markdown, options) {
        match event {
            Event::Start(tag) => match tag {
                Tag::Paragraph => {
                    close_loose(&mut open);
                    if let Some(Open::Blocks(_, Kind::Item(_))) = open.last() {
                        // (a paragraph in a list item: the list is a loose one)
                        let at = open.len() - 2;
                        if let Open::Blocks(_, Kind::List(_, loose, _)) = &mut open[at] {
                            *loose = true;
                        }
                    }
                    open.push(Open::Inlines(Vec::new(), 7));
                }
                Tag::Heading { level, .. } => {
                    close_loose(&mut open);
                    let level = match level {
                        HeadingLevel::H1 => 1,
                        HeadingLevel::H2 => 2,
                        HeadingLevel::H3 => 3,
                        HeadingLevel::H4 => 4,
                        HeadingLevel::H5 => 5,
                        HeadingLevel::H6 => 6,
                    };
                    open.push(Open::Inlines(Vec::new(), level));
                }
                Tag::BlockQuote(kind) => {
                    close_loose(&mut open);
                    let kind = kind.map(|kind| match kind {
                        BlockQuoteKind::Note => "Note",
                        BlockQuoteKind::Tip => "Tip",
                        BlockQuoteKind::Important => "Important",
                        BlockQuoteKind::Warning => "Warning",
                        BlockQuoteKind::Caution => "Caution",
                    });
                    open.push(Open::Blocks(Vec::new(), Kind::Quote(kind)));
                }
                Tag::List(first) => {
                    close_loose(&mut open);
                    open.push(Open::Blocks(Vec::new(), Kind::List(first, false, Vec::new())));
                }
                Tag::Item => open.push(Open::Blocks(Vec::new(), Kind::Item(None))),
                Tag::CodeBlock(kind) => {
                    close_loose(&mut open);
                    let language = match kind {
                        CodeBlockKind::Fenced(language) => language.to_string(),
                        CodeBlockKind::Indented => String::new(),
                    };
                    open.push(Open::Code(language, String::new()));
                }
                Tag::Table(sides) => {
                    close_loose(&mut open);
                    let sides = sides.iter().map(|side| match side {
                        Alignment::Center => 0,
                        Alignment::Right => 1,
                        _ => -1,
                    }).collect();
                    open.push(Open::Table { sides, head: Vec::new(), rows: Vec::new(), row: Vec::new(), in_head: false });
                }
                Tag::TableHead => {
                    if let Some(Open::Table { in_head, .. }) = open.last_mut() {
                        *in_head = true;
                    }
                }
                Tag::TableCell => open.push(Open::Inlines(Vec::new(), 8)),
                Tag::Strong => style.bold = true,
                Tag::Emphasis => style.italic = true,
                Tag::Strikethrough => style.strike = true,
                Tag::Link { dest_url, .. } => {
                    links.push(dest_url.to_string());
                    style.link = Some(links.len() - 1);
                }
                _ => {}
            },
            Event::End(tag) => match tag {
                TagEnd::Paragraph | TagEnd::Heading(_) => {
                    if let Some(Open::Inlines(inlines, level)) = open.pop() {
                        add(&mut open, if level == 7 { Block::Paragraph(inlines) } else { Block::Heading(level, inlines) });
                    }
                }
                TagEnd::BlockQuote(_) | TagEnd::List(_) | TagEnd::Item => {
                    close_loose(&mut open);
                    match open.pop() {
                        Some(Open::Blocks(blocks, Kind::Quote(kind))) => add(&mut open, Block::Quote { kind, blocks }),
                        Some(Open::Blocks(_, Kind::List(first, loose, items))) => add(&mut open, Block::List { first, loose, items }),
                        Some(Open::Blocks(blocks, Kind::Item(task))) => {
                            if let Some(Open::Blocks(_, Kind::List(_, _, items))) = open.last_mut() {
                                items.push(ListItem { task, blocks });
                            }
                        }
                        _ => {}
                    }
                }
                TagEnd::CodeBlock => {
                    if let Some(Open::Code(language, text)) = open.pop() {
                        add(&mut open, Block::Code { language, text });
                    }
                }
                TagEnd::TableCell => {
                    if let Some(Open::Inlines(cell, _)) = open.pop() {
                        if let Some(Open::Table { row, .. }) = open.last_mut() {
                            row.push(cell);
                        }
                    }
                }
                TagEnd::TableHead | TagEnd::TableRow => {
                    if let Some(Open::Table { head, rows, row, in_head, .. }) = open.last_mut() {
                        if *in_head {
                            *head = std::mem::take(row);
                            *in_head = false;
                        } else {
                            rows.push(std::mem::take(row));
                        }
                    }
                }
                TagEnd::Table => {
                    if let Some(Open::Table { sides, head, rows, .. }) = open.pop() {
                        add(&mut open, Block::Table { sides, head, rows });
                    }
                }
                TagEnd::Strong => style.bold = false,
                TagEnd::Emphasis => style.italic = false,
                TagEnd::Strikethrough => style.strike = false,
                TagEnd::Link => style.link = None,
                _ => {}
            },
            Event::Text(text) => match open.last_mut() {
                Some(Open::Code(_, code)) => code.push_str(&text),
                _ => inlines(&mut open).push(Inline::Text(text.to_string(), style)),
            },
            Event::Code(text) => inlines(&mut open).push(Inline::Text(text.to_string(), Style { code: true, ..style })),
            Event::InlineMath(text) => inlines(&mut open).push(Inline::Math(text.to_string())),
            Event::DisplayMath(text) => {
                // (alone in its paragraph it is a block of its own; that is seen when it is laid out)
                inlines(&mut open).push(Inline::Math(format!("\u{0}{text}")));
            }
            Event::SoftBreak => inlines(&mut open).push(Inline::Text(" ".to_string(), style)),
            Event::HardBreak => inlines(&mut open).push(Inline::Break),
            Event::Rule => add(&mut open, Block::Rule),
            Event::TaskListMarker(done) => {
                for entry in open.iter_mut().rev() {
                    if let Open::Blocks(_, Kind::Item(task)) = entry {
                        *task = Some(done);
                        break;
                    }
                }
            }
            Event::Html(text) | Event::InlineHtml(text) => inlines(&mut open).push(Inline::Text(text.to_string(), style)),
            Event::FootnoteReference(name) => inlines(&mut open).push(Inline::Text(format!("[{name}]"), style)),
        }
    }
    close_loose(&mut open);
    match open.into_iter().next() {
        Some(Open::Blocks(blocks, _)) => Page { blocks, links },
        _ => Page { blocks: Vec::new(), links },
    }
}

/// The page's diagrams (the Mermaid they are written in), in the order they are laid out.
pub fn diagrams(page: &Page) -> Vec<&str> {
    fn walk<'a>(blocks: &'a [Block], out: &mut Vec<&'a str>) {
        for block in blocks {
            match block {
                Block::Code { language, text } if language == "mermaid" => out.push(text.as_str()),
                Block::Quote { blocks, .. } => walk(blocks, out),
                Block::List { items, .. } => {
                    for item in items {
                        walk(&item.blocks, out);
                    }
                }
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    walk(&page.blocks, &mut out);
    out
}

/// What a formula is known by where formulas are handed over: how it is set (on a line of its own, or in one) and what it is written as.
pub fn formula_key(source: &str, display: bool) -> String {
    format!("{}{}", if display { 'd' } else { 'i' }, source)
}

/// The page's formulas, each once, as `formula_key` names them.
pub fn formulas(markdown: &str) -> Vec<String> {
    let options = Options::ENABLE_TABLES | Options::ENABLE_FOOTNOTES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS | Options::ENABLE_MATH | Options::ENABLE_GFM;
    let mut found = std::collections::BTreeSet::new();
    for event in Parser::new_ext(markdown, options) {
        match event {
            Event::InlineMath(source) => {
                found.insert(formula_key(&source, false));
            }
            Event::DisplayMath(source) => {
                // (alone in its paragraph it is on lines of its own; else in the line: both are asked for)
                found.insert(formula_key(&source, true));
                found.insert(formula_key(&source, false));
            }
            _ => {}
        }
    }
    found.into_iter().collect()
}
