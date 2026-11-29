//! Diagrams: Mermaid's, read, laid out and drawn by merman, which is
//! Mermaid in Rust (the same layouts, ELK among them, and the same
//! hand-drawn look), and put on the page with the page's own marks.
//!
//! merman is told how wide writing is by the page's fonts, and how tall as
//! a browser has it, so that a diagram comes out as the page has always had
//! it; what it draws (an SVG) is read here and turned into marks.

use crate::draw::{Color, Item, Step, Theme};
use crate::font::{shaped, Font, Fonts};
use merman::svg::{DeterministicTextMeasurer, MeasurementProfileId, TextMeasurementPolicy, TextMeasurementProfile, TextMeasurementProfileIdentity, TextMeasurer, TextMetrics, TextStyle, WrapMode};
use merman::{MermaidEngine, OperationControl, RenderOutput, RenderRequest, Renderer, SourcePresentationConfig, SvgEnvironment, SvgRequest};
use std::sync::{Arc, OnceLock};

pub struct Drawing {
    pub items: Vec<Item>,
    pub width: f64,
    pub height: f64,
}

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
        if let Some((length, _)) = crate::emoji::at(&characters, index) {
            total += shaped(fonts(), &run).iter().map(|sign| sign.3).sum::<f64>() + crate::emoji::WIDE;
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

/// The diagram as merman draws it: an SVG.
pub fn svg(source: &str) -> Option<String> {
    let measurer = DeterministicTextMeasurer::default().with_width_callback(|text, style| wide(text) * style.font_size.max(1.0));
    let measurer: Arc<dyn TextMeasurer + Send + Sync> = Arc::new(Hand { inner: measurer });
    let identity = TextMeasurementProfileIdentity::new(MeasurementProfileId::new("notebook.hand").ok()?, "1:Handlee-Regular".to_string()).ok()?;
    let policy = TextMeasurementPolicy::uniform(TextMeasurementProfile::new(identity, measurer));
    let renderer = Renderer::new().with_presentation_engine(MermaidEngine::new().with_site_config(SourcePresentationConfig::from_value(config())));
    let request = SvgRequest { environment: SvgEnvironment::deterministic().with_text_measurement_policy(policy), ..Default::default() };
    match renderer.render(RenderRequest::svg(source, OperationControl::new(), request)).ok()? {
        RenderOutput::Svg(Some(svg)) => Some(svg.svg().to_string()),
        _ => None,
    }
}

/// A diagram's drawing, from its top left, or nothing if it cannot be drawn.
pub fn draw(source: &str, _fonts: &Fonts, theme: Theme) -> Option<Drawing> {
    let svg = svg(source)?;
    let mut options = usvg::Options::default();
    options.fontdb_mut().load_font_data(Font::Hand.data().to_vec());
    options.font_family = "Handlee".to_string();
    let tree = usvg::Tree::from_str(&svg, &options).ok()?;
    let mut items = Vec::new();
    group(tree.root(), theme, &mut items);
    Some(Drawing { items, width: tree.size().width() as f64, height: tree.size().height() as f64 })
}

/// The page's colour that a colour of the drawing stands for.
fn colour(color: usvg::Color, theme: Theme) -> Color {
    match (color.red, color.green, color.blue) {
        (1, 2, 3) => theme.ink,
        (4, 5, 6) => theme.faded,
        (7, 8, 9) => theme.rule,
        (10, 11, 12) => theme.accent,
        (250, 251, 252) => theme.paper,
        (red, green, blue) => Color(red, green, blue),
    }
}

fn paint(paint: &usvg::Paint, theme: Theme) -> Option<Color> {
    match paint {
        usvg::Paint::Color(color) => Some(colour(*color, theme)),
        _ => None,
    }
}

fn group(group: &usvg::Group, theme: Theme, items: &mut Vec<Item>) {
    for node in group.children() {
        match node {
            usvg::Node::Group(inner) => self::group(inner, theme, items),
            usvg::Node::Path(path) if path.is_visible() => {
                let to = path.abs_transform();
                let at = |x: f32, y: f32| ((to.sx * x + to.kx * y + to.tx) as f64, (to.ky * x + to.sy * y + to.ty) as f64);
                let mut steps = Vec::new();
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
                        if let Some(color) = paint(fill.paint(), theme) {
                            items.push(Item::Shape { steps: steps.clone(), clip: None, color });
                        }
                    }
                }
                if let Some(stroke) = path.stroke() {
                    if stroke.opacity().get() > 0.02 {
                        if let Some(color) = paint(stroke.paint(), theme) {
                            items.push(Item::Stroke { steps, width: stroke.width().get() as f64 * scale, color, dashed: stroke.dasharray().is_some() });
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
                    let color = span.fill().and_then(|fill| paint(fill.paint(), theme)).unwrap_or(theme.ink);
                    let x = chunk.x().map_or(cursor, |x| x as f64) + text.dx().get(index).copied().unwrap_or(0.0) as f64;
                    let y = chunk.y().map_or(line, |y| y as f64) + text.dy().get(index).copied().unwrap_or(0.0) as f64;
                    let (written, wide) = words(chunk.text(), size, color, span.font().weight() >= 600);
                    let start = match chunk.anchor() {
                        usvg::TextAnchor::Start => x,
                        usvg::TextAnchor::Middle => x - wide / 2.0,
                        usvg::TextAnchor::End => x - wide,
                    };
                    let (left, foot) = ((to.sx as f64 * start + to.kx as f64 * y + to.tx as f64), (to.ky as f64 * start + to.sy as f64 * y + to.ty as f64));
                    items.extend(Drawing { items: written, width: 0.0, height: 0.0 }.placed(scale, left, foot));
                    cursor = start + wide;
                    line = y;
                    index += chunk.text().chars().count();
                }
            }
            _ => {}
        }
    }
}

/// A line of words, written from (0, 0): its marks, and how wide it is.
fn words(text: &str, size: f64, color: Color, bold: bool) -> (Vec<Item>, f64) {
    let characters: Vec<char> = text.chars().collect();
    let mut items = Vec::new();
    let mut at = 0.0;
    let mut run = String::new();
    let write = |run: &mut String, at: &mut f64, items: &mut Vec<Item>| {
        // Runs of one font; and a new run after a glyph the font moves closer to the next
        // (a run is written with each glyph's own width).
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
            items.push(Item::Glyphs { x: *at, y: 0.0, font, size, color, bold, slant: false, pitch: None, glyphs: signs[from..to].iter().map(|sign| sign.2).collect(), text: signs[from..to].iter().map(|sign| sign.0).collect(), width: wide });
            *at += wide;
            from = to;
        }
        run.clear();
    };
    let mut index = 0;
    while index < characters.len() {
        if let Some((length, name)) = crate::emoji::at(&characters, index) {
            write(&mut run, &mut at, &mut items);
            items.push(Item::Picture { x: at, y: -crate::emoji::ABOVE * size, width: crate::emoji::WIDE * size, height: crate::emoji::TALL * size, name });
            at += crate::emoji::WIDE * size;
            index += length;
            continue;
        }
        run.push(characters[index]);
        index += 1;
    }
    write(&mut run, &mut at, &mut items);
    (items, at)
}

