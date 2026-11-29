#![recursion_limit = "512"]
//! The notebook's diagrams: Mermaid's, read, laid out and drawn by merman,
//! which is Mermaid in Rust (the same layouts, ELK among them, and the same
//! hand-drawn look), and handed over as marks (paper/marks) for the paper
//! to put on a page. A module of its own: it is large, a page without a diagram never loads
//! it, and the paper can change without this being built again.
//!
//! merman is told how wide writing is by the page's fonts, and how tall as
//! a browser has it, so that a diagram comes out as the page has always
//! had it; what it draws (an SVG) is read here and turned into marks.

use infinity_paper::emoji;
use infinity_paper::font::{Font, Fonts};
use merman::svg::{DeterministicTextMeasurer, MeasurementProfileId, TextMeasurementPolicy, TextMeasurementProfile, TextMeasurementProfileIdentity, TextMeasurer, TextMetrics, TextStyle, WrapMode};
use merman::{MermaidEngine, OperationControl, RenderOutput, RenderRequest, Renderer, SourcePresentationConfig, SvgEnvironment, SvgRequest};
use infinity_paper_marks::{encode, Drawing, Ink, Mark, Step};
use std::sync::{Arc, OnceLock};
use wasm_bindgen::prelude::*;

// A diagram is drawn in these colours, which stand for the page's own.
const INK: &str = "#010203";
const FADED: &str = "#040506";
const RULE: &str = "#070809";
const ACCENT: &str = "#0a0b0c";
const PAPER: &str = "#fafbfc";

fn fonts() -> &'static Fonts {
    static FONTS: OnceLock<Fonts> = OnceLock::new();
    FONTS.get_or_init(Fonts::new)
}

/// How wide some writing is, for a size of 1 (an emoji as wide as its picture).
fn wide(text: &str) -> f64 {
    let characters: Vec<char> = text.chars().filter(|character| *character != '\u{ad}').collect();
    let mut total = 0.0;
    let mut run = String::new();
    let mut index = 0;
    while index < characters.len() {
        if let Some((length, _)) = emoji::at(&characters, index) {
            total += shaped(fonts(), &run).iter().map(|sign| sign.3).sum::<f64>() + emoji::WIDE;
            run.clear();
            index += length;
            continue;
        }
        run.push(characters[index]);
        index += 1;
    }
    total + shaped(fonts(), &run).iter().map(|sign| sign.3).sum::<f64>()
}

/// Text as a browser measures it in the page's hand: widths from the font,
/// heights as Chrome gives them for Handlee (a line is the font's rise and
/// fall, each rounded up to a whole pixel; every further line 1.1 em more).
struct Hand {
    inner: Arc<dyn TextMeasurer + Send + Sync>,
}

impl Hand {
    fn first(size: f64) -> f64 {
        (0.934 * size).ceil() + (0.401 * size).ceil()
    }
    fn fixed(mut metrics: TextMetrics, style: &TextStyle) -> TextMetrics {
        metrics.height = if metrics.line_count == 0 { 0.0 } else { Hand::first(style.font_size) + (metrics.line_count as f64 - 1.0) * 1.1 * style.font_size };
        metrics
    }
}

