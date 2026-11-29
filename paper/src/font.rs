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
    /// one of the fonts math is set in (those of KaTeX: which of MATH below)
    Math(u8),
}

impl Font {
    const OWN: [Font; 5] = [Font::Hand, Font::Mono, Font::MonoBold, Font::Relief, Font::ReliefBold];

    pub fn all() -> Vec<Font> {
        let mut all = Font::OWN.to_vec();
        all.extend((0..MATH.len()).map(|index| Font::Math(index as u8)));
        all
    }

    pub fn data(self) -> &'static [u8] {
        match self {
            Font::Hand => include_bytes!("../../www/type/Handlee-Regular.ttf"),
            Font::Mono => include_bytes!("../../www/type/ComicMono.ttf"),
            Font::MonoBold => include_bytes!("../../www/type/ComicMono-Bold.ttf"),
            Font::Relief => include_bytes!("../../www/type/ComicRelief-Regular.ttf"),
            Font::ReliefBold => include_bytes!("../../www/type/ComicRelief-Bold.ttf"),
            Font::Math(index) => MATH[index as usize].1,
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
            Font::Math(index) => MATH[index as usize].0.to_string(),
        }
    }

    pub fn index(self) -> usize {
        match self {
            Font::Math(index) => Font::OWN.len() + index as usize,
            own => Font::OWN.iter().position(|font| *font == own).unwrap(),
        }
    }

    /// The font of that name (as `name` gives it), if the page has it.
    pub fn named(name: &str) -> Option<Font> {
        Font::all().into_iter().find(|font| font.name() == name)
    }
}

/// The fonts math is set in: KaTeX's, as files (www/type), by the names they have inside.
const MATH: [(&str, &[u8]); 20] = [
    ("KaTeX_AMS-Regular", include_bytes!("../../www/type/KaTeX_AMS-Regular.ttf")),
    ("KaTeX_Caligraphic-Bold", include_bytes!("../../www/type/KaTeX_Caligraphic-Bold.ttf")),
    ("KaTeX_Caligraphic-Regular", include_bytes!("../../www/type/KaTeX_Caligraphic-Regular.ttf")),
    ("KaTeX_Fraktur-Bold", include_bytes!("../../www/type/KaTeX_Fraktur-Bold.ttf")),
    ("KaTeX_Fraktur-Regular", include_bytes!("../../www/type/KaTeX_Fraktur-Regular.ttf")),
    ("KaTeX_Main-Bold", include_bytes!("../../www/type/KaTeX_Main-Bold.ttf")),
    ("KaTeX_Main-BoldItalic", include_bytes!("../../www/type/KaTeX_Main-BoldItalic.ttf")),
    ("KaTeX_Main-Italic", include_bytes!("../../www/type/KaTeX_Main-Italic.ttf")),
    ("KaTeX_Main-Regular", include_bytes!("../../www/type/KaTeX_Main-Regular.ttf")),
    ("KaTeX_Math-BoldItalic", include_bytes!("../../www/type/KaTeX_Math-BoldItalic.ttf")),
    ("KaTeX_Math-Italic", include_bytes!("../../www/type/KaTeX_Math-Italic.ttf")),
    ("KaTeX_SansSerif-Bold", include_bytes!("../../www/type/KaTeX_SansSerif-Bold.ttf")),
    ("KaTeX_SansSerif-Italic", include_bytes!("../../www/type/KaTeX_SansSerif-Italic.ttf")),
    ("KaTeX_SansSerif-Regular", include_bytes!("../../www/type/KaTeX_SansSerif-Regular.ttf")),
    ("KaTeX_Script-Regular", include_bytes!("../../www/type/KaTeX_Script-Regular.ttf")),
    ("KaTeX_Size1-Regular", include_bytes!("../../www/type/KaTeX_Size1-Regular.ttf")),
    ("KaTeX_Size2-Regular", include_bytes!("../../www/type/KaTeX_Size2-Regular.ttf")),
    ("KaTeX_Size3-Regular", include_bytes!("../../www/type/KaTeX_Size3-Regular.ttf")),
    ("KaTeX_Size4-Regular", include_bytes!("../../www/type/KaTeX_Size4-Regular.ttf")),
    ("KaTeX_Typewriter-Regular", include_bytes!("../../www/type/KaTeX_Typewriter-Regular.ttf")),
];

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

    /// How much closer (less than nothing) or further apart two glyphs that
    /// follow each other stand than their widths say, for writing of size 1:
    /// what the font says of the pair (its kerning), as a browser applies it.
    pub fn kern(&self, font: Font, left: u16, right: u16) -> f64 {
        use ttf_parser::gpos::{PairAdjustment, PositioningSubtable};
        let face = self.face(font);
        let Some(table) = face.tables().gpos else { return 0.0 };
        let (left, right) = (GlyphId(left), GlyphId(right));
        for feature in table.features.into_iter().filter(|feature| feature.tag == ttf_parser::Tag::from_bytes(b"kern")) {
            for index in feature.lookup_indices {
                let Some(lookup) = table.lookups.get(index) else { continue };
                for subtable in lookup.subtables.into_iter::<PositioningSubtable>() {
                    let PositioningSubtable::Pair(pair) = subtable else { continue };
                    let found = match pair {
                        PairAdjustment::Format1 { coverage, sets } => coverage.get(left).and_then(|place| sets.get(place)).and_then(|set| set.get(right)),
                        PairAdjustment::Format2 { coverage, classes, matrix } => coverage.get(left).and_then(|_| matrix.get((classes.0.get(left), classes.1.get(right)))),
                    };
                    if let Some((first, _)) = found {
                        return first.x_advance as f64 / face.units_per_em() as f64;
                    }
                }
            }
        }
        0.0
    }

    /// How far a glyph moves the pen, for writing of size 1.
    pub fn advance(&self, font: Font, glyph: u16) -> f64 {
        let face = self.face(font);
        face.glyph_hor_advance(GlyphId(glyph)).unwrap_or(0) as f64 / face.units_per_em() as f64
    }
}
