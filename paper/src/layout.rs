//! Laying a page out: its blocks become rows of the ruled paper, each row a
//! whole number of lines tall, with the marks on it. Nothing here asks a
//! browser anything: the widths are those in the font files, the lines are
//! broken here, and the same page comes out the same wherever this runs.

use crate::doc::{Block, Inline, ListItem, Page, Style};
use crate::draw::{Ink, Item, Step};
use std::rc::Rc;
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
    ink: Ink,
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
    ink: Ink,
    bold: bool,
    slant: bool,
    strike: bool,
    link: Option<usize>,
    /// a line ends here whatever its length
    ends: bool,
    /// not a character but something drawn (a formula), as wide as the advance
    mark: Option<Rc<Vec<Item>>>,
}

impl Sign {
    /// Whether another sign is written in the same run as this one: the same font and look.
    fn same(&self, other: &Sign) -> bool {
        self.mark.is_none() && other.mark.is_none() && self.font == other.font && self.size == other.size && self.ink == other.ink && self.bold == other.bold && self.slant == other.slant && self.strike == other.strike && self.link == other.link
    }
}

/// What a page is handed besides itself: what other modules, and the page's
/// program, have made of parts of it.
#[derive(Default)]
pub struct Handed {
    /// the page's diagrams, drawn (by paper/diagrams), in the order they are on the page; none where one could not be drawn
    pub drawings: Vec<Option<infinity_paper_marks::Drawing>>,
    /// the page's formulas, set (by paper/math), by what `doc::formula_key` calls them
    pub formulas: std::collections::BTreeMap<String, infinity_paper_marks::Drawing>,
    /// what the page's program answered
    pub answer: crate::program::Answer,
    /// which of the page's sections that fold away are open (by their keys); nothing said: all of them, as on paper
    pub open: Option<std::collections::BTreeSet<String>>,
}

pub struct Layout<'a> {
    pub fonts: &'a Fonts,
    pub width: f64,
    links: &'a [String],
    handed: &'a Handed,
    /// how many of the diagrams have been put on the page so far, and how many of the program's blocks
    drawn: std::cell::Cell<usize>,
    ran: std::cell::Cell<usize>,
    /// how many sections that fold away there have been so far
    folds: std::cell::Cell<usize>,
    /// the footnotes pointed to so far, in that order: a footnote's number is its place here
    noted: std::cell::RefCell<Vec<String>>,
}

/// What is worked out is written in this blue (the notebook's code blue).
const WORKED: Ink = Ink::Worked;

pub fn lay(page: &Page, fonts: &Fonts, width: f64, handed: &Handed) -> Vec<Row> {
    let layout = Layout { fonts, width, links: &page.links, handed, drawn: std::cell::Cell::new(0), ran: std::cell::Cell::new(0), folds: std::cell::Cell::new(0), noted: std::cell::RefCell::new(Vec::new()) };
    let mut rows = layout.blocks(&page.blocks, width, false);
    // The footnotes that were pointed to, under a short rule, each behind its number.
    let noted = layout.noted.borrow().clone();
    let mut first = true;
    for (index, name) in noted.iter().enumerate() {
        let Some((_, blocks)) = page.notes.iter().find(|(other, _)| other == name) else { continue };
        if first {
            rows.push(Row::blank());
            rows.push(Row { lines: 1, items: vec![Item::Line { x1: 0.0, y1: LINE / 2.0, x2: width * 0.3, y2: LINE / 2.0, width: 1.5, ink: Ink::Ink }], blank: false, keep: true });
            rows.push(Row::blank());
            first = false;
        }
        let inset = LINE;
        let mut inner = layout.blocks(blocks, width - inset, false);
        for row in &mut inner {
            row.items = std::mem::take(&mut row.items).into_iter().map(|item| item.moved(inset, 0.0)).collect();
        }
        if let Some(head) = inner.first_mut() {
            let number = [Inline::Text(format!("{}.", index + 1), Style::default())];
            let signs = layout.signs(&number, Hand { size: TEXT, ink: Ink::Ink, bold: false });
            let wide: f64 = signs.iter().map(|sign| sign.advance).sum();
            head.items.extend(layout.put(&signs, (inset - 6.0 - wide).max(0.0), head.lines as f64 * LINE - LINE + FOOT));
        }
        rows.extend(inner);
    }
    rows
}

