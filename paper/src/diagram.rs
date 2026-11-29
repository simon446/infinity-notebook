//! Diagrams: Mermaid's, read and laid out by mermaid-core (vendor/), which
//! places a flowchart with a port of the library Mermaid itself uses, and
//! drawn here in the page's own ink and hand.

use crate::draw::{Color, Item, Step, Theme};
use crate::font::{Font, Fonts, WRITING};
use mermaid_core::ast::flowchart::{ArrowEnd, LineStyle, NodeShape};
use mermaid_core::font::FontProvider;
use mermaid_core::layout::flowchart::{layout_flowchart, PositionedGraph};
use mermaid_core::layout::text_measure::TextMeasurer;
use mermaid_core::parser::flowchart::parse_flowchart;

const TEXT: f64 = 19.0;
const PITCH: f64 = 24.0;

pub struct Drawing {
    pub items: Vec<Item>,
    pub width: f64,
    pub height: f64,
}

/// A diagram's drawing, from its top left, or nothing if it is of a kind (or written in a way) not drawn here.
pub fn draw(source: &str, fonts: &Fonts, theme: Theme) -> Option<Drawing> {
    let first = source.lines().map(str::trim).find(|line| !line.is_empty() && !line.starts_with("%%"))?;
    if !(first.starts_with("flowchart") || first.starts_with("graph")) {
        return None;
    }
    let ast = parse_flowchart(source).ok()?;
    let provider = FontProvider::from_bytes(Font::Hand.data().to_vec()).ok()?;
    let measurer = TextMeasurer::new(provider.font_ref().ok()?, TEXT as f32);
    let graph = layout_flowchart(&ast, &measurer).ok()?;
    let mut graph = graph;
    // (a label is as wide as it was measured: broken where the layout broke it)
    for node in &mut graph.nodes {
        let label = node.label.trim().trim_matches('"').to_string();
        node.label = if label.contains('\n') || label.contains("<br") { label } else { measurer.wrap_text(&label, mermaid_core::layout::flowchart::types::MAX_NODE_TEXT_WIDTH) };
    }
    Some(flowchart(&graph, fonts, theme))
}

fn flowchart(graph: &PositionedGraph, fonts: &Fonts, theme: Theme) -> Drawing {
    let mut items = Vec::new();
    let ink = theme.ink;
    for group in &graph.subgraphs {
        items.push(outline(&rounded(group.x, group.y, group.width, group.height, 4.0), 1.0, theme.faded));
        if let Some(label) = &group.label {
            items.extend(words(fonts, label, group.x + group.width / 2.0, group.y + 14.0, theme.faded, None));
        }
    }
    for edge in &graph.edges {
        if edge.line_style == LineStyle::Invisible || edge.points.len() < 2 {
            continue;
        }
        let width = if edge.line_style == LineStyle::Thick { 3.0 } else { 1.5 };
        items.push(Item::Stroke { steps: basis(&edge.points), width, color: ink, dashed: edge.line_style == LineStyle::Dotted });
        let last = edge.points.len() - 1;
        if edge.arrow_end == ArrowEnd::Arrow {
            items.push(head(edge.points[last - 1], edge.points[last], ink));
        }
        if edge.arrow_start == ArrowEnd::Arrow {
            items.push(head(edge.points[1], edge.points[0], ink));
        }
    }
    for node in &graph.nodes {
        let (left, top, wide, tall) = (node.x - node.width / 2.0, node.y - node.height / 2.0, node.width, node.height);
        let shape = match node.shape {
            NodeShape::Diamond => vec![Step::Move(node.x, top), Step::Line(left + wide, node.y), Step::Line(node.x, top + tall), Step::Line(left, node.y), Step::Close],
            NodeShape::Stadium => rounded(left, top, wide, tall, tall / 2.0),
            NodeShape::RoundedRectangle => rounded(left, top, wide, tall, 6.0),
            NodeShape::Circle | NodeShape::DoubleCircle => rounded(left, top, wide, tall, wide.min(tall) / 2.0),
            NodeShape::Hexagon => {
                let cut = tall / 4.0;
                vec![Step::Move(left + cut, top), Step::Line(left + wide - cut, top), Step::Line(left + wide, node.y), Step::Line(left + wide - cut, top + tall), Step::Line(left + cut, top + tall), Step::Line(left, node.y), Step::Close]
            }
            _ => vec![Step::Move(left, top), Step::Line(left + wide, top), Step::Line(left + wide, top + tall), Step::Line(left, top + tall), Step::Close],
        };
        // (a shape hides the rules of the paper, and whatever line passes behind it)
        items.push(Item::Shape { steps: shape.clone(), clip: None, color: theme.paper });
        items.push(outline(&shape, 1.5, ink));
        items.extend(words(fonts, &node.label, node.x, node.y, ink, None));
    }
    for edge in &graph.edges {
        if let (Some(label), Some(x), Some(y)) = (&edge.label, edge.label_x, edge.label_y) {
            items.extend(words(fonts, label, x, y, ink, Some(theme.paper)));
        }
    }
    Drawing { items, width: graph.width, height: graph.height }
}

fn outline(steps: &[Step], width: f64, color: Color) -> Item {
    Item::Stroke { steps: steps.to_vec(), width, color, dashed: false }
}

