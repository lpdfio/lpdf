/// Layers — coordinate-based overlay/underlay rendering.
///
/// This module owns the layer type model, XML and JSON parsers, and the
/// function that stamps layers onto already-laid-out `RenderPage`s.
///
/// Layers use top-left origin, y-down coordinates.  The PDF render layer
/// (`pdf.rs`) flips to bottom-up when emitting content streams.

use std::collections::HashMap;
use std::rc::Rc;
use crate::tokens::{parse_number, FontDef, Tokens};
use crate::parse::{
    Node, Ocg, PageScope, Shadow, Shape, ShapeKind, TextDefaults,
    parse_measurement, parse_shadow, parse_signed_measurement, parse_page_scope,
    elems, jattr, node_loc, at_element_for, parse_at_node, parse_tree_at_node,
};
use crate::page_numbers::{PageTokens, SectionNumbers};
use crate::page_scope::page_scope_indices;
use crate::render::{
    RenderCanvasClip, RenderCanvasEllipse, RenderCanvasLayer,
    RenderBox, RenderCanvasLine, RenderCanvasPath, RenderCanvasRect,
    RenderNode, RenderPage, Tag, TagKind,
};

// ── Canvas types ──────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq)]
pub enum Anchor {
    TopLeft, TopCenter, TopRight,
    CenterLeft, Center, CenterRight,
    BottomLeft, BottomCenter, BottomRight,
}

#[derive(Debug, Clone)]
pub struct CanvasRect {
    pub x:            f32,
    pub y:            f32,
    pub w:            f32,
    pub h:            f32,
    pub fill:         Option<String>,
    pub stroke:       Option<String>,
    pub stroke_width: Option<f32>,
    pub stroke_dash:  Option<String>,
    pub radius:       Option<f32>,
    pub shadow:       Option<Shadow>,
    pub ocg:          Option<Ocg>,
    /// The point of the page `x` and `y` are measured from (`anchor`); `None` for the top left corner.
    pub anchor:       Option<Anchor>,
}

/// Circle: `cx`/`cy` is the centre point, worked out from the box `x` and `y` place.
#[derive(Debug, Clone)]
pub struct CanvasCircle {
    pub cx:           f32,
    pub cy:           f32,
    pub r:            f32,
    pub fill:         Option<String>,
    pub stroke:       Option<String>,
    pub stroke_width: Option<f32>,
    pub stroke_dash:  Option<String>,
    pub shadow:       Option<Shadow>,
    pub ocg:          Option<Ocg>,
    /// The point of the page the box's `x` and `y` are measured from (`anchor`); `None` for the top left corner.
    pub anchor:       Option<Anchor>,
}

/// Ellipse: `cx`/`cy` is the centre point, worked out from the box `x` and `y` place.
#[derive(Debug, Clone)]
pub struct CanvasEllipse {
    pub cx:           f32,
    pub cy:           f32,
    pub rx:           f32,
    pub ry:           f32,
    pub fill:         Option<String>,
    pub stroke:       Option<String>,
    pub stroke_width: Option<f32>,
    pub stroke_dash:  Option<String>,
    pub shadow:       Option<Shadow>,
    pub ocg:          Option<Ocg>,
    /// The point of the page the box's `x` and `y` are measured from (`anchor`); `None` for the top left corner.
    pub anchor:       Option<Anchor>,
}

/// Line: no anchor — absolute coordinates always required.
#[derive(Debug, Clone)]
pub struct CanvasLine {
    pub x1:           f32,
    pub y1:           f32,
    pub x2:           f32,
    pub y2:           f32,
    pub stroke:       Option<String>,
    pub stroke_width: Option<f32>,
    pub stroke_dash:  Option<String>,
    pub line_cap:     Option<String>,
    pub ocg:          Option<Ocg>,
}

/// Path: no anchor — coordinates are embedded in the SVG `d` string.
#[derive(Debug, Clone)]
pub struct CanvasPath {
    pub d:            String,
    pub fill:         Option<String>,
    pub stroke:       Option<String>,
    pub fill_rule:    Option<String>,
    pub stroke_width: Option<f32>,
    pub stroke_dash:  Option<String>,
    pub line_cap:     Option<String>,
    pub ocg:          Option<Ocg>,
}

/// A `text-at`, `img-at` or `barcode-at`: the text, image or barcode of the layout, put at a fixed place. It is
/// the same node, and the layout's own code measures, wraps and draws it; only where it goes is the layer's.
#[derive(Debug, Clone)]
pub struct PlacedNode {
    pub node:   Node,
    /// Where `anchor` goes: the anchor point of the page, moved by the element's `x` and `y`.
    pub x:      f32,
    pub y:      f32,
    /// The point of the node's box that lands on `x`, `y`. The top left corner without an `anchor`.
    pub anchor: Anchor,
}

#[derive(Debug, Clone)]
pub enum CanvasPrimitive {
    Rect(CanvasRect),
    Circle(CanvasCircle),
    Ellipse(CanvasEllipse),
    Line(CanvasLine),
    Path(CanvasPath),
    Placed(PlacedNode),
    /// The lines of a section's ruling, which no document writes in a layer: the section adds the layer
    /// (`ruling::layer`). Every page draws the same drawing, so the PDF writes it once.
    Ruling(Rc<crate::ruling::Drawing>),
}

/// A `<layer>`: a graphics-state scope, a direct child of `<section>`.  Document
/// order of layers is paint order (first = bottom).  Anchors and transforms are
/// resolved at parse time.
#[derive(Debug, Clone)]
pub struct CanvasLayer {
    pub children:  Vec<CanvasPrimitive>,
    pub page:      Option<PageScope>,
    pub opacity:   Option<f32>,
    /// Optional 6-element CTM [a b c d e f] in canvas (top-down) space.
    pub transform: Option<[f32; 6]>,
    /// Optional clip rectangle `[x, y, w, h]`: what the layer draws outside it is cut off.
    pub clip:      Option<[f32; 4]>,
    /// Draw the layer only when this value is truthy, and only when `data_if_not` is falsy. Bound by `data.rs`.
    pub data_if:     Option<String>,
    pub data_if_not: Option<String>,
    /// What the layer shows, which makes it one figure a screen reader reads in a tagged PDF. Without it the layer is
    /// decoration, as a header is.
    pub alt:         Option<String>,
    /// The optional content group the layer and everything it draws are in (`Node::ocg`).
    pub ocg:         Option<Ocg>,
}

impl CanvasLayer {
    /// Take the layer and everything it draws out of their optional content groups.
    pub(crate) fn forget_ocg(&mut self) {
        self.ocg = None;
        for child in &mut self.children {
            match child {
                CanvasPrimitive::Rect(r)    => r.ocg = None,
                CanvasPrimitive::Circle(c)  => c.ocg = None,
                CanvasPrimitive::Ellipse(e) => e.ocg = None,
                CanvasPrimitive::Line(l)    => l.ocg = None,
                CanvasPrimitive::Path(p)    => p.ocg = None,
                CanvasPrimitive::Placed(p)  => crate::parse::forget_ocg(&mut p.node),
                // Its group is the layer's.
                CanvasPrimitive::Ruling(_)  => {}
            }
        }
    }