impl TextMeasurer for Hand {
    fn measure_html_line_width_px(&self, text: &str, style: &TextStyle) -> f64 { self.inner.measure_html_line_width_px(text, style) }
    fn measure_html_line_height_px(&self, text: &str, style: &TextStyle) -> f64 { self.inner.measure_html_line_height_px(text, style) }
    fn measure(&self, text: &str, style: &TextStyle) -> TextMetrics { Hand::fixed(self.inner.measure(text, style), style) }
    fn measure_svg_text_computed_length_px(&self, text: &str, style: &TextStyle) -> f64 { self.inner.measure_svg_text_computed_length_px(text, style) }
    fn measure_svg_text_bbox_x(&self, text: &str, style: &TextStyle) -> (f64, f64) { self.inner.measure_svg_text_bbox_x(text, style) }
    fn measure_svg_text_bbox_x_with_ascii_overhang(&self, text: &str, style: &TextStyle) -> (f64, f64) { self.inner.measure_svg_text_bbox_x_with_ascii_overhang(text, style) }
    fn measure_svg_title_bbox_x(&self, text: &str, style: &TextStyle) -> (f64, f64) { self.inner.measure_svg_title_bbox_x(text, style) }
    fn measure_svg_simple_text_bbox_width_px(&self, text: &str, style: &TextStyle) -> f64 { self.inner.measure_svg_simple_text_bbox_width_px(text, style) }
    fn measure_svg_raw_text_bbox_width_px(&self, text: &str, style: &TextStyle) -> f64 { self.inner.measure_svg_raw_text_bbox_width_px(text, style) }
    fn measure_svg_preserved_raw_text_bbox_width_px(&self, text: &str, style: &TextStyle) -> f64 { self.inner.measure_svg_preserved_raw_text_bbox_width_px(text, style) }
    fn measure_svg_raw_text_bbox_height_px(&self, _text: &str, style: &TextStyle) -> f64 { Hand::first(style.font_size) }
    fn measure_svg_text_bounding_client_rect_width_px(&self, text: &str, style: &TextStyle) -> f64 { self.inner.measure_svg_text_bounding_client_rect_width_px(text, style) }
    fn measure_svg_tspan_text_bbox_width_px(&self, text: &str, style: &TextStyle) -> f64 { self.inner.measure_svg_tspan_text_bbox_width_px(text, style) }
    fn measure_svg_preserved_tspan_text_bbox_width_px(&self, text: &str, style: &TextStyle) -> f64 { self.inner.measure_svg_preserved_tspan_text_bbox_width_px(text, style) }
    fn measure_svg_tspan_text_bbox_height_px(&self, _text: &str, style: &TextStyle) -> f64 { Hand::first(style.font_size) }
    fn measure_svg_simple_text_bbox_width_for_wrap_px(&self, text: &str, style: &TextStyle) -> f64 { self.inner.measure_svg_simple_text_bbox_width_for_wrap_px(text, style) }
    fn measure_mermaid_calculate_text_dimensions(&self, text: &str, style: &TextStyle) -> TextMetrics { Hand::fixed(self.inner.measure_mermaid_calculate_text_dimensions(text, style), style) }
    fn measure_canvas_text_width_px(&self, text: &str, style: &TextStyle) -> f64 { self.inner.measure_canvas_text_width_px(text, style) }
    fn measure_svg_simple_text_bbox_height_px(&self, _text: &str, style: &TextStyle) -> f64 { Hand::first(style.font_size) }
    fn measure_wrapped(&self, text: &str, style: &TextStyle, max_width: Option<f64>, wrap_mode: WrapMode) -> TextMetrics { Hand::fixed(self.inner.measure_wrapped(text, style, max_width, wrap_mode), style) }
    fn measure_wrapped_with_raw_width(&self, text: &str, style: &TextStyle, max_width: Option<f64>, wrap_mode: WrapMode) -> (TextMetrics, Option<f64>) {
        let (metrics, raw) = self.inner.measure_wrapped_with_raw_width(text, style, max_width, wrap_mode);
        (Hand::fixed(metrics, style), raw)
    }
}

