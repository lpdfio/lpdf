//! The `<chart>` of the layout: what it says (`ChartSpec`), its series and categories once they are read (`ChartData`),
//! and how it is drawn (`draw`).
//!
//! A chart is written like a table: `<series>` are its columns, each `<category>` a row and each `<value>` a cell. They
//! stay nodes of the tree until the data is bound, so that `data-source` repeats them as it repeats any element, and
//! are then read into a `ChartData` (`lower`), which the layout draws: a static chart when it is parsed, a bound one
//! right after its data is bound, and one with data attributes rendered without data when it is laid out. The engine
//! draws the chart as the rects, lines and text it already draws, by fixed rules for the axis, the steps, the labels
//! and the legend: bars as one node of rects for each color (`RenderBars`), the lines and areas of a series as one
//! node of runs of points (`RenderPolylines`), and the slices of a pie or a donut as one node of arcs for each color
//! (`RenderSectors`).

use crate::angles::sin_cos;
use crate::layout::{text_width, ELLIPSIS};
use crate::parse::{Attrs, Detail, Node, NodeKind};
use crate::render::{
    PolylinePaint, RenderBars, RenderBox, RenderCanvasRect, RenderLine, RenderNode, RenderPolylines, RenderSectors,
    RenderText,
};
use crate::tokens::{words_of, Tokens};

/// The most categories a chart holds, counted after the data is bound.
pub(crate) const MAX_CATEGORIES: usize = 10_000;
/// The most series a chart holds, counted after the data is bound.
pub(crate) const MAX_SERIES: usize = 100;
/// The farthest from zero a value, a stack's total, `min` and `max` reach. Every whole number up to it is exact as a
/// float, so every step and label is written as it is, and a hundred of them stacked are still far from overflowing.
pub(crate) const MAX_VALUE: f64 = 1e15;
/// The share of the chart's height a legend above or below the plot takes at most.
const LEGEND_SHARE: f32 = 0.5;

/// The fixed palette the series take their colors from, in order, when they set none. It starts over past the eighth.
pub(crate) const PALETTE: [&str; 8] = [
    "#1763cf", "#e8590c", "#2f9e44", "#c2255c", "#6741d9", "#0c8599", "#f59f00", "#868e96",
];

/// The most lines a category label wraps onto before it ends in an ellipsis.
const LABEL_LINES: usize = 3;
/// The share of a category's room between it and the next, when `category-gap` sets none.
const CATEGORY_GAP_SHARE: f32 = 0.25;
/// The gap between the bars of a category, as a share of a bar, when `bar-gap` sets none.
const BAR_GAP_SHARE: f32 = 0.1;
/// The distance between lines of the chart's text, as a factor of its size.
const LINE_HEIGHT: f32 = 1.2;
/// The thickness of a gridline and of the zero line, in pt.
const GRIDLINE: f32 = 0.5;
const ZERO_LINE: f32 = 0.75;
/// The most decimals a value is written with when the chart sets none and it was written with more.
const MAX_WRITTEN_DECIMALS: u8 = 12;
/// The width of the lines of a line and an area chart, and of a sparkline's, in pt, when `stroke-width` sets none.
const LINE_WIDTH: f32 = 1.5;
const SPARKLINE_WIDTH: f32 = 1.0;
/// How strong an area's fill is, from 0 to 1: the gridlines, and an area behind it, show through.
const AREA_OPACITY: f32 = 0.3;
/// How much wider than its line a value with no value next to it is drawn, as a dot: as wide as the line, it
/// would hardly show.
const DOT_SCALE: f32 = 2.5;
/// The steps a line's category labels are written at: every label, or every 2nd, 3rd or 5th.
const LABEL_STEPS: [usize; 4] = [1, 2, 3, 5];
/// The hole of a donut as a share of its size, when `hole` sets none, and the most and the least it can be.
const HOLE: f32 = 0.6;
const HOLE_LEAST: f64 = 0.1;
const HOLE_MOST: f64 = 0.9;

/// The kind of chart: `type`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChartKind {
    Bar,
    Line,
    Area,
    Pie,
    Donut,
    Sparkline,
}

impl ChartKind {
    /// How an error names a chart of this kind.
    fn named(self) -> &'static str {
        match self {
            ChartKind::Bar => "a bar chart",
            ChartKind::Line => "a line chart",
            ChartKind::Area => "an area chart",
            ChartKind::Pie => "a pie chart",
            ChartKind::Donut => "a donut chart",
            ChartKind::Sparkline => "a sparkline",
        }
    }
}

/// The kinds that write text: every kind but a sparkline, which draws its line alone.
const WITH_TEXT: &[ChartKind] = &[ChartKind::Bar, ChartKind::Line, ChartKind::Area, ChartKind::Pie, ChartKind::Donut];
/// The kinds with a value axis, whose steps and value labels are numbers written with the chart's marks, prefix and
/// suffix. A pie and a donut write only shares, with the decimal mark alone (`share_text`).
const WITH_AXIS: &[ChartKind] = &[ChartKind::Bar, ChartKind::Line, ChartKind::Area];

/// The attributes of a `<chart>` that only some kinds use, and the kinds that use each. Any other kind refuses it,
/// since there it would do nothing. An attribute not listed is used by every kind.
const USED_BY: &[(&str, &[ChartKind])] = &[
    ("direction", &[ChartKind::Bar]),
    ("stacked", &[ChartKind::Bar, ChartKind::Area]),
    ("prefix", WITH_AXIS),
    ("suffix", WITH_AXIS),
    ("decimals", WITH_TEXT),
    ("min", &[ChartKind::Bar, ChartKind::Line, ChartKind::Area, ChartKind::Sparkline]),
    ("max", &[ChartKind::Bar, ChartKind::Line, ChartKind::Area, ChartKind::Sparkline]),
    ("thousands-mark", WITH_AXIS),
    ("decimal-mark", WITH_TEXT),
    ("gap", WITH_TEXT),
    ("bar-gap", &[ChartKind::Bar]),
    ("category-gap", &[ChartKind::Bar]),
    ("legend", WITH_TEXT),
    ("value-labels", WITH_AXIS),
    ("stroke-width", &[ChartKind::Line, ChartKind::Area, ChartKind::Sparkline]),
    ("hole", &[ChartKind::Donut]),
    ("hole-text", &[ChartKind::Donut]),
    ("data-hole-text", &[ChartKind::Donut]),
    ("font", WITH_TEXT),
    ("font-size", WITH_TEXT),
];

/// The attributes of a `<category>` that only some kinds use: a label is written beside the axis or in the legend of
/// a pie or a donut, and a color colors a slice, or the bar of a bar chart of one series (`check_category_color`).
const CATEGORY_USED_BY: &[(&str, &[ChartKind])] = &[
    ("label", WITH_TEXT),
    ("data-label", WITH_TEXT),
    ("color", &[ChartKind::Bar, ChartKind::Pie, ChartKind::Donut]),
    ("data-color", &[ChartKind::Bar, ChartKind::Pie, ChartKind::Donut]),
];

/// What an error says a category's color is for.
const CATEGORY_COLOR_IS_FOR: &str = "a pie or a donut chart, or a bar chart of one series";

/// How an error names the kinds an attribute is for: `a bar or an area chart`, `a line or an area chart, or a
/// sparkline`.
fn kinds_named(kinds: &[ChartKind]) -> String {
    let charts: Vec<&str> = kinds
        .iter()
        .filter_map(|kind| match kind {
            ChartKind::Bar => Some("a bar"),
            ChartKind::Line => Some("a line"),
            ChartKind::Area => Some("an area"),
            ChartKind::Pie => Some("a pie"),
            ChartKind::Donut => Some("a donut"),
            ChartKind::Sparkline => None,
        })
        .collect();
    let charts = match charts.as_slice() {
        [] => String::new(),
        [one] => format!("{one} chart"),
        [rest @ .., last] => format!("{} or {last} chart", rest.join(", ")),
    };
    match (charts.is_empty(), kinds.contains(&ChartKind::Sparkline)) {
        (_, false) => charts,
        (true, true) => ChartKind::Sparkline.named().to_string(),
        (false, true) => format!("{charts}, or {}", ChartKind::Sparkline.named()),
    }
}

/// The kinds `table` says use `name`, or `None` when every kind does.
fn used_by(table: &[(&str, &'static [ChartKind])], name: &str) -> Option<&'static [ChartKind]> {
    table.iter().find(|(attr, _)| *attr == name).map(|(_, kinds)| *kinds)
}

/// Whether a chart of `kind` uses its attribute `name`.
fn uses(kind: ChartKind, name: &str) -> bool {
    used_by(USED_BY, name).is_none_or(|kinds| kinds.contains(&kind))
}

/// Refuse an attribute of a `<chart>` that its kind doesn't use.
fn check_used(kind: ChartKind, name: &str) -> Result<(), String> {
    match used_by(USED_BY, name) {
        Some(kinds) if !kinds.contains(&kind) => {
            Err(format!("{name} is for {}, and this is {}", kinds_named(kinds), kind.named()))
        }
        _ => Ok(()),
    }
}

/// Refuse an attribute a `<category>` is written with that a chart of its kind doesn't use: a color but in a bar
/// chart, a pie or a donut, and a label in a sparkline. A bar chart's categories are checked again once its series
/// are known (`check_category_color`).
pub(crate) fn check_category_attr(spec: &ChartSpec, name: &str) -> Result<(), String> {
    match used_by(CATEGORY_USED_BY, name) {
        Some(kinds) if !kinds.contains(&spec.kind) => {
            let is_for = if name.ends_with("color") { CATEGORY_COLOR_IS_FOR.to_string() } else { kinds_named(kinds) };
            Err(format!("{name} on a category is for {is_for}, and this is {}", spec.kind.named()))
        }
        _ => Ok(()),
    }
}

/// Where the legend goes: `legend`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Legend {
    Bottom,
    Top,
    Right,
    None,
}

/// The characters a number is written with: between the groups of three digits, if any, and before the decimals.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Marks {
    pub thousands: Option<char>,
    pub decimal:   char,
}

/// A value of a chart, and the decimals it was written with, which its label keeps when the chart sets none.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Number {
    pub value:    f64,
    pub decimals: u8,
}

/// A series: its entry in the legend and its color, `None` for the palette's.
#[derive(Debug, Clone, PartialEq)]
pub struct Series {
    pub label: String,
    pub color: Option<String>,
}

/// A category: its label, its color, which a chart of one series gives its bar, and a value for each series, `None`
/// where there is no value.
#[derive(Debug, Clone, PartialEq)]
pub struct Category {
    pub label:  String,
    pub color:  Option<String>,
    pub values: Vec<Option<Number>>,
}

