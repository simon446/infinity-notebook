//! A page as a PDF: its sheets, written out here byte by byte. Nothing in
//! the file depends on when or where it is made (no dates, no random
//! names), so the same page is always the same file.

use crate::draw::{Color, Item, Step, Theme};
use crate::font::{Font, Fonts};
use crate::layout::{Row, LINE};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use ttf_parser::GlyphId;

/// A sheet of A4, in the page's own measure (a 96th of an inch).
pub const SHEET_WIDE: f64 = 794.0;
pub const SHEET_TALL: f64 = 1123.0;
/// The column of writing on it: 22 squares, and 34 lines of which the first and last stay empty.
pub const COLUMN: f64 = 661.0;
const LEFT: f64 = 66.0;
const TOP: f64 = 51.0;
const LINES: u32 = 34;
const WRITTEN: u32 = 32;

/// Which rows go on which sheet: whole rows only, and no heading left behind at a foot.
pub fn sheets(rows: &[Row]) -> Vec<Vec<(usize, u32)>> {
    let mut sheets: Vec<Vec<(usize, u32)>> = vec![Vec::new()];
    let mut used = 0;
    let mut index = 0;
    while index < rows.len() {
        let row = &rows[index];
        let sheet = sheets.last_mut().unwrap();
        if sheet.is_empty() && row.blank {
            index += 1;
            continue;
        }
        if used + row.lines > WRITTEN && !sheet.is_empty() {
            // What was to stay with this row goes over with it (unless that is all there is on the sheet).
            let mut back = sheet.len();
            while back > 0 && rows[sheet[back - 1].0].keep {
                back -= 1;
            }
            let moved = if back > 0 { sheet.split_off(back) } else { Vec::new() };
            while matches!(sheet.last(), Some((last, _)) if rows[*last].blank) {
                sheet.pop();
            }
            index = moved.first().map_or(index, |(first, _)| *first);
            sheets.push(Vec::new());
            used = 0;
            continue;
        }
        sheet.push((index, used));
        used += row.lines;
        index += 1;
    }
    sheets
}

struct Used {
    glyphs: BTreeMap<u16, char>,
}

/// A font as it goes into the file: only the glyphs the page uses (the
/// rest of the font left out), and where each of those now is.
struct Kept {
    file: Vec<u8>,
    name: String,
    places: BTreeMap<u16, u16>,
}

impl Kept {
    fn of(font: Font, used: &Used) -> Kept {
        // (the glyph for "no such character" is always kept, first, as fonts have it)
        let mut glyphs: Vec<u16> = vec![0];
        glyphs.extend(used.glyphs.keys().copied().filter(|glyph| *glyph != 0));
        let remapper = subsetter::GlyphRemapper::new_from_glyphs_sorted(&glyphs);
        match subsetter::subset(font.data(), 0, &remapper) {
            Ok(file) => {
                // A font cut down is named with six letters in front, by which cuts differ:
                // here made from which glyphs were kept, so the same cut has the same name.
                let mut sum: u64 = 0xcbf29ce484222325;
                for glyph in &glyphs {
                    for byte in glyph.to_be_bytes() {
                        sum = (sum ^ byte as u64).wrapping_mul(0x100000001b3);
                    }
                }
                let tag: String = (0..6).map(|index| (b'A' + ((sum >> (index * 8)) % 26) as u8) as char).collect();
                Kept { file, name: format!("{tag}+{}", font.name()), places: glyphs.iter().filter_map(|glyph| remapper.get(*glyph).map(|place| (*glyph, place))).collect() }
            }
            // (a font that cannot be cut down goes in whole, its glyphs where they were)
            Err(_) => Kept { file: font.data().to_vec(), name: font.name(), places: glyphs.iter().map(|glyph| (*glyph, *glyph)).collect() },
        }
    }

    fn place(&self, glyph: u16) -> u16 {
        self.places.get(&glyph).copied().unwrap_or(0)
    }
}

