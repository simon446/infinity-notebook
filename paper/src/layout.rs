//! Laying a page out: its blocks become rows of the ruled paper, each row a
//! whole number of lines tall, with the marks on it. Nothing here asks a
//! browser anything: the widths are those in the font files, the lines are
//! broken here, and the same page comes out the same wherever this runs.

use crate::doc::{Block, Inline, ListItem, Page, Style};
use crate::draw::{Color, Item, Theme};
use crate::font::{Font, Fonts, CODE, CODE_BOLD, WRITING};

pub const LINE: f64 = 30.0;
/// Where writing stands in a line: just on its rule (the last of the line's 30).
const FOOT: f64 = 28.0;
const TEXT: f64 = 19.0;
const CODE_SIZE: f64 = 17.0;
/// A character of code: a third of a square.
const CELL: f64 = LINE / 3.0;

#[derive(Clone, Debug)]
pub struct Row {
    /// how many lines tall
    pub lines: u32,
    pub items: Vec<Item>,
    /// an empty line between two blocks: not needed at the top of a sheet
    pub blank: bool,
    /// not to be the last row of a sheet (a heading, before what it is the heading of)
    pub keep: bool,
}

impl Row {
    fn blank() -> Row {
        Row { lines: 1, items: Vec::new(), blank: true, keep: false }
    }
}

#[derive(Clone, Copy)]
struct Hand {
    size: f64,
    color: Color,
    bold: bool,
}

/// One character, ready to be put on a line.
#[derive(Clone)]
struct Sign {
    character: char,
    font: Font,
    glyph: u16,
    advance: f64,
    size: f64,
    color: Color,
    bold: bool,
    slant: bool,
    strike: bool,
    link: Option<usize>,
    /// a line ends here whatever its length
    ends: bool,
}

pub struct Layout<'a> {
    pub fonts: &'a Fonts,
    pub theme: Theme,
    pub width: f64,
    links: &'a [String],
}

pub fn lay(page: &Page, fonts: &Fonts, theme: Theme, width: f64) -> Vec<Row> {
    let layout = Layout { fonts, theme, width, links: &page.links };
    layout.blocks(&page.blocks, width, false)
}

impl<'a> Layout<'a> {
    fn blocks(&self, blocks: &[Block], width: f64, tight: bool) -> Vec<Row> {
        let mut rows = Vec::new();
        for (index, block) in blocks.iter().enumerate() {
            if index > 0 && !tight {
                let mut gap = Row::blank();
                // (the empty line under a heading stays with it)
                gap.keep = rows.last().map_or(false, |row: &Row| row.keep);
                rows.push(gap);
            }
            rows.extend(self.block(block, width));
        }
        rows
    }