impl<'a> Layout<'a> {
    fn blocks(&self, blocks: &[Block], width: f64, tight: bool) -> Vec<Row> {
        let mut rows = Vec::new();
        let mut prev_math = false;
        for block in blocks {
            let is_math = matches!(block, Block::Program { math: true, .. });
            let made = self.block(block, width);
            // (a block that takes no room, as a part of the program that shows nothing, has no empty line before it either)
            if made.iter().all(|row| row.lines == 0) {
                continue;
            }
            if !rows.is_empty() && !tight {
                let mut gap = if prev_math && is_math {
                    // Subtle dashed hairline between consecutive calculator blocks, inside the blank line.
                    let y = LINE / 2.0;
                    let divider = Item::Stroke {
                        steps: vec![Step::Move(10.0, y), Step::Line((width - 10.0).max(20.0), y)],
                        width: 1.0,
                        ink: Ink::Faded,
                        dashed: true,
                    };
                    Row { lines: 1, items: vec![divider], blank: true, keep: false }
                } else {
                    Row::blank()
                };
                // (the empty line under a heading stays with it)
                gap.keep = rows.last().map_or(false, |row: &Row| row.keep);
                rows.push(gap);
            }
            rows.extend(made);
            prev_math = is_math;
        }
        rows
    }

    fn block(&self, block: &Block, width: f64) -> Vec<Row> {
        match block {
            Block::Paragraph(inlines) if matches!(inlines.as_slice(), [Inline::Math(source)] if source.starts_with('\u{0}')) => match &inlines[0] {
                Inline::Math(source) => self.display(&source[1..], width),
                _ => unreachable!(),
            },
            Block::Paragraph(inlines) => self.writing(inlines, width, Hand { size: TEXT, ink: Ink::Ink, bold: false }, 1),
            Block::Heading(level, inlines) => {
                let (size, lines) = match level {
                    1 => (34.0, 2),
                    2 => (27.0, 1),
                    3 => (22.0, 1),
                    _ => (TEXT, 1),
                };
                let mut rows = self.writing(inlines, width, Hand { size, ink: Ink::Ink, bold: true }, lines);
                for row in &mut rows {
                    row.keep = true;
                }
                rows
            }
            Block::Rule => {
                let line = Item::Line { x1: width * 0.3, y1: LINE / 2.0, x2: width * 0.7, y2: LINE / 2.0, width: 1.5, ink: Ink::Ink };
                vec![Row { lines: 1, items: vec![line], blank: false, keep: false }]
            }
            Block::Table { sides, head, rows } => self.table(sides, head, rows, width),
            Block::Sketch(text) => self.sketch(text, width),
            Block::Program { source, hide, .. } => self.program(source, *hide, width),
            Block::Details { summary, blocks } => {
                // Its heading, behind a small arrow: down when it is open, to the side when it is folded away.
                let index = self.folds.get();
                self.folds.set(index + 1);
                let key = format!("{index}:{summary}");
                let open = self.handed.open.as_ref().map_or(true, |open| open.contains(&key));
                let heading = [Inline::Text(summary.clone(), Style::default())];
                let inset = 20.0;
                let mut rows = self.writing(&heading, width - inset, Hand { size: TEXT, ink: Ink::Ink, bold: false }, 1);
                for row in &mut rows {
                    row.items = std::mem::take(&mut row.items).into_iter().map(|item| item.moved(inset, 0.0)).collect();
                    row.keep = open;
                }
                let tall = rows.iter().map(|row| row.lines).sum::<u32>() as f64 * LINE;
                if let Some(head) = rows.first_mut() {
                    let arrow = if open { vec![Step::Move(2.0, 13.0), Step::Line(13.0, 13.0), Step::Line(7.5, 22.0), Step::Close] } else { vec![Step::Move(4.0, 11.0), Step::Line(13.0, 16.5), Step::Line(4.0, 22.0), Step::Close] };
                    head.items.push(Item::Shape { steps: arrow, clip: None, ink: Ink::Ink });
                    head.items.push(Item::Fold { x: 0.0, y: 0.0, width, height: tall, key, open });
                }
                if open && !blocks.is_empty() {
                    let mut gap = Row::blank();
                    gap.keep = true;
                    rows.push(gap);
                    rows.extend(self.blocks(blocks, width, false));
                } else if !open {
                    // (what is in it is still read, unseen: its diagrams and its program's blocks are counted, so that those after it stay the right ones)
                    let _ = self.blocks(blocks, width, false);
                }
                rows
            }
            Block::Code { language, text } if language == "mermaid" => match {
                let index = self.drawn.get();
                self.drawn.set(index + 1);
                self.handed.drawings.get(index).and_then(Option::as_ref)
            } {
                Some(drawing) => {
                    // As it is drawn, or smaller to go on the page; in the middle, on whole lines.
                    // (and no taller than a sheet: it is not cut in two)
                    let scale = (width / drawing.width).min(30.0 * LINE / drawing.height).min(1.0);
                    let (wide, tall) = (drawing.width * scale, drawing.height * scale);
                    let lines = ((tall + 10.0) / LINE).ceil().max(1.0) as u32;
                    let (by_x, by_y) = ((width - wide) / 2.0, (lines as f64 * LINE - tall) / 2.0);
                    let items = crate::diagram::items(drawing, self.fonts).into_iter().map(|item| item.placed(scale, by_x, by_y)).collect();
                    vec![Row { lines, items, blank: false, keep: false }]
                }
                None => self.code(text, width),
            },
            Block::Code { language, text } => self.code_in(text, width, language),
            Block::Math(source) => self.code(source, width),
            Block::Quote { kind, blocks } => {
                let inset = 16.0;
                let mut rows = Vec::new();
                if let Some(kind) = kind {
                    let title = [Inline::Text(kind.to_string(), Style::default())];
                    rows.extend(self.writing(&title, width - inset, Hand { size: TEXT, ink: Ink::Accent, bold: true }, 1));
                }
                rows.extend(self.blocks(blocks, width - inset, false));
                for row in &mut rows {
                    let tall = row.lines as f64 * LINE;
                    row.items = std::mem::take(&mut row.items).into_iter().map(|item| item.moved(inset, 0.0)).collect();
                    row.items.push(Item::Fill { x: 0.0, y: 0.0, width: 2.0, height: tall, ink: if kind.is_some() { Ink::Accent } else { Ink::Faded } });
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
                    let ink = Ink::Ink;
                    let head = &mut inner[0];
                    match (task, first) {
                        (Some(done), _) => {
                            // a box, drawn: and what is done, ticked
                            let (x, y, side) = (6.0, 10.0, 14.0);
                            for (x1, y1, x2, y2) in [(x, y, x + side, y), (x + side, y, x + side, y + side), (x + side, y + side, x, y + side), (x, y + side, x, y)] {
                                head.items.push(Item::Line { x1, y1, x2, y2, width: 1.5, ink: ink });
                            }
                            if *done {
                                head.items.push(Item::Line { x1: x + 3.0, y1: y + 7.0, x2: x + 6.5, y2: y + 11.0, width: 1.8, ink: ink });
                                head.items.push(Item::Line { x1: x + 6.5, y1: y + 11.0, x2: x + side + 3.0, y2: y - 3.0, width: 1.8, ink: ink });
                            }
                        }
                        (None, Some(first)) => {
                            let number = format!("{}.", first + index as u64);
                            let signs = self.signs(&[Inline::Text(number, Style::default())], Hand { size: TEXT, ink: ink, bold: false });
                            let wide: f64 = signs.iter().map(|sign| sign.advance).sum();
                            head.items.extend(self.put(&signs, (inset - 6.0 - wide).max(0.0), head.lines as f64 * LINE - LINE + FOOT));
                        }
                        (None, None) => {
                            let signs = self.signs(&[Inline::Text("\u{2022}".to_string(), Style::default())], Hand { size: TEXT, ink: ink, bold: false });
                            head.items.extend(self.put(&signs, 10.0, head.lines as f64 * LINE - LINE + FOOT));
                        }
                    }
                    rows.extend(inner);
                }
                rows
            }
        }
    }