    /// Move what the layer places from a point of the page other than its top left corner (`anchor`) to that point
    /// of a page that grew by `dw` and `dh` (`grow`). A plain `x` and `y` count from the top left, and stay.
    pub(crate) fn follow_grown_page(&mut self, dw: f32, dh: f32) {
        let moved = |anchor: Option<&Anchor>| anchor.map_or((0.0, 0.0), |anchor| resolve_anchor(anchor, dw, dh));
        for child in &mut self.children {
            let (x, y, (dx, dy)) = match child {
                CanvasPrimitive::Rect(r)    => (&mut r.x, &mut r.y, moved(r.anchor.as_ref())),
                CanvasPrimitive::Circle(c)  => (&mut c.cx, &mut c.cy, moved(c.anchor.as_ref())),
                CanvasPrimitive::Ellipse(e) => (&mut e.cx, &mut e.cy, moved(e.anchor.as_ref())),
                CanvasPrimitive::Placed(p)  => (&mut p.x, &mut p.y, moved(Some(&p.anchor))),
                // A line and a path have no anchor, and the section draws its ruling again.
                CanvasPrimitive::Line(_) | CanvasPrimitive::Path(_) | CanvasPrimitive::Ruling(_) => continue,
            };
            *x += dx;
            *y += dy;
        }
    }

    /// Whether a `text-at` of the layer shows `{page}` or `{pages}`.
    pub(crate) fn shows_page_numbers(&self) -> bool {
        self.children.iter().any(|child| matches!(child, CanvasPrimitive::Placed(p) if crate::layout::has_page_tokens(&p.node)))
    }
}

// ── Anchor helpers ────────────────────────────────────────────────────────────

pub fn parse_anchor(s: &str) -> Result<Anchor, String> {
    match s {
        "top-left"      => Ok(Anchor::TopLeft),
        "top-center"    => Ok(Anchor::TopCenter),
        "top-right"     => Ok(Anchor::TopRight),
        "center-left"   => Ok(Anchor::CenterLeft),
        "center"        => Ok(Anchor::Center),
        "center-right"  => Ok(Anchor::CenterRight),
        "bottom-left"   => Ok(Anchor::BottomLeft),
        "bottom-center" => Ok(Anchor::BottomCenter),
        "bottom-right"  => Ok(Anchor::BottomRight),
        other => Err(format!(
            "invalid anchor value: '{other}' — expected top-left, top-center, top-right, center-left, center, center-right, bottom-left, bottom-center, or bottom-right"
        )),
    }
}

/// The `line-cap` of a line or a path, as the text the drawing reads it from (`line_cap_to_u8`).
fn parse_line_cap(s: &str) -> Result<String, String> {
    match s {
        "butt" | "round" | "square" => Ok(s.to_string()),
        other => Err(format!("invalid line-cap value: '{other}' — expected butt, round, or square")),
    }
}

/// The `fill-rule` of a path, as the text the drawing reads it from.
fn parse_fill_rule(s: &str) -> Result<String, String> {
    match s {
        "nonzero" | "evenodd" => Ok(s.to_string()),
        other => Err(format!("invalid fill-rule value: '{other}' — expected nonzero or evenodd")),
    }
}

pub(crate) fn resolve_anchor(anchor: &Anchor, page_w: f32, page_h: f32) -> (f32, f32) {
    match anchor {
        Anchor::TopLeft      => (0.0,          0.0),
        Anchor::TopCenter    => (page_w / 2.0, 0.0),
        Anchor::TopRight     => (page_w,       0.0),
        Anchor::CenterLeft   => (0.0,          page_h / 2.0),
        Anchor::Center       => (page_w / 2.0, page_h / 2.0),
        Anchor::CenterRight  => (page_w,       page_h / 2.0),
        Anchor::BottomLeft   => (0.0,          page_h),
        Anchor::BottomCenter => (page_w / 2.0, page_h),
        Anchor::BottomRight  => (page_w,       page_h),
    }
}

// ── The limit on a layer's numbers ────────────────────────────────────────────

/// The largest number a layer takes, either side of zero, as it is written: a length in points, a number of its
/// path data or of its transform. Far past any page, and far inside what a float holds once the engine multiplies
/// two of them, as when it turns a transform's factor into the page's coordinates, times the page's height.
const LAYER_NUMBER_LIMIT: f32 = 1_000_000.0;

fn within_limit(number: f32) -> bool {
    number.abs() <= LAYER_NUMBER_LIMIT
}

/// The error for `subject`, a number past `LAYER_NUMBER_LIMIT`: `unit` is `"pt"` for a length.
fn past_the_limit(subject: &str, unit: &str) -> String {
    format!("{subject} is past the limit of 1,000,000{unit} a layer takes, either side of zero")
}

/// The length `text` of the attribute `name`, read by `read`: an error when it is past the limit.
fn layer_length(name: &str, text: &str, read: fn(&str) -> Result<f32, String>) -> Result<f32, String> {
    let points = read(text)?;
    if within_limit(points) { Ok(points) } else { Err(past_the_limit(&format!("{name} '{text}'"), "pt")) }
}

/// A `shadow`: an error when it moves its copy past the limit.
fn layer_shadow(text: &str, tokens: &Tokens) -> Result<Shadow, String> {
    let shadow = parse_shadow(text, tokens)?;
    if within_limit(shadow.dx) && within_limit(shadow.dy) {
        Ok(shadow)
    } else {
        Err(past_the_limit(&format!("shadow '{text}'"), "pt"))
    }
}

/// A `stroke-dash`, kept as written for the drawing (`stroke_dash_to_vec`): an error when a number of it is past the
/// limit.
fn layer_stroke_dash(text: &str) -> Result<String, String> {
    if text.split_whitespace().filter_map(parse_number).all(within_limit) {
        Ok(text.to_string())
    } else {
        Err(past_the_limit(&format!("stroke-dash '{text}'"), "pt"))
    }
}

/// The `width` and `height` of a `text-at`, `img-at` or `barcode-at`, as `attribute` gives them: an error when one is
/// past the limit. Each is read as it is written, a length or a token of its row, and not as the node has it, since a
/// QR code keeps the smaller of the two for both. A value that is neither, such as `fill`, has been read by the
/// element already.
fn check_placed_size<'a>(tokens: &Tokens, attribute: impl Fn(&str) -> Option<&'a str>) -> Result<(), String> {
    let sides: [(&str, fn(&Tokens, &str) -> Result<f32, String>); 2] =
        [("width", Tokens::resolve_width), ("height", Tokens::resolve_height)];
    for (name, read) in sides {
        let Some(text) = attribute(name) else { continue };
        if read(tokens, text).is_ok_and(|points| !within_limit(points)) {
            return Err(past_the_limit(&format!("{name} '{text}'"), "pt"));
        }
    }
    Ok(())
}

// ── XML parse helpers ─────────────────────────────────────────────────────────

/// The length of the attribute `name` of `elem`, read by `read` and held to the limit; `None` without it.
fn xml_length(elem: &roxmltree::Node, name: &str, read: fn(&str) -> Result<f32, String>) -> Result<Option<f32>, String> {
    elem.attribute(name).map(|text| layer_length(name, text, read)).transpose()
}