/// The series and the categories of a chart, read from its children.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ChartData {
    /// Empty for a chart that writes no `<series>`, which has one.
    pub series:     Vec<Series>,
    pub categories: Vec<Category>,
}

/// What a `<chart>` says, besides its box: the node keeps the width, the height, the gap, the font and the color.
#[derive(Debug, Clone, PartialEq)]
pub struct ChartSpec {
    pub kind:         ChartKind,
    pub horizontal:   bool,
    pub stacked:      bool,
    pub prefix:       String,
    pub suffix:       String,
    pub decimals:     Option<u8>,
    pub min:          Option<f64>,
    pub max:          Option<f64>,
    pub marks:        Marks,
    pub bar_gap:      Option<f32>,
    pub category_gap: Option<f32>,
    pub legend:       Option<Legend>,
    pub value_labels: bool,
    /// The width of the lines of a line, an area and a sparkline: `None` for the default of the kind.
    pub stroke_width: Option<f32>,
    /// A donut's hole as a share of its size, from 0.1 to 0.9.
    pub hole:         f32,
    /// The text in a donut's hole, as the template or the data writes it.
    pub hole_text:    Option<String>,
    /// A sparkline's own `color`, which its line takes, as it has no text for it to color: `None` for the palette's
    /// first. A color the chart inherits doesn't count.
    pub line_color:   Option<String>,
    /// What the chart shows, for a tagged PDF; empty marks it as decoration.
    pub alt:          Option<String>,
    /// The color of the gridlines: the `line` color of the tokens.
    pub grid_color:   String,
    /// The series and categories once read (`lower`); `None` while they are the node's children.
    pub data:         Option<ChartData>,
}

/// What a `<series>` or a `<category>` adds to its node: its label, and a category's values once its `<value>` children
/// are read (`fold_values`), so a chart of many categories keeps numbers and not a node for each value.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ChartPart {
    pub label:      String,
    pub values:     Option<Vec<Option<Number>>>,
    /// The path `data-color` read a category's color from, which an error names when the chart can't use the color.
    pub color_path: Option<String>,
}

impl ChartSpec {
    /// Whether the chart is a pie or a donut: a slice for each category, with no axis.
    fn is_slices(&self) -> bool {
        matches!(self.kind, ChartKind::Pie | ChartKind::Donut)
    }
}

// ── Reading ───────────────────────────────────────────────────────────────────

/// Read the attributes of a `<chart>` that its node doesn't keep. `width`, `gap`, `font`, `font-size` and `color` are
/// read with the box attributes, and `height` by the parser.
pub(crate) fn read_spec(a: &impl Attrs, tokens: &Tokens) -> Result<ChartSpec, String> {
    let kind = match a.get("type") {
        Some("bar") => ChartKind::Bar,
        Some("line") => ChartKind::Line,
        Some("area") => ChartKind::Area,
        Some("pie") => ChartKind::Pie,
        Some("donut") => ChartKind::Donut,
        Some("sparkline") => ChartKind::Sparkline,
        Some(other) => {
            return Err(format!("invalid chart type '{other}': expected bar, line, area, pie, donut or sparkline"));
        }
        None => return Err("missing required attribute 'type'".into()),
    };
    let mut spec = ChartSpec {
        kind,
        horizontal:   false,
        stacked:      false,
        prefix:       String::new(),
        suffix:       String::new(),
        decimals:     None,
        min:          None,
        max:          None,
        marks:        Marks { thousands: Some(','), decimal: '.' },
        bar_gap:      None,
        category_gap: None,
        legend:       None,
        value_labels: false,
        stroke_width: None,
        hole:         HOLE,
        hole_text:    None,
        line_color:   None,
        alt:          None,
        grid_color:   tokens.resolve_color("line")?,
        data:         None,
    };
    for (name, v) in a.each() {
        check_used(kind, name)?;
        match name {
            "hole"           => spec.hole = read_hole(v)?,
            "hole-text"      => spec.hole_text = Some(v.to_string()),
            "direction" => spec.horizontal = match v {
                "vertical"   => false,
                "horizontal" => true,
                other        => return Err(format!("invalid direction '{other}': expected vertical or horizontal")),
            },
            "stacked"        => spec.stacked = v == "true",
            "stroke-width"   => spec.stroke_width = Some(read_stroke_width(v)?),
            "color" if kind == ChartKind::Sparkline => spec.line_color = Some(tokens.resolve_color(v)?),
            "prefix"         => spec.prefix = v.to_string(),
            "suffix"         => spec.suffix = v.to_string(),
            "decimals"       => spec.decimals = Some(read_decimals(v)?),
            "min"            => spec.min = Some(read_bound("min", v)?),
            "max"            => spec.max = Some(read_bound("max", v)?),
            "thousands-mark" => spec.marks.thousands = read_mark("thousands-mark", v, true)?,
            "decimal-mark"   => spec.marks.decimal = read_mark("decimal-mark", v, false)?.unwrap_or('.'),
            "bar-gap"        => spec.bar_gap = Some(tokens.resolve_space(v)?),
            "category-gap"   => spec.category_gap = Some(tokens.resolve_space(v)?),
            "legend"         => spec.legend = Some(match v {
                "bottom" => Legend::Bottom,
                "top"    => Legend::Top,
                "right"  => Legend::Right,
                "none"   => Legend::None,
                other    => return Err(format!("invalid legend '{other}': expected bottom, top, right or none")),
            }),
            "value-labels"   => spec.value_labels = v == "true",
            "alt"            => spec.alt = Some(v.to_string()),
            _ => {}
        }
    }
    // A pie and a donut group no digits, as a share is 100 at most, so their decimal mark can be the comma.
    if uses(kind, "thousands-mark") && spec.marks.thousands == Some(spec.marks.decimal) {
        return Err(format!(
            "thousands-mark and decimal-mark are both '{}', which would make 1234.5 unreadable: give them two characters",
            spec.marks.decimal
        ));
    }
    Ok(spec)
}

/// A `hole`: a plain number from 0.1 to 0.9.
fn read_hole(v: &str) -> Result<f32, String> {
    match read_number(v) {
        Ok(Some(number)) if (HOLE_LEAST..=HOLE_MOST).contains(&number.value) => Ok(number.value as f32),
        _ => Err(format!("invalid hole '{v}': expected a number from {HOLE_LEAST} to {HOLE_MOST}, such as 0.6")),
    }
}

/// A `stroke-width`: a length of zero or more, as on a layer's shapes. Zero draws no line.
fn read_stroke_width(v: &str) -> Result<f32, String> {
    crate::parse::parse_measurement(v)
        .ok()
        .filter(|width| *width >= 0.0)
        .ok_or_else(|| format!("invalid stroke-width '{v}': expected a length of zero or more, such as 1.5pt"))
}

/// Refuse a `<series>` in a chart of a kind that has one series: a pie, a donut and a sparkline.
pub(crate) fn check_series(spec: &ChartSpec) -> Result<(), String> {
    match spec.kind {
        ChartKind::Pie | ChartKind::Donut | ChartKind::Sparkline => {
            Err(format!("{} has one series, and takes no <series>", spec.kind.named()))
        }
        _ => Ok(()),
    }
}

fn read_decimals(v: &str) -> Result<u8, String> {
    v.parse::<u8>().ok().filter(|d| *d <= 6).ok_or_else(|| format!("invalid decimals '{v}': expected a whole number from 0 to 6"))
}

fn read_bound(name: &str, v: &str) -> Result<f64, String> {
    match read_number(v) {
        Ok(Some(number)) if number.value.abs() > MAX_VALUE => Err(format!(
            "{name} '{}' is past what a chart holds: {}", shown(number.value), past_the_limit(),
        )),
        Ok(Some(number)) => Ok(number.value),
        _ => Err(format!("invalid {name} '{v}': expected a number, such as 100 or -50")),
    }
}

/// The end of the error for a number past `MAX_VALUE`.
fn past_the_limit() -> String {
    format!("a chart holds values of {} at most, either side of zero", group_digits(&format!("{MAX_VALUE}"), Some(',')))
}

/// A number in an error: in full, or with an exponent past `MAX_VALUE`, where its digits would run on.
fn shown(value: f64) -> String {
    if value.abs() > MAX_VALUE { format!("{value:e}") } else { format!("{value}") }
}

/// One character, or none where `empty` lets the mark be left out.
fn read_mark(name: &str, v: &str, empty: bool) -> Result<Option<char>, String> {
    let mut chars = v.chars();
    match (chars.next(), chars.next()) {
        (None, _) if empty => Ok(None),
        (Some(c), None) => Ok(Some(c)),
        _ if empty => Err(format!("invalid {name} '{v}': expected one character, or none")),
        _ => Err(format!("invalid {name} '{v}': expected one character")),
    }
}

/// The value a `<value>`'s text is: a plain number, such as `41200`, `-3.5` or `0.25`, or `None` for no text, which is
/// no value. Anything else, such as `41,200`, `$41200` or `12%`, is an error that says what to write.
pub(crate) fn read_number(text: &str) -> Result<Option<Number>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
    let plain = !(whole.is_empty() && fraction.is_empty())
        && whole.bytes().all(|b| b.is_ascii_digit())
        && fraction.bytes().all(|b| b.is_ascii_digit());
    match text.parse::<f64>() {
        Ok(value) if plain && value.is_finite() => Ok(Some(Number {
            value,
            decimals: u8::try_from(fraction.len()).unwrap_or(u8::MAX).min(MAX_WRITTEN_DECIMALS),
        })),
        _ => Err(format!(
            "'{text}' is not a plain number: write digits, with a - before them for a negative value and a . before \
             the decimals, such as 41200 or -3.5, and leave marks, currency and % to the chart's prefix and suffix"
        )),
    }
}

/// A number of the data as the text of a `<value>`: as it is, with no exponent, which a plain number has none of.
pub(crate) fn plain_number(number: &serde_json::Number) -> String {
    if let Some(whole) = number.as_i64() {
        return whole.to_string();
    }
    if let Some(whole) = number.as_u64() {
        return whole.to_string();
    }
    // Rust writes a float in full, without an exponent: 1e-7 is 0.0000001.
    number.as_f64().map(|value| value.to_string()).unwrap_or_default()
}

// ── Lowering ──────────────────────────────────────────────────────────────────

/// The words of a `<value>` node: what its text, or its data, says.
fn value_text(node: &Node) -> String {
    node.text_runs.iter().map(|run| run.text.as_str()).collect()
}