/// How the notebook has Mermaid draw: by hand, in the page's hand and ink.
fn config() -> serde_json::Value {
    let family = "Handlee, 'Comic Sans MS', cursive";
    let natural = serde_json::json!({ "useMaxWidth": false });
    serde_json::json!({
        "look": "handDrawn", "handDrawnSeed": 7, "theme": "base", "fontFamily": family, "fontSize": 19, "htmlLabels": false,
        "flowchart": { "useMaxWidth": false, "htmlLabels": false },
        "sequence": { "useMaxWidth": false, "actorFontFamily": family, "noteFontFamily": family, "messageFontFamily": family, "actorFontSize": 19, "noteFontSize": 19, "messageFontSize": 19 },
        "gantt": natural, "journey": natural, "class": natural, "state": natural, "er": natural, "pie": natural, "gitGraph": natural, "mindmap": natural,
        "timeline": natural, "quadrantChart": natural, "xyChart": natural, "requirement": natural, "c4": natural, "sankey": natural, "block": natural, "kanban": natural,
        "themeVariables": {
            "fontFamily": family, "fontSize": "19px", "background": PAPER,
            "primaryColor": PAPER, "primaryTextColor": INK, "primaryBorderColor": INK,
            "secondaryColor": RULE, "secondaryTextColor": INK, "secondaryBorderColor": FADED,
            "tertiaryColor": PAPER, "tertiaryTextColor": INK, "tertiaryBorderColor": FADED,
            "lineColor": INK, "textColor": INK, "titleColor": INK,
            "mainBkg": PAPER, "nodeBorder": INK, "nodeTextColor": INK,
            "clusterBkg": PAPER, "clusterBorder": FADED,
            "edgeLabelBackground": PAPER, "defaultLinkColor": INK,
            "noteBkgColor": RULE, "noteTextColor": INK, "noteBorderColor": FADED,
            "actorBkg": PAPER, "actorBorder": INK, "actorTextColor": INK, "actorLineColor": FADED,
            "signalColor": INK, "signalTextColor": INK,
            "labelBoxBkgColor": PAPER, "labelBoxBorderColor": INK, "labelTextColor": INK, "loopTextColor": INK,
            "activationBkgColor": RULE, "activationBorderColor": INK, "sequenceNumberColor": PAPER,
            "classText": INK, "labelColor": INK, "altBackground": RULE, "errorBkgColor": RULE, "errorTextColor": ACCENT,
            "pie1": "#1c4a6e", "pie2": "#2f5a22", "pie3": "#6b430f", "pie4": ACCENT, "pie5": FADED, "pie6": RULE, "pie7": PAPER,
            "pie8": "#1c4a6e", "pie9": "#2f5a22", "pie10": "#6b430f", "pie11": ACCENT, "pie12": FADED,
            "pieStrokeColor": INK, "pieOuterStrokeColor": INK, "pieStrokeWidth": "1.5px", "pieOpacity": "0.55",
            "pieTitleTextColor": INK, "pieSectionTextColor": INK, "pieLegendTextColor": INK
        }
    })
}

/// The diagram as merman draws it: an SVG. Or why it cannot be drawn.
pub fn svg(source: &str) -> Result<String, String> {
    let measurer = DeterministicTextMeasurer::default().with_width_callback(|text, style| wide(text) * style.font_size.max(1.0));
    let measurer: Arc<dyn TextMeasurer + Send + Sync> = Arc::new(Hand { inner: measurer });
    let identity = MeasurementProfileId::new("notebook.hand").and_then(|id| TextMeasurementProfileIdentity::new(id, "1:Handlee-Regular".to_string())).map_err(|problem| format!("{problem}"))?;
    let policy = TextMeasurementPolicy::uniform(TextMeasurementProfile::new(identity, measurer));
    let renderer = Renderer::new().with_presentation_engine(MermaidEngine::new().with_site_config(SourcePresentationConfig::from_value(config())));
    let request = SvgRequest { environment: SvgEnvironment::deterministic().with_text_measurement_policy(policy), ..Default::default() };
    match renderer.render(RenderRequest::svg(source, OperationControl::new(), request)) {
        Ok(RenderOutput::Svg(Some(svg))) => Ok(svg.svg().to_string()),
        Ok(_) => Err("this is not a diagram Mermaid knows".to_string()),
        Err(problem) => Err(format!("{problem}")),
    }
}

/// The diagram `source` (Mermaid): its marks, from its top left. Or why it cannot be drawn.
pub fn draw(source: &str) -> Result<Drawing, String> {
    let svg = svg(source)?;
    let mut options = usvg::Options::default();
    options.fontdb_mut().load_font_data(Font::Hand.data().to_vec());
    options.font_family = "Handlee".to_string();
    let tree = usvg::Tree::from_str(&svg, &options).map_err(|problem| format!("what was drawn cannot be read: {problem}"))?;
    let mut marks = Vec::new();
    group(tree.root(), &mut marks);
    Ok(Drawing { width: tree.size().width() as f64, height: tree.size().height() as f64, depth: 0.0, marks })
}

/// The same, for the page's script: the marks as bytes (for the paper's
/// `give_diagram`), or an error that says why the diagram cannot be drawn.
#[wasm_bindgen]
pub fn diagram(source: &str) -> Result<Vec<u8>, JsError> {
    draw(source).map(|drawing| encode(&drawing)).map_err(|problem| JsError::new(&problem))
}

/// (hundredths of a pixel: finer than can be seen, and marks that are smaller written out)
fn n(value: f64) -> f64 {
    let rounded = (value * 100.0).round() / 100.0;
    if rounded == 0.0 { 0.0 } else { rounded }
}