/// The marks of each sheet, each at its place on the sheet: the rules of
/// the paper, and on them the rows that go on it.
pub fn sheet_items(rows: &[Row]) -> Vec<Vec<Item>> {
    sheets(rows)
        .iter()
        .map(|sheet| {
            let mut items: Vec<Item> = (0..LINES)
                .map(|line| {
                    let y = TOP + (line + 1) as f64 * LINE - 0.5;
                    Item::Line { x1: LEFT - 20.0, y1: y, x2: LEFT + COLUMN + 20.0, y2: y, width: 1.0, ink: crate::draw::Ink::Rule }
                })
                .collect();
            for (index, line) in sheet {
                let (left, top) = (LEFT, TOP + LINE + *line as f64 * LINE);
                items.extend(rows[*index].items.iter().map(|item| item.clone().moved(left, top)));
            }
            items
        })
        .collect()
}

fn number(value: f64) -> String {
    // (hundredths: finer than anything printed, and the same digits everywhere)
    let hundredths = (value * 100.0).round() as i64;
    let (whole, part) = (hundredths / 100, (hundredths % 100).abs());
    let sign = if hundredths < 0 && whole == 0 { "-" } else { "" };
    if part == 0 {
        format!("{sign}{whole}")
    } else if part % 10 == 0 {
        format!("{sign}{whole}.{}", part / 10)
    } else {
        format!("{sign}{whole}.{part:02}")
    }
}

/// (thousandths, for the outlines of small shapes)
fn fine(value: f64) -> String {
    let thousandths = (value * 1000.0).round() / 1000.0;
    format!("{thousandths}")
}

fn colour(ink: Color) -> String {
    format!("{} {} {}", number(ink.0 as f64 / 255.0), number(ink.1 as f64 / 255.0), number(ink.2 as f64 / 255.0))
}

fn text(value: &str) -> String {
    // (as UTF-16, in hex: any title can be written so)
    let mut out = String::from("<FEFF");
    for unit in value.encode_utf16() {
        write!(out, "{unit:04X}").unwrap();
    }
    out.push('>');
    out
}