/// What a `<series>`, a `<category>` or a `<value>` node adds: its label, and its values once they are read.
fn part(node: &Node) -> Option<&ChartPart> {
    match node.detail.as_deref() {
        Some(Detail::ChartPart(part)) => Some(part),
        _ => None,
    }
}

/// The values of the `<value>` children of a `<category>`, in order: the number each one's text is, or the numbers of a
/// list the data repeats one of, which the binding read (`data::bind_values`).
fn values_of(category: &Node) -> Result<Vec<Option<Number>>, String> {
    let mut values = Vec::with_capacity(category.children.len());
    for value in &category.children {
        match part(value).and_then(|part| part.values.as_ref()) {
            Some(list) => values.extend_from_slice(list),
            None => values.push(read_number(&value_text(value)).map_err(|e| format!("<value>: {e}"))?),
        }
    }
    Ok(values)
}

/// Read the `<value>` children of a `<category>` into its numbers, which the chart keeps in their place.
pub(crate) fn fold_values(category: &mut Node) -> Result<(), String> {
    if part(category).is_some_and(|part| part.values.is_some()) {
        return Ok(());
    }
    let values = values_of(category)?;
    category.children = Vec::new();
    match category.detail.as_deref_mut() {
        Some(Detail::ChartPart(part)) => part.values = Some(values),
        _ => {
            let part = ChartPart { values: Some(values), ..ChartPart::default() };
            category.detail = Some(Box::new(Detail::ChartPart(part)));
        }
    }
    Ok(())
}

/// The spec of a `<chart>` node.
pub(crate) fn spec_of(node: &Node) -> Option<&ChartSpec> {
    match node.detail.as_deref() {
        Some(Detail::Chart(spec)) => Some(spec),
        _ => None,
    }
}

/// The series and categories of a `<chart>` node, read from its children: what `lower` keeps.
fn read_data(node: &Node) -> Result<ChartData, String> {
    let spec = spec_of(node).ok_or("a chart without its attributes")?;
    let mut data = ChartData::default();
    for child in &node.children {
        let label = part(child).map(|part| part.label.clone()).unwrap_or_default();
        match child.kind {
            NodeKind::ChartSeries => data.series.push(Series { label, color: child.color.clone() }),
            NodeKind::ChartCategory => {
                let values = match part(child).and_then(|part| part.values.clone()) {
                    Some(values) => values,
                    None => values_of(child)?,
                };
                let category = Category { label, color: child.color.clone(), values };
                // The series come first, so they are all known here. A color the data gave is named by its path.
                if let Some(path) = part(child).and_then(|part| part.color_path.as_deref()) {
                    let attr = format!("data-color=\"{path}\"");
                    check_category_color(spec, data.series.len(), &category, data.categories.len(), &attr)?;
                }
                data.categories.push(category);
            }
            _ => {}
        }
    }
    check(spec, &data)?;
    Ok(data)
}

/// Keep on a `<category>` the path its color was read from, once `data-color` has set it.
pub(crate) fn color_from_data(category: &mut Node, path: &str) {
    if category.kind != NodeKind::ChartCategory {
        return;
    }
    match category.detail.as_deref_mut() {
        Some(Detail::ChartPart(part)) => part.color_path = Some(path.to_owned()),
        _ => {
            let part = ChartPart { color_path: Some(path.to_owned()), ..ChartPart::default() };
            category.detail = Some(Box::new(Detail::ChartPart(part)));
        }
    }
}

/// Refuse the color of a category where the chart doesn't use it: in a bar chart of two series or more, whose bars
/// take the colors of their series, and on a kind whose categories take no color, which `check_category_attr`
/// refuses where it is written. `series` is the count of the chart's `<series>`, and `attr` names the attribute
/// the color came from.
fn check_category_color(
    spec: &ChartSpec, series: usize, category: &Category, index: usize, attr: &str,
) -> Result<(), String> {
    if category.color.is_none() {
        return Ok(());
    }
    let this = match spec.kind {
        ChartKind::Pie | ChartKind::Donut => return Ok(()),
        ChartKind::Bar if series <= 1 => return Ok(()),
        ChartKind::Bar => format!("a bar chart of {series} series"),
        kind => kind.named().to_string(),
    };
    Err(format!("{attr} on {} is for {CATEGORY_COLOR_IS_FOR}, and this is {this}", category_name(category, index)))
}

/// Read the series and categories of a `<chart>` node into its spec, and drop its children: what the layout draws.
pub(crate) fn lower(node: &mut Node) -> Result<(), String> {
    // A chart that reads no data was read when it was parsed.
    if spec_of(node).is_some_and(|spec| spec.data.is_some()) {
        return Ok(());
    }
    let data = read_data(node).map_err(|e| format!("<chart>: {e}"))?;
    node.children = Vec::new();
    if let Some(Detail::Chart(spec)) = node.detail.as_deref_mut() {
        spec.data = Some(data);
    }
    Ok(())
}

/// The series and categories the layout draws: those `lower` read, or else read from the children now, for a chart
/// with data attributes rendered without data.
pub(crate) fn data_of(node: &Node) -> Result<std::borrow::Cow<'_, ChartData>, String> {
    match spec_of(node).and_then(|spec| spec.data.as_ref()) {
        Some(data) => Ok(std::borrow::Cow::Borrowed(data)),
        None => read_data(node).map(std::borrow::Cow::Owned).map_err(|e| format!("<chart>: {e}")),
    }
}

/// How a category is named in an error: by its label, or by its place.
fn category_name(category: &Category, index: usize) -> String {
    if category.label.is_empty() { format!("category {}", index + 1) } else { format!("category '{}'", category.label) }
}

/// Refuse what the chart can't draw, once its series and categories are known.
pub(crate) fn check(spec: &ChartSpec, data: &ChartData) -> Result<(), String> {
    if data.series.len() > MAX_SERIES {
        return Err(too_many("series", MAX_SERIES, data.series.len()));
    }
    if data.categories.len() > MAX_CATEGORIES {
        return Err(too_many("categories", MAX_CATEGORIES, data.categories.len()));
    }
    let series = data.series.len().max(1);
    for (index, category) in data.categories.iter().enumerate() {
        if category.values.len() != series {
            return Err(format!(
                "{} has {} value{}, and the chart has {series} series: a category holds a value for each series, in \
                 their order",
                category_name(category, index), category.values.len(), if category.values.len() == 1 { "" } else { "s" },
            ));
        }
        check_category_color(spec, data.series.len(), category, index, "color")?;
        if let Some(number) = category.values.iter().flatten().find(|number| number.value.abs() > MAX_VALUE) {
            return Err(format!(
                "{} has the value {}, and {}", category_name(category, index), shown(number.value), past_the_limit(),
            ));
        }
        if spec.stacked
            && let Some(number) = category.values.iter().flatten().find(|number| number.value < 0.0)
        {
            return Err(format!(
                "{} has the value {}, and a stacked chart can't hold a negative value",
                category_name(category, index), number.value,
            ));
        }
        if spec.is_slices()
            && let Some(number) = category.values.iter().flatten().find(|number| number.value < 0.0)
        {
            return Err(format!(
                "{} has the value {}, and {} can't hold a negative value",
                category_name(category, index), number.value, spec.kind.named(),
            ));
        }
        let total: f64 = category.values.iter().flatten().map(|number| number.value).sum();
        if spec.stacked && total > MAX_VALUE {
            return Err(format!(
                "the values of {} total {}, and {}", category_name(category, index), shown(total), past_the_limit(),
            ));
        }
    }
    if spec.is_slices() && slices_total(data) <= 0.0 {
        return Err(format!(
            "the values of {} add up to zero, so there is no whole to share into slices", spec.kind.named(),
        ));
    }
    Ok(())
}

/// What the slices of a pie or a donut add up to: the sum of the values, which are not negative, in the order of the
/// categories, so a running sum of them ends on exactly the total.
fn slices_total(data: &ChartData) -> f64 {
    data.categories.iter().filter_map(|category| category.values.first().copied().flatten()).map(|n| n.value).sum()
}

/// The error for more parts than a chart holds.
pub(crate) fn too_many(parts: &str, most: usize, found: usize) -> String {
    format!("a chart holds {} {parts} at most, and this one has {}", thousands(most), thousands(found))
}

/// The error for a list of the data that repeats more parts than a chart holds.
pub(crate) fn too_many_in_data(parts: &str, most: usize, path: &str, found: usize) -> String {
    format!("a chart holds {} {parts} at most; the data of '{path}' gives {}", thousands(most), thousands(found))
}

/// A count with a comma between its groups of three digits, for an error.
fn thousands(count: usize) -> String {
    group_digits(&count.to_string(), Some(','))
}

// ── Numbers ───────────────────────────────────────────────────────────────────

/// `digits` with `mark` between its groups of three, from the right.
fn group_digits(digits: &str, mark: Option<char>) -> String {
    let Some(mark) = mark else { return digits.to_string() };
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, c) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(mark);
        }
        out.push(c);
    }
    out
}

/// The digits of `value`, without its sign, with `decimals` decimals, rounded half up on the number as it reads: 72.25
/// to one decimal is 72.3, as a reader rounds it, where the float's own rounding gives the even 72.2.
fn fixed(value: f64, decimals: usize) -> String {
    // Rust writes the shortest digits that read back as the float, and never an exponent.
    let written = value.abs().to_string();
    let (whole, fraction) = written.split_once('.').unwrap_or((&written, ""));
    if fraction.len() <= decimals {
        return if decimals == 0 { whole.to_string() } else { format!("{whole}.{fraction:0<decimals$}") };
    }
    let mut digits: Vec<u8> = whole.bytes().chain(fraction.bytes().take(decimals)).collect();
    if fraction.as_bytes()[decimals] >= b'5' {
        let mut carry = true;
        for digit in digits.iter_mut().rev() {
            if *digit == b'9' {
                *digit = b'0';
            } else {
                *digit += 1;
                carry = false;
                break;
            }
        }
        if carry {
            digits.insert(0, b'1');
        }
    }
    let (whole, fraction) = digits.split_at(digits.len() - decimals);
    let whole = String::from_utf8_lossy(whole);
    if decimals == 0 { whole.into_owned() } else { format!("{whole}.{}", String::from_utf8_lossy(fraction)) }
}