/// Adjust `(x, y)` so that the named anchor point of a sized element (w × h)
/// lands on the resolved coordinate.  For example, `anchor="center"` means the
/// centre of the element should be at `(x, y)`, so we shift by `(-w/2, -h/2)`.
pub(crate) fn apply_anchor_offset(anchor: &Anchor, x: f32, y: f32, w: f32, h: f32) -> (f32, f32) {
    let ox = match anchor {
        Anchor::TopCenter | Anchor::Center | Anchor::BottomCenter => w / 2.0,
        Anchor::TopRight  | Anchor::CenterRight | Anchor::BottomRight => w,
        _ => 0.0,
    };
    let oy = match anchor {
        Anchor::CenterLeft | Anchor::Center | Anchor::CenterRight => h / 2.0,
        Anchor::BottomLeft | Anchor::BottomCenter | Anchor::BottomRight => h,
        _ => 0.0,
    };
    (x - ox, y - oy)
}

/// Parse canvas position from element attributes, resolving anchors immediately.
/// Returns `(x, y)` in canvas top-down coordinates.  With an anchor, `x` and `y` are
/// offsets from that point of the page.
fn parse_canvas_position(elem: &roxmltree::Node, page_w: f32, page_h: f32) -> Result<(f32, f32), String> {
    let dx = xml_length(elem, "x", parse_signed_measurement)?.unwrap_or(0.0);
    let dy = xml_length(elem, "y", parse_signed_measurement)?.unwrap_or(0.0);
    match elem.attribute("anchor") {
        Some(a) => {
            let (bx, by) = resolve_anchor(&parse_anchor(a)?, page_w, page_h);
            Ok((bx + dx, by + dy))
        }
        None => Ok((dx, dy)),
    }
}

/// The top-left corner of a box of the given size, placed by `x` and `y`: with an anchor, the box's
/// own anchor point lands on the position.
fn parse_canvas_box_position(
    elem:   &roxmltree::Node,
    page_w: f32,
    page_h: f32,
    w:      f32,
    h:      f32,
) -> Result<(f32, f32), String> {
    let (x, y) = parse_canvas_position(elem, page_w, page_h)?;
    match elem.attribute("anchor") {
        Some(a) => Ok(apply_anchor_offset(&parse_anchor(a)?, x, y, w, h)),
        None => Ok((x, y)),
    }
}

/// The forms a layer's `transform` takes, for its errors.
const TRANSFORM_FORMS: &str = "translate(x y), scale(x y), rotate(angle cx cy) or matrix(a b c d e f)";

/// Read a layer's `transform`: one of `translate`, `scale`, `rotate` and `matrix`, its numbers plain and separated
/// by commas or spaces, into a 6-element CTM. `None` for one that changes nothing. Anything else is an error that
/// names it, since a layer drawn in the wrong place without a word is what the engine doesn't do: a number with a
/// unit (`translate(10pt 20pt)`), another function (`skewX(30)`), a list of two.
fn parse_transform(s: &str) -> Result<Option<[f32; 6]>, String> {
    let invalid = |why: String| format!("invalid transform '{s}': {why}");
    let (name, inner) = s.trim()
        .split_once('(')
        .and_then(|(name, rest)| Some((name.trim(), rest.trim_end().strip_suffix(')')?)))
        .ok_or_else(|| invalid(format!("a transform is {TRANSFORM_FORMS}")))?;
    if inner.contains(['(', ')']) {
        return Err(invalid("a layer takes one transform: write two as one matrix".into()));
    }
    let written: Vec<&str> = inner.split(|c: char| c == ',' || c.is_whitespace()).filter(|t| !t.is_empty()).collect();
    let p = written.iter()
        .map(|t| parse_number(t).ok_or_else(|| invalid(format!("'{t}' is not a number: a transform's numbers are plain, with no unit"))))
        .collect::<Result<Vec<f32>, String>>()?;
    let ctm = match (name, p.as_slice()) {
        ("matrix", &[a, b, c, d, e, f]) => [a, b, c, d, e, f],
        ("translate", &[tx])           => [1.0, 0.0, 0.0, 1.0, tx, 0.0],
        ("translate", &[tx, ty])       => [1.0, 0.0, 0.0, 1.0, tx, ty],
        ("scale", &[sx])               => [sx, 0.0, 0.0, sx, 0.0, 0.0],
        ("scale", &[sx, sy])           => [sx, 0.0, 0.0, sy, 0.0, 0.0],
        ("rotate", &[deg])             => rotation(deg, 0.0, 0.0),
        ("rotate", &[deg, cx, cy])     => rotation(deg, cx, cy),
        ("matrix", _)    => return Err(invalid("matrix takes six numbers, a b c d e f".into())),
        ("translate", _) => return Err(invalid("translate takes x, or x and y".into())),
        ("scale", _)     => return Err(invalid("scale takes one factor, or one across and one down".into())),
        ("rotate", _)    => return Err(invalid("rotate takes an angle, or an angle and the point cx cy it turns around".into())),
        _ => return Err(invalid(format!("a layer doesn't read {name}: a transform is {TRANSFORM_FORMS}"))),
    };
    // A rotation's angle is taken within a turn, so any angle draws; every other number is held to the limit.
    let angles = usize::from(name == "rotate");
    if let Some(text) = written.iter().zip(&p).skip(angles).find_map(|(text, number)| (!within_limit(*number)).then_some(text)) {
        return Err(invalid(past_the_limit(&format!("'{text}'"), "")));
    }
    Ok((ctm != [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]).then_some(ctm))
}

/// The CTM that turns by `deg` degrees around `cx`, `cy`, with the engine's own sine and cosine, so every build
/// writes the same numbers. The angle is taken within a turn first, which is exact, so a huge one stays finite.
fn rotation(deg: f32, cx: f32, cy: f32) -> [f32; 6] {
    let (sin, cos) = crate::angles::sin_cos((deg % 360.0).to_radians());
    let (sin, cos) = (sin as f32, cos as f32);
    let e = cx - cx * cos + cy * sin;
    let f = cy - cx * sin - cy * cos;
    [cos, sin, -sin, cos, e, f]
}

/// The commands a layer's path reads, for its errors.
const PATH_COMMANDS: &str = "M, L, H, V, C, S, Q, T and Z, or m, l, h, v, c, s, q, t and z for relative numbers";