    /// A table: its columns as wide as what is in them, or, when that is
    /// more than the page, sharing the page; a cell's writing goes on in
    /// the lines below, and a row is as many lines as its tallest cell.
    fn table(&self, sides: &[i8], head: &[Vec<Inline>], rows: &[Vec<Vec<Inline>>], width: f64) -> Vec<Row> {
        const BETWEEN: f64 = 20.0;
        let columns = head.len().max(1);
        let hand = |bold| Hand { size: TEXT, ink: Ink::Ink, bold };
        let natural = |cell: &Vec<Inline>, bold| -> f64 { self.signs(cell, hand(bold)).iter().map(|sign| sign.advance).sum() };
        let mut wide = vec![0.0f64; columns];
        for (index, cell) in head.iter().enumerate() {
            wide[index] = wide[index].max(natural(cell, true));
        }
        for row in rows {
            for (index, cell) in row.iter().enumerate().take(columns) {
                wide[index] = wide[index].max(natural(cell, false));
            }
        }
        let room = width - BETWEEN * (columns as f64 - 1.0);
        if wide.iter().sum::<f64>() > room {
            // The narrow columns keep their width; the others share what is left.
            let mut fixed = vec![false; columns];
            loop {
                let open = fixed.iter().filter(|fixed| !**fixed).count();
                if open == 0 {
                    break;
                }
                let left = room - wide.iter().zip(&fixed).filter(|(_, fixed)| **fixed).map(|(wide, _)| *wide).sum::<f64>();
                let share = (left / open as f64).max(TEXT * 2.0);
                let mut changed = false;
                for index in 0..columns {
                    if !fixed[index] && wide[index] <= share {
                        fixed[index] = true;
                        changed = true;
                    }
                }
                if !changed {
                    for index in 0..columns {
                        if !fixed[index] {
                            wide[index] = share.floor();
                        }
                    }
                    break;
                }
            }
        }
        let mut out = Vec::new();
        let mut one = |cells: &[Vec<Inline>], bold: bool| {
            let mut row = Row { lines: 1, items: Vec::new(), blank: false, keep: bold };
            let mut left = 0.0;
            for index in 0..columns {
                let empty = Vec::new();
                let cell = cells.get(index).unwrap_or(&empty);
                for (line, written) in self.writing(cell, wide[index], hand(bold), 1).into_iter().enumerate() {
                    let used: f64 = written.items.iter().map(|item| match item { Item::Glyphs { width, .. } | Item::Picture { width, .. } => *width, _ => 0.0 }).sum();
                    let spare = wide[index] - used;
                    let shift = match sides.get(index) {
                        Some(0) => spare / 2.0,
                        Some(1) => spare,
                        _ => 0.0,
                    };
                    row.items.extend(written.items.into_iter().map(|item| item.moved(left + shift.max(0.0), line as f64 * LINE)));
                    row.lines = row.lines.max(line as u32 + 1);
                }
                left += wide[index] + BETWEEN;
            }
            if bold {
                // (the head of a table is underlined, by a rule drawn over in ink)
                let y = row.lines as f64 * LINE - 0.5;
                row.items.push(Item::Line { x1: 0.0, y1: y, x2: left - BETWEEN, y2: y, width: 1.5, ink: Ink::Ink });
            }
            out.push(row);
        };
        one(head, true);
        for row in rows {
            one(row, false);
        }
        out
    }

