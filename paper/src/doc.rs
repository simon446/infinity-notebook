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
    /// small and above the line (the number of a footnote)
    pub raised: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Inline {
    Text(String, Style),
    Math(String),
    /// a line ended on purpose
    Break,
    /// a footnote is pointed to here: its name
    Note(String),
    /// a value the page's program works out: which of them, and what it is written as
    Value(usize, String),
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
    /// a block of the page's program (```python run): its code, whether that is put away, and whether it renders as math
    Program { source: String, hide: bool, math: bool },
    /// a drawing (```sketch), as it is written
    Sketch(String),
    /// a section that can be folded away, under its heading
    Details { summary: String, blocks: Vec<Block> },
}

#[derive(Clone, PartialEq, Debug)]
pub struct ListItem {
    pub task: Option<bool>,
    pub blocks: Vec<Block>,
}

pub struct Page {
    pub blocks: Vec<Block>,
    pub links: Vec<String>,
    /// the footnotes: each its name and what it says
    pub notes: Vec<(String, Vec<Block>)>,
    /// whether the page has a program (Python that runs)
    pub computing: bool,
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
    Details(String),
    Note(String),
}

// A value in the page's writing ({people * 2}) is taken out before the
// Markdown is read, and a sign left in its place: read as Markdown, its
// stars and underscores would be taken for emphasis.
const VALUE: char = '\u{e000}';
const VALUE_END: char = '\u{e001}';

/// Whether the page has a program: a block of Python that runs.
pub fn computing(markdown: &str) -> bool {
    markdown.lines().any(|line| is_program(line.trim_start().trim_start_matches(['`', '~']).trim()).is_some() && (line.trim_start().starts_with("```") || line.trim_start().starts_with("~~~")))
}

/// For the first line of a fenced block (what follows the fence): whether it is of the page's program,
/// whether its code is put away, and whether it renders as typeset math.
fn is_program(info: &str) -> Option<(bool, bool)> {
    let mut words = info.split_whitespace();
    if !words.next()?.eq_ignore_ascii_case("python") || !words.next()?.eq_ignore_ascii_case("run") {
        return None;
    }
    let mut hide = false;
    let mut math = false;
    for word in words {
        if word.eq_ignore_ascii_case("hide") {
            hide = true;
        } else if word.eq_ignore_ascii_case("math") {
            math = true;
            hide = true;
        }
    }
    Some((hide, math))
}

/// The page with its values taken out (a sign and a number in the place of each), and the values: what each is written as.
pub fn values(markdown: &str) -> (String, Vec<String>) {
    if !computing(markdown) {
        return (markdown.to_string(), Vec::new());
    }
    let mut out = String::with_capacity(markdown.len());
    let mut found = Vec::new();
    let mut fence: Option<String> = None;
    let mut display = false;
    for line in markdown.split_inclusive('\n') {
        let trimmed = line.trim_start();
        if let Some(open) = &fence {
            if trimmed.starts_with(open.as_str()) && trimmed.trim_end().chars().all(|character| character == open.chars().next().unwrap()) {
                fence = None;
            }
            out.push_str(line);
            continue;
        }
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            let mark = trimmed.chars().next().unwrap();
            fence = Some(trimmed.chars().take_while(|character| *character == mark).collect());
            out.push_str(line);
            continue;
        }
        // (not in code, and not in math: a formula on lines of its own goes on over several lines)
        let characters: Vec<char> = line.chars().collect();
        let mut index = 0;
        while index < characters.len() {
            let character = characters[index];
            if character == '$' && characters.get(index + 1) == Some(&'$') {
                display = !display;
                out.push_str("$$");
                index += 2;
                continue;
            }
            if display {
                out.push(character);
                index += 1;
                continue;
            }
            if character == '`' || character == '$' {
                if let Some(close) = characters[index + 1..].iter().position(|other| *other == character) {
                    out.extend(&characters[index..=index + 1 + close]);
                    index += close + 2;
                    continue;
                }
            }
            if character == '{' {
                let (mut end, mut deep) = (index + 1, 1);
                while end < characters.len() && deep > 0 && characters[end] != '\n' {
                    deep += match characters[end] { '{' => 1, '}' => -1, _ => 0 };
                    end += 1;
                }
                let inside: String = characters[index + 1..end.saturating_sub(1).max(index + 1)].iter().collect();
                if deep == 0 && !inside.trim().is_empty() {
                    out.push(VALUE);
                    out.push_str(&found.len().to_string());
                    out.push(VALUE_END);
                    found.push(inside.trim().to_string());
                    index = end;
                    continue;
                }
            }
            out.push(character);
            index += 1;
        }
    }
    (out, found)
}