    fn block(&self, block: &Block, width: f64) -> Vec<Row> {
        match block {
            Block::Paragraph(inlines) => self.writing(inlines, width, Hand { size: TEXT, color: self.theme.ink, bold: false }, 1),
            Block::Heading(level, inlines) => {
                let (size, lines) = match level {
                    1 => (34.0, 2),
                    2 => (27.0, 1),
                    3 => (22.0, 1),
                    _ => (TEXT, 1),
                };
                let mut rows = self.writing(inlines, width, Hand { size, color: self.theme.ink, bold: true }, lines);
                for row in &mut rows {
                    row.keep = true;
                }
                rows
            }
            Block::Rule => {
                let line = Item::Line { x1: width * 0.3, y1: LINE / 2.0, x2: width * 0.7, y2: LINE / 2.0, width: 1.5, color: self.theme.ink };
                vec![Row { lines: 1, items: vec![line], blank: false, keep: false }]
            }
            Block::Code { text, .. } => self.code(text, width),
            Block::Math(source) => self.code(source, width),
            Block::Quote { kind, blocks } => {
                let inset = 16.0;
                let mut rows = Vec::new();
                if let Some(kind) = kind {
                    let title = [Inline::Text(kind.to_string(), Style::default())];
                    rows.extend(self.writing(&title, width - inset, Hand { size: TEXT, color: self.theme.accent, bold: true }, 1));
                }
                rows.extend(self.blocks(blocks, width - inset, false));
                for row in &mut rows {
                    let tall = row.lines as f64 * LINE;
                    row.items = std::mem::take(&mut row.items).into_iter().map(|item| item.moved(inset, 0.0)).collect();
                    row.items.push(Item::Fill { x: 0.0, y: 0.0, width: 2.0, height: tall, color: if kind.is_some() { self.theme.accent } else { self.theme.faded } });
                    row.blank = false;
                }
                rows
            }
            Block::List { first, loose, items } => {
                let mut rows = Vec::new();
                for (index, ListItem { task, blocks }) in items.iter().enumerate() {
                    if index > 0 && *loose {
                        rows.push(Row::blank());
                    }
                    let inset = LINE;
                    let mut inner = self.blocks(blocks, width - inset, !*loose);
                    for row in &mut inner {
                        row.items = std::mem::take(&mut row.items).into_iter().map(|item| item.moved(inset, 0.0)).collect();
                    }
                    if inner.is_empty() {
                        inner.push(Row { lines: 1, items: Vec::new(), blank: false, keep: false });
                    }
                    let ink = self.theme.ink;
                    let head = &mut inner[0];
                    match (task, first) {
                        (Some(done), _) => {
                            // a box, drawn: and what is done, ticked
                            let (x, y, side) = (6.0, 10.0, 14.0);
                            for (x1, y1, x2, y2) in [(x, y, x + side, y), (x + side, y, x + side, y + side), (x + side, y + side, x, y + side), (x, y + side, x, y)] {
                                head.items.push(Item::Line { x1, y1, x2, y2, width: 1.5, color: ink });
                            }
                            if *done {
                                head.items.push(Item::Line { x1: x + 3.0, y1: y + 7.0, x2: x + 6.5, y2: y + 11.0, width: 1.8, color: ink });
                                head.items.push(Item::Line { x1: x + 6.5, y1: y + 11.0, x2: x + side + 3.0, y2: y - 3.0, width: 1.8, color: ink });
                            }
                        }
                        (None, Some(first)) => {
                            let number = format!("{}.", first + index as u64);
                            let signs = self.signs(&[Inline::Text(number, Style::default())], Hand { size: TEXT, color: ink, bold: false });
                            let wide: f64 = signs.iter().map(|sign| sign.advance).sum();
                            head.items.extend(self.put(&signs, (inset - 6.0 - wide).max(0.0), head.lines as f64 * LINE - LINE + FOOT));
                        }
                        (None, None) => {
                            let signs = self.signs(&[Inline::Text("\u{2022}".to_string(), Style::default())], Hand { size: TEXT, color: ink, bold: false });
                            head.items.extend(self.put(&signs, 10.0, head.lines as f64 * LINE - LINE + FOOT));
                        }
                    }
                    rows.extend(inner);
                }
                rows
            }
        }
    }

    /// The characters of some writing, each in the font that has it.
    fn signs(&self, inlines: &[Inline], hand: Hand) -> Vec<Sign> {
        let mut signs = Vec::new();
        for inline in inlines {
            let (text, style) = match inline {
                Inline::Text(text, style) => (text.as_str(), *style),
                Inline::Math(source) => (source.trim_start_matches('\u{0}'), Style { code: true, ..Style::default() }),
                Inline::Break => {
                    if let Some(last) = signs.last_mut() {
                        let last: &mut Sign = last;
                        last.ends = true;
                    }
                    continue;
                }
            };
            let bold = hand.bold || style.bold;
            let fonts: &[Font] = if !style.code { &WRITING } else if bold { &CODE_BOLD } else { &CODE };
            let size = if style.code { (hand.size * 16.0 / TEXT).round() } else { hand.size };
            for character in text.chars() {
                let character = if character == '\n' || character == '\t' { ' ' } else { character };
                let (font, glyph) = self.fonts.pick(fonts, character);
                signs.push(Sign {
                    character,
                    font,
                    glyph,
                    advance: self.fonts.advance(font, glyph) * size,
                    size,
                    color: if style.link.is_some() { self.theme.accent } else { hand.color },
                    // (the hand has no bold of its own: its strokes are made thicker; code has)
                    bold: bold && !style.code,
                    slant: style.italic,
                    strike: style.strike,
                    link: style.link,
                    ends: false,
                });
            }
        }
        signs
    }