    /// The characters of some writing, each in the font that has it.
    fn signs(&self, inlines: &[Inline], hand: Hand) -> Vec<Sign> {
        let mut signs = Vec::new();
        for inline in inlines {
            let worked: String;
            let mut ink = hand.ink;
            let (text, style) = match inline {
                Inline::Text(text, style) => (text.as_str(), *style),
                Inline::Note(name) => {
                    // The footnote's number, small and raised: its place among those pointed to so far.
                    let number = {
                        let mut noted = self.noted.borrow_mut();
                        match noted.iter().position(|other| other == name) {
                            Some(place) => place + 1,
                            None => {
                                noted.push(name.clone());
                                noted.len()
                            }
                        }
                    };
                    let size = (hand.size * 0.68).round();
                    let text = number.to_string();
                    let glyphs: Vec<u16> = text.chars().map(|character| self.fonts.pick(&WRITING, character).1).collect();
                    let wide: f64 = glyphs.iter().map(|glyph| self.fonts.advance(Font::Hand, *glyph) * size).sum();
                    let raised = Item::Glyphs { x: 1.0, y: -hand.size * 0.42, font: Font::Hand, size, ink: Ink::Accent, bold: false, slant: false, pitch: None, glyphs, text, width: wide, kerns: Vec::new() };
                    signs.push(Sign { character: '\u{fffc}', font: Font::Hand, glyph: 0, advance: wide + 2.0, size: hand.size, ink: hand.ink, bold: false, slant: false, strike: false, link: None, ends: false, mark: Some(Rc::new(vec![raised])) });
                    continue;
                }
                Inline::Value(index, written) => {
                    // What the page's program made of it; or, if it could make nothing, as it is written.
                    match self.handed.answer.values.get(*index) {
                        Some(crate::program::Value { text: Some(text), error: None }) => {
                            worked = text.clone();
                            ink = WORKED;
                        }
                        Some(_) => {
                            worked = format!("{{{written}}}");
                            ink = Ink::Wrong;
                        }
                        None => worked = format!("{{{written}}}"),
                    }
                    (worked.as_str(), Style::default())
                }
                Inline::Math(source) => {
                    let source = source.trim_start_matches('\u{0}');
                    if let Some((items, wide, _, _)) = self.formula(source, false, hand.size, hand.ink) {
                        signs.push(Sign {
                            character: '\u{fffc}',
                            font: Font::Hand,
                            glyph: 0,
                            advance: wide,
                            size: hand.size,
                            ink: hand.ink,
                            bold: false,
                            slant: false,
                            strike: false,
                            link: None,
                            ends: false,
                            mark: Some(Rc::new(items)),
                        });
                        continue;
                    }
                    // (what cannot be set is shown as it was written)
                    (source, Style { code: true, ..Style::default() })
                }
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
            let characters: Vec<char> = text.chars().collect();
            let mut index = 0;
            while index < characters.len() {
                if let Some((length, name)) = crate::emoji::at(&characters, index) {
                    let picture = Item::Picture { x: 0.0, y: -crate::emoji::ABOVE * size, width: crate::emoji::WIDE * size, height: crate::emoji::TALL * size, name };
                    signs.push(Sign { character: '\u{fffc}', font: Font::Hand, glyph: 0, advance: crate::emoji::WIDE * size, size, ink: hand.ink, bold: false, slant: false, strike: false, link: style.link, ends: false, mark: Some(Rc::new(vec![picture])) });
                    index += length;
                    continue;
                }
                let character = characters[index];
                index += 1;
                let character = if character == '\n' || character == '\t' { ' ' } else { character };
                let (font, glyph) = self.fonts.pick(fonts, character);
                signs.push(Sign {
                    character,
                    font,
                    glyph,
                    advance: self.fonts.advance(font, glyph) * size,
                    size,
                    ink: if style.link.is_some() { Ink::Accent } else { ink },
                    // (the hand has no bold of its own: its strokes are made thicker; code has)
                    bold: bold && !style.code,
                    slant: style.italic,
                    strike: style.strike,
                    link: style.link,
                    ends: false,
                    mark: None,
                });
            }
        }
        // Letters of one run stand as close as their font says the pair should (kerning):
        // each sign's advance takes what is between it and its follower.
        for index in 1..signs.len() {
            let (left, right) = (&signs[index - 1], &signs[index]);
            if left.same(right) {
                let kern = self.fonts.kern(left.font, left.glyph, right.glyph) * left.size;
                signs[index - 1].advance += kern;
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
            if let Some(mark) = &first.mark {
                items.extend(mark.iter().cloned().map(|item| item.moved(at, y)));
                at += first.advance;
                index += 1;
                continue;
            }
            let same = |sign: &Sign| first.same(sign);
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
                ink: first.ink,
                bold: first.bold,
                slant: first.slant,
                pitch: None,
                glyphs: run.iter().map(|sign| sign.glyph).collect(),
                text: run.iter().map(|sign| sign.character).collect(),
                width: wide,
                kerns: {
                    // (what of each advance is not the glyph's own width; none, for most writing)
                    let kerns: Vec<f64> = run.iter().map(|sign| sign.advance - self.fonts.advance(sign.font, sign.glyph) * sign.size).collect();
                    if kerns.iter().all(|kern| *kern == 0.0) { Vec::new() } else { kerns }
                },
            });
            if first.strike {
                let through = y - first.size * 0.28;
                items.push(Item::Line { x1: at, y1: through, x2: at + wide, y2: through, width: 1.5, ink: first.ink });
            }
            if let Some(link) = first.link {
                items.push(Item::Link { x: at, y: y - first.size, width: wide, height: first.size * 1.3, to: self.links[link].clone() });
            }
            at += wide;
            index = end;
        }
        items
    }