pub fn read(markdown: &str) -> Page {
    let (markdown, exprs) = values(markdown);
    let computing = computing(&markdown);
    let markdown = markdown.as_str();
    let mut notes: Vec<(String, Vec<Block>)> = Vec::new();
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
                Tag::FootnoteDefinition(name) => {
                    close_loose(&mut open);
                    open.push(Open::Blocks(Vec::new(), Kind::Note(name.to_string())));
                }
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
                        let block = match is_program(&language) {
                            Some((hide, math)) => Block::Program { source: text, hide, math },
                            None if language.trim().eq_ignore_ascii_case("sketch") => Block::Sketch(text),
                            None => Block::Code { language, text },
                        };
                        add(&mut open, block);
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
                TagEnd::FootnoteDefinition => {
                    close_loose(&mut open);
                    if let Some(Open::Blocks(blocks, Kind::Note(name))) = open.pop() {
                        notes.push((name, blocks));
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
                _ => {
                    // (the signs left where values were: each becomes its value)
                    let mut rest: &str = &text;
                    while let Some(at) = rest.find(VALUE) {
                        if at > 0 {
                            inlines(&mut open).push(Inline::Text(rest[..at].to_string(), style));
                        }
                        let after = &rest[at + VALUE.len_utf8()..];
                        let end = after.find(VALUE_END).unwrap_or(after.len());
                        let index: usize = after[..end].parse().unwrap_or(usize::MAX);
                        if let Some(expr) = exprs.get(index) {
                            inlines(&mut open).push(Inline::Value(index, expr.clone()));
                        }
                        rest = &after[(end + VALUE_END.len_utf8()).min(after.len())..];
                    }
                    if !rest.is_empty() {
                        inlines(&mut open).push(Inline::Text(rest.to_string(), style));
                    }
                }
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
            Event::Html(text) | Event::InlineHtml(text) => {
                // A section that folds away: <details>, its heading in <summary>, and what is in it.
                let lower = text.to_ascii_lowercase();
                let mut taken = false;
                if lower.contains("<details") {
                    close_loose(&mut open);
                    open.push(Open::Blocks(Vec::new(), Kind::Details(String::new())));
                    taken = true;
                }
                if let (Some(from), Some(to)) = (lower.find("<summary>"), lower.find("</summary>")) {
                    for entry in open.iter_mut().rev() {
                        if let Open::Blocks(_, Kind::Details(summary)) = entry {
                            *summary = text[from + 9..to.max(from + 9)].trim().to_string();
                            break;
                        }
                    }
                    taken = true;
                }
                if lower.contains("</details>") {
                    close_loose(&mut open);
                    if matches!(open.last(), Some(Open::Blocks(_, Kind::Details(_)))) {
                        if let Some(Open::Blocks(blocks, Kind::Details(summary))) = open.pop() {
                            add(&mut open, Block::Details { summary, blocks });
                        }
                    }
                    taken = true;
                }
                if !taken {
                    inlines(&mut open).push(Inline::Text(text.to_string(), style));
                }
            }
            Event::FootnoteReference(name) => inlines(&mut open).push(Inline::Note(name.to_string())),
        }
    }
    close_loose(&mut open);
    match open.into_iter().next() {
        Some(Open::Blocks(blocks, _)) => Page { blocks, links, notes, computing },
        _ => Page { blocks: Vec::new(), links, notes, computing },
    }
}

/// The page's diagrams (the Mermaid they are written in), in the order they are laid out.
pub fn diagrams(page: &Page) -> Vec<&str> {
    fn walk<'a>(blocks: &'a [Block], out: &mut Vec<&'a str>) {
        for block in blocks {
            match block {
                Block::Code { language, text } if language == "mermaid" => out.push(text.as_str()),
                Block::Quote { blocks, .. } | Block::Details { blocks, .. } => walk(blocks, out),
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
    // (as the page itself is read: with the values of its program taken out)
    let (markdown, _) = values(markdown);
    for event in Parser::new_ext(&markdown, options) {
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

/// The page's program: the code of its blocks, in order.
pub fn cells(page: &Page) -> Vec<&str> {
    fn walk<'a>(blocks: &'a [Block], out: &mut Vec<&'a str>) {
        for block in blocks {
            match block {
                Block::Program { source, .. } => out.push(source.as_str()),
                Block::Quote { blocks, .. } | Block::Details { blocks, .. } => walk(blocks, out),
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

/// For each block of the page's program, in order: whether it is a math block (```python run math).
pub fn cell_math(page: &Page) -> Vec<bool> {
    fn walk(blocks: &[Block], out: &mut Vec<bool>) {
        for block in blocks {
            match block {
                Block::Program { math, .. } => out.push(*math),
                Block::Quote { blocks, .. } | Block::Details { blocks, .. } => walk(blocks, out),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn python_run_math_is_hidden_math_program() {
        let md = "```python run math\nx = 2 + 2\n```\n\n```python run\ny = 3\n```\n";
        let page = read(md);
        assert!(page.computing);
        assert_eq!(cells(&page), vec!["x = 2 + 2\n", "y = 3\n"]);
        assert_eq!(cell_math(&page), vec![true, false]);
        assert!(matches!(&page.blocks[0], Block::Program { hide: true, math: true, .. }));
        assert!(matches!(&page.blocks[1], Block::Program { hide: false, math: false, .. }));
    }
}