impl Drawing {
    /// The drawing made `scale` times as large, and moved.
    pub fn placed(self, scale: f64, by_x: f64, by_y: f64) -> Vec<Item> {
        let at = |x: f64, y: f64| (x * scale + by_x, y * scale + by_y);
        let step = |step: Step| match step {
            Step::Move(x, y) => { let (x, y) = at(x, y); Step::Move(x, y) }
            Step::Line(x, y) => { let (x, y) = at(x, y); Step::Line(x, y) }
            Step::Curve(x1, y1, x2, y2, x, y) => { let ((x1, y1), (x2, y2), (x, y)) = (at(x1, y1), at(x2, y2), at(x, y)); Step::Curve(x1, y1, x2, y2, x, y) }
            Step::Close => Step::Close,
        };
        self.items
            .into_iter()
            .map(|item| match item {
                Item::Glyphs { x, y, font, size, color, bold, slant, pitch, glyphs, text, width } => { let (x, y) = at(x, y); Item::Glyphs { x, y, font, size: size * scale, color, bold, slant, pitch, glyphs, text, width: width * scale } }
                Item::Line { x1, y1, x2, y2, width, color } => { let ((x1, y1), (x2, y2)) = (at(x1, y1), at(x2, y2)); Item::Line { x1, y1, x2, y2, width: width * scale, color } }
                Item::Fill { x, y, width, height, color } => { let (x, y) = at(x, y); Item::Fill { x, y, width: width * scale, height: height * scale, color } }
                Item::Shape { steps, clip, color } => Item::Shape { steps: steps.into_iter().map(step).collect(), clip, color },
                Item::Stroke { steps, width, color, dashed } => Item::Stroke { steps: steps.into_iter().map(step).collect(), width: width * scale, color, dashed },
                Item::Link { x, y, width, height, to } => { let (x, y) = at(x, y); Item::Link { x, y, width: width * scale, height: height * scale, to } }
                Item::Picture { x, y, width, height, name } => { let (x, y) = at(x, y); Item::Picture { x, y, width: width * scale, height: height * scale, name } }
            })
            .collect()
    }
}