/// The page's colour that a colour of the drawing stands for, or the colour itself.
fn colour(color: usvg::Color) -> Ink {
    match (color.red, color.green, color.blue) {
        (1, 2, 3) => Ink::Ink,
        (4, 5, 6) => Ink::Faded,
        (7, 8, 9) => Ink::Rule,
        (10, 11, 12) => Ink::Accent,
        (250, 251, 252) => Ink::Paper,
        (red, green, blue) => Ink::Rgb(red, green, blue),
    }
}

fn paint(paint: &usvg::Paint) -> Option<Ink> {
    match paint {
        usvg::Paint::Color(color) => Some(colour(*color)),
        _ => None,
    }
}

fn group(group: &usvg::Group, marks: &mut Vec<Mark>) {
    for node in group.children() {
        match node {
            usvg::Node::Group(inner) => self::group(inner, marks),
            usvg::Node::Path(path) if path.is_visible() => {
                let to = path.abs_transform();
                let at = |x: f32, y: f32| (n((to.sx * x + to.kx * y + to.tx) as f64), n((to.ky * x + to.sy * y + to.ty) as f64));
                let mut steps: Vec<Step> = Vec::new();
                let mut last = (0.0f32, 0.0f32);
                for segment in path.data().segments() {
                    use usvg::tiny_skia_path::PathSegment;
                    match segment {
                        PathSegment::MoveTo(point) => {
                            let (x, y) = at(point.x, point.y);
                            steps.push(Step::Move(x, y));
                            last = (point.x, point.y);
                        }
                        PathSegment::LineTo(point) => {
                            let (x, y) = at(point.x, point.y);
                            steps.push(Step::Line(x, y));
                            last = (point.x, point.y);
                        }
                        PathSegment::QuadTo(control, point) => {
                            // (a curve with one handle, as one with two)
                            let first = (last.0 + 2.0 / 3.0 * (control.x - last.0), last.1 + 2.0 / 3.0 * (control.y - last.1));
                            let second = (point.x + 2.0 / 3.0 * (control.x - point.x), point.y + 2.0 / 3.0 * (control.y - point.y));
                            let ((x1, y1), (x2, y2), (x, y)) = (at(first.0, first.1), at(second.0, second.1), at(point.x, point.y));
                            steps.push(Step::Curve(x1, y1, x2, y2, x, y));
                            last = (point.x, point.y);
                        }
                        PathSegment::CubicTo(first, second, point) => {
                            let ((x1, y1), (x2, y2), (x, y)) = (at(first.x, first.y), at(second.x, second.y), at(point.x, point.y));
                            steps.push(Step::Curve(x1, y1, x2, y2, x, y));
                            last = (point.x, point.y);
                        }
                        PathSegment::Close => steps.push(Step::Close),
                    }
                }
                let scale = ((to.sx * to.sy - to.kx * to.ky).abs() as f64).sqrt();
                if let Some(fill) = path.fill() {
                    if fill.opacity().get() > 0.02 {
                        if let Some(ink) = paint(fill.paint()) {
                            marks.push(Mark::Shape { steps: steps.clone(), clip: None, ink });
                        }
                    }
                }
                if let Some(stroke) = path.stroke() {
                    if stroke.opacity().get() > 0.02 {
                        if let Some(ink) = paint(stroke.paint()) {
                            marks.push(Mark::Stroke { steps, width: n(stroke.width().get() as f64 * scale), ink, dashed: stroke.dasharray().is_some() });
                        }
                    }
                }
            }
            usvg::Node::Text(text) => {
                let to = text.abs_transform();
                let scale = ((to.sx * to.sy - to.kx * to.ky).abs() as f64).sqrt();
                let (mut index, mut cursor, mut line) = (0usize, 0.0f64, 0.0f64);
                for chunk in text.chunks() {
                    let Some(span) = chunk.spans().first() else { continue };
                    let size = span.font_size().get() as f64;
                    let ink = span.fill().and_then(|fill| paint(fill.paint())).unwrap_or(Ink::Ink);
                    let x = chunk.x().map_or(cursor, |x| x as f64) + text.dx().get(index).copied().unwrap_or(0.0) as f64;
                    let y = chunk.y().map_or(line, |y| y as f64) + text.dy().get(index).copied().unwrap_or(0.0) as f64;
                    let wide = wide(chunk.text()) * size;
                    let start = match chunk.anchor() {
                        usvg::TextAnchor::Start => x,
                        usvg::TextAnchor::Middle => x - wide / 2.0,
                        usvg::TextAnchor::End => x - wide,
                    };
                    let (left, foot) = ((to.sx as f64 * start + to.kx as f64 * y + to.tx as f64), (to.ky as f64 * start + to.sy as f64 * y + to.ty as f64));
                    words(chunk.text(), left, foot, size * scale, ink, span.font().weight() >= 600, marks);
                    cursor = start + wide;
                    line = y;
                    index += chunk.text().chars().count();
                }
            }
            _ => {}
        }
    }
}