/// Check a path's data as `emit_svg_path` (`pdf.rs`) draws it: the commands of `PATH_COMMANDS`, each followed by its
/// numbers, compact (`M10 20L30 40`) or spaced, from a first M. Anything else is an error that names the character
/// it can't read. An arc (`A`, `a`) is an error that names it: drawing one takes a sine and a cosine, which the
/// platform's libm rounds differently from one build to the next, so the same document would give another file. A
/// number past the limit is an error too, a relative one as it is written: within the limit, the points the relative
/// numbers add up to stay far inside what a page holds.
pub(crate) fn check_path_data(d: &str) -> Result<(), String> {
    use svgtypes::PathSegment as Segment;
    for segment in svgtypes::PathParser::from(d) {
        let numbers = match segment.map_err(|error| unreadable_path_data(d, &error))? {
            Segment::EllipticalArc { abs, .. } => {
                let command = if abs { 'A' } else { 'a' };
                return Err(format!(
                    "the path data has an arc ({command}), which a layer doesn't draw: write it as curves, with C"
                ));
            }
            // Each command's numbers, the rest of the six as zeros.
            Segment::MoveTo { x, y, .. } | Segment::LineTo { x, y, .. } | Segment::SmoothQuadratic { x, y, .. } => {
                [x, y, 0.0, 0.0, 0.0, 0.0]
            }
            Segment::HorizontalLineTo { x, .. } => [x, 0.0, 0.0, 0.0, 0.0, 0.0],
            Segment::VerticalLineTo { y, .. } => [y, 0.0, 0.0, 0.0, 0.0, 0.0],
            Segment::CurveTo { x1, y1, x2, y2, x, y, .. } => [x1, y1, x2, y2, x, y],
            Segment::SmoothCurveTo { x2, y2, x, y, .. } => [x2, y2, x, y, 0.0, 0.0],
            Segment::Quadratic { x1, y1, x, y, .. } => [x1, y1, x, y, 0.0, 0.0],
            Segment::ClosePath { .. } => [0.0; 6],
        };
        if let Some(number) = numbers.into_iter().find(|number| number.abs() > f64::from(LAYER_NUMBER_LIMIT)) {
            return Err(past_the_limit(&format!("the path data's number {}", path_number(number)), ""));
        }
    }
    Ok(())
}

/// A number of path data for an error, as it is likely written: in full, or with an exponent when it is huge.
fn path_number(number: f64) -> String {
    if number.abs() < 1e15 { number.to_string() } else { format!("{number:e}") }
}

/// The error for path data that `svgtypes` can't read: the character where it stops and the text from there.
fn unreadable_path_data(d: &str, error: &svgtypes::Error) -> String {
    let at = match *error {
        svgtypes::Error::UnexpectedData(at) | svgtypes::Error::InvalidNumber(at) => at,
        _ => return format!("the path data ends in the middle of a command: it is {PATH_COMMANDS}, each with its numbers"),
    };
    let rest: String = d.chars().skip(at.saturating_sub(1)).take(12).collect();
    let preceded_by_digit = at >= 2 && d.chars().nth(at - 2).is_some_and(|c| c.is_ascii_digit() || c == '.');
    let why = if preceded_by_digit && ["pt", "mm", "cm", "in", "px", "%"].iter().any(|unit| rest.starts_with(unit)) {
        "its numbers are plain, in points, with no unit".to_string()
    } else {
        format!("it is {PATH_COMMANDS}, each with its numbers, from a first M")
    };
    format!("the path data can't be read at character {at}, at '{rest}': {why}")
}

fn opt_canvas_color(
    elem:   &roxmltree::Node,
    attr:   &str,
    tokens: &Tokens,
) -> Result<Option<String>, String> {
    elem.attribute(attr).map(|v| tokens.resolve_color(v)).transpose()
}

/// The `fill` of a shape: a color, or `gradient:name`.
fn opt_canvas_fill(elem: &roxmltree::Node, tokens: &Tokens) -> Result<Option<String>, String> {
    elem.attribute("fill").map(|v| tokens.resolve_fill(v)).transpose()
}

fn opt_canvas_shadow(elem: &roxmltree::Node, tokens: &Tokens) -> Result<Option<Shadow>, String> {
    elem.attribute("shadow").map(|v| layer_shadow(v, tokens)).transpose()
}

fn opt_stroke_dash(elem: &roxmltree::Node) -> Result<Option<String>, String> {
    elem.attribute("stroke-dash").map(layer_stroke_dash).transpose()
}

/// The optional content group of a layer or of what it draws.
fn opt_ocg(elem: &roxmltree::Node) -> Result<Option<Ocg>, String> {
    elem.attribute("ocg").map(Ocg::of).transpose()
}

fn parse_canvas_rect(elem: &roxmltree::Node, tokens: &Tokens, page_w: f32, page_h: f32) -> Result<CanvasPrimitive, String> {
    let w            = xml_length(elem, "width", parse_measurement)?.unwrap_or(0.0);
    let h            = xml_length(elem, "height", parse_measurement)?.unwrap_or(0.0);
    let (x, y)       = parse_canvas_box_position(elem, page_w, page_h, w, h)?;
    let fill         = opt_canvas_fill(elem, tokens)?;
    let stroke       = opt_canvas_color(elem, "stroke", tokens)?;
    let stroke_width = xml_length(elem, "stroke-width", parse_measurement)?;
    let stroke_dash  = opt_stroke_dash(elem)?;
    let radius       = xml_length(elem, "radius", parse_measurement)?;
    let shadow       = opt_canvas_shadow(elem, tokens)?;
    let ocg          = opt_ocg(elem)?;
    let anchor       = elem.attribute("anchor").map(parse_anchor).transpose()?;
    Ok(CanvasPrimitive::Rect(CanvasRect { x, y, w, h, fill, stroke, stroke_width, stroke_dash, radius, shadow, ocg, anchor }))
}

fn parse_canvas_circle(elem: &roxmltree::Node, tokens: &Tokens, page_w: f32, page_h: f32) -> Result<CanvasPrimitive, String> {
    let r            = xml_length(elem, "r", parse_measurement)?.unwrap_or(0.0);
    let (x, y)       = parse_canvas_box_position(elem, page_w, page_h, 2.0 * r, 2.0 * r)?;
    let (cx, cy)     = (x + r, y + r);
    let fill         = opt_canvas_fill(elem, tokens)?;
    let stroke       = opt_canvas_color(elem, "stroke", tokens)?;
    let stroke_width = xml_length(elem, "stroke-width", parse_measurement)?;
    let stroke_dash  = opt_stroke_dash(elem)?;
    let shadow       = opt_canvas_shadow(elem, tokens)?;
    let ocg          = opt_ocg(elem)?;
    let anchor       = elem.attribute("anchor").map(parse_anchor).transpose()?;
    Ok(CanvasPrimitive::Circle(CanvasCircle { cx, cy, r, fill, stroke, stroke_width, stroke_dash, shadow, ocg, anchor }))
}

fn parse_canvas_ellipse(elem: &roxmltree::Node, tokens: &Tokens, page_w: f32, page_h: f32) -> Result<CanvasPrimitive, String> {
    let rx           = xml_length(elem, "rx", parse_measurement)?.unwrap_or(0.0);
    let ry           = xml_length(elem, "ry", parse_measurement)?.unwrap_or(0.0);
    let (x, y)       = parse_canvas_box_position(elem, page_w, page_h, 2.0 * rx, 2.0 * ry)?;
    let (cx, cy)     = (x + rx, y + ry);
    let fill         = opt_canvas_fill(elem, tokens)?;
    let stroke       = opt_canvas_color(elem, "stroke", tokens)?;
    let stroke_width = xml_length(elem, "stroke-width", parse_measurement)?;
    let stroke_dash  = opt_stroke_dash(elem)?;
    let shadow       = opt_canvas_shadow(elem, tokens)?;
    let ocg          = opt_ocg(elem)?;
    let anchor       = elem.attribute("anchor").map(parse_anchor).transpose()?;
    Ok(CanvasPrimitive::Ellipse(CanvasEllipse { cx, cy, rx, ry, fill, stroke, stroke_width, stroke_dash, shadow, ocg, anchor }))
}

