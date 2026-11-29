//! Laying a page out: its blocks become rows of the ruled paper, each row a
//! whole number of lines tall, with the marks on it. Nothing here asks a
//! browser anything: the widths are those in the font files, the lines are
//! broken here, and the same page comes out the same wherever this runs.

use crate::doc::{Block, Inline, ListItem, Page, Style};
use crate::draw::{Color, Item, Step, Theme};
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
    /// not a character but something drawn (a formula), as wide as the advance
    mark: Option<Rc<Vec<Item>>>,
}

pub struct Layout<'a> {
    pub fonts: &'a Fonts,
    pub theme: Theme,
    pub width: f64,
    links: &'a [String],
    math: katex_native::katex::KatexContext,
}

pub fn lay(page: &Page, fonts: &Fonts, theme: Theme, width: f64) -> Vec<Row> {
    let layout = Layout { fonts, theme, width, links: &page.links, math: katex_native::katex::KatexContext::default() };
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
            Block::Paragraph(inlines) if matches!(inlines.as_slice(), [Inline::Math(source)] if source.starts_with('\u{0}')) => match &inlines[0] {
                Inline::Math(source) => self.display(&source[1..], width),
                _ => unreachable!(),
            },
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
            Block::Table { sides, head, rows } => self.table(sides, head, rows, width),
            Block::Code { language, text } if language == "mermaid" => match crate::diagram::draw(text, self.fonts, self.theme) {
                Some(drawing) => {
                    // As it is drawn, or smaller to go on the page; in the middle, on whole lines.
                    // (and no taller than a sheet: it is not cut in two)
                    let scale = (width / drawing.width).min(30.0 * LINE / drawing.height).min(1.0);
                    let (wide, tall) = (drawing.width * scale, drawing.height * scale);
                    let lines = ((tall + 10.0) / LINE).ceil().max(1.0) as u32;
                    let items = drawing.placed(scale, (width - wide) / 2.0, (lines as f64 * LINE - tall) / 2.0);
                    vec![Row { lines, items, blank: false, keep: false }]
                }
                None => self.code(text, width),
            },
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

    /// A table: its columns as wide as what is in them, or, when that is
    /// more than the page, sharing the page; a cell's writing goes on in
    /// the lines below, and a row is as many lines as its tallest cell.
    fn table(&self, sides: &[i8], head: &[Vec<Inline>], rows: &[Vec<Vec<Inline>>], width: f64) -> Vec<Row> {
        const BETWEEN: f64 = 20.0;
        let columns = head.len().max(1);
        let hand = |bold| Hand { size: TEXT, color: self.theme.ink, bold };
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
                row.items.push(Item::Line { x1: 0.0, y1: y, x2: left - BETWEEN, y2: y, width: 1.5, color: self.theme.ink });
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
            let (text, style) = match inline {
                Inline::Text(text, style) => (text.as_str(), *style),
                Inline::Math(source) => {
                    let source = source.trim_start_matches('\u{0}');
                    if let Some((items, wide, _, _)) = self.formula(source, false, hand.size, hand.color) {
                        signs.push(Sign {
                            character: '\u{fffc}',
                            font: Font::Hand,
                            glyph: 0,
                            advance: wide,
                            size: hand.size,
                            color: hand.color,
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
                    signs.push(Sign { character: '\u{fffc}', font: Font::Hand, glyph: 0, advance: crate::emoji::WIDE * size, size, color: hand.color, bold: false, slant: false, strike: false, link: style.link, ends: false, mark: Some(Rc::new(vec![picture])) });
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
                    color: if style.link.is_some() { self.theme.accent } else { hand.color },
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
            let same = |sign: &Sign| sign.mark.is_none() && sign.font == first.font && sign.size == first.size && sign.color == first.color && sign.bold == first.bold && sign.slant == first.slant && sign.strike == first.strike && sign.link == first.link;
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

    /// A formula, set by KaTeX (in Rust: katex-rs, and katex-native for where
    /// each mark goes): its marks from the left end of the line it stands
    /// on, how wide it is, and how far it reaches above and below that line.
    fn formula(&self, source: &str, display: bool, size: f64, color: Color) -> Option<(Vec<Item>, f64, f64, f64)> {
        let layout = katex_native::layout(&self.math, source, display).ok()?;
        let ink = |given: Option<katex_native::Color>| given.map_or(color, |given| Color(given.r, given.g, given.b));
        let mut items = Vec::new();
        for item in &layout.items {
            match item {
                katex_native::Item::Text { x, y, text, font, size: scale, color } => {
                    let font = Font::of_math(*font);
                    let glyphs: Vec<u16> = text.chars().map(|character| self.fonts.pick(&[font], character).1).collect();
                    let wide = glyphs.iter().map(|glyph| self.fonts.advance(font, *glyph) * scale * size).sum();
                    items.push(Item::Glyphs { x: x * size, y: y * size, font, size: scale * size, color: ink(*color), bold: false, slant: false, pitch: None, glyphs, text: text.clone(), width: wide });
                }
                katex_native::Item::Rect { x, y, width, height, color } => items.push(Item::Fill { x: x * size, y: y * size, width: width * size, height: height * size, color: ink(*color) }),
                katex_native::Item::Line { from, to, thickness, color } => items.push(Item::Line { x1: from.0 * size, y1: from.1 * size, x2: to.0 * size, y2: to.1 * size, width: thickness * size, color: ink(*color) }),
                katex_native::Item::Path { commands, clip, color } => {
                    let steps = commands
                        .iter()
                        .map(|command| match command {
                            katex_native::PathCommand::MoveTo(x, y) => Step::Move(x * size, y * size),
                            katex_native::PathCommand::LineTo(x, y) => Step::Line(x * size, y * size),
                            katex_native::PathCommand::CubicTo(x1, y1, x2, y2, x, y) => Step::Curve(x1 * size, y1 * size, x2 * size, y2 * size, x * size, y * size),
                            katex_native::PathCommand::Close => Step::Close,
                        })
                        .collect();
                    items.push(Item::Shape { steps, clip: Some((clip.x * size, clip.y * size, clip.width * size, clip.height * size)), color: ink(*color) });
                }
                _ => {}
            }
        }
        Some((items, layout.width * size, layout.height * size, layout.depth * size))
    }

    /// A formula on lines of its own, on squared paper: as many lines as it
    /// is tall, and made smaller if it is wider than the page.
    fn display(&self, source: &str, width: f64) -> Vec<Row> {
        const INSET: f64 = 10.0;
        let mut size = 21.0;
        let Some((mut items, mut wide, mut above, mut below)) = self.formula(source, true, size, self.theme.ink) else {
            return self.code(source, width);
        };
        if wide > width - 2.0 * INSET {
            size *= (width - 2.0 * INSET) / wide;
            match self.formula(source, true, size, self.theme.ink) {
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
        let squares = ((width - 1.0) / LINE).floor().max(4.0);
        let room = (squares * 3.0) as usize;
        let mut rows = Vec::new();
        for line in text.trim_end_matches('\n').split('\n') {
            // What is in each cell: a character, or an emoji, which takes two.
            let characters: Vec<char> = line.chars().map(|character| if character == '\t' { ' ' } else { character }).collect();
            let mut cells: Vec<(char, Option<String>)> = Vec::new();
            let mut index = 0;
            while index < characters.len() {
                match crate::emoji::at(&characters, index) {
                    Some((length, name)) => {
                        cells.push(('\u{fffc}', Some(name)));
                        cells.push(('\u{fffc}', None));
                        index += length;
                    }
                    None => {
                        cells.push((characters[index], None));
                        index += 1;
                    }
                }
            }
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
                let ink = self.theme.faded;
                let stroke = |x1: f64, y1: f64, x2: f64, y2: f64| Item::Line { x1, y1, x2, y2, width: 1.5, color: ink };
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
                    let mut to = from;
                    let mut glyphs = Vec::new();
                    while to < end && cells[to].0 != '\u{fffc}' {
                        let (other, glyph) = self.fonts.pick(&CODE, cells[to].0);
                        if other != font {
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
                        color: self.theme.ink,
                        bold: false,
                        slant: false,
                        pitch: Some(CELL),
                        glyphs,
                        text: cells[from..to].iter().map(|cell| cell.0).collect(),
                        width: (to - from) as f64 * CELL,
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

    /// The lines down a row of squared paper, from the rule above it to its own.
    fn squares(&self, squares: f64) -> Vec<Item> {
        self.squares_of(squares, 1)
    }

    fn squares_of(&self, squares: f64, lines: u32) -> Vec<Item> {
        (0..=squares as usize)
            .map(|index| {
                let x = index as f64 * LINE + 0.5;
                Item::Line { x1: x, y1: -1.0, x2: x, y2: lines as f64 * LINE - 1.0, width: 1.0, color: self.theme.rule }
            })
            .collect()
    }
}