/// `value` written with `decimals` decimals and the chart's marks, `prefix` before it and `suffix` after it, and a
/// minus before them all for a negative value: `-$1,200.50`.
pub(crate) fn format_number(value: f64, decimals: u8, spec: &ChartSpec) -> String {
    let fixed = fixed(value, usize::from(decimals));
    let (whole, fraction) = fixed.split_once('.').unwrap_or((&fixed, ""));
    // A value that rounds to zero is written without a sign.
    let negative = value < 0.0 && fixed.bytes().any(|b| b.is_ascii_digit() && b != b'0');
    let mut out = String::with_capacity(fixed.len() + spec.prefix.len() + spec.suffix.len() + 4);
    if negative {
        out.push('-');
    }
    out.push_str(&spec.prefix);
    out.push_str(&group_digits(whole, spec.marks.thousands));
    if !fraction.is_empty() {
        out.push(spec.marks.decimal);
        out.push_str(fraction);
    }
    out.push_str(&spec.suffix);
    out
}

// ── The value axis ────────────────────────────────────────────────────────────

/// The value axis: from `lo` to `hi` in steps of `step`, each written with `decimals` decimals.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Axis {
    pub lo:       f64,
    pub hi:       f64,
    pub step:     f64,
    pub decimals: u8,
}

/// The round step at or above `raw`: 1, 2 or 5 times a power of ten.
fn round_step(raw: f64) -> f64 {
    let power = 10f64.powf(raw.log10().floor());
    let factor = raw / power;
    let round = if factor <= 1.0 { 1.0 } else if factor <= 2.0 { 2.0 } else if factor <= 5.0 { 5.0 } else { 10.0 };
    round * power
}

/// The steps the axis aims for.
const STEPS: usize = 5;

/// The round step after `step`: 1 to 2, 2 to 5, 5 to 10.
fn next_step(step: f64) -> f64 {
    round_step(step * 1.5)
}

/// The decimals a step needs: none from 1 up, one for 0.5, two for 0.05.
fn step_decimals(step: f64) -> u8 {
    let power = step.log10().floor();
    if power >= 0.0 { 0 } else { (-power).min(f64::from(MAX_WRITTEN_DECIMALS)) as u8 }
}

impl Axis {
    /// The axis of values from `low` to `high`, with zero on it and about five steps, each at least `spacing` pt apart
    /// on an axis `length` pt long.
    pub(crate) fn fit(low: f64, high: f64, length: f32, spacing: f32) -> Axis {
        let low = low.min(0.0);
        let mut high = high.max(0.0);
        if high - low <= 0.0 {
            high = 1.0;
        }
        // The round step whose count is nearest five, the larger of two as near.
        let power = 10f64.powf(((high - low) / STEPS as f64).log10().floor());
        let mut axis = [0.1, 1.0, 10.0]
            .into_iter()
            .flat_map(|scale| [1.0, 2.0, 5.0].map(|round| round * power * scale))
            .map(|step| Axis::with_step(low, high, step))
            .min_by(|a, b| a.count().abs_diff(STEPS).cmp(&b.count().abs_diff(STEPS)).then(b.step.total_cmp(&a.step)))
            .expect("nine steps to choose from");
        // Fewer steps where the labels would crowd: as many as `spacing` lets the length hold, one at least, or two
        // when the values run either side of zero, where a larger step leaves no fewer.
        while axis.count() > 1 && f64::from(length) * axis.step / (axis.hi - axis.lo) < f64::from(spacing) {
            let larger = Axis::with_step(low, high, next_step(axis.step));
            if larger.count() >= axis.count() {
                break;
            }
            axis = larger;
        }
        axis
    }

    fn with_step(low: f64, high: f64, step: f64) -> Axis {
        // A small allowance, so a value that is a whole number of steps doesn't round up to one more.
        let lo = ((low / step) + 1e-9).floor() * step;
        let hi = ((high / step) - 1e-9).ceil() * step;
        Axis { lo, hi: if hi > lo { hi } else { lo + step }, step, decimals: step_decimals(step) }
    }

    /// The axis of a line, fitted to its values from `low` to `high`: from a round step under the lowest to one over
    /// the highest, 96 to 106 for values from 98 to 104, but not past zero where the values don't cross it, so a count
    /// never shows below zero. `min` and `max` only widen it, and `min` of zero brings it down to zero. About five
    /// steps, each at least `spacing` pt apart on an axis `length` pt long.
    pub(crate) fn fit_line(low: f64, high: f64, min: Option<f64>, max: Option<f64>, length: f32, spacing: f32) -> Axis {
        let span_low = min.map_or(low, |min| min.min(low));
        let span_high = max.map_or(high, |max| max.max(high));
        if span_high - span_low <= 0.0 && span_low == 0.0 {
            // Nothing but zero: from zero to one, as bars.
            return Axis::fit(0.0, 0.0, length, spacing);
        }
        // Values that are all the same take the round step of a fifth of their size, the line in the middle.
        let span = if span_high > span_low { span_high - span_low } else { span_low.abs() * 0.2 };
        let padded = |step: f64| Axis::padded(low, high, min, max, step);
        let power = 10f64.powf((span / STEPS as f64).log10().floor());
        let mut axis = [0.1, 1.0, 10.0]
            .into_iter()
            .flat_map(|scale| [1.0, 2.0, 5.0].map(|round| round * power * scale))
            .map(padded)
            .min_by(|a, b| a.count().abs_diff(STEPS).cmp(&b.count().abs_diff(STEPS)).then(b.step.total_cmp(&a.step)))
            .expect("nine steps to choose from");
        // Fewer steps where the labels would crowd, until a larger step leaves no fewer.
        while axis.count() > 1 && f64::from(length) * axis.step / (axis.hi - axis.lo) < f64::from(spacing) {
            let larger = padded(next_step(axis.step));
            if larger.count() >= axis.count() {
                break;
            }
            axis = larger;
        }
        axis
    }

    /// The axis of a line from `low` to `high` in steps of `step`, a step under and over them (`fit_line`).
    fn padded(low: f64, high: f64, min: Option<f64>, max: Option<f64>, step: f64) -> Axis {
        // A small allowance, so a value a hair past a whole number of steps doesn't take one more.
        let mut lo = (((low / step) - 1e-9).ceil() - 1.0) * step;
        let mut hi = (((high / step) + 1e-9).floor() + 1.0) * step;
        if low >= 0.0 {
            lo = lo.max(0.0);
        }
        if high <= 0.0 {
            hi = hi.min(0.0);
        }
        if let Some(min) = min {
            lo = lo.min(((min / step) + 1e-9).floor() * step);
        }
        if let Some(max) = max {
            hi = hi.max(((max / step) - 1e-9).ceil() * step);
        }
        Axis { lo, hi: if hi > lo { hi } else { lo + step }, step, decimals: step_decimals(step) }
    }

    /// How many steps the axis has.
    fn count(&self) -> usize {
        ((self.hi - self.lo) / self.step).round() as usize
    }

    /// The values of the steps, from the lowest.
    pub(crate) fn steps(&self) -> impl Iterator<Item = f64> + '_ {
        (0..=self.count()).map(|i| self.lo + i as f64 * self.step)
    }

    /// Where `value` is along an axis from `start` (its `lo`) to `end` (its `hi`).
    fn place(&self, value: f64, start: f32, end: f32) -> f32 {
        start + (end - start) * ((value - self.lo) / (self.hi - self.lo)) as f32
    }
}

// ── Text ──────────────────────────────────────────────────────────────────────

/// What the chart's text is set in.
#[derive(Debug, Clone, Copy)]
struct Type<'a> {
    font:  &'a str,
    size:  f32,
    color: &'a str,
}

impl Type<'_> {
    fn width(&self, text: &str) -> f32 {
        text_width(self.font, text, self.size)
    }

    fn line_height(&self) -> f32 {
        self.size * LINE_HEIGHT
    }

    /// A line of text, `x` its left edge, its center or its right edge as `align` says, `top` the top of its line.
    fn text(&self, content: String, x: f32, top: f32, align: &str) -> RenderNode {
        RenderNode::Text(RenderText {
            x, y: top, content,
            font: self.font.to_string(), size: self.size, color: self.color.to_string(),
            text_align: align.to_string(), line_width: 0.0, word_gap: 0.0,
        })
    }

    /// `text` shortened until it and an ellipsis fit in `width`: the text alone when it fits.
    fn shortened(&self, text: &str, width: f32) -> String {
        if self.width(text) <= width + 0.01 {
            return text.to_string();
        }
        let mut cut = text.trim_end().to_string();
        while !cut.is_empty() {
            cut.pop();
            let trimmed = cut.trim_end();
            if self.width(trimmed) + self.width(ELLIPSIS) <= width + 0.01 {
                return format!("{trimmed}{ELLIPSIS}");
            }
        }
        if self.width(ELLIPSIS) <= width + 0.01 { ELLIPSIS.to_string() } else { String::new() }
    }

    /// `text` wrapped at spaces into lines no wider than `width`, `lines` at most: the last one that holds what is
    /// left ends in an ellipsis, and so does a word wider than a whole line. A no-break space stays in its word.
    fn wrapped(&self, text: &str, width: f32, lines: usize) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut words = words_of(text).peekable();
        while let Some(word) = words.next() {
            let mut line = word.to_string();
            while let Some(next) = words.peek() {
                let longer = format!("{line} {next}");
                if self.width(&longer) > width + 0.01 {
                    break;
                }
                line = longer;
                words.next();
            }
            if out.len() + 1 == lines.max(1) {
                // The last line holds the rest, shortened.
                let rest: Vec<&str> = words.collect();
                let whole = if rest.is_empty() { line } else { format!("{line} {}", rest.join(" ")) };
                out.push(self.shortened(&whole, width));
                return out;
            }
            out.push(self.shortened(&line, width));
        }
        out
    }
}

// ── Drawing ───────────────────────────────────────────────────────────────────

/// The color of series `index`.
fn series_color(data: &ChartData, index: usize) -> &str {
    data.series.get(index).and_then(|s| s.color.as_deref()).unwrap_or(PALETTE[index % PALETTE.len()])
}

/// The color of the bar of series `series` in `category`: the category's own in a chart of one series.
fn bar_color<'a>(data: &'a ChartData, category: &'a Category, series: usize) -> &'a str {
    match (&category.color, data.series.len() <= 1) {
        (Some(color), true) => color,
        _ => series_color(data, series),
    }
}

/// Where the legend goes: where `legend` says, or beside a pie or a donut, or under a chart of two series or more. A
/// sparkline has none.
fn legend_place(spec: &ChartSpec, data: &ChartData) -> Legend {
    match spec.kind {
        ChartKind::Sparkline => Legend::None,
        ChartKind::Pie | ChartKind::Donut => spec.legend.unwrap_or(Legend::Right),
        _ => spec.legend.unwrap_or(if data.series.len() >= 2 { Legend::Bottom } else { Legend::None }),
    }
}

/// An entry of the legend: a swatch, a label that shortens to fit, and a tail that is always written after it, a
/// slice's share.
struct Entry<'a> {
    color: &'a str,
    label: &'a str,
    tail:  String,
}