/// A line of words, from (x, y): runs of one font, a new run after a glyph
/// the font moves closer to the next (a run is written with each glyph's
/// own width), and an emoji as its picture.
fn words(text: &str, x: f64, y: f64, size: f64, ink: Ink, bold: bool, marks: &mut Vec<Mark>) {
    let characters: Vec<char> = text.chars().collect();
    let mut at = x;
    let mut run = String::new();
    let write = |run: &mut String, at: &mut f64, marks: &mut Vec<Mark>| {
        let signs = shaped(fonts(), run);
        let mut from = 0;
        while from < signs.len() {
            let font = signs[from].1;
            let mut to = from;
            let mut wide = 0.0;
            while to < signs.len() && signs[to].1 == font {
                wide += signs[to].3 * size;
                to += 1;
                if (signs[to - 1].3 - fonts().advance(font, signs[to - 1].2)).abs() > 1e-9 {
                    break;
                }
            }
            marks.push(Mark::Writing { x: n(*at), y: n(y), font: font.name(), size: n(size), ink, bold, text: signs[from..to].iter().map(|sign| sign.0).collect() });
            *at += wide;
            from = to;
        }
        run.clear();
    };
    let mut index = 0;
    while index < characters.len() {
        if let Some((length, name)) = emoji::at(&characters, index) {
            write(&mut run, &mut at, marks);
            marks.push(Mark::Picture { x: n(at), y: n(y - emoji::ABOVE * size), width: n(emoji::WIDE * size), height: n(emoji::TALL * size), name });
            at += emoji::WIDE * size;
            index += length;
            continue;
        }
        run.push(characters[index]);
        index += 1;
    }
    write(&mut run, &mut at, marks);
}

/// Writing in the hand, shaped as a browser shapes it: each character's
/// font and glyph, and how far the pen moves after it for a size of 1 (two
/// letters that belong closer together are: the font says which).
pub fn shaped(fonts: &Fonts, text: &str) -> Vec<(char, Font, u16, f64)> {
    // (the hand, read once)
    static HAND: OnceLock<rustybuzz::Face<'static>> = OnceLock::new();
    let hand = HAND.get_or_init(|| rustybuzz::Face::from_slice(Font::Hand.data(), 0).expect("the hand"));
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
        let glyphs = rustybuzz::shape(hand, &features, buffer);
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

#[cfg(test)]
mod tests {
    use super::*;

    const FLOW: &str = "flowchart TD\n    A[Start] --> B{Is it?}\n    B -->|Yes| C([Done 🍕])\n";

    #[test]
    fn a_flowchart_is_drawn() {
        let drawing = draw(FLOW).expect("a flowchart");
        assert!(drawing.width > 0.0 && drawing.height > 0.0);
        // (a word may be several runs: a new one starts where the font moves two letters closer)
        let said: String = drawing.marks.iter().filter_map(|mark| if let Mark::Writing { text, .. } = mark { Some(text.as_str()) } else { None }).collect();
        assert!(said.contains("Start") && said.contains("Is it?") && said.contains("Done"), "{said}");
        assert!(drawing.marks.iter().any(|mark| matches!(mark, Mark::Picture { name, .. } if name == "1f355")));
        // (in the page's own inks, not in colours of its own)
        assert!(drawing.marks.iter().any(|mark| matches!(mark, Mark::Stroke { ink: Ink::Ink, .. })));
    }

    #[test]
    fn the_same_diagram_is_the_same_bytes() {
        assert_eq!(encode(&draw(FLOW).unwrap()), encode(&draw(FLOW).unwrap()));
    }

    #[test]
    fn what_cannot_be_drawn_says_why() {
        assert!(draw("this is no diagram").is_err());
    }
}