    /// Writing, broken into lines no wider than `width`: a row for each.
    fn writing(&self, inlines: &[Inline], width: f64, hand: Hand, lines: u32) -> Vec<Row> {
        let signs = self.signs(inlines, hand);
        let mut rows = Vec::new();
        let mut start = 0;
        while start < signs.len() {
            // As many words as go on the line; a word too long for a line by itself is cut.
            let (mut end, mut wide, mut last_gap) = (start, 0.0, None);
            let mut forced = false;
            while end < signs.len() {
                let sign = &signs[end];
                if sign.character == ' ' {
                    last_gap = Some(end);
                } else if wide + sign.advance > width + 0.001 && end > start {
                    break;
                }
                wide += sign.advance;
                end += 1;
                if sign.ends {
                    forced = true;
                    break;
                }
            }
            let mut next = end;
            if end < signs.len() && !forced {
                if let Some(gap) = last_gap {
                    end = gap;
                    next = gap + 1;
                }
            }
            // (spaces at the end of a line, and at the start of the next, are not written)
            let mut last = end;
            while last > start && signs[last - 1].character == ' ' {
                last -= 1;
            }
            while next < signs.len() && signs[next].character == ' ' && !forced {
                next += 1;
            }
            let foot = lines as f64 * LINE - LINE + FOOT;
            rows.push(Row { lines, items: self.put(&signs[start..last], 0.0, foot), blank: false, keep: false });
            start = next.max(start + 1);
        }
        if rows.is_empty() {
            rows.push(Row { lines, items: Vec::new(), blank: false, keep: false });
        }
        rows
    }

    /// Signs written from `x` on the line at `y`: runs of the same font and look.
    fn put(&self, signs: &[Sign], x: f64, y: f64) -> Vec<Item> {
        let mut items = Vec::new();
        let mut at = x;
        let mut index = 0;
        while index < signs.len() {
            let first = &signs[index];
            let same = |sign: &Sign| sign.font == first.font && sign.size == first.size && sign.color == first.color && sign.bold == first.bold && sign.slant == first.slant && sign.strike == first.strike && sign.link == first.link;
            let mut end = index;
            let mut wide = 0.0;
            while end < signs.len() && same(&signs[end]) {
                wide += signs[end].advance;
                end += 1;
            }
            let run = &signs[index..end];
            items.push(Item::Glyphs {
                x: at,
                y,
                font: first.font,
                size: first.size,
                color: first.color,
                bold: first.bold,
                slant: first.slant,
                pitch: None,
                glyphs: run.iter().map(|sign| sign.glyph).collect(),
                text: run.iter().map(|sign| sign.character).collect(),
                width: wide,
            });
            if first.strike {
                let through = y - first.size * 0.28;
                items.push(Item::Line { x1: at, y1: through, x2: at + wide, y2: through, width: 1.5, color: first.color });
            }
            if let Some(link) = first.link {
                items.push(Item::Link { x: at, y: y - first.size, width: wide, height: first.size * 1.3, to: self.links[link].clone() });
            }
            at += wide;
            index = end;
        }
        items
    }

    /// Code, on squared paper: three characters to a square, a row for each
    /// of its lines (one too long goes on in the next row, a square in).
    fn code(&self, text: &str, width: f64) -> Vec<Row> {
        let squares = ((width - 1.0) / LINE).floor().max(4.0);
        let room = (squares * 3.0) as usize;
        let mut rows = Vec::new();
        for line in text.trim_end_matches('\n').split('\n') {
            let characters: Vec<char> = line.chars().map(|character| if character == '\t' { ' ' } else { character }).collect();
            let mut start = 0;
            loop {
                let inset = if start == 0 { 0 } else { 3 };
                let end = (start + room - inset).min(characters.len());
                let mut items = self.squares(squares);
                let x = inset as f64 * CELL;
                // (runs of one font: nearly always all of it)
                let mut from = start;
                while from < end {
                    let (font, _) = self.fonts.pick(&CODE, characters[from]);
                    let mut to = from;
                    let mut glyphs = Vec::new();
                    while to < end {
                        let (other, glyph) = self.fonts.pick(&CODE, characters[to]);
                        if other != font {
                            break;
                        }
                        glyphs.push(glyph);
                        to += 1;
                    }
                    items.push(Item::Glyphs {
                        x: x + (from - start) as f64 * CELL,
                        y: FOOT,
                        font,
                        size: CODE_SIZE,
                        color: self.theme.ink,
                        bold: false,
                        slant: false,
                        pitch: Some(CELL),
                        glyphs,
                        text: characters[from..to].iter().collect(),
                        width: (to - from) as f64 * CELL,
                    });
                    from = to;
                }
                rows.push(Row { lines: 1, items, blank: false, keep: false });
                start = end;
                if start >= characters.len() {
                    break;
                }
            }
        }
        rows
    }

    /// The lines down a row of squared paper, from the rule above it to its own.
    fn squares(&self, squares: f64) -> Vec<Item> {
        (0..=squares as usize)
            .map(|index| {
                let x = index as f64 * LINE + 0.5;
                Item::Line { x1: x, y1: -1.0, x2: x, y2: LINE - 1.0, width: 1.0, color: self.theme.rule }
            })
            .collect()
    }
}