/// The entries of the legend: a swatch of each series' color and its label, or of each slice's color and its label
/// and share.
fn legend_entries<'a>(spec: &ChartSpec, data: &'a ChartData) -> Vec<Entry<'a>> {
    if spec.is_slices() {
        let total = slices_total(data);
        return data.categories.iter().enumerate().map(|(index, category)| Entry {
            color: slice_color(category, index),
            label: category.label.as_str(),
            tail: category.values.first().copied().flatten().map_or_else(String::new, |n| share_text(n.value, total, spec)),
        }).collect();
    }
    let count = data.series.len().max(1);
    (0..count).map(|i| Entry {
        color: series_color(data, i),
        label: data.series.get(i).map_or("", |s| s.label.as_str()),
        tail: String::new(),
    }).collect()
}

/// The color of the slice of the category at `index`: its own, or the palette's in order, started over past the eighth.
fn slice_color(category: &Category, index: usize) -> &str {
    category.color.as_deref().unwrap_or(PALETTE[index % PALETTE.len()])
}

/// A slice's share of the whole as a percent, `22%`: a whole number unless `decimals` says otherwise, with the chart's
/// decimal mark. Written on its own, with no `prefix` or `suffix`, which belong to the values.
fn share_text(value: f64, total: f64, spec: &ChartSpec) -> String {
    let share = fixed(value / total * 100.0, usize::from(spec.decimals.unwrap_or(0)));
    let share = match share.split_once('.') {
        Some((whole, fraction)) => format!("{whole}{}{fraction}", spec.marks.decimal),
        None => share,
    };
    format!("{share}%")
}

/// A filled rectangle.
fn rect(x: f32, y: f32, w: f32, h: f32, color: &str) -> RenderNode {
    RenderNode::CanvasRect(RenderCanvasRect {
        x, y, w, h, fill: Some(color.to_string()), stroke: None, stroke_width: 0.0, stroke_dash: None,
        border_radius: 0.0, shadow: None,
    })
}

/// The bars of a chart, by color in the order each color is first drawn: one node and one fill for each color,
/// however many bars there are.
#[derive(Default)]
struct BarSets(Vec<RenderBars>);

impl BarSets {
    fn add(&mut self, color: &str, x: f32, y: f32, w: f32, h: f32) {
        match self.0.iter_mut().find(|set| set.fill == color) {
            Some(set) => set.rects.push([x, y, w, h]),
            None => self.0.push(RenderBars { fill: color.to_string(), rects: vec![[x, y, w, h]] }),
        }
    }

    fn drawn(self) -> impl Iterator<Item = RenderNode> {
        self.0.into_iter().map(RenderNode::Bars)
    }
}

/// A straight line.
fn line(x1: f32, y1: f32, x2: f32, y2: f32, color: &str, thickness: f32) -> RenderNode {
    RenderNode::Line(RenderLine { x1, y1, x2, y2, color: color.to_string(), thickness, dash: None })
}

/// The room a legend takes, and what it draws once placed.
struct LegendLayout {
    width:  f32,
    height: f32,
    /// Each entry: its swatch color, its label shortened to fit, and its place from the legend's top left.
    entries: Vec<(String, String, f32, f32)>,
}

/// The legend of `entries`: in rows that wrap at `width` and are centered in it, or, `in_column`, one entry a line in
/// a column at most `width` wide, `height` high at most. Entries past what fits give way to an ellipsis, in place of
/// the last that fits, and a legend with no room for a line has none.
fn legend_layout(entries: &[Entry], text: Type, width: f32, height: f32, in_column: bool) -> LegendLayout {
    let swatch = text.size * 0.8;
    let swatch_gap = text.size * 0.4;
    let between = text.size * 1.2;
    let lh = text.line_height();
    let room = (width - swatch - swatch_gap).max(0.0);
    let space = text.width(" ");
    let measured: Vec<(String, String, f32)> = entries.iter().map(|entry| {
        // The tail is always written, so the label shortens to what it leaves.
        let tail = if entry.tail.is_empty() { 0.0 } else { text.width(&entry.tail) };
        let apart = if entry.label.is_empty() || entry.tail.is_empty() { 0.0 } else { space };
        let label = text.shortened(entry.label, (room - tail - apart).max(0.0));
        let label = match (label.is_empty(), entry.tail.is_empty()) {
            (_, true) => label,
            (true, false) => entry.tail.clone(),
            (false, false) => format!("{label} {}", entry.tail),
        };
        let w = swatch + if label.is_empty() { 0.0 } else { swatch_gap + text.width(&label) };
        (entry.color.to_string(), label, w)
    }).collect();
    let lines = (height / lh + 0.01).floor() as usize;
    let rest = (String::new(), ELLIPSIS.to_string(), text.width(ELLIPSIS));
    if in_column {
        let mut measured = measured;
        if measured.len() > lines {
            measured.truncate(lines.saturating_sub(1));
            if lines > 0 {
                measured.push(rest);
            }
        }
        let widest = measured.iter().map(|(_, _, w)| *w).fold(0.0, f32::max);
        let entries = measured.into_iter().enumerate()
            .map(|(i, (color, label, _))| (color, label, 0.0, i as f32 * lh))
            .collect::<Vec<_>>();
        return LegendLayout { width: widest, height: entries.len() as f32 * lh, entries };
    }
    // Rows: as many entries as fit, each row centered.
    let mut rows: Vec<Vec<(String, String, f32)>> = vec![Vec::new()];
    let mut used = 0.0;
    for entry in measured {
        let row = rows.last_mut().expect("rows starts with one");
        let need = if row.is_empty() { entry.2 } else { used + between + entry.2 };
        if !row.is_empty() && need > width + 0.01 {
            used = entry.2;
            rows.push(vec![entry]);
        } else {
            used = need;
            row.push(entry);
        }
    }
    if rows.len() > lines {
        rows.truncate(lines);
        if let Some(last) = rows.last_mut() {
            // The ellipsis takes the place of the entries it doesn't leave room for.
            let row_w = |row: &[(String, String, f32)]| {
                row.iter().map(|e| e.2).sum::<f32>() + between * row.len() as f32
            };
            while !last.is_empty() && row_w(last) + rest.2 > width + 0.01 {
                last.pop();
            }
            last.push(rest);
        }
    }
    let mut placed = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        let row_w: f32 = row.iter().map(|e| e.2).sum::<f32>() + between * row.len().saturating_sub(1) as f32;
        let mut x = ((width - row_w) / 2.0).max(0.0);
        for (color, label, w) in row {
            placed.push((color.clone(), label.clone(), x, index as f32 * lh));
            x += w + between;
        }
    }
    LegendLayout { width, height: rows.len() as f32 * lh, entries: placed }
}

/// Draw the legend's entries with its top left at `x`, `y`.
fn draw_legend(legend: &LegendLayout, text: Type, x: f32, y: f32, out: &mut Vec<RenderNode>) {
    let swatch = text.size * 0.8;
    let swatch_gap = text.size * 0.4;
    let lh = text.line_height();
    for (color, label, ex, ey) in &legend.entries {
        // The ellipsis of the entries left out has no swatch.
        let label_x = if color.is_empty() {
            x + ex
        } else {
            out.push(rect(x + ex, y + ey + (lh - swatch) / 2.0, swatch, swatch, color));
            x + ex + swatch + swatch_gap
        };
        if !label.is_empty() {
            out.push(text.text(label.clone(), label_x, y + ey + (lh - text.size) / 2.0, "left"));
        }
    }
}

/// The top of a line of text whose capitals sit centered on `y`.
fn centered_top(y: f32, size: f32) -> f32 {
    y - size * 0.65
}

/// The lowest and the highest a bar or an area reaches, from zero: the values, or the totals of the stacks, with `min`
/// and `max`.
fn extent(spec: &ChartSpec, data: &ChartData) -> (f64, f64) {
    let mut low = spec.min.unwrap_or(0.0).min(0.0);
    let mut high = spec.max.unwrap_or(0.0).max(0.0);
    for category in &data.categories {
        if spec.stacked {
            high = high.max(category.values.iter().flatten().map(|n| n.value).sum());
        } else {
            for number in category.values.iter().flatten() {
                low = low.min(number.value);
                high = high.max(number.value);
            }
        }
    }
    (low, high)
}

/// What the value label of a bar says: the value, or the total of a stack, with `decimals`, or else as written.
fn value_label(spec: &ChartSpec, numbers: &[Number]) -> String {
    let total: f64 = numbers.iter().map(|n| n.value).sum();
    let decimals = spec.decimals.unwrap_or_else(|| numbers.iter().map(|n| n.decimals).max().unwrap_or(0));
    format_number(total, decimals, spec)
}

/// The bars of a category in the room from `start`, `room` long across the bars: for each series, where its bar
/// starts and how thick it is. A stack is one bar.
fn bar_slots(spec: &ChartSpec, series: usize, start: f32, room: f32) -> Vec<(f32, f32)> {
    let gap = spec.category_gap.unwrap_or(room * CATEGORY_GAP_SHARE).min(room);
    let bars = room - gap;
    let start = start + gap / 2.0;
    if spec.stacked || series <= 1 {
        return vec![(start, bars.max(0.0)); series.max(1)];
    }
    let n = series as f32;
    let (thickness, bar_gap) = match spec.bar_gap {
        Some(bar_gap) => (((bars - bar_gap * (n - 1.0)) / n).max(0.0), bar_gap),
        None => {
            let thickness = bars / (n + BAR_GAP_SHARE * (n - 1.0));
            (thickness.max(0.0), thickness * BAR_GAP_SHARE)
        }
    };
    (0..series).map(|i| (start + i as f32 * (thickness + bar_gap), thickness)).collect()
}

/// The parts of the bars of a category along the value axis: for each series with a value, from where to where it
/// runs, in values, and its number. Side by side each starts at zero; stacked, each starts where the one before ends.
fn bar_spans(spec: &ChartSpec, category: &Category) -> Vec<Option<(f64, f64, Number)>> {
    let mut base = 0.0;
    category.values.iter().map(|value| value.map(|number| {
        if spec.stacked {
            let span = (base, base + number.value, number);
            base += number.value;
            span
        } else {
            (0.0, number.value, number)
        }
    })).collect()
}