    /// A formula, as it was set elsewhere (paper/math, by KaTeX in Rust): its
    /// marks from the left end of the line it stands on, how wide it is, and
    /// how far it reaches above and below that line.
    fn formula(&self, source: &str, display: bool, size: f64, ink: Ink) -> Option<(Vec<Item>, f64, f64, f64)> {
        let drawing = self.handed.formulas.get(&crate::doc::formula_key(source, display))?;
        // (a formula is written in the ink it stands in, unless it names a colour itself; and at the size of the writing)
        let items = crate::diagram::inked(crate::diagram::items(drawing, self.fonts), ink).into_iter().map(|item| item.placed(size, 0.0, 0.0)).collect();
        Some((items, drawing.width * size, drawing.height * size, drawing.depth * size))
    }

    /// A formula on lines of its own, on squared paper: as many lines as it
    /// is tall, and made smaller if it is wider than the page.
    fn display(&self, source: &str, width: f64) -> Vec<Row> {
        const INSET: f64 = 10.0;
        let mut size = 21.0;
        let Some((mut items, mut wide, mut above, mut below)) = self.formula(source, true, size, Ink::Ink) else {
            return self.code(source, width);
        };
        if wide > width - 2.0 * INSET {
            size *= (width - 2.0 * INSET) / wide;
            match self.formula(source, true, size, Ink::Ink) {
                Some(smaller) => (items, wide, above, below) = smaller,
                None => return self.code(source, width),
            }
        }
        let _ = wide;
        let lines = (((above + below + 8.0) / LINE).ceil() as u32).max(1);
        // (a formula of one line stands on the rule; a taller one is in the middle of its lines)
        let foot = if lines == 1 { FOOT } else { (lines as f64 * LINE - 1.0 - (above + below)) / 2.0 + above };
        let squares = ((width - 1.0) / LINE).floor().max(4.0);
        let mut all = self.squares_of(squares, lines);
        all.extend(items.into_iter().map(|item| item.moved(INSET, foot)));
        vec![Row { lines, items: all, blank: false, keep: false }]
    }