fn parse_canvas_line(elem: &roxmltree::Node, tokens: &Tokens) -> Result<CanvasPrimitive, String> {
    let x1           = xml_length(elem, "x1", parse_signed_measurement)?.unwrap_or(0.0);
    let y1           = xml_length(elem, "y1", parse_signed_measurement)?.unwrap_or(0.0);
    let x2           = xml_length(elem, "x2", parse_signed_measurement)?.unwrap_or(0.0);
    let y2           = xml_length(elem, "y2", parse_signed_measurement)?.unwrap_or(0.0);
    let stroke       = opt_canvas_color(elem, "stroke", tokens)?;
    let stroke_width = xml_length(elem, "stroke-width", parse_measurement)?;
    let stroke_dash  = opt_stroke_dash(elem)?;
    let line_cap     = elem.attribute("line-cap").map(parse_line_cap).transpose()?;
    let ocg          = opt_ocg(elem)?;
    Ok(CanvasPrimitive::Line(CanvasLine { x1, y1, x2, y2, stroke, stroke_width, stroke_dash, line_cap, ocg }))
}

fn parse_canvas_path(elem: &roxmltree::Node, tokens: &Tokens) -> Result<CanvasPrimitive, String> {
    let d            = elem.attribute("d").unwrap_or("").to_string();
    check_path_data(&d)?;
    let fill         = opt_canvas_fill(elem, tokens)?;
    let stroke       = opt_canvas_color(elem, "stroke", tokens)?;
    let fill_rule    = elem.attribute("fill-rule").map(parse_fill_rule).transpose()?;
    let stroke_width = xml_length(elem, "stroke-width", parse_measurement)?;
    let stroke_dash  = opt_stroke_dash(elem)?;
    let line_cap     = elem.attribute("line-cap").map(parse_line_cap).transpose()?;
    let ocg          = opt_ocg(elem)?;
    Ok(CanvasPrimitive::Path(CanvasPath { d, fill, stroke, fill_rule, stroke_width, stroke_dash, line_cap, ocg }))
}

/// What a layer's elements are read against: the document's assets and tokens, the defaults its section gives
/// text, and the size of the section's pages, which anchors measure from.
pub(crate) struct LayerContext<'a> {
    pub tokens:       &'a Tokens,
    pub asset_images: &'a HashMap<String, String>,
    pub asset_fonts:  &'a HashMap<String, FontDef>,
    pub text:         &'a TextDefaults,
    pub page_w:       f32,
    pub page_h:       f32,
}

/// A `text-at`, `img-at` or `barcode-at`: the node of its flow version, and where it goes.
fn parse_placed_elem(elem: &roxmltree::Node, ctx: &LayerContext) -> Result<CanvasPrimitive, String> {
    let node = parse_at_node(elem, ctx.tokens, ctx.asset_images, ctx.asset_fonts, ctx.text)?;
    check_placed_size(ctx.tokens, |name| elem.attribute(name))?;
    let anchor = elem.attribute("anchor").map(parse_anchor).transpose()?.unwrap_or(Anchor::TopLeft);
    let (x, y) = parse_canvas_position(elem, ctx.page_w, ctx.page_h)?;
    Ok(CanvasPrimitive::Placed(PlacedNode { node, x, y, anchor }))
}

fn parse_canvas_primitive_elem(elem: &roxmltree::Node, ctx: &LayerContext) -> Result<CanvasPrimitive, String> {
    let tag = elem.tag_name().name();
    let located = |e: String| format!("<{tag}>{}: {e}", node_loc(elem));
    let (tokens, page_w, page_h) = (ctx.tokens, ctx.page_w, ctx.page_h);
    match tag {
        "rect"       => parse_canvas_rect(elem, tokens, page_w, page_h),
        "circle"     => parse_canvas_circle(elem, tokens, page_w, page_h),
        "ellipse"    => parse_canvas_ellipse(elem, tokens, page_w, page_h),
        "line"       => parse_canvas_line(elem, tokens),
        "path"       => parse_canvas_path(elem, tokens),
        "text-at" | "img-at" | "barcode-at" => parse_placed_elem(elem, ctx),
        "text" | "img" | "barcode" => Err(format!(
            "in a layer, a {tag} is a <{}>", at_element_for(tag).expect("text, img or barcode")
        )),
        other => Err(format!("unknown element in <layer>: <{other}>")),
    }
    .map_err(located)
}

/// The rectangle of `clip="x y w h"`.
fn parse_clip(s: &str) -> Result<[f32; 4], String> {
    let parts: Vec<&str> = s.split(|c: char| c == ',' || c.is_whitespace()).filter(|t| !t.is_empty()).collect();
    let [x, y, w, h] = parts.as_slice() else {
        return Err(format!("invalid clip '{s}': expected x y w h, like \"0pt 0pt 200pt 100pt\""));
    };
    let clip = [parse_signed_measurement(x)?, parse_signed_measurement(y)?, parse_measurement(w)?, parse_measurement(h)?];
    if clip.into_iter().all(within_limit) { Ok(clip) } else { Err(past_the_limit(&format!("clip '{s}'"), "pt")) }
}

/// Parse a `<layer>` element.
pub(crate) fn parse_layer_elem(elem: &roxmltree::Node, ctx: &LayerContext) -> Result<CanvasLayer, String> {
    let located = |e: String| format!("<layer>{}: {e}", node_loc(elem));
    let page = elem.attribute("page")
        .map(parse_page_scope)
        .transpose()
        .map_err(located)?;
    let opacity = elem.attribute("opacity")
        .map(|v| v.parse::<f32>().map_err(|_| located(format!("invalid layer opacity '{v}'"))))
        .transpose()?;
    let transform = elem.attribute("transform").map(parse_transform).transpose().map_err(located)?.flatten();
    let clip = elem.attribute("clip").map(parse_clip).transpose().map_err(located)?;

    // Its text-at take what the layer sets for text over what the section gives it.
    let text = ctx.text
        .overridden_by(ctx.tokens, elem.attribute("font"), elem.attribute("font-size"), elem.attribute("color"))
        .map_err(located)?;
    let ctx = LayerContext { text: &text, ..*ctx };

    let mut children = Vec::new();
    for child in elems(elem) {
        children.push(parse_canvas_primitive_elem(&child, &ctx)?);
    }
    Ok(CanvasLayer {
        children, page, opacity, transform, clip,
        data_if:     elem.attribute("data-if").map(str::to_string),
        data_if_not: elem.attribute("data-if-not").map(str::to_string),
        alt:         elem.attribute("alt").map(str::to_string),
        ocg:         opt_ocg(elem).map_err(located)?,
    })
}

// ── JSON parse path ───────────────────────────────────────────────────────────