/// Lay out a chart in a box `width` wide at `x`, `y`: its height is its own. Each part takes room inside the box,
/// and the plot gets the rest.
pub(crate) fn draw(node: &Node, spec: &ChartSpec, data: &ChartData, x: f32, y: f32, width: f32) -> (RenderNode, f32) {
    let height = node.img_height_constraint.unwrap_or(0.0);
    let text = Type {
        font: &node.font,
        size: node.font_size,
        color: node.text_color.as_deref().unwrap_or("#1a1a1a"),
    };
    let gap = node.gap;
    let mut out = Vec::new();

    // The legend first: it takes its room from the box, and the plot the rest.
    let (px, mut py, mut pw, mut ph) = (x, y, width, height);
    match legend_place(spec, data) {
        Legend::None => {}
        place @ (Legend::Bottom | Legend::Top) => {
            let legend = legend_layout(&legend_entries(spec, data), text, width, height * LEGEND_SHARE, false);
            let room = if legend.entries.is_empty() { 0.0 } else { legend.height + gap };
            ph = (ph - room).max(0.0);
            let top = if place == Legend::Top {
                py += room;
                y
            } else {
                y + height - legend.height
            };
            draw_legend(&legend, text, x, top, &mut out);
        }
        Legend::Right => {
            let legend = legend_layout(&legend_entries(spec, data), text, width / 3.0, height, true);
            pw = (pw - if legend.entries.is_empty() { 0.0 } else { legend.width + gap }).max(0.0);
            draw_legend(&legend, text, x + width - legend.width, y, &mut out);
        }
    }

    let area = (px, py, pw, ph);
    match spec.kind {
        ChartKind::Bar if spec.horizontal => draw_horizontal(spec, data, text, gap, area, &mut out),
        ChartKind::Bar => draw_vertical(spec, data, text, gap, area, &mut out),
        ChartKind::Line | ChartKind::Area => draw_lines(spec, data, text, gap, area, &mut out),
        ChartKind::Pie | ChartKind::Donut => draw_slices(spec, data, text, area, &mut out),
        ChartKind::Sparkline => draw_sparkline(spec, data, area, &mut out),
    }
    let chart = RenderNode::Box(RenderBox {
        x, y, width, height,
        fill: None, border_width: 0.0, border_color: None, radius: 0.0, opacity: 1.0, shadow: None,
        debug_self: node.debug, tag: None, ocg: None, children: out,
    });
    (chart, height)
}

/// The widest of the labels of an axis's steps.
fn widest_step(spec: &ChartSpec, axis: &Axis, text: Type) -> f32 {
    axis.steps().map(|value| text.width(&format_number(value, axis.decimals, spec))).fold(0.0, f32::max)
}

/// The plot of a chart whose categories run along the bottom, with the value axis on its left: where it is, its axis,
/// the room of a category, and the lines of each category's label under it, written every `step`th category.
struct Frame {
    plot_x: f32,
    plot_y: f32,
    plot_w: f32,
    plot_h: f32,
    band:   f32,
    axis:   Axis,
    step:   usize,
    lines:  Vec<Vec<String>>,
}

impl Frame {
    /// The plot in `area`, `top` and `bottom` kept free above and below it: `fit` gives the axis of a plot that high,
    /// and `labels` every how many categories a label is written and the lines of each category's label, for a plot
    /// whose left edge is at its first argument, in categories as wide as its second. The steps set the room of their
    /// labels, which sets the room of the categories, which sets how many lines their labels take, which sets the room
    /// left for the plot, which sets how many steps fit: twice round settles it.
    #[allow(clippy::too_many_arguments)]
    fn settle(
        spec: &ChartSpec, data: &ChartData, text: Type, gap: f32, area: (f32, f32, f32, f32), top: f32, bottom: f32,
        fit: impl Fn(f32) -> Axis, labels: impl Fn(f32, f32) -> (usize, Vec<Vec<String>>),
    ) -> Frame {
        let (x, y, width, height) = area;
        let lh = text.line_height();
        let categories = data.categories.len();
        let labeled = data.categories.iter().any(|c| !c.label.trim().is_empty());
        let mut axis = fit(height);
        let mut layout = (0.0, 0.0, 0.0, 1, Vec::new());
        for _ in 0..2 {
            let axis_w = widest_step(spec, &axis, text);
            let plot_x = x + axis_w + gap;
            let plot_w = (width - axis_w - gap).max(0.0);
            let band = if categories == 0 { plot_w } else { plot_w / categories as f32 };
            let (step, lines) = labels(plot_x, band);
            let label_h = lines.iter().map(Vec::len).max().unwrap_or(0) as f32 * lh;
            let below = if labeled { gap + label_h } else { 0.0 };
            let plot_h = (height - top - bottom - below).max(0.0);
            axis = fit(plot_h);
            layout = (plot_x, plot_w, plot_h, step, lines);
        }
        let (plot_x, plot_w, plot_h, step, lines) = layout;
        // The last axis's steps can write wider than the steps the plot was laid out for: the plot then moves right
        // by the difference, and narrows by as much, so it still ends at the chart's right edge.
        let moved = (x + widest_step(spec, &axis, text) + gap - plot_x).max(0.0);
        let plot_w = (plot_w - moved).max(0.0);
        Frame {
            plot_x: plot_x + moved,
            plot_y: y + top,
            plot_w,
            plot_h,
            band: if categories == 0 { 0.0 } else { plot_w / categories as f32 },
            axis,
            step,
            lines,
        }
    }

    /// The bottom of the plot.
    fn bottom(&self) -> f32 {
        self.plot_y + self.plot_h
    }

    /// Where `value` is, up the plot.
    fn at(&self, value: f64) -> f32 {
        self.axis.place(value, self.bottom(), self.plot_y)
    }

    /// The gridlines and the steps' labels.
    fn draw_steps(&self, spec: &ChartSpec, text: Type, gap: f32, out: &mut Vec<RenderNode>) {
        for value in self.axis.steps() {
            let line_y = self.at(value);
            out.push(line(self.plot_x, line_y, self.plot_x + self.plot_w, line_y, &spec.grid_color, GRIDLINE));
            let label = format_number(value, self.axis.decimals, spec);
            out.push(text.text(label, self.plot_x - gap, centered_top(line_y, text.size), "right"));
        }
    }

    /// The zero line, when the axis runs below zero.
    fn draw_zero_line(&self, text: Type, out: &mut Vec<RenderNode>) {
        if self.axis.lo < 0.0 {
            let zero = self.at(0.0);
            out.push(line(self.plot_x, zero, self.plot_x + self.plot_w, zero, text.color, ZERO_LINE));
        }
    }
}

/// Bars that stand up from the value axis on the left, the categories along the bottom.
fn draw_vertical(
    spec: &ChartSpec, data: &ChartData, text: Type, gap: f32, area: (f32, f32, f32, f32), out: &mut Vec<RenderNode>,
) {
    let lh = text.line_height();
    let (low, high) = extent(spec, data);
    let series = data.series.len().max(1);
    // A value label above the highest bar, and below the lowest when it is negative, needs a line of room.
    let label_room = text.size * 1.5;
    let top = if spec.value_labels { label_room } else { text.size * 0.7 };
    let bottom = if spec.value_labels && low < 0.0 { label_room } else { 0.0 };
    let frame = Frame::settle(
        spec, data, text, gap, area, top, bottom,
        |plot_h| Axis::fit(low, high, plot_h, lh * 1.2),
        |_, band| (1, data.categories.iter().map(|c| text.wrapped(&c.label, band * 0.95, LABEL_LINES)).collect()),
    );
    frame.draw_steps(spec, text, gap, out);
    let (plot_x, band, lines) = (frame.plot_x, frame.band, &frame.lines);
    let plot_bottom = frame.bottom();
    let at = |value: f64| frame.at(value);

    // The bars, and their labels after them.
    let mut bars = BarSets::default();
    let mut labels = Vec::new();
    for (index, category) in data.categories.iter().enumerate() {
        let band_x = plot_x + index as f32 * band;
        let slots = bar_slots(spec, series, band_x, band);
        let spans = bar_spans(spec, category);
        for (series_index, (slot, span)) in slots.iter().zip(&spans).enumerate() {
            let (Some((from, to, _)), (left, thickness)) = (span, slot) else { continue };
            let (top_y, bottom_y) = (at(from.max(*to)), at(from.min(*to)));
            if bottom_y - top_y > 0.0 && *thickness > 0.0 {
                bars.add(bar_color(data, category, series_index), *left, top_y, *thickness, bottom_y - top_y);
            }
        }
        let out = &mut labels;
        if spec.value_labels {
            let numbers: Vec<Number> = category.values.iter().flatten().copied().collect();
            if spec.stacked && !numbers.is_empty() {
                let (left, thickness) = slots[0];
                let total: f64 = numbers.iter().map(|n| n.value).sum();
                out.push(text.text(value_label(spec, &numbers), left + thickness / 2.0, at(total) - text.size * 1.25, "center"));
            } else if !spec.stacked {
                for ((left, thickness), span) in slots.iter().zip(&spans) {
                    let Some((_, value, number)) = span else { continue };
                    let top_y = if *value < 0.0 { at(*value) + text.size * 0.25 } else { at(*value) - text.size * 1.25 };
                    out.push(text.text(value_label(spec, &[*number]), left + thickness / 2.0, top_y, "center"));
                }
            }
        }
        for (line_index, label) in lines.get(index).into_iter().flatten().enumerate() {
            let top_y = plot_bottom + bottom + gap + line_index as f32 * lh + (lh - text.size) / 2.0;
            out.push(text.text(label.clone(), band_x + band / 2.0, top_y, "center"));
        }
    }
    out.extend(bars.drawn());
    out.append(&mut labels);

    // The zero line, over the bars.
    frame.draw_zero_line(text, out);
}

/// The lowest and the highest value of a line, or `None` when it has none.
fn line_extent(data: &ChartData) -> Option<(f64, f64)> {
    data.categories.iter().flat_map(|c| c.values.iter().flatten()).fold(None, |extent, number| {
        let (low, high) = extent.unwrap_or((number.value, number.value));
        Some((low.min(number.value), high.max(number.value)))
    })
}

/// The room of the label of the category at `index` on a line that writes every `step`th label, its categories `band`
/// wide from `plot_x`: from halfway to the label before to halfway to the one after, cut at the edges of the chart,
/// from `left` to `right`, so the labels never overlap and stay inside it. Its left edge and its width.
fn label_span(index: usize, step: usize, plot_x: f32, band: f32, left: f32, right: f32) -> (f32, f32) {
    let point = plot_x + (index as f32 + 0.5) * band;
    let half = step as f32 * band / 2.0;
    let (from, to) = ((point - half).max(left), (point + half).min(right));
    (from, (to - from).max(0.0))
}