    /// Code, on squared paper: three characters to a square, a row for each
    /// of its lines (one too long goes on in the next row, a square in).
    fn code(&self, text: &str, width: f64) -> Vec<Row> {
        self.code_in(text, width, "")
    }

    /// The same, coloured as code in `language` is (colour.rs), if that is a language that is known.
    fn code_in(&self, text: &str, width: f64, language: &str) -> Vec<Row> {
        let squares = ((width - 1.0) / LINE).floor().max(4.0);
        let room = (squares * 3.0) as usize;
        let mut rows = Vec::new();
        let text = text.trim_end_matches('\n');
        let inks = crate::colour::of(text, language);
        // (where in the whole block the line being written starts)
        let mut before = 0;
        for line in text.split('\n') {
            // What is in each cell: a character, or an emoji, which takes two.
            let characters: Vec<char> = line.chars().map(|character| if character == '\t' { ' ' } else { character }).collect();
            let mut cells: Vec<(char, Option<String>, Ink)> = Vec::new();
            let mut index = 0;
            while index < characters.len() {
                let ink = inks.get(before + index).copied().unwrap_or(Ink::Ink);
                match crate::emoji::at(&characters, index) {
                    Some((length, name)) => {
                        cells.push(('\u{fffc}', Some(name), ink));
                        cells.push(('\u{fffc}', None, ink));
                        index += length;
                    }
                    None => {
                        cells.push((characters[index], None, ink));
                        index += 1;
                    }
                }
            }
            before += characters.len() + 1;
            let mut start = 0;
            loop {
                let inset = if start == 0 { 0 } else { 3 };
                // (the last two cells of a line are left for the mark that says it goes on)
                let mut end = if cells.len() - start <= room - inset { cells.len() } else { start + room - inset - 2 };
                // (an emoji is not cut in two)
                if end < cells.len() && end > start + 1 && cells[end].0 == '\u{fffc}' && cells[end].1.is_none() {
                    end -= 1;
                }
                let mut items = self.squares(squares);
                let ink = Ink::Faded;
                let stroke = |x1: f64, y1: f64, x2: f64, y2: f64| Item::Line { x1, y1, x2, y2, width: 1.5, ink: ink };
                if start > 0 {
                    // goes on from the line above: down, and along to where it starts
                    let tip = 3.0 * CELL - 2.0;
                    items.extend([stroke(12.0, 8.0, 12.0, 21.0), stroke(12.0, 21.0, tip, 21.0), stroke(tip - 5.0, 17.0, tip, 21.0), stroke(tip - 5.0, 25.0, tip, 21.0)]);
                }
                if end < cells.len() {
                    // goes on in the line below: from where it stops, down and back
                    let from = (inset + end - start) as f64 * CELL + 3.0;
                    items.extend([stroke(from + 12.0, 9.0, from + 12.0, 21.0), stroke(from + 12.0, 21.0, from, 21.0), stroke(from + 5.0, 17.0, from, 21.0), stroke(from + 5.0, 25.0, from, 21.0)]);
                }
                let x = inset as f64 * CELL;
                // (runs of one font: nearly always all of it)
                let mut from = start;
                while from < end {
                    let place = x + (from - start) as f64 * CELL;
                    if cells[from].0 == '\u{fffc}' {
                        if let Some(name) = &cells[from].1 {
                            // (two cells wide, and as tall as that makes it)
                            let wide = 2.0 * CELL;
                            let size = wide / crate::emoji::WIDE;
                            items.push(Item::Picture { x: place, y: FOOT - crate::emoji::ABOVE * size - 1.0, width: wide, height: crate::emoji::TALL * size, name: name.clone() });
                        }
                        from += 1;
                        continue;
                    }
                    let (font, _) = self.fonts.pick(&CODE, cells[from].0);
                    let colour = cells[from].2;
                    let mut to = from;
                    let mut glyphs = Vec::new();
                    while to < end && cells[to].0 != '\u{fffc}' {
                        let (other, glyph) = self.fonts.pick(&CODE, cells[to].0);
                        // (a run is of one font and one ink)
                        if other != font || cells[to].2 != colour {
                            break;
                        }
                        glyphs.push(glyph);
                        to += 1;
                    }
                    items.push(Item::Glyphs {
                        x: place,
                        y: FOOT,
                        font,
                        size: CODE_SIZE,
                        ink: colour,
                        bold: false,
                        slant: false,
                        pitch: Some(CELL),
                        glyphs,
                        text: cells[from..to].iter().map(|cell| cell.0).collect(),
                        width: (to - from) as f64 * CELL,
                        kerns: Vec::new(),
                    });
                    from = to;
                }
                rows.push(Row { lines: 1, items, blank: false, keep: false });
                start = end;
                if start >= cells.len() {
                    break;
                }
            }
        }
        rows
    }