/// Parse a layer from a JSON tree node.
pub(crate) fn parse_tree_layer(json: &serde_json::Value, ctx: &LayerContext) -> Result<CanvasLayer, String> {
    let page = jattr(json, "page").map(parse_page_scope).transpose()?;
    let opacity = jattr(json, "opacity")
        .map(|v| v.parse::<f32>().map_err(|_| format!("invalid layer opacity '{v}'")))
        .transpose()?;
    let transform = jattr(json, "transform").map(parse_transform).transpose().map_err(|e| format!("layer: {e}"))?.flatten();
    let clip = jattr(json, "clip").map(parse_clip).transpose().map_err(|e| format!("layer: {e}"))?;

    // Its text-at take what the layer sets for text over what the section gives it.
    let text = ctx.text
        .overridden_by(ctx.tokens, jattr(json, "font"), jattr(json, "font-size"), jattr(json, "color"))
        .map_err(|e| format!("layer: {e}"))?;
    let ctx = LayerContext { text: &text, ..*ctx };

    let mut children = Vec::new();
    if let Some(arr) = json.get("nodes").and_then(|v| v.as_array()) {
        for n in arr {
            children.push(parse_tree_canvas_primitive(n, &ctx)?);
        }
    }
    Ok(CanvasLayer {
        children, page, opacity, transform, clip,
        data_if:     jattr(json, "data-if").map(str::to_string),
        data_if_not: jattr(json, "data-if-not").map(str::to_string),
        alt:         jattr(json, "alt").map(str::to_string),
        ocg:         jattr(json, "ocg").map(Ocg::of).transpose().map_err(|e| format!("layer: {e}"))?,
    })
}

/// A primitive of a layer in a kit tree. Its errors start with its type, as an XML element's with its tag.
fn parse_tree_canvas_primitive(json: &serde_json::Value, ctx: &LayerContext) -> Result<CanvasPrimitive, String> {
    let type_str = json.get("type").and_then(|v| v.as_str())
        .ok_or("canvas primitive missing 'type'")?;
    read_tree_canvas_primitive(json, ctx, type_str).map_err(|e| format!("{type_str}: {e}"))
}

fn read_tree_canvas_primitive(json: &serde_json::Value, ctx: &LayerContext, type_str: &str) -> Result<CanvasPrimitive, String> {
    let (tokens, page_w, page_h) = (ctx.tokens, ctx.page_w, ctx.page_h);

    let get_attr = |k: &str| jattr(json, k);
    let get_color = |k: &str| -> Result<Option<String>, String> {
        get_attr(k).map(|v| tokens.resolve_color(v)).transpose()
    };
    let get_fill = || -> Result<Option<String>, String> {
        get_attr("fill").map(|v| tokens.resolve_fill(v)).transpose()
    };
    let get_shadow = || -> Result<Option<Shadow>, String> {
        get_attr("shadow").map(|v| layer_shadow(v, tokens)).transpose()
    };
    let get_stroke_dash = || -> Result<Option<String>, String> {
        get_attr("stroke-dash").map(layer_stroke_dash).transpose()
    };
    let get_ocg = || -> Result<Option<Ocg>, String> {
        get_attr("ocg").map(Ocg::of).transpose()
    };
    let get_anchor = || -> Result<Option<Anchor>, String> {
        get_attr("anchor").map(parse_anchor).transpose()
    };
    let get_f32 = |k: &str| -> Result<Option<f32>, String> {
        get_attr(k).map(|text| layer_length(k, text, parse_measurement)).transpose()
    };
    let get_f32_signed = |k: &str| -> Result<Option<f32>, String> {
        get_attr(k).map(|text| layer_length(k, text, parse_signed_measurement)).transpose()
    };
    // The position of a primitive: `x` and `y`. With an anchor they are offsets from it.
    let get_pos = || -> Result<(f32, f32), String> {
        let dx = get_f32_signed("x")?.unwrap_or(0.0);
        let dy = get_f32_signed("y")?.unwrap_or(0.0);
        match get_attr("anchor") {
            Some(a) => {
                let (bx, by) = resolve_anchor(&parse_anchor(a)?, page_w, page_h);
                Ok((bx + dx, by + dy))
            }
            None => Ok((dx, dy)),
        }
    };
    // The top-left corner of a box of the given size: with an anchor, the box is placed so that its own
    // anchor point lands on the position, as in XML.
    let get_box_pos = |w: f32, h: f32| -> Result<(f32, f32), String> {
        let (x, y) = get_pos()?;
        match get_attr("anchor") {
            Some(a) => Ok(apply_anchor_offset(&parse_anchor(a)?, x, y, w, h)),
            None => Ok((x, y)),
        }
    };

    match type_str {
        "rect" => {
            let w = get_f32("width")?.unwrap_or(0.0);
            let h = get_f32("height")?.unwrap_or(0.0);
            let (x, y) = get_box_pos(w, h)?;
            Ok(CanvasPrimitive::Rect(CanvasRect {
                x, y, w, h,
                fill:         get_fill()?,
                stroke:       get_color("stroke")?,
                stroke_width: get_f32("stroke-width")?,
                stroke_dash:  get_stroke_dash()?,
                radius:       get_f32("radius")?,
                shadow:       get_shadow()?,
                ocg:          get_ocg()?,
                anchor:       get_anchor()?,
            }))
        }
        "circle" => {
            let r = get_f32("r")?.unwrap_or(0.0);
            let (x, y) = get_box_pos(2.0 * r, 2.0 * r)?;
            Ok(CanvasPrimitive::Circle(CanvasCircle {
                cx: x + r, cy: y + r, r,
                fill:         get_fill()?,
                stroke:       get_color("stroke")?,
                stroke_width: get_f32("stroke-width")?,
                stroke_dash:  get_stroke_dash()?,
                shadow:       get_shadow()?,
                ocg:          get_ocg()?,
                anchor:       get_anchor()?,
            }))
        }
        "ellipse" => {
            let rx = get_f32("rx")?.unwrap_or(0.0);
            let ry = get_f32("ry")?.unwrap_or(0.0);
            let (x, y) = get_box_pos(2.0 * rx, 2.0 * ry)?;
            Ok(CanvasPrimitive::Ellipse(CanvasEllipse {
                cx: x + rx, cy: y + ry, rx, ry,
                fill:         get_fill()?,
                stroke:       get_color("stroke")?,
                stroke_width: get_f32("stroke-width")?,
                stroke_dash:  get_stroke_dash()?,
                shadow:       get_shadow()?,
                ocg:          get_ocg()?,
                anchor:       get_anchor()?,
            }))
        }
        "line" => Ok(CanvasPrimitive::Line(CanvasLine {
            x1:           get_f32_signed("x1")?.unwrap_or(0.0),
            y1:           get_f32_signed("y1")?.unwrap_or(0.0),
            x2:           get_f32_signed("x2")?.unwrap_or(0.0),
            y2:           get_f32_signed("y2")?.unwrap_or(0.0),
            stroke:       get_color("stroke")?,
            stroke_width: get_f32("stroke-width")?,
            stroke_dash:  get_stroke_dash()?,
            line_cap:     get_attr("line-cap").map(parse_line_cap).transpose()?,
            ocg:          get_ocg()?,
        })),
        "path" => Ok(CanvasPrimitive::Path(CanvasPath {
            d:            get_attr("d").map(|d| check_path_data(d).map(|()| d.to_string()))
                .transpose()?
                .unwrap_or_default(),
            fill:         get_fill()?,
            stroke:       get_color("stroke")?,
            fill_rule:    get_attr("fill-rule").map(parse_fill_rule).transpose()?,
            stroke_width: get_f32("stroke-width")?,
            stroke_dash:  get_stroke_dash()?,
            line_cap:     get_attr("line-cap").map(parse_line_cap).transpose()?,
            ocg:          get_ocg()?,
        })),
        "text-at" | "img-at" | "barcode-at" => {
            let node = parse_tree_at_node(json, tokens, ctx.asset_images, ctx.asset_fonts, ctx.text)?;
            check_placed_size(tokens, get_attr)?;
            let anchor = get_attr("anchor").map(parse_anchor).transpose()?.unwrap_or(Anchor::TopLeft);
            let (x, y) = get_pos()?;
            Ok(CanvasPrimitive::Placed(PlacedNode { node, x, y, anchor }))
        }
        "text" | "img" | "barcode" => Err(format!(
            "in a layer, a {type_str} is a '{}'", at_element_for(type_str).expect("text, img or barcode")
        )),
        _ => Err("a layer has no such element: it holds rect, circle, ellipse, line, path, text-at, img-at and barcode-at".into()),
    }
}