/// `pictures` are the emoji a page has, each as the PNG file it is (www/emoji).
pub fn write(rows: &[Row], fonts: &Fonts, theme: Theme, title: &str, pictures: &BTreeMap<String, Vec<u8>>) -> Vec<u8> {
    let mut shown: BTreeMap<String, usize> = BTreeMap::new();
    let pages = sheet_items(rows);
    // What of each font the page uses: only that goes into the file. A glyph
    // is then known by its place among those kept, not by its place in the
    // whole font.
    let mut used: BTreeMap<Font, Used> = BTreeMap::new();
    for item in pages.iter().flatten() {
        if let Item::Glyphs { font, glyphs, text, .. } = item {
            let entry = used.entry(*font).or_insert_with(|| Used { glyphs: BTreeMap::new() });
            for (glyph, character) in glyphs.iter().zip(text.chars()) {
                entry.glyphs.entry(*glyph).or_insert(character);
            }
        }
    }
    let kept: BTreeMap<Font, Kept> = used.iter().map(|(font, entry)| (*font, Kept::of(*font, entry))).collect();
    let mut contents: Vec<String> = Vec::new();
    let mut links: Vec<Vec<(f64, f64, f64, f64, String)>> = Vec::new();

    for page in &pages {
        let mut out = String::new();
        let mut here = Vec::new();
        // The page's measure, from the top left: a PDF's own is from the bottom, in points.
        writeln!(out, "0.75 0 0 -0.75 0 {} cm", number(SHEET_TALL * 0.75)).unwrap();
        {
            for item in page {
                match item.clone() {
                    Item::Line { x1, y1, x2, y2, width, ink } => {
                        writeln!(out, "{} RG {} w {} {} m {} {} l S", colour(theme.colour(ink)), number(width), number(x1), number(y1), number(x2), number(y2)).unwrap();
                    }
                    Item::Fill { x, y, width, height, ink } => {
                        writeln!(out, "{} rg {} {} {} {} re f", colour(theme.colour(ink)), number(x), number(y), number(width), number(height)).unwrap();
                    }
                    Item::Stroke { steps, width, ink, dashed } => {
                        write!(out, "q {} RG {} w 1 J 1 j{}", colour(theme.colour(ink)), number(width), if dashed { " [3 4] 0 d" } else { "" }).unwrap();
                        for step in steps {
                            match step {
                                Step::Move(x, y) => write!(out, " {} {} m", fine(x), fine(y)).unwrap(),
                                Step::Line(x, y) => write!(out, " {} {} l", fine(x), fine(y)).unwrap(),
                                Step::Curve(x1, y1, x2, y2, x, y) => write!(out, " {} {} {} {} {} {} c", fine(x1), fine(y1), fine(x2), fine(y2), fine(x), fine(y)).unwrap(),
                                Step::Close => out.push_str(" h"),
                            }
                        }
                        out.push_str(" S Q\n");
                    }
                    Item::Shape { steps, clip, ink } => {
                        out.push_str("q ");
                        if let Some((x, y, width, height)) = clip {
                            write!(out, "{} {} {} {} re W n ", number(x), number(y), number(width), number(height)).unwrap();
                        }
                        write!(out, "{} rg", colour(theme.colour(ink))).unwrap();
                        for step in steps {
                            match step {
                                Step::Move(x, y) => write!(out, " {} {} m", fine(x), fine(y)).unwrap(),
                                Step::Line(x, y) => write!(out, " {} {} l", fine(x), fine(y)).unwrap(),
                                Step::Curve(x1, y1, x2, y2, x, y) => write!(out, " {} {} {} {} {} {} c", fine(x1), fine(y1), fine(x2), fine(y2), fine(x), fine(y)).unwrap(),
                                Step::Close => out.push_str(" h"),
                            }
                        }
                        out.push_str(" f Q\n");
                    }
                    Item::Link { x, y, width, height, to } => here.push((x, y, width, height, to)),
                    Item::Control { .. } | Item::Fold { .. } => {}
                    Item::Picture { x, y, width, height, name } => {
                        if pictures.contains_key(&name) {
                            let next = shown.len();
                            let number_of = *shown.entry(name).or_insert(next);
                            // (a picture fills a square of one by one, bottom up: stretched and turned over into its place)
                            writeln!(out, "q {} 0 0 {} {} {} cm /P{} Do Q", fine(width), fine(-height), fine(x), fine(y + height), number_of).unwrap();
                        }
                    }
                    Item::Glyphs { x, y, font, size, ink, bold, slant, pitch, glyphs, text, kerns, .. } => {
                        let _ = &text;
                        write!(out, "BT /F{} {} Tf {} rg ", font.index(), number(size), colour(theme.colour(ink))).unwrap();
                        if bold {
                            write!(out, "2 Tr {} RG {} w ", colour(theme.colour(ink)), number(size * 0.035)).unwrap();
                        }
                        if let Some(pitch) = pitch {
                            // (each glyph a cell on: what its own width lacks is added after it)
                            let own = glyphs.first().map_or(0.0, |glyph| fonts.advance(font, *glyph) * size);
                            write!(out, "{} Tc ", number(pitch - own)).unwrap();
                        }
                        write!(out, "1 0 {} -1 {} {} Tm ", if slant { "0.2" } else { "0" }, number(x), number(y)).unwrap();
                        if kerns.is_empty() {
                            out.push('<');
                            for glyph in &glyphs {
                                write!(out, "{:04X}", kept[&font].place(*glyph)).unwrap();
                            }
                            out.push_str("> Tj");
                        } else {
                            // (between glyphs, how much closer the next one stands: in thousandths of the writing's size, taken away)
                            out.push_str("[<");
                            for (index, glyph) in glyphs.iter().enumerate() {
                                write!(out, "{:04X}", kept[&font].place(*glyph)).unwrap();
                                let kern = kerns[index];
                                if kern != 0.0 && index + 1 < glyphs.len() {
                                    write!(out, "> {} <", number(-kern / size * 1000.0)).unwrap();
                                }
                            }
                            out.push_str(">] TJ");
                        }
                        if pitch.is_some() {
                            out.push_str(" 0 Tc");
                        }
                        if bold {
                            out.push_str(" 0 Tr");
                        }
                        out.push_str(" ET\n");
                    }
                }
            }
        }
        contents.push(out);
        links.push(here);
    }

    // The file: its objects one after another, then where each of them is.
    let mut file: Vec<u8> = b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n".to_vec();
    // (1 and 2 are the catalogue and the list of sheets, written last: they name the others)
    let mut places: Vec<usize> = vec![0, 0];
    let mut object = |file: &mut Vec<u8>, body: &[u8]| -> usize {
        places.push(file.len());
        let id = places.len();
        file.extend_from_slice(format!("{id} 0 obj\n").as_bytes());
        file.extend_from_slice(body);
        file.extend_from_slice(b"\nendobj\n");
        id
    };
    let stream = |dictionary: &str, data: &[u8]| -> Vec<u8> {
        let packed = miniz_oxide::deflate::compress_to_vec_zlib(data, 9);
        let mut body = format!("<< {dictionary}/Filter /FlateDecode /Length {} >>\nstream\n", packed.len()).into_bytes();
        body.extend_from_slice(&packed);
        body.extend_from_slice(b"\nendstream");
        body
    };

    let mut font_ids: BTreeMap<Font, usize> = BTreeMap::new();
    for (font, entry) in &used {
        let face = fonts.face(*font);
        let scale = 1000.0 / face.units_per_em() as f64;
        let keep = &kept[font];
        let program = object(&mut file, &stream(&format!("/Length1 {} ", keep.file.len()), &keep.file));
        let bounds = face.global_bounding_box();
        let descriptor = object(
            &mut file,
            format!(
                "<< /Type /FontDescriptor /FontName /{} /Flags 4 /FontBBox [{} {} {} {}] /ItalicAngle 0 /Ascent {} /Descent {} /CapHeight {} /StemV 80 /FontFile2 {program} 0 R >>",
                keep.name,
                number(bounds.x_min as f64 * scale),
                number(bounds.y_min as f64 * scale),
                number(bounds.x_max as f64 * scale),
                number(bounds.y_max as f64 * scale),
                number(face.ascender() as f64 * scale),
                number(face.descender() as f64 * scale),
                number(face.capital_height().unwrap_or(face.ascender()) as f64 * scale),
            )
            .as_bytes(),
        );
        let mut widths = String::new();
        for glyph in entry.glyphs.keys() {
            write!(widths, "{} [{}] ", keep.place(*glyph), number(face.glyph_hor_advance(GlyphId(*glyph)).unwrap_or(0) as f64 * scale)).unwrap();
        }
        let descendant = object(
            &mut file,
            format!(
                "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /{} /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor {descriptor} 0 R /CIDToGIDMap /Identity /DW 0 /W [{}] >>",
                keep.name,
                widths.trim_end()
            )
            .as_bytes(),
        );
        // What each glyph says, for a reader to copy or search.
        let mut map = String::from("/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n/CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n");
        let pairs: Vec<(&u16, &char)> = entry.glyphs.iter().collect();
        for chunk in pairs.chunks(100) {
            writeln!(map, "{} beginbfchar", chunk.len()).unwrap();
            for (glyph, character) in chunk {
                write!(map, "<{:04X}> <", keep.place(**glyph)).unwrap();
                let mut units = [0u16; 2];
                for unit in character.encode_utf16(&mut units) {
                    write!(map, "{unit:04X}").unwrap();
                }
                map.push_str(">\n");
            }
            map.push_str("endbfchar\n");
        }
        map.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
        let unicode = object(&mut file, &stream("", map.as_bytes()));
        let id = object(
            &mut file,
            format!("<< /Type /Font /Subtype /Type0 /BaseFont /{} /Encoding /Identity-H /DescendantFonts [{descendant} 0 R] /ToUnicode {unicode} 0 R >>", keep.name).as_bytes(),
        );
        font_ids.insert(*font, id);
    }
    let mut resources = String::from("<< /Font <<");
    for (font, id) in &font_ids {
        write!(resources, " /F{} {id} 0 R", font.index()).unwrap();
    }
    resources.push_str(" >>");
    // The pictures: each its colours, and apart from them how much of it shows through.
    let mut picture_ids: Vec<(usize, usize)> = Vec::new();
    for (name, number_of) in &shown {
        let Some((wide, tall, colours, cover)) = picture(&pictures[name]) else { continue };
        let mask = object(&mut file, &stream(&format!("/Type /XObject /Subtype /Image /Width {wide} /Height {tall} /ColorSpace /DeviceGray /BitsPerComponent 8 "), &cover));
        let id = object(&mut file, &stream(&format!("/Type /XObject /Subtype /Image /Width {wide} /Height {tall} /ColorSpace /DeviceRGB /BitsPerComponent 8 /SMask {mask} 0 R "), &colours));
        picture_ids.push((*number_of, id));
    }
    if !picture_ids.is_empty() {
        resources.push_str(" /XObject <<");
        for (number_of, id) in &picture_ids {
            write!(resources, " /P{number_of} {id} 0 R").unwrap();
        }
        resources.push_str(" >>");
    }
    resources.push_str(" >>");
    let resources = object(&mut file, resources.as_bytes());

    let mut kids = Vec::new();
    for (content, here) in contents.iter().zip(&links) {
        let content = object(&mut file, &stream("", content.as_bytes()));
        let mut notes = Vec::new();
        for (x, y, width, height, to) in here {
            let (left, bottom, right, top) = (x * 0.75, (SHEET_TALL - y - height) * 0.75, (x + width) * 0.75, (SHEET_TALL - y) * 0.75);
            let address: String = to.chars().filter(|character| character.is_ascii() && !character.is_ascii_control()).flat_map(|character| if "()\\".contains(character) { vec!['\\', character] } else { vec![character] }).collect();
            notes.push(object(
                &mut file,
                format!("<< /Type /Annot /Subtype /Link /Rect [{} {} {} {}] /Border [0 0 0] /A << /S /URI /URI ({address}) >> >>", number(left), number(bottom), number(right), number(top)).as_bytes(),
            ));
        }
        let notes: String = notes.iter().map(|id| format!("{id} 0 R ")).collect();
        kids.push(object(
            &mut file,
            format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Resources {resources} 0 R /Contents {content} 0 R /Annots [{}] >>", number(SHEET_WIDE * 0.75), number(SHEET_TALL * 0.75), notes.trim_end()).as_bytes(),
        ));
    }
    let info = object(&mut file, format!("<< /Title {} /Producer (Infinity Notebook) >>", text(title)).as_bytes());

    let count = places.len();
    places[0] = file.len();
    file.extend_from_slice(b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n");
    places[1] = file.len();
    let kids_list: String = kids.iter().map(|id| format!("{id} 0 R ")).collect();
    file.extend_from_slice(format!("2 0 obj\n<< /Type /Pages /Count {} /Kids [{}] >>\nendobj\n", kids.len(), kids_list.trim_end()).as_bytes());

    let table = file.len();
    file.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", count + 1).as_bytes());
    for place in &places {
        file.extend_from_slice(format!("{place:010} 00000 n \n").as_bytes());
    }
    file.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R /Info {info} 0 R >>\nstartxref\n{table}\n%%EOF\n", count + 1).as_bytes());
    file
}


/// A PNG file as a PDF wants it: its size, its colours (three bytes a dot), and its cover (one).
fn picture(file: &[u8]) -> Option<(u32, u32, Vec<u8>, Vec<u8>)> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(file));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let mut dots = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut dots).ok()?;
    let dots = &dots[..info.buffer_size()];
    let count = (info.width * info.height) as usize;
    let (mut colours, mut cover) = (Vec::with_capacity(count * 3), Vec::with_capacity(count));
    match info.color_type {
        png::ColorType::Rgba => {
            for dot in dots.chunks_exact(4) {
                colours.extend_from_slice(&dot[..3]);
                cover.push(dot[3]);
            }
        }
        png::ColorType::Rgb => {
            colours.extend_from_slice(dots);
            cover.resize(count, 255);
        }
        png::ColorType::GrayscaleAlpha => {
            for dot in dots.chunks_exact(2) {
                colours.extend_from_slice(&[dot[0], dot[0], dot[0]]);
                cover.push(dot[1]);
            }
        }
        png::ColorType::Grayscale => {
            for dot in dots {
                colours.extend_from_slice(&[*dot, *dot, *dot]);
            }
            cover.resize(count, 255);
        }
        _ => return None,
    }
    Some((info.width, info.height, colours, cover))
}