    /// A sketch, on squared paper: as many lines as it is tall, and made smaller if it is wider than the page.
    fn sketch(&self, text: &str, width: f64) -> Vec<Row> {
        let (items, right, bottom) = crate::sketch::draw(text, self.fonts, Ink::Ink);
        let squares = ((width - 1.0) / LINE).floor().max(4.0);
        let room = squares * LINE;
        let scale = if right + 5.0 > room { room / (right + 5.0) } else { 1.0 };
        let lines = (((bottom * scale + crate::sketch::UNIT) / LINE).ceil() as u32).max(1);
        let mut all = self.squares_of(squares, lines);
        // (a sketch's lines are those of the paper: its top is the rule above it)
        all.extend(items.into_iter().map(|item| item.placed(scale, 0.5, -0.5)));
        vec![Row { lines, items: all, blank: false, keep: false }]
    }

    /// A block of the page's program: its code (unless that is put away),
    /// its controls, and what it answered when it ran.
    fn program(&self, source: &str, hide: bool, width: f64) -> Vec<Row> {
        use crate::program::Out;
        let index = self.ran.get();
        self.ran.set(index + 1);
        let mut parts: Vec<Vec<Row>> = Vec::new();
        if !hide {
            parts.push(self.code_in(source, width, "python"));
        }
        if let Some(cell) = self.handed.answer.cells.get(index) {
            let controls: Vec<Row> = cell.controls.iter().map(|control| self.control(control)).collect();
            if !controls.is_empty() {
                parts.push(controls);
            }
            let said = |text: &str, ink: Ink| {
                let mut rows = Vec::new();
                for line in text.trim_end_matches('\n').split('\n') {
                    rows.extend(self.writing(&[Inline::Text(line.to_string(), Style::default())], width, Hand { size: TEXT, ink, bold: false }, 1));
                }
                rows
            };
            for out in &cell.out {
                match out {
                    Out::Text { text } => parts.push(said(text, WORKED)),
                    Out::Markdown { text } => {
                        // (Markdown of its own: a table, a sketch, writing, formulas: set as the page's own are)
                        let page = crate::doc::read(text);
                        let handed = Handed { formulas: self.handed.formulas.clone(), ..Handed::default() };
                        let inner = Layout { fonts: self.fonts, width, links: &page.links, handed: &handed, drawn: std::cell::Cell::new(0), ran: std::cell::Cell::new(0), folds: std::cell::Cell::new(0), noted: std::cell::RefCell::new(Vec::new()) };
                        parts.push(inner.blocks(&page.blocks, width, false));
                    }
                }
            }
            if let Some(error) = &cell.error {
                parts.push(said(error, Ink::Wrong));
            }
        }
        let mut rows = Vec::new();
        for part in parts.into_iter().filter(|part| !part.is_empty()) {
            if !rows.is_empty() {
                rows.push(Row::blank());
            }
            rows.extend(part);
        }
        if rows.is_empty() {
            // (a block that shows nothing takes no room; the empty line after it is not needed either)
            rows.push(Row { lines: 0, items: Vec::new(), blank: true, keep: false });
        }
        rows
    }