/// Every how many categories a line writes a label: the smallest of `LABEL_STEPS` at which each label it writes fits
/// on one line in its room (`label_span`), and the largest when none does.
fn label_step(data: &ChartData, text: Type, plot_x: f32, band: f32, left: f32, right: f32) -> usize {
    LABEL_STEPS
        .into_iter()
        .find(|&step| {
            data.categories.iter().enumerate().step_by(step).all(|(index, c)| {
                let (_, room) = label_span(index, step, plot_x, band, left, right);
                text.width(c.label.trim()) <= room * 0.95 + 0.01
            })
        })
        .unwrap_or(LABEL_STEPS[LABEL_STEPS.len() - 1])
}

/// The runs of points of `values`, one for each stretch with no missing value: a missing value breaks a line.
fn runs_of(values: &[Option<f64>], point: impl Fn(usize, f64) -> [f32; 2]) -> Vec<Vec<[f32; 2]>> {
    let mut runs = Vec::new();
    let mut run = Vec::new();
    for (index, value) in values.iter().enumerate() {
        match value {
            Some(value) => run.push(point(index, *value)),
            None if !run.is_empty() => runs.push(std::mem::take(&mut run)),
            None => {}
        }
    }
    if !run.is_empty() {
        runs.push(run);
    }
    runs
}

/// Whether the point at `index` is lower than each point beside it on its line, so that its line runs up from it on
/// every side it has and its value label goes under it. A point with no point beside it isn't.
fn is_low_point(values: &[Option<f64>], index: usize) -> bool {
    let Some(value) = values[index] else { return false };
    let before = index.checked_sub(1).and_then(|i| values[i]);
    let after = values.get(index + 1).copied().flatten();
    (before.is_some() || after.is_some()) && [before, after].into_iter().flatten().all(|beside| beside > value)
}

/// What a series draws along its points: its line, `width` wide, or its area.
fn polylines(color: &str, paint: PolylinePaint, runs: Vec<Vec<[f32; 2]>>) -> RenderNode {
    RenderNode::Polylines(RenderPolylines { color: color.to_string(), paint, runs })
}

/// The line of a series, `width` wide, through its runs of points, and a value with no value next to it as a dot
/// `DOT_SCALE` times as wide. Nothing for a width of zero.
fn draw_line(color: &str, width: f32, runs: Vec<Vec<[f32; 2]>>, out: &mut Vec<RenderNode>) {
    if width <= 0.0 {
        return;
    }
    let (dots, lines): (Vec<_>, Vec<_>) = runs.into_iter().partition(|run| run.len() == 1);
    if !lines.is_empty() {
        out.push(polylines(color, PolylinePaint::Stroke { width }, lines));
    }
    if !dots.is_empty() {
        out.push(polylines(color, PolylinePaint::Stroke { width: width * DOT_SCALE }, dots));
    }
}

/// The width of the chart's lines: `stroke-width`, or the default of its kind.
fn stroke_width(spec: &ChartSpec) -> f32 {
    spec.stroke_width.unwrap_or(if spec.kind == ChartKind::Sparkline { SPARKLINE_WIDTH } else { LINE_WIDTH })
}

/// A line or an area chart: each series' values as points at the middle of their categories, joined by a line, and for
/// an area filled down to zero, or stacked, down to the series under it. A line's axis fits its values, an area's
/// keeps zero; the labels under the plot are written every 2nd, 3rd or 5th category where they don't all fit.
fn draw_lines(
    spec: &ChartSpec, data: &ChartData, text: Type, gap: f32, area: (f32, f32, f32, f32), out: &mut Vec<RenderNode>,
) {
    let (x, _, width, _) = area;
    let lh = text.line_height();
    let is_area = spec.kind == ChartKind::Area;
    let series = data.series.len().max(1);
    // The values each series' line runs through: a stacked area's are the tops of its band, a missing value counting
    // as zero, so the series above still sit on something.
    let mut totals = vec![0.0; data.categories.len()];
    let tops: Vec<Vec<Option<f64>>> = (0..series)
        .map(|s| {
            data.categories.iter().zip(totals.iter_mut())
                .map(|(category, total)| {
                    let value = category.values.get(s).copied().flatten().map(|n| n.value);
                    if spec.stacked {
                        *total += value.unwrap_or(0.0);
                        Some(*total)
                    } else {
                        value
                    }
                })
                .collect()
        })
        .collect();

    // A value label goes over its point, or under a low point, where its line doesn't run. The lowest point is near the
    // plot's bottom, so a line of room is kept under the plot for the labels under the points.
    let top = if spec.value_labels { text.size * 1.5 } else { text.size * 0.7 };
    let labels_under = spec.value_labels
        && !spec.stacked
        && tops.iter().any(|values| (0..values.len()).any(|index| is_low_point(values, index)));
    let bottom = if labels_under { text.size * 1.5 } else { 0.0 };
    let fit = |plot_h: f32| {
        if is_area {
            let (low, high) = extent(spec, data);
            Axis::fit(low, high, plot_h, lh * 1.2)
        } else {
            let (low, high) = line_extent(data).unwrap_or((0.0, 0.0));
            Axis::fit_line(low, high, spec.min, spec.max, plot_h, lh * 1.2)
        }
    };
    let (left, right) = (x, x + width);
    let labels = |plot_x: f32, band: f32| {
        let step = label_step(data, text, plot_x, band, left, right);
        let lines = data.categories.iter().enumerate()
            .map(|(index, c)| {
                if index % step != 0 {
                    return Vec::new();
                }
                let (_, room) = label_span(index, step, plot_x, band, left, right);
                text.wrapped(&c.label, room * 0.95, LABEL_LINES)
            })
            .collect();
        (step, lines)
    };
    let frame = Frame::settle(spec, data, text, gap, area, top, bottom, fit, labels);
    let step = frame.step;
    frame.draw_steps(spec, text, gap, out);
    let point_x = |index: usize| frame.plot_x + (index as f32 + 0.5) * frame.band;
    let point = |index: usize, value: f64| [point_x(index), frame.at(value)];

    // The areas first, so every line is drawn over them: each run closed along zero, or a stacked band along the top
    // of the band under it, from the last category back to the first.
    if is_area {
        let zero = frame.at(0.0);
        for (s, values) in tops.iter().enumerate() {
            let runs: Vec<Vec<[f32; 2]>> = runs_of(values, point).into_iter().map(|mut run| {
                if spec.stacked {
                    let under = (0..values.len()).rev().map(|index| {
                        let below = if s == 0 { 0.0 } else { tops[s - 1][index].unwrap_or(0.0) };
                        point(index, below)
                    });
                    run.extend(under);
                } else if let (Some(first), Some(last)) = (run.first().copied(), run.last().copied()) {
                    run.extend([[last[0], zero], [first[0], zero]]);
                }
                run
            }).collect();
            if !runs.is_empty() {
                out.push(polylines(series_color(data, s), PolylinePaint::Fill { opacity: AREA_OPACITY }, runs));
            }
        }
    }
    frame.draw_zero_line(text, out);
    for (s, values) in tops.iter().enumerate() {
        draw_line(series_color(data, s), stroke_width(spec), runs_of(values, point), out);
    }

    // The value labels over the points, or under a low point, where its line doesn't run, a stack's total over its top,
    // then the categories' labels, each centered in its room under its point.
    if spec.value_labels {
        for (index, category) in data.categories.iter().enumerate() {
            let numbers: Vec<Number> = category.values.iter().flatten().copied().collect();
            if spec.stacked {
                if let Some(total) = tops.last().and_then(|tops| tops[index]).filter(|_| !numbers.is_empty()) {
                    let label = value_label(spec, &numbers);
                    out.push(text.text(label, point_x(index), frame.at(total) - text.size * 1.25, "center"));
                }
            } else {
                // The labels over their points first, then those of the low points under them, where their lines
                // don't run, unless one would cover a label already written in the category: it then goes over its
                // point too.
                let numbers = category.values.iter().enumerate().filter_map(|(s, number)| number.map(|n| (s, n)));
                let (under, over): (Vec<_>, Vec<_>) = numbers.partition(|(s, _)| is_low_point(&tops[*s], index));
                let labels = over.into_iter().map(|l| (l, false)).chain(under.into_iter().map(|l| (l, true)));
                let mut written: Vec<f32> = Vec::new();
                for ((_, number), low) in labels {
                    let at = frame.at(number.value);
                    let under_y = at + text.size * 0.25;
                    let free = written.iter().all(|y| (y - under_y).abs() >= text.size);
                    let top_y = if low && free { under_y } else { at - text.size * 1.25 };
                    written.push(top_y);
                    out.push(text.text(value_label(spec, &[number]), point_x(index), top_y, "center"));
                }
            }
        }
    }
    for (index, lines) in frame.lines.iter().enumerate().filter(|(_, lines)| !lines.is_empty()) {
        let (from, room) = label_span(index, step, frame.plot_x, frame.band, left, right);
        let center = from + room / 2.0;
        for (line_index, label) in lines.iter().enumerate() {
            let top_y = frame.bottom() + bottom + gap + line_index as f32 * lh + (lh - text.size) / 2.0;
            out.push(text.text(label.clone(), center, top_y, "center"));
        }
    }
}

/// A sparkline: a line through the values in the whole box, the first at its left edge and the last at its right,
/// from the lowest value at the bottom to the highest at the top, or `min` and `max` past them. No axis, labels or
/// legend. Its color is its own `color`.
fn draw_sparkline(spec: &ChartSpec, data: &ChartData, area: (f32, f32, f32, f32), out: &mut Vec<RenderNode>) {
    let (x, y, width, height) = area;
    let line_width = stroke_width(spec);
    let values: Vec<Option<f64>> =
        data.categories.iter().map(|c| c.values.first().copied().flatten().map(|n| n.value)).collect();
    let Some((low, high)) = line_extent(data) else { return };
    let low = spec.min.map_or(low, |min| min.min(low));
    let high = spec.max.map_or(high, |max| max.max(high));
    // Values that are all the same draw a line across the middle.
    let (low, high) = if high > low { (low, high) } else { (low - 1.0, high + 1.0) };
    // The line's round ends and joins, and the dot of a value with no value next to it, stay inside the box.
    let alone = |index: usize| {
        values[index].is_some()
            && (index == 0 || values[index - 1].is_none())
            && values.get(index + 1).is_none_or(Option::is_none)
    };
    let widest = if (0..values.len()).any(alone) { line_width * DOT_SCALE } else { line_width };
    let inset = (widest / 2.0).min(width / 2.0).min(height / 2.0);
    let last = values.len().saturating_sub(1).max(1) as f32;
    let point = |index: usize, value: f64| {
        let px = if values.len() == 1 { x + width / 2.0 } else { x + inset + (width - 2.0 * inset) * index as f32 / last };
        [px, y + inset + (height - 2.0 * inset) * ((high - value) / (high - low)) as f32]
    };
    draw_line(spec.line_color.as_deref().unwrap_or(PALETTE[0]), line_width, runs_of(&values, point), out);
}