// ── Render conversion ─────────────────────────────────────────────────────────

fn stroke_dash_to_vec(s: &str) -> Option<Vec<f32>> {
    let v: Vec<f32> = s.split_whitespace().filter_map(parse_number).collect();
    if v.is_empty() { None } else { Some(v) }
}

fn line_cap_to_u8(s: &str) -> u8 {
    match s { "round" => 1, "square" => 2, _ => 0 }
}

/// `page` is the number of the page the layer is drawn on, counted from 1 in its section, and `pages` how many
/// pages the section has: what `{page}` and `{pages}` in a `text-at` stand for.
fn primitive_to_render_node(prim: &CanvasPrimitive, tokens: PageTokens) -> RenderNode {
    let ocg = match prim {
        CanvasPrimitive::Rect(r)    => r.ocg,
        CanvasPrimitive::Circle(c)  => c.ocg,
        CanvasPrimitive::Ellipse(e) => e.ocg,
        CanvasPrimitive::Line(l)    => l.ocg,
        CanvasPrimitive::Path(p)    => p.ocg,
        // Put in its group where it is laid out, which knows its box.
        CanvasPrimitive::Placed(_)  => None,
        CanvasPrimitive::Ruling(_)  => None,
    };
    crate::layout::in_group(primitive_drawing(prim, tokens), ocg, 0.0, 0.0, 0.0, 0.0)
}

/// What a layer's element draws, out of any group.
fn primitive_drawing(prim: &CanvasPrimitive, tokens: PageTokens) -> RenderNode {
    match prim {
        CanvasPrimitive::Rect(r) => RenderNode::CanvasRect(RenderCanvasRect {
            x:             r.x,
            y:             r.y,
            w:             r.w,
            h:             r.h,
            fill:          r.fill.clone(),
            stroke:        r.stroke.clone(),
            stroke_width:  r.stroke_width.unwrap_or(1.0),
            stroke_dash:   r.stroke_dash.as_deref().and_then(stroke_dash_to_vec),
            border_radius: r.radius.unwrap_or(0.0),
            shadow:        r.shadow.clone(),
        }),
        CanvasPrimitive::Circle(c) => RenderNode::CanvasEllipse(RenderCanvasEllipse {
            cx:           c.cx,
            cy:           c.cy,
            rx:           c.r,
            ry:           c.r,
            fill:         c.fill.clone(),
            stroke:       c.stroke.clone(),
            stroke_width: c.stroke_width.unwrap_or(1.0),
            stroke_dash:  c.stroke_dash.as_deref().and_then(stroke_dash_to_vec),
            shadow:       c.shadow.clone(),
        }),
        CanvasPrimitive::Ellipse(e) => RenderNode::CanvasEllipse(RenderCanvasEllipse {
            cx:           e.cx,
            cy:           e.cy,
            rx:           e.rx,
            ry:           e.ry,
            fill:         e.fill.clone(),
            stroke:       e.stroke.clone(),
            stroke_width: e.stroke_width.unwrap_or(1.0),
            stroke_dash:  e.stroke_dash.as_deref().and_then(stroke_dash_to_vec),
            shadow:       e.shadow.clone(),
        }),
        CanvasPrimitive::Line(l) => RenderNode::CanvasLine(RenderCanvasLine {
            x1:           l.x1,
            y1:           l.y1,
            x2:           l.x2,
            y2:           l.y2,
            stroke:       l.stroke.as_deref().unwrap_or("#000000").to_string(),
            stroke_width: l.stroke_width.unwrap_or(1.0),
            stroke_dash:  l.stroke_dash.as_deref().and_then(stroke_dash_to_vec),
            line_cap:     l.line_cap.as_deref().map(line_cap_to_u8).unwrap_or(0),
            line_join:    0,
        }),
        CanvasPrimitive::Path(p) => RenderNode::CanvasPath(RenderCanvasPath {
            d:                  p.d.clone(),
            fill:               p.fill.clone(),
            stroke:             p.stroke.clone(),
            stroke_width:       p.stroke_width.unwrap_or(1.0),
            stroke_dash:        p.stroke_dash.as_deref().and_then(stroke_dash_to_vec),
            fill_rule_evenodd:  p.fill_rule.as_deref() == Some("evenodd"),
            line_cap:           p.line_cap.as_deref().map(line_cap_to_u8).unwrap_or(0),
            line_join:          0,
        }),
        CanvasPrimitive::Placed(placed) => crate::layout::layout_placed(placed, tokens),
        CanvasPrimitive::Ruling(drawing) => RenderNode::Ruling(Rc::clone(drawing)),
    }
}

/// What a `<shape>` of the layout draws in its box `x`, `y`, `w`, `h`, which the flow gave it: the rect, circle
/// or ellipse of a layer, fitted to the box. A rect has the corners `radius` rounds; a circle's box is square.
pub(crate) fn draw_flow_shape(shape: &Shape, radius: f32, x: f32, y: f32, w: f32, h: f32) -> RenderNode {
    let Shape { fill, stroke, stroke_width, stroke_dash, .. } = shape.clone();
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    let primitive = match shape.kind {
        ShapeKind::Rect => CanvasPrimitive::Rect(CanvasRect {
            x, y, w, h, fill, stroke, stroke_width, stroke_dash, radius: Some(radius), shadow: None, ocg: None, anchor: None,
        }),
        ShapeKind::Circle => CanvasPrimitive::Circle(CanvasCircle {
            cx, cy, r: w / 2.0, fill, stroke, stroke_width, stroke_dash, shadow: None, ocg: None, anchor: None,
        }),
        ShapeKind::Ellipse => CanvasPrimitive::Ellipse(CanvasEllipse {
            cx, cy, rx: w / 2.0, ry: h / 2.0, fill, stroke, stroke_width, stroke_dash, shadow: None, ocg: None, anchor: None,
        }),
        ShapeKind::Checkbox => return draw_checkbox(shape, radius, x, y, w, h),
    };
    primitive_to_render_node(&primitive, PageTokens::FIRST)
}

/// The three points of a checkbox's tick, as fractions of its box: a short stroke down to the foot, and a long one up
/// to the right.
const TICK: [(f32, f32); 3] = [(0.22, 0.54), (0.43, 0.76), (0.80, 0.26)];

/// The stroke of a tick, as a fraction of the side of the box.
const TICK_STROKE: f32 = 0.14;