    /// The row of a control: its name, the control as drawn, and where a screen lays a real one over it.
    fn control(&self, control: &crate::program::Control) -> Row {
        let (low, high, value) = (control.low, control.high, control.value.as_str());
        let (ink, faded) = (Ink::Ink, Ink::Faded);
        let label = self.signs(&[Inline::Text(control.name.clone(), Style::default())], Hand { size: TEXT, ink: faded, bold: false });
        let mut items = self.put(&label, 0.0, FOOT);
        let mut at: f64 = label.iter().map(|sign| sign.advance).sum::<f64>() + 12.0;
        let shown = |text: &str, x: f64| self.put(&self.signs(&[Inline::Text(text.to_string(), Style::default())], Hand { size: TEXT, ink: WORKED, bold: false }), x, FOOT);
        let middle = LINE / 2.0 + 3.0;
        let over = |x: f64, y: f64, width: f64, height: f64| Item::Control { x, y, width, height, control: control.clone() };
        match control.kind.as_str() {
            "slider" => {
                let long = 160.0;
                let part = if high > low { ((value.parse::<f64>().unwrap_or(low) - low) / (high - low)).clamp(0.0, 1.0) } else { 0.0 };
                items.push(Item::Line { x1: at, y1: middle, x2: at + long, y2: middle, width: 2.0, ink });
                let (x, r) = (at + 6.0 + part * (long - 12.0), 6.0);
                let k = r * 0.5523;
                let knob = vec![Step::Move(x + r, middle), Step::Curve(x + r, middle + k, x + k, middle + r, x, middle + r), Step::Curve(x - k, middle + r, x - r, middle + k, x - r, middle), Step::Curve(x - r, middle - k, x - k, middle - r, x, middle - r), Step::Curve(x + k, middle - r, x + r, middle - k, x + r, middle), Step::Close];
                items.push(Item::Shape { steps: knob.clone(), clip: None, ink: Ink::Paper });
                items.push(Item::Stroke { steps: knob, width: 2.0, ink, dashed: false });
                items.push(over(at, 0.0, long, LINE));
                at += long + 12.0;
                items.extend(shown(value, at));
            }
            "checkbox" => {
                let (x, y, side) = (at, 10.0, 14.0);
                for (x1, y1, x2, y2) in [(x, y, x + side, y), (x + side, y, x + side, y + side), (x + side, y + side, x, y + side), (x, y + side, x, y)] {
                    items.push(Item::Line { x1, y1, x2, y2, width: 1.5, ink });
                }
                if value == "true" {
                    items.push(Item::Line { x1: x + 3.0, y1: y + 7.0, x2: x + 6.5, y2: y + 11.0, width: 1.8, ink });
                    items.push(Item::Line { x1: x + 6.5, y1: y + 11.0, x2: x + side + 3.0, y2: y - 3.0, width: 1.8, ink });
                }
                items.push(over(x - 4.0, 4.0, side + 8.0, side + 10.0));
            }
            _ => {
                // a number or some words, on a line of their own to write on
                let long = 140.0;
                items.extend(shown(value, at + 2.0));
                items.push(Item::Line { x1: at, y1: LINE - 2.5, x2: at + long, y2: LINE - 2.5, width: 1.0, ink: faded });
                items.push(over(at, 0.0, long, LINE));
            }
        }
        Row { lines: 1, items, blank: false, keep: false }
    }

    /// The lines down a row of squared paper, from the rule above it to its own.
    fn squares(&self, squares: f64) -> Vec<Item> {
        self.squares_of(squares, 1)
    }

    fn squares_of(&self, squares: f64, lines: u32) -> Vec<Item> {
        (0..=squares as usize)
            .map(|index| {
                let x = index as f64 * LINE + 0.5;
                Item::Line { x1: x, y1: -1.0, x2: x, y2: lines as f64 * LINE - 1.0, width: 1.0, ink: Ink::Rule }
            })
            .collect()
    }
}