/// The point at `angle` on the circle of `radius`, from its center with y down: the angle runs clockwise from the top,
/// in radians.
pub(crate) fn arc_point(radius: f32, angle: f32) -> [f32; 2] {
    let (sin, cos) = sin_cos(angle);
    [(f64::from(radius) * sin) as f32, (-f64::from(radius) * cos) as f32]
}

/// The arc of `radius` from the angle `from` to `to`, clockwise when `to` is the larger, as cubic Béziers of a quarter
/// turn at most: `curve` gets each one's two control points and its end, from the center with y down, the start being
/// `arc_point(radius, from)`.
pub(crate) fn arc_curves(radius: f32, from: f32, to: f32, mut curve: impl FnMut([f32; 2], [f32; 2], [f32; 2])) {
    let span = to - from;
    let pieces = (span.abs() / std::f32::consts::FRAC_PI_2 - 1e-4).ceil().max(1.0) as usize;
    let step = span / pieces as f32;
    // The handle of a Bézier that follows an arc of `step` closely, 0.5523 of the radius for a quarter turn.
    let (quarter_sin, quarter_cos) = sin_cos(step / 4.0);
    let handle = 4.0 / 3.0 * quarter_sin / quarter_cos * f64::from(radius);
    for piece in 0..pieces {
        let start = from + step * piece as f32;
        let end = if piece + 1 == pieces { to } else { start + step };
        let (from_point, to_point) = (arc_point(radius, start), arc_point(radius, end));
        let ((leaving_sin, leaving_cos), (arriving_sin, arriving_cos)) = (sin_cos(start), sin_cos(end));
        // The way the arc runs at its start and its end: where the angle grows, the cosine along x and the sine along y.
        curve(
            [
                from_point[0] + (handle * leaving_cos) as f32,
                from_point[1] + (handle * leaving_sin) as f32,
            ],
            [
                to_point[0] - (handle * arriving_cos) as f32,
                to_point[1] - (handle * arriving_sin) as f32,
            ],
            to_point,
        );
    }
}

/// The slices of a pie or a donut, by color in the order each color is first drawn: one node for each, however many
/// slices it has.
fn slice_sets(data: &ChartData, center: [f32; 2], outer: f32, inner: f32) -> Vec<RenderSectors> {
    let total = slices_total(data);
    let mut sets: Vec<RenderSectors> = Vec::new();
    let mut running = 0.0;
    for (index, category) in data.categories.iter().enumerate() {
        let Some(number) = category.values.first().copied().flatten().filter(|n| n.value > 0.0) else { continue };
        let from = running / total * f64::from(std::f32::consts::TAU);
        running += number.value;
        let to = running / total * f64::from(std::f32::consts::TAU);
        let slice = [from as f32, to as f32];
        let color = slice_color(category, index);
        match sets.iter_mut().find(|set| set.fill == color) {
            Some(set) => set.slices.push(slice),
            None => sets.push(RenderSectors { fill: color.to_string(), center, outer, inner, slices: vec![slice] }),
        }
    }
    sets
}

/// A pie or a donut: a slice for each category, clockwise from the top, as wide as its share of the whole, in the
/// largest circle the plot holds, centered in it. A donut's hole is `hole` of the circle, with its text in the middle.
fn draw_slices(spec: &ChartSpec, data: &ChartData, text: Type, area: (f32, f32, f32, f32), out: &mut Vec<RenderNode>) {
    let (x, y, width, height) = area;
    let outer = width.min(height) / 2.0;
    if outer <= 0.0 {
        return;
    }
    let center = [x + width / 2.0, y + height / 2.0];
    let inner = if spec.kind == ChartKind::Donut { outer * spec.hole } else { 0.0 };
    out.extend(slice_sets(data, center, outer, inner).into_iter().map(RenderNode::Sectors));
    if let Some(words) = spec.hole_text.as_deref() {
        draw_hole_text(words, text, center, inner, out);
    }
}

/// The text in the middle of a donut's hole, centered, in the square the hole's circle holds: wrapped at spaces onto
/// as many lines as fit, three at most, and shortened with an ellipsis where it is still too wide.
fn draw_hole_text(words: &str, text: Type, center: [f32; 2], inner: f32, out: &mut Vec<RenderNode>) {
    let side = inner * std::f32::consts::SQRT_2;
    let line_height = text.line_height();
    let lines = ((side / line_height + 0.01).floor() as usize).min(LABEL_LINES);
    if lines == 0 {
        return;
    }
    let rows = text.wrapped(words, side, lines);
    let top = center[1] - rows.len() as f32 * line_height / 2.0;
    for (index, row) in rows.into_iter().enumerate() {
        let line_top = top + index as f32 * line_height;
        out.push(text.text(row, center[0], line_top + (line_height - text.size) / 2.0, "center"));
    }
}

/// Bars that run right from the value axis along the bottom, the categories down the left side.
fn draw_horizontal(
    spec: &ChartSpec, data: &ChartData, text: Type, gap: f32, area: (f32, f32, f32, f32), out: &mut Vec<RenderNode>,
) {
    let (x, y, width, height) = area;
    let lh = text.line_height();
    let (low, high) = extent(spec, data);
    let categories = data.categories.len();
    let series = data.series.len().max(1);

    // The steps' row along the bottom.
    let plot_h = (height - gap - lh).max(0.0);
    let band = if categories == 0 { plot_h } else { plot_h / categories as f32 };
    // The lines a label wraps onto: none where a category has no room for one, as the vertical form shortens its
    // labels to nothing, so they don't pile on each other.
    let lines_per_label = ((band / lh + 0.01).floor() as usize).min(LABEL_LINES);
    // The labels take a column as wide as the longest, a third of the chart at most.
    let label_w = if lines_per_label == 0 {
        0.0
    } else {
        data.categories.iter().map(|c| text.width(c.label.trim())).fold(0.0, f32::max).min(width / 3.0)
    };
    let label_column = if label_w > 0.0 { label_w + gap } else { 0.0 };

    // Room for the value labels beside the bars, and for half of the first and the last steps' labels.
    let value_room = |negative: bool| -> f32 {
        if !spec.value_labels {
            return 0.0;
        }
        data.categories.iter()
            .filter_map(|category| {
                let numbers: Vec<Number> = category.values.iter().flatten().copied().collect();
                if spec.stacked {
                    (!negative && !numbers.is_empty()).then(|| text.width(&value_label(spec, &numbers)))
                } else {
                    numbers.iter().filter(|n| (n.value < 0.0) == negative)
                        .map(|n| text.width(&value_label(spec, &[*n]))).reduce(f32::max)
                }
            })
            .fold(0.0, f32::max)
            .max(0.0) + if spec.value_labels { text.size * 0.25 } else { 0.0 }
    };
    let (left_values, right_values) = (if low < 0.0 { value_room(true) } else { 0.0 }, value_room(false));

    let mut axis = Axis::fit(low, high, width, text.size * 5.0);
    let mut plot = (0.0, 0.0);
    for _ in 0..2 {
        let first = text.width(&format_number(axis.lo, axis.decimals, spec)) / 2.0;
        let last = text.width(&format_number(axis.hi, axis.decimals, spec)) / 2.0;
        let plot_x = x + (label_column + left_values).max(first);
        let plot_w = (x + width - right_values.max(last) - plot_x).max(0.0);
        let spacing = widest_step(spec, &axis, text) + text.size;
        axis = Axis::fit(low, high, plot_w, spacing);
        plot = (plot_x, plot_w);
    }
    let (plot_x, plot_w) = plot;
    let plot_y = y;
    let at = |value: f64| axis.place(value, plot_x, plot_x + plot_w);

    for value in axis.steps() {
        let line_x = at(value);
        out.push(line(line_x, plot_y, line_x, plot_y + plot_h, &spec.grid_color, GRIDLINE));
        out.push(text.text(format_number(value, axis.decimals, spec), line_x, plot_y + plot_h + gap + (lh - text.size) / 2.0, "center"));
    }

    let mut bars = BarSets::default();
    let mut labels = Vec::new();
    for (index, category) in data.categories.iter().enumerate() {
        let band_y = plot_y + index as f32 * band;
        let slots = bar_slots(spec, series, band_y, band);
        let spans = bar_spans(spec, category);
        for (series_index, (slot, span)) in slots.iter().zip(&spans).enumerate() {
            let (Some((from, to, _)), (top, thickness)) = (span, slot) else { continue };
            let (left, right) = (at(from.min(*to)), at(from.max(*to)));
            if right - left > 0.0 && *thickness > 0.0 {
                bars.add(bar_color(data, category, series_index), left, *top, right - left, *thickness);
            }
        }
        let out = &mut labels;
        if spec.value_labels {
            let numbers: Vec<Number> = category.values.iter().flatten().copied().collect();
            if spec.stacked && !numbers.is_empty() {
                let (top, thickness) = slots[0];
                let total: f64 = numbers.iter().map(|n| n.value).sum();
                let middle = top + thickness / 2.0;
                out.push(text.text(value_label(spec, &numbers), at(total) + text.size * 0.25, centered_top(middle, text.size), "left"));
            } else if !spec.stacked {
                for ((top, thickness), span) in slots.iter().zip(&spans) {
                    let Some((_, value, number)) = span else { continue };
                    let middle = centered_top(top + thickness / 2.0, text.size);
                    let label = value_label(spec, &[*number]);
                    if *value < 0.0 {
                        out.push(text.text(label, at(*value) - text.size * 0.25, middle, "right"));
                    } else {
                        out.push(text.text(label, at(*value) + text.size * 0.25, middle, "left"));
                    }
                }
            }
        }
        if label_w > 0.0 {
            let lines = text.wrapped(&category.label, label_w, lines_per_label);
            let block = lines.len() as f32 * lh;
            let first = band_y + (band - block) / 2.0;
            for (line_index, label) in lines.into_iter().enumerate() {
                out.push(text.text(label, x + label_w, first + line_index as f32 * lh + (lh - text.size) / 2.0, "right"));
            }
        }
    }
    out.extend(bars.drawn());
    out.append(&mut labels);

    if axis.lo < 0.0 {
        let zero = at(0.0);
        out.push(line(zero, plot_y, zero, plot_y + plot_h, text.color, ZERO_LINE));
    }
}

#[cfg(test)]
#[path = "chart_tests.rs"]
mod tests;
