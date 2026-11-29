//! The hands a page is written in: the font files themselves (www/type),
//! read here for what each character is and how wide.

use ttf_parser::{Face, GlyphId};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Font {
    Hand,
    Mono,
    MonoBold,
    Relief,
    ReliefBold,
    /// one of the fonts math is set in (those of KaTeX: which of katex_native::FONTS)
    Math(u8),
}

impl Font {
    const OWN: [Font; 5] = [Font::Hand, Font::Mono, Font::MonoBold, Font::Relief, Font::ReliefBold];

    pub fn all() -> Vec<Font> {
        let mut all = Font::OWN.to_vec();
        all.extend((0..katex_native::FONTS.len()).map(|index| Font::Math(index as u8)));
        all
    }

    pub fn data(self) -> &'static [u8] {
        match self {
            Font::Hand => include_bytes!("../../www/type/Handlee-Regular.ttf"),
            Font::Mono => include_bytes!("../../www/type/ComicMono.ttf"),
            Font::MonoBold => include_bytes!("../../www/type/ComicMono-Bold.ttf"),
            Font::Relief => include_bytes!("../../www/type/ComicRelief-Regular.ttf"),
            Font::ReliefBold => include_bytes!("../../www/type/ComicRelief-Bold.ttf"),
            Font::Math(index) => katex_native::FONTS[index as usize].data,
        }
    }

    /// Its name in a PDF, and in the page's style sheet.
    pub fn name(self) -> String {
        match self {
            Font::Hand => "Handlee-Regular".to_string(),
            Font::Mono => "ComicMono".to_string(),
            Font::MonoBold => "ComicMono-Bold".to_string(),
            Font::Relief => "ComicRelief-Regular".to_string(),
            Font::ReliefBold => "ComicRelief-Bold".to_string(),
            Font::Math(index) => katex_native::FONTS[index as usize].postscript_name(),
        }
    }

    pub fn index(self) -> usize {
        match self {
            Font::Math(index) => Font::OWN.len() + index as usize,
            own => Font::OWN.iter().position(|font| *font == own).unwrap(),
        }
    }

    /// The font of math that a mark of a formula asks for.
    pub fn of_math(font: katex_native::Font) -> Font {
        let fonts = katex_native::FONTS;
        let found = fonts.iter().position(|file| file.font == font).or_else(|| fonts.iter().position(|file| file.font.family == font.family)).unwrap_or(0);
        Font::Math(found as u8)
    }
}

/// Writing: the hand, with what it lacks (Greek, arrows, signs) from the next.
pub const WRITING: [Font; 2] = [Font::Hand, Font::Relief];
pub const CODE: [Font; 2] = [Font::Mono, Font::Relief];
pub const CODE_BOLD: [Font; 2] = [Font::MonoBold, Font::ReliefBold];

pub struct Fonts {
    faces: Vec<Face<'static>>,
}

impl Fonts {
    pub fn new() -> Fonts {
        Fonts { faces: Font::all().iter().map(|font| Face::parse(font.data(), 0).expect("a font of the notebook")).collect() }
    }

    pub fn face(&self, font: Font) -> &Face<'static> {
        &self.faces[font.index()]
    }

    /// The first of the fonts that has the character, and which of its glyphs it is.
    pub fn pick(&self, fonts: &[Font], character: char) -> (Font, u16) {
        for font in fonts {
            if let Some(glyph) = self.face(*font).glyph_index(character) {
                return (*font, glyph.0);
            }
        }
        (fonts[0], 0)
    }

    /// How far a glyph moves the pen, for writing of size 1.
    pub fn advance(&self, font: Font, glyph: u16) -> f64 {
        let face = self.face(font);
        face.glyph_hor_advance(GlyphId(glyph)).unwrap_or(0) as f64 / face.units_per_em() as f64
    }
}

/// Writing in the hand, shaped as a browser shapes it: each character's
/// font and glyph, and how far the pen moves after it for a size of 1 (two
/// letters that belong closer together are: the font says which).
pub fn shaped(fonts: &Fonts, text: &str) -> Vec<(char, Font, u16, f64)> {
    let hand = rustybuzz::Face::from_slice(Font::Hand.data(), 0).expect("the hand");
    let mut out = Vec::new();
    let mut run = String::new();
    let flush = |run: &mut String, out: &mut Vec<(char, Font, u16, f64)>| {
        if run.is_empty() {
            return;
        }
        let mut buffer = rustybuzz::UnicodeBuffer::new();
        buffer.push_str(run);
        // (no joined letters: one glyph for each character, as the page has it everywhere)
        let features = [rustybuzz::Feature::new(rustybuzz::ttf_parser::Tag::from_bytes(b"liga"), 0, ..)];
        let glyphs = rustybuzz::shape(&hand, &features, buffer);
        let characters: Vec<char> = run.chars().collect();
        if glyphs.glyph_infos().len() == characters.len() {
            for ((info, place), character) in glyphs.glyph_infos().iter().zip(glyphs.glyph_positions()).zip(&characters) {
                out.push((*character, Font::Hand, info.glyph_id as u16, place.x_advance as f64 / hand.units_per_em() as f64));
            }
        } else {
            for character in characters {
                let (font, glyph) = fonts.pick(&[Font::Hand], character);
                out.push((character, font, glyph, fonts.advance(font, glyph)));
            }
        }
        run.clear();
    };
    for character in text.chars() {
        if fonts.face(Font::Hand).glyph_index(character).is_some() {
            run.push(character);
        } else {
            flush(&mut run, &mut out);
            let (font, glyph) = fonts.pick(&[Font::Relief], character);
            out.push((character, font, glyph, if glyph == 0 { 0.5 } else { fonts.advance(font, glyph) }));
        }
    }
    flush(&mut run, &mut out);
    out
}