/// A checkbox in the box `x`, `y`, `w`, `h`: an outline with rounded corners, and a tick in it when `shape.tick` has
/// a color. The stroke of the outline is centered on its edge, so the outline is drawn inside the box by half of it
/// and ends where the box does.
fn draw_checkbox(shape: &Shape, radius: f32, x: f32, y: f32, w: f32, h: f32) -> RenderNode {
    let stroke_width = shape.stroke_width.unwrap_or(1.0);
    let inset = stroke_width / 2.0;
    let outline = CanvasPrimitive::Rect(CanvasRect {
        x: x + inset, y: y + inset, w: (w - stroke_width).max(0.0), h: (h - stroke_width).max(0.0),
        fill: shape.fill.clone(), stroke: shape.stroke.clone(), stroke_width: Some(stroke_width), stroke_dash: None,
        radius: Some((radius - inset).max(0.0)), shadow: None, ocg: None, anchor: None,
    });
    let mut children = vec![primitive_to_render_node(&outline, PageTokens::FIRST)];
    if let Some(color) = &shape.tick {
        let [a, b, c] = TICK.map(|(fx, fy)| format!("{} {}", x + fx * w, y + fy * h));
        let tick = CanvasPrimitive::Path(CanvasPath {
            d: format!("M {a} L {b} L {c}"),
            fill: None, stroke: Some(color.clone()), fill_rule: None,
            stroke_width: Some(TICK_STROKE * w), stroke_dash: None, line_cap: Some("round".to_string()), ocg: None,
        });
        children.push(primitive_to_render_node(&tick, PageTokens::FIRST));
    }
    RenderNode::Box(RenderBox { tag: None, ocg: None,
        x, y, width: w, height: h,
        fill: None, border_width: 0.0, border_color: None, radius: 0.0,
        opacity: 1.0, shadow: None, debug_self: false,
        children,
    })
}

fn layer_to_render_node(layer: &CanvasLayer, tokens: PageTokens) -> RenderNode {
    let children = layer.children.iter()
        .map(|p| primitive_to_render_node(p, tokens))
        .collect();
    // In a tagged section a layer is decoration, as a header is, unless its `alt` says what it shows: then it is one
    // figure, read where the layer is written.
    let tag = crate::layout::tagging().then(|| {
        let kind = match layer.alt.as_deref().map(str::trim) {
            Some(alt) if !alt.is_empty() => TagKind::Figure(alt.to_string()),
            _ => TagKind::Artifact,
        };
        Box::new(Tag { id: 0, kind })
    });
    let drawn = RenderNode::CanvasLayer(RenderCanvasLayer { tag,
        transform: layer.transform,
        clip:      layer.clip.map(|[x, y, w, h]| RenderCanvasClip { x, y, w, h, border_radius: 0.0 }),
        opacity:   layer.opacity.unwrap_or(1.0).clamp(0.0, 1.0),
        children,
    });
    crate::layout::in_group(drawn, layer.ocg, 0.0, 0.0, 0.0, 0.0)
}

/// Stamp layers onto the render pages produced by `layout_page`.
///
/// When `prepend = true` (underlays) the layer's render node is inserted at
/// index 0 of the target page's node list so it paints beneath layout content.
/// Underlays are inserted in **reverse** document order so that the first layer
/// in the document ends up at index 0 after all inserts.
///
/// When `prepend = false` (overlays) the layer is appended.
///
/// `pages` must be the pages of a single section, which have `numbers`.  `first`, `last` and ranges count the pages
/// of this slice, and `odd` and `even` follow their printed numbers (`page_scope_indices`).
pub(crate) fn apply_canvas_layers(
    pages:   &mut [RenderPage],
    layers:  &[CanvasLayer],
    prepend: bool,
    numbers: &SectionNumbers,
) {
    let n = pages.len();
    if n == 0 || layers.is_empty() { return; }

    if prepend {
        for layer in layers.iter().rev() {
            for i in page_scope_indices(&layer.page, n, numbers.first) {
                let node = layer_to_render_node(layer, PageTokens::new(numbers, i));
                pages[i].nodes.insert(0, node);
            }
        }
    } else {
        for layer in layers {
            for i in page_scope_indices(&layer.page, n, numbers.first) {
                let node = layer_to_render_node(layer, PageTokens::new(numbers, i));
                pages[i].nodes.push(node);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn checkbox(tick: Option<&str>) -> Shape {
        Shape {
            kind: ShapeKind::Checkbox, fill: None, stroke: Some("#737373".into()), stroke_width: Some(1.0),
            stroke_dash: None, tick: tick.map(str::to_string),
        }
    }

    #[test]
    fn a_rotation_takes_the_engines_sine_and_cosine_at_every_half_degree() {
        // The platform's sin and cos differ from them in the last digit at some of these angles.
        for step in 0..720 {
            let deg = step as f32 / 2.0;
            let (sin, cos) = crate::angles::sin_cos(deg.to_radians());
            let (sin, cos) = (sin as f32, cos as f32);
            let [a, b, c, d, _, _] = rotation(deg, 0.0, 0.0);
            assert_eq!([a, b, c, d], [cos, sin, -sin, cos], "{deg}");
        }
    }

    #[test]
    fn a_huge_rotation_turns_as_its_angle_within_a_turn_does() {
        let huge = rotation(1e30, 100.0, 100.0);
        assert!(huge.iter().all(|n| n.is_finite()), "{huge:?}");
        assert_eq!(huge, rotation(1e30_f32 % 360.0, 100.0, 100.0));
    }

    #[test]
    fn an_open_checkbox_is_an_outline_that_ends_where_its_box_does() {
        let RenderNode::Box(drawn) = draw_flow_shape(&checkbox(None), 2.0, 10.0, 20.0, 10.0, 10.0) else { panic!("a box") };
        assert_eq!(drawn.children.len(), 1);
        let RenderNode::CanvasRect(outline) = &drawn.children[0] else { panic!("a rect") };
        // The stroke is centered on the edge, so a stroke of 1 puts the rect half of it inside on each side.
        assert_eq!((outline.x, outline.y, outline.w, outline.h), (10.5, 20.5, 9.0, 9.0));
        assert_eq!((outline.fill.clone(), outline.stroke.as_deref(), outline.border_radius), (None, Some("#737373"), 1.5));
    }

    #[test]
    fn a_checked_checkbox_has_a_tick_of_three_points_inside_the_box_in_the_color_of_the_tick() {
        let RenderNode::Box(drawn) = draw_flow_shape(&checkbox(Some("#1a1a1a")), 2.0, 0.0, 0.0, 10.0, 10.0) else { panic!("a box") };
        assert_eq!(drawn.children.len(), 2);
        let RenderNode::CanvasPath(tick) = &drawn.children[1] else { panic!("a path") };
        assert_eq!(tick.stroke.as_deref(), Some("#1a1a1a"));
        assert_eq!((tick.fill.clone(), tick.line_cap), (None, 1));
        let numbers: Vec<f32> = tick.d.split_whitespace().filter_map(|word| word.parse().ok()).collect();
        assert_eq!(numbers.len(), 6);
        assert!(numbers.iter().all(|n| (0.0..=10.0).contains(n)), "{}", tick.d);
    }
}