/// A box with its corners rounded (all the way: a pill, or a circle).
fn rounded(x: f64, y: f64, wide: f64, tall: f64, radius: f64) -> Vec<Step> {
    let r = radius.min(wide / 2.0).min(tall / 2.0);
    let k = r * 0.5523; // how far a quarter circle's handles reach
    let (right, bottom) = (x + wide, y + tall);
    vec![
        Step::Move(x + r, y),
        Step::Line(right - r, y),
        Step::Curve(right - r + k, y, right, y + r - k, right, y + r),
        Step::Line(right, bottom - r),
        Step::Curve(right, bottom - r + k, right - r + k, bottom, right - r, bottom),
        Step::Line(x + r, bottom),
        Step::Curve(x + r - k, bottom, x, bottom - r + k, x, bottom - r),
        Step::Line(x, y + r),
        Step::Curve(x, y + r - k, x + r - k, y, x + r, y),
        Step::Close,
    ]
}

/// A smooth line by the points (the "basis" curve Mermaid draws edges with).
fn basis(points: &[(f64, f64)]) -> Vec<Step> {
    let mut steps = vec![Step::Move(points[0].0, points[0].1)];
    if points.len() < 3 {
        steps.extend(points[1..].iter().map(|point| Step::Line(point.0, point.1)));
        return steps;
    }
    let curve = |a: (f64, f64), b: (f64, f64), c: (f64, f64)| {
        Step::Curve((2.0 * a.0 + b.0) / 3.0, (2.0 * a.1 + b.1) / 3.0, (a.0 + 2.0 * b.0) / 3.0, (a.1 + 2.0 * b.1) / 3.0, (a.0 + 4.0 * b.0 + c.0) / 6.0, (a.1 + 4.0 * b.1 + c.1) / 6.0)
    };
    steps.push(Step::Line((5.0 * points[0].0 + points[1].0) / 6.0, (5.0 * points[0].1 + points[1].1) / 6.0));
    for index in 2..points.len() {
        steps.push(curve(points[index - 2], points[index - 1], points[index]));
    }
    let last = points.len() - 1;
    steps.push(curve(points[last - 1], points[last], points[last]));
    steps.push(Step::Line(points[last].0, points[last].1));
    steps
}

/// The head of an arrow that comes from `from` and ends at `tip`.
fn head(from: (f64, f64), tip: (f64, f64), color: Color) -> Item {
    let (dx, dy) = (tip.0 - from.0, tip.1 - from.1);
    let long = (dx * dx + dy * dy).sqrt().max(0.001);
    let (ux, uy) = (dx / long, dy / long);
    let (back_x, back_y) = (tip.0 - ux * 9.0, tip.1 - uy * 9.0);
    Item::Shape {
        steps: vec![Step::Move(tip.0, tip.1), Step::Line(back_x - uy * 4.0, back_y + ux * 4.0), Step::Line(back_x + uy * 4.0, back_y - ux * 4.0), Step::Close],
        clip: None,
        color,
    }
}

/// Words, each line in the middle of (x, y); on a ground of their own when they lie on a line.
fn words(fonts: &Fonts, label: &str, x: f64, y: f64, color: Color, ground: Option<Color>) -> Vec<Item> {
    let label = label.trim().trim_matches('"').replace("<br>", "\n").replace("<br/>", "\n").replace("<br />", "\n");
    let lines: Vec<&str> = label.lines().collect();
    let mut items = Vec::new();
    let mut widest: f64 = 0.0;
    let top = y - lines.len() as f64 * PITCH / 2.0;
    for (index, line) in lines.iter().enumerate() {
        let picked: Vec<(Font, u16, char)> = line.chars().map(|character| { let (font, glyph) = fonts.pick(&WRITING, character); (font, glyph, character) }).collect();
        let wide: f64 = picked.iter().map(|(font, glyph, _)| fonts.advance(*font, *glyph) * TEXT).sum();
        widest = widest.max(wide);
        let mut at = x - wide / 2.0;
        let foot = top + index as f64 * PITCH + PITCH * 0.72;
        let mut from = 0;
        while from < picked.len() {
            let font = picked[from].0;
            let mut to = from;
            while to < picked.len() && picked[to].0 == font {
                to += 1;
            }
            let run = &picked[from..to];
            let run_wide: f64 = run.iter().map(|(_, glyph, _)| fonts.advance(font, *glyph) * TEXT).sum();
            items.push(Item::Glyphs { x: at, y: foot, font, size: TEXT, color, bold: false, slant: false, pitch: None, glyphs: run.iter().map(|(_, glyph, _)| *glyph).collect(), text: run.iter().map(|(_, _, character)| *character).collect(), width: run_wide });
            at += run_wide;
            from = to;
        }
    }
    if let Some(ground) = ground {
        items.insert(0, Item::Fill { x: x - widest / 2.0 - 3.0, y: top, width: widest + 6.0, height: lines.len() as f64 * PITCH, color: ground });
    }
    items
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
                Item::Stroke { steps, width, color, dashed } => Item::Stroke { steps: steps.into_iter().map(step).collect(), width: width * scale.max(0.6), color, dashed },
                Item::Link { x, y, width, height, to } => { let (x, y) = at(x, y); Item::Link { x, y, width: width * scale, height: height * scale, to } }
            })
            .collect()
    }
}
