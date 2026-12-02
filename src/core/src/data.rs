use std::collections::HashMap;
use std::rc::Rc;

use serde_json::Value;

use crate::canvas::{CanvasLayer, CanvasPrimitive};
use crate::parse::{BoundAttr, Document, Node, NodeKind, Role, TextRun, TOC_DATA_KEY};
use crate::tokens::Tokens;

// ── Path resolution ───────────────────────────────────────────────────────────

/// Walk a dot-separated path through a JSON value, returning `None` if any
/// segment is absent.
///
/// Each dot-segment may carry a trailing `[n]` bracket index, e.g.
/// `sections[0].title` is parsed as key `sections`, index `0`, key `title`.
fn resolve_dotpath<'a>(path: &str, value: &'a Value) -> Option<&'a Value> {
    if path.is_empty() {
        return Some(value);
    }
    let mut current = value;
    for segment in path.split('.') {
        if segment.is_empty() {
            continue;
        }
        // Split off any trailing bracket indices: "sections[0][1]" → key "sections", indices [0, 1]
        let mut part = segment;
        // Resolve the key portion (everything before the first '[')
        if let Some(bracket_pos) = part.find('[') {
            let key = &part[..bracket_pos];
            part = &part[bracket_pos..];
            if !key.is_empty() {
                current = current.get(key)?;
            }
        } else {
            current = current.get(part)?;
            continue;
        }
        // Resolve consecutive bracket indices
        while part.starts_with('[') {
            let close = part.find(']')?;
            let idx_str = &part[1..close];
            let idx: usize = idx_str.parse().ok()?;
            current = current.get(idx)?;
            part = &part[close + 1..];
        }
    }
    Some(current)
}

/// Resolve a data-binding path against the scope stack and JSON root.
///
/// - `/…`   — absolute: always resolves from root.
/// - `../…` — each `../` prefix ascends one scope level; clamped at root.
/// - `…`    — relative: resolves from the innermost loop scope, or root when
///            the stack is empty.
fn resolve_path<'a>(path: &str, stack: &[&'a Value], root: &'a Value) -> Option<&'a Value> {
    if let Some(rest) = path.strip_prefix('/') {
        return resolve_dotpath(rest, root);
    }
    let mut remaining = path;
    let mut depth = stack.len(); // current item lives at stack[depth-1]
    while let Some(rest) = remaining.strip_prefix("../") {
        remaining = rest;
        if depth > 0 {
            depth -= 1;
        }
    }
    let scope = if depth == 0 { root } else { stack[depth - 1] };
    resolve_dotpath(remaining, scope)
}

// ── Prefixed data ─────────────────────────────────────────────────────────────

/// Data a render binds under a prefix, beside the caller's: `invoice:seller.name` reads `seller.name` in the data
/// bound under `invoice`, the values of an invoice read through its map (`cross_industry_invoice.rs`). The caller's
/// data keeps all its keys. A path whose prefix has nothing bound under it leaves its element as the document wrote
/// it, as a render with no data does, so a template that binds an invoice's values shows its own text without one.
#[derive(Debug, Default)]
pub(crate) struct Prefixed(Vec<(String, Value)>);

impl Prefixed {
    /// `data` bound under `prefix`.
    pub(crate) fn one(prefix: &str, data: Value) -> Self {
        Prefixed(vec![(prefix.to_string(), data)])
    }

    fn get(&self, prefix: &str) -> Option<&Value> {
        self.0.iter().find(|(name, _)| name == prefix).map(|(_, data)| data)
    }
}

/// The prefix and the rest of a path that starts with one, a name and a colon: `invoice:seller.name`.
pub(crate) fn split_prefix(path: &str) -> Option<(&str, &str)> {
    let (prefix, rest) = path.split_once(':')?;
    let mut characters = prefix.chars();
    let is_name = characters.next().is_some_and(|first| first.is_ascii_alphabetic())
        && characters.all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'));
    is_name.then_some((prefix, rest))
}

/// What a path finds in the data of a render.
enum Lookup<'a> {
    /// The value at the path, or nothing.
    Found(Option<&'a Value>),
    /// The path's prefix has nothing bound under it: the element stays as the document wrote it.
    Unbound,
}

/// Looks `path` up: a path with a prefix in the data bound under it, from its root, and any other from the scope
/// `stack` and `root`, as `resolve_path` does.
fn lookup<'a>(path: &str, stack: &[&'a Value], root: &'a Value, prefixed: &'a Prefixed) -> Lookup<'a> {
    match split_prefix(path) {
        Some((prefix, rest)) => match prefixed.get(prefix) {
            Some(data) => Lookup::Found(resolve_dotpath(rest, data)),
            None => Lookup::Unbound,
        },
        None => Lookup::Found(resolve_path(path, stack, root)),
    }
}

/// Whether an element with this `data-if` stays: what the path finds is truthy, or its prefix has nothing bound.
fn passes_if(lookup: Lookup) -> bool {
    match lookup {
        Lookup::Found(value) => is_truthy(value),
        Lookup::Unbound => true,
    }
}

/// Whether an element with this `data-if-not` stays: what the path finds is falsy, or its prefix has nothing bound.
fn passes_if_not(lookup: Lookup) -> bool {
    match lookup {
        Lookup::Found(value) => !is_truthy(value),
        Lookup::Unbound => true,
    }
}

// ── Truthiness ───────────────────────────────────────────────────────────────

fn is_truthy(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().map_or(false, |v| v != 0.0),
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Array(a)) => !a.is_empty(),
        Some(Value::Object(o)) => !o.is_empty(),
    }
}

/// Render a scalar JSON value to a display string.  Objects and arrays produce
/// an empty string (use `data-source` for arrays).
fn value_to_string(value: Option<&Value>) -> String {
    match value {
        None | Some(Value::Null) => String::new(),
        Some(Value::Bool(b)) => b.to_string(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(_)) | Some(Value::Object(_)) => String::new(),
    }
}

/// The Markdown at `path` in the data, for a `<markdown-content data-value>`: a path the data lacks gives none,
/// and a value that is not a string is an error that names the path. `None` when the path's prefix has nothing bound
/// under it, so the Markdown written inline stays.
pub(crate) fn text_at(path: &str, root: &Value, prefixed: &Prefixed) -> Result<Option<String>, String> {
    let found = match lookup(path, &[], root, prefixed) {
        Lookup::Found(found) => found,
        Lookup::Unbound => return Ok(None),
    };
    match found {
        None | Some(Value::Null) => Ok(Some(String::new())),
        Some(Value::String(text)) => Ok(Some(text.clone())),
        Some(other) => Err(format!(
            "<markdown-content data-value=\"{path}\">: the Markdown must be a string, but the data has {}",
            json_type(other)
        )),
    }
}

// ── Bound attributes ──────────────────────────────────────────────────────────

/// What a bound attribute is checked against once its value is known: the document's colors and gradients, and
/// the images declared in `<assets>`. Binding calls the parser's own checks through these and has none of its own.
struct Resolvers {
    tokens: Tokens,
    images: HashMap<String, String>,
}

impl Resolvers {
    fn of(doc: &Document) -> Self {
        Self {
            tokens: Tokens { colors: doc.colors.clone(), spots: doc.spots.clone(), gradients: doc.gradients.clone(), ..Tokens::default() },
            images: doc.images.clone(),
        }
    }
}

/// Everything a walk over the tree reads besides the scope stack.
struct Bind<'a> {
    root: &'a Value,
    /// The data bound under a prefix, beside `root`.
    prefixed: &'a Prefixed,
    /// The data that `root` and `prefixed` are, kept for the records of a bulk container (`BulkRecords`): `None` where
    /// none can stand, in a table of contents section, and while a record is bound.
    shared: Option<(&'a Rc<Value>, &'a Rc<Prefixed>)>,
    /// Set while binding a table of contents section; see `apply_toc`.
    toc_indent_step: Option<f32>,
    /// `None` in a table of contents section, which refuses bound attributes (`refuse_bound_attrs`).
    resolvers: Option<&'a Rc<Resolvers>>,
}

/// A bound attribute that can't be used, naming the attribute and the data path it reads.
fn bound_error(attr: BoundAttr, path: &str, problem: &str) -> String {
    format!("{}=\"{path}\": {problem}", attr.data_attribute())
}

fn json_type(value: &Value) -> &'static str {
    match value {
        Value::Null      => "null",
        Value::Bool(_)   => "a boolean",
        Value::Number(_) => "a number",
        Value::String(_) => "a string",
        Value::Array(_)  => "an array",
        Value::Object(_) => "an object",
    }
}

/// Set the attributes that read the data. A path that finds nothing, or an empty string, leaves the attribute
/// the document wrote; a value that is not a string, or that the attribute would not have accepted written in
/// the document, is an error.
fn bind_attributes(
    node: &mut Node,
    bound: &[(BoundAttr, String)],
    stack: &[&Value],
    bind: &Bind,
    resolvers: &Resolvers,
) -> Result<(), String> {
    for (attr, path) in bound {
        let found = match lookup(path, stack, bind.root, bind.prefixed) {
            Lookup::Found(found) => found,
            Lookup::Unbound => continue,
        };
        let number;
        let value = match found {
            None | Some(Value::Null) => continue,
            Some(Value::String(text)) if text.is_empty() => continue,
            Some(Value::String(text)) => text,
            // A label is text, which a year or a week number is in the data as a number.
            Some(Value::Number(n)) if *attr == BoundAttr::Label => {
                number = n.to_string();
                &number
            }
            Some(other) => return Err(bound_error(*attr, path, &format!("expected a string, found {}", json_type(other)))),
        };
        set_bound(node, *attr, value, resolvers).map_err(|problem| bound_error(*attr, path, &problem))?;
        if *attr == BoundAttr::Color {
            crate::chart::color_from_data(node, path);
        }
    }
    Ok(())
}

/// Set the field that the attribute of this name sets on a node when it is read from the document.
fn set_bound(node: &mut Node, attr: BoundAttr, value: &str, resolvers: &Resolvers) -> Result<(), String> {
    match attr {
        BoundAttr::Href => node.url = Some(value.to_owned()),
        BoundAttr::Name => {
            let registry_key = resolvers
                .images
                .get(value)
                .ok_or_else(|| format!("'{value}' is not an image declared in <assets>"))?;
            node.image_name = Some(registry_key.clone());
        }
        BoundAttr::Color => {
            let color = resolvers.tokens.resolve_color(value)?;
            match node.kind {
                NodeKind::Divider | NodeKind::ChartSeries | NodeKind::ChartCategory => node.color = Some(color),
                NodeKind::Barcode => node.barcode_color = Some(color),
                _                 => node.text_color = Some(color),
            }
        }
        BoundAttr::Background => match node.kind {
            NodeKind::Barcode => node.barcode_bg = Some(resolvers.tokens.resolve_color(value)?),
            _                 => node.background = Some(resolvers.tokens.resolve_fill(value)?),
        },
        BoundAttr::Fill => {
            let fill = resolvers.tokens.resolve_fill(value)?;
            if let Some(shape) = node.shape_mut() {
                shape.fill = Some(fill);
            }
        }
        BoundAttr::Label => match node.detail.as_deref_mut() {
            Some(crate::parse::Detail::ChartPart(part)) => part.label = value.to_owned(),
            _ => {
                let part = crate::chart::ChartPart { label: value.to_owned(), ..crate::chart::ChartPart::default() };
                node.detail = Some(Box::new(crate::parse::Detail::ChartPart(part)));
            }
        },
        BoundAttr::HoleText => {
            if let Some(crate::parse::Detail::Chart(spec)) = node.detail.as_deref_mut() {
                spec.hole_text = Some(value.to_owned());
            }
        }
    }
    Ok(())
}

/// A table of contents section is bound after layout, without the document's tokens, so it can't check a bound
/// attribute: refuse one when the data is applied.
fn refuse_bound_attrs(nodes: &[Node]) -> Result<(), String> {
    for node in nodes {
        if let Some((attr, _)) = node.data_attrs.as_ref().and_then(|d| d.bound.first()) {
            return Err(format!("'{}' is not supported in a table of contents section", attr.data_attribute()));
        }
        refuse_bound_attrs(&node.children)?;
    }
    Ok(())
}

// ── Public API ────────────────────────────────────────────────────────────────

/// The data of a render, given as JSON text: `apply` takes it parsed.
///
/// Returns an error that says where `json_data` is not valid JSON.
// The WASI binary binds the data of its request, which comes parsed, so this is for the engine and the tests.
#[allow(dead_code)]
pub fn parse(json_data: &str) -> Result<Value, String> {
    serde_json::from_str(json_data).map_err(|e| format!("data JSON parse error: {e}"))
}

/// Apply data binding to every page in `doc` using `json_data` as the data
/// source.
///
/// The pass is a pure tree transformation: it expands `data-source` loops,
/// filters `data-if` / `data-if-not` conditionals, substitutes `data-value`
/// text content, and sets the attributes that read the data (`data-href`,
/// `data-name`, `data-color`, `data-background`, `data-fill`).  Layout and PDF
/// emit receive a plain `Document` with no `data-*` attributes remaining,
/// except in a table of contents section: it keeps the data and is bound by
/// `apply_toc` once `$toc` exists, and a bulk container, which keeps its
/// template and the data for the layout to bind its records (`BulkRecords`).
///
/// Returns an error if a bound attribute reads a value it can't use.
pub fn apply(doc: &mut Document, root: Value) -> Result<(), String> {
    apply_with(doc, root, Prefixed::default())
}

/// Apply data binding as `apply` does, with `prefixed` bound under its prefixes beside `root`.
///
/// Returns an error if a bound attribute reads a value it can't use.
pub(crate) fn apply_with(doc: &mut Document, root: Value, prefixed: Prefixed) -> Result<(), String> {
    let resolvers = Rc::new(Resolvers::of(doc));
    let shared = Rc::new(root);
    let prefixed = Rc::new(prefixed);
    let root = &*shared;
    let bind = Bind {
        root, prefixed: &prefixed, shared: Some((&shared, &prefixed)), toc_indent_step: None, resolvers: Some(&resolvers),
    };

    for section in &mut doc.sections {
        if let Some(toc) = &mut section.options.toc {
            for sc in &section.children {
                if let crate::parse::SectionChild::Layout { children, .. } = sc {
                    for lc in children {
                        match lc {
                            crate::parse::LayoutChild::Content(node) => refuse_bound_attrs(std::slice::from_ref(node))?,
                            crate::parse::LayoutChild::Region(region) => refuse_bound_attrs(&region.children)?,
                        }
                    }
                }
            }
            toc.data = Some(root.clone());
            continue;
        }
        // A layer is drawn or not by its data-if and data-if-not, and what is in it is bound like the layout.
        let mut children = Vec::with_capacity(section.children.len());
        for mut sc in std::mem::take(&mut section.children) {
            if let crate::parse::SectionChild::Layer(layer) = &mut sc {
                if !bind_layer(layer, &bind)? {
                    continue;
                }
            }
            children.push(sc);
        }
        section.children = children;
        for sc in &mut section.children {
            if let crate::parse::SectionChild::Layout { children: layout_children, .. } = sc {
                // Expand the flat content list (data-source loops can expand nodes).
                let content_nodes = std::mem::take(layout_children);
                let mut new_children = Vec::with_capacity(content_nodes.len());
                let mut out = Vec::new();
                for lc in content_nodes {
                    match lc {
                        crate::parse::LayoutChild::Content(node) => {
                            out.clear();
                            apply_single_node(node, &[], &bind, &mut out)?;
                            new_children.extend(out.drain(..).map(crate::parse::LayoutChild::Content));
                        }
                        crate::parse::LayoutChild::Region(mut region) => {
                            let children = std::mem::take(&mut region.children);
                            region.children = apply_nodes(children, &[], &bind)?;
                            new_children.push(crate::parse::LayoutChild::Region(region));
                        }
                    }
                }
                *layout_children = new_children;
            }
        }
    }

    crate::markdown::expand_pending(&mut doc.sections, Some((root, &*prefixed)), crate::markdown::Pass::Data)?;
    Ok(())
}

/// Bind a layer. Returns `false` when its `data-if` or `data-if-not` say it is not drawn.
///
/// A layer reads single values: an array is read by index (`signers[0].name`), and there is no `data-source`
/// on what is in it.
fn bind_layer(layer: &mut CanvasLayer, bind: &Bind) -> Result<bool, String> {
    if let Some(path) = &layer.data_if {
        if !passes_if(lookup(path, &[], bind.root, bind.prefixed)) { return Ok(false); }
    }
    if let Some(path) = &layer.data_if_not {
        if !passes_if_not(lookup(path, &[], bind.root, bind.prefixed)) { return Ok(false); }
    }
    let mut bound = Vec::with_capacity(layer.children.len());
    for child in std::mem::take(&mut layer.children) {
        match child {
            CanvasPrimitive::Placed(mut placed) => {
                let mut out = Vec::new();
                apply_single_node(placed.node.clone(), &[], bind, &mut out)?;
                // A node filtered out by its data-if is not drawn; there is no data-source to repeat it.
                if let Some(node) = out.pop() {
                    placed.node = node;
                    bound.push(CanvasPrimitive::Placed(placed));
                }
            }
            shape => bound.push(shape),
        }
    }
    layer.children = bound;
    Ok(true)
}

/// Bind the content of a table of contents section. `root` is the caller's data with `$toc` added. Each item
/// that `data-source="$toc"` expands gets `(level - 1) × indent_step` more left padding, and its `href="#"`
/// links point at its entry's bookmark.
pub(crate) fn apply_toc(nodes: Vec<Node>, root: &Value, indent_step: f32) -> Vec<Node> {
    // A table of contents lists the bookmarks, from `$toc`: nothing is bound under a prefix there.
    let prefixed = Prefixed::default();
    let bind = Bind { root, prefixed: &prefixed, shared: None, toc_indent_step: Some(indent_step), resolvers: None };
    // Only a bound attribute can fail, and `apply` refused those in this section when the data came in, or the
    // memory cap, which stops the render at its next check.
    apply_nodes(nodes, &[], &bind).unwrap_or_default()
}

// ── Tree walking ──────────────────────────────────────────────────────────────

fn apply_nodes(nodes: Vec<Node>, stack: &[&Value], bind: &Bind) -> Result<Vec<Node>, String> {
    let mut out = Vec::with_capacity(nodes.len());
    for node in nodes {
        apply_single_node(node, stack, bind, &mut out)?;
    }
    Ok(out)
}

/// Process one node, appending results to `out`.  May produce:
/// - 0 outputs: the node is filtered out by `data-if` / `data-if-not`
/// - 1 output:  the normal case (data resolved and children recursed)
/// - N outputs: the node has `data-source` and is expanded once per array item
fn apply_single_node(node: Node, stack: &[&Value], bind: &Bind, out: &mut Vec<Node>) -> Result<(), String> {
    // A loop over a big array can make many times the nodes of the template, so the cap and the deadline are
    // checked for each.
    crate::memory::check()?;
    crate::deadline::check();
    let (root, prefixed) = (bind.root, bind.prefixed);
    let di  = node.data_attrs.as_ref().and_then(|d| d.data_if.as_deref()).map(str::to_owned);
    let din = node.data_attrs.as_ref().and_then(|d| d.data_if_not.as_deref()).map(str::to_owned);
    let ds  = node.data_attrs.as_ref().and_then(|d| d.data_source.as_deref()).map(str::to_owned);
    let dv  = node.data_attrs.as_ref().and_then(|d| d.data_value.as_deref()).map(str::to_owned);

    // 1. data-if: skip when the path evaluates to a falsy value.
    if let Some(ref path) = di {
        if !passes_if(lookup(path, stack, root, prefixed)) {
            return Ok(());
        }
    }

    // 2. data-if-not: skip when the path evaluates to a truthy value.
    if let Some(ref path) = din {
        if !passes_if_not(lookup(path, stack, root, prefixed)) {
            return Ok(());
        }
    }

    // 3. data-source: expand into one copy per array element. A prefix with nothing bound under it leaves the element
    //    and what is in it as the document wrote them, once.
    if let Some(ref path) = ds {
        let found = match lookup(path, stack, root, prefixed) {
            Lookup::Found(found) => found,
            Lookup::Unbound => {
                out.push(node);
                return Ok(());
            }
        };
        if let Some(Value::Array(items)) = found {
            check_chart_list(&node.kind, path, items.len())?;
            if node.kind == NodeKind::ChartValue {
                out.push(bind_values(node, items, stack, bind)?);
                return Ok(());
            }
            let toc_entries = bind.toc_indent_step.filter(|_| path == TOC_DATA_KEY);
            for item in items {
                let mut new_stack = stack.to_vec();
                new_stack.push(item);
                let mut template = node.clone();
                // Clear binding attrs that belong to the container level so
                // they are not re-evaluated when we recurse into the clone.
                if let Some(d) = &mut template.data_attrs {
                    d.data_source = None;
                    d.data_if     = None;
                    d.data_if_not = None;
                }
                let first = out.len();
                apply_single_node(template, &new_stack, bind, out)?;
                if let Some(indent_step) = toc_entries {
                    for entry_node in &mut out[first..] {
                        finish_toc_entry(entry_node, item, indent_step);
                    }
                }
            }
        }
        // Non-array value or missing path → node produces no output.
        return Ok(());
    }

    // 4. data-value: substitute the text content, or the data a barcode encodes.
    let mut node = node;
    let found = dv.as_deref().map(|path| lookup(path, stack, root, prefixed));
    if let Some(Lookup::Found(found)) = found {
        let text = match node.kind {
            // A chart's value is written without an exponent, and is refused here, by its path, when it is no number.
            NodeKind::ChartValue => value_text(found, dv.as_deref().unwrap_or_default())?,
            _ => value_to_string(found),
        };
        if node.kind == NodeKind::Barcode {
            node.barcode_data = Some(text);
        } else {
            node.text_runs = if text.is_empty() {
                vec![]
            } else {
                vec![TextRun {
                    text,
                    leading_space: false,
                    font:      None,
                    color:     None,
                    href:      None,
                    underline: false,
                    strike:    false,
                    bold:      false,
                    background: None,
                    footnote: None,
                    reference: None,
                }]
            };
        }
    }
    if dv.is_some() {
        if let Some(d) = &mut node.data_attrs {
            d.data_value = None;
        }
    }

    // 5. data-href, data-name, data-color, data-background, data-fill: set the attribute from the data.
    if let Some(resolvers) = bind.resolvers {
        let bound = node.data_attrs.as_mut().map(|d| std::mem::take(&mut d.bound)).unwrap_or_default();
        bind_attributes(&mut node, &bound, stack, bind, resolvers)?;
    }

    // 6. Recurse into children with the current scope. The child a bulk container repeats stays a template, with
    //    its records in the data.
    if let (Some(data), Some(resolvers)) = (node.data_attrs.as_mut().filter(|d| d.bulk), bind.shared.zip(bind.resolvers)) {
        let ((shared, shared_prefixed), resolvers) = resolvers;
        let mut children = Vec::with_capacity(node.children.len());
        for child in std::mem::take(&mut node.children) {
            // A record under a prefix with nothing bound under it is laid out as the document wrote it, once, as a
            // bulk container rendered without data lays out its children.
            let source = child.data_attrs.as_ref().and_then(|d| d.data_source.as_deref());
            let unbound = source.is_some_and(|path| matches!(lookup(path, stack, shared, shared_prefixed), Lookup::Unbound));
            if source.is_some() && !unbound {
                let records = BulkRecords::new(child, children.len(), stack, shared, shared_prefixed, resolvers);
                data.records = Some(Rc::new(records));
            } else {
                apply_single_node(child, stack, bind, &mut children)?;
            }
        }
        node.children = children;
    } else {
        node.children = apply_nodes(std::mem::take(&mut node.children), stack, bind)?;
    }
    // A category keeps its values as numbers once they are bound, and a chart its series and categories, so a chart
    // of many categories doesn't keep a node for each value.
    match node.kind {
        NodeKind::ChartCategory => crate::chart::fold_values(&mut node)?,
        NodeKind::Chart => crate::chart::lower(&mut node)?,
        _ => {}
    }
    out.push(node);
    Ok(())
}

/// The text of a chart's value from the data at `path`: a number as it is, without an exponent, and else the value's
/// text, refused by its path when it is no number.
fn value_text(found: Option<&Value>, path: &str) -> Result<String, String> {
    let text = match found {
        Some(Value::Number(n)) => crate::chart::plain_number(n),
        other => value_to_string(other),
    };
    crate::chart::read_number(&text).map_err(|e| format!("<value data-value=\"{path}\">: {e}"))?;
    Ok(text)
}

/// The values a `<value data-source>` repeats, read into numbers on one node that its category folds with its other
/// values (`chart::fold_values`): a chart of 10,000 categories of 100 series binds a million values, and a node cloned
/// and bound for each took most of its time. Each item is read as the clone of the template would be: its `data-value`
/// in the item's scope, or the template's text where the path's prefix has nothing bound. The template's `data-if` and
/// `data-if-not` were read before the list, as for any element that `data-source` repeats.
fn bind_values(template: Node, items: &[Value], stack: &[&Value], bind: &Bind) -> Result<Node, String> {
    let path = template.data_attrs.as_ref().and_then(|d| d.data_value.clone());
    let written: String = template.text_runs.iter().map(|run| run.text.as_str()).collect();
    let written = crate::chart::read_number(&written).map_err(|e| format!("<value>: {e}"))?;
    let mut scope = stack.to_vec();
    let mut numbers = Vec::with_capacity(items.len());
    for item in items {
        crate::memory::check()?;
        crate::deadline::check();
        scope.push(item);
        let number = match path.as_deref().map(|path| (path, lookup(path, &scope, bind.root, bind.prefixed))) {
            Some((path, Lookup::Found(found))) => crate::chart::read_number(&value_text(found, path)?)?,
            _ => written,
        };
        scope.pop();
        numbers.push(number);
    }
    let mut node = template;
    node.data_attrs = None;
    node.text_runs = Vec::new();
    node.detail = Some(Box::new(crate::parse::Detail::ChartPart(crate::chart::ChartPart {
        values: Some(numbers),
        ..crate::chart::ChartPart::default()
    })));
    Ok(node)
}

/// Refuse a list of the data that repeats more of a chart's parts than a chart holds, before they are made: a category
/// for each of 50,000 items would be 50,000 nodes. What the parts add up to is checked when the chart is read.
fn check_chart_list(kind: &NodeKind, path: &str, items: usize) -> Result<(), String> {
    use crate::chart::{too_many_in_data, MAX_CATEGORIES, MAX_SERIES};
    match kind {
        NodeKind::ChartCategory if items > MAX_CATEGORIES => Err(too_many_in_data("categories", MAX_CATEGORIES, path, items)),
        NodeKind::ChartSeries if items > MAX_SERIES => Err(too_many_in_data("series", MAX_SERIES, path, items)),
        NodeKind::ChartValue if items > MAX_SERIES => {
            Err(format!("{}: a category holds a value for each series", too_many_in_data("series", MAX_SERIES, path, items)))
        }
        _ => Ok(()),
    }
}

// ── Bulk records ──────────────────────────────────────────────────────────────

/// The records of a bulk container: the template its child with `data-source` is, and the data that holds them, which
/// `bind` makes the node of one record from. The layout binds them as its pages reach them (`layout::bulk`), so a page
/// of records is a page of nodes at a time, and the data is the only copy of the rest.
#[derive(Clone)]
pub(crate) struct BulkRecords {
    template: Node,
    data:     Rc<Value>,
    prefixed: Rc<Prefixed>,
    path:     String,
    count:    usize,
    /// Where the records stand among the container's children once they are bound: after the children before them.
    pub(crate) at: usize,
    resolvers: Rc<Resolvers>,
    /// How the items of a bulk list are marked, which `lists::lower` sets when it lowers the list.
    pub(crate) list: Option<crate::lists::BulkItems>,
}

impl std::fmt::Debug for BulkRecords {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BulkRecords").field("path", &self.path).field("count", &self.count).field("at", &self.at).finish()
    }
}

impl BulkRecords {
    /// The records of `template`, which stands at `at` among the bound children of its container, with the scope
    /// `stack` around the container. Its `data-if` and `data-if-not` are read once, there, as they are for a loop
    /// that the binding expands; what does not hold an array gives no records.
    fn new(
        mut template: Node, at: usize, stack: &[&Value], data: &Rc<Value>, prefixed: &Rc<Prefixed>, resolvers: &Rc<Resolvers>,
    ) -> Self {
        let attrs = template.data_attrs.as_mut().map(|d| {
            (d.data_source.take().unwrap_or_default(), d.data_if.take(), d.data_if_not.take())
        });
        let (path, data_if, data_if_not) = attrs.unwrap_or_default();
        let found = |path: &str| lookup(path, stack, data, prefixed);
        let shown = data_if.is_none_or(|p| passes_if(found(&p))) && data_if_not.is_none_or(|p| passes_if_not(found(&p)));
        let count = match found(&path) {
            Lookup::Found(Some(Value::Array(items))) if shown => items.len(),
            _ => 0,
        };
        BulkRecords {
            template, data: Rc::clone(data), prefixed: Rc::clone(prefixed), path, count, at, resolvers: Rc::clone(resolvers),
            list: None,
        }
    }

    /// How many records there are.
    pub(crate) fn len(&self) -> usize {
        self.count
    }

    /// The template, for what the document does to every node before the layout, such as leaving out the optional
    /// content groups of a PDF/A file.
    pub(crate) fn template_mut(&mut self) -> &mut Node {
        &mut self.template
    }

    /// The nodes of the records `range`, bound as the binding binds a loop's copies, and lowered when they are the
    /// items of a list.
    ///
    /// Returns an error if a bound attribute reads a value it can't use, or the render is past its memory cap.
    pub(crate) fn bind(&self, range: std::ops::Range<usize>) -> Result<Vec<Node>, String> {
        // A bulk container stands directly in the layout, so its records are found from the root.
        let Lookup::Found(Some(Value::Array(items))) = lookup(&self.path, &[], &self.data, &self.prefixed) else {
            return Ok(Vec::new());
        };
        let bind = Bind {
            root: &self.data, prefixed: &self.prefixed, shared: None, toc_indent_step: None, resolvers: Some(&self.resolvers),
        };
        let mut out = Vec::with_capacity(range.len());
        for index in range {
            let Some(item) = items.get(index) else { break };
            apply_single_node(self.template.clone(), &[item], &bind, &mut out)?;
            if let (Some(list), Some(node)) = (&self.list, out.last_mut()) {
                crate::lists::lower_bulk_item(node, list, index);
            }
        }
        Ok(out)
    }
}

/// Indent an item expanded from `$toc` by its entry's level, and point the item's `href="#"` links at the
/// entry's bookmark.
fn finish_toc_entry(node: &mut Node, entry: &Value, indent_step: f32) {
    // An entry of the table of contents, which a tagged PDF writes as one (`TOCI`).
    node.role = Role::TocItem;
    let level = entry.get("level").and_then(Value::as_u64).unwrap_or(1);
    node.padding[3] += level.saturating_sub(1) as f32 * indent_step;
    if let Some(anchor) = entry.get("anchor").and_then(Value::as_str) {
        point_links_at(node, anchor);
    }
}

fn point_links_at(node: &mut Node, anchor: &str) {
    if node.url.as_deref() == Some("#") {
        node.url = Some(anchor.to_string());
    }
    for run in &mut node.text_runs {
        if run.href.as_deref() == Some("#") {
            run.href = Some(anchor.to_string());
        }
    }
    for child in &mut node.children {
        point_links_at(child, anchor);
    }
}

// ── Unit tests ────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::{
        Align, BarcodeOptions, DataAttrs, DEFAULT_LINE_HEIGHT, DEFAULT_ORPHANS, DEFAULT_WIDOWS, Direction, HeightMode, Justify, Meta, NodeKind,
        Paginate, RowKeep, TextAlign,
    };
    use std::collections::HashMap;

    // ── Node / Document builders ──────────────────────────────────────────────

    fn bare_node(kind: NodeKind) -> Node {
        Node {
            kind,
            gap: 0.0,
            padding: [0.0; 4],
            background: None,
            border: None,
            radius: 0.0,
            opacity: 1.0,
            shadow: None,
            height_mode: HeightMode::Auto,
            width_constraint: None,
            width_fill: false,
            page_scope: None,
            paginate: Paginate::None,
            keep: RowKeep::None,
            ocg: None,
            role: Role::Auto,
            tag_id: 0,
            debug: false,
            align: Align::Stretch,
            justify: Justify::Start,
            cols: 1,
            col_width: None,
            direction: Direction::Horizontal,
            color: None,
            thickness: 1.0,
            text_runs: vec![],
            font: "Helvetica".to_owned(),
            font_size: 11.0,
            text_color: None,
            text_align: TextAlign::Left,
            widows: DEFAULT_WIDOWS,
            orphans: DEFAULT_ORPHANS,
            line_height: DEFAULT_LINE_HEIGHT,
            max_lines: None,
            ellipsis: false,
            pre_tab: 0,
            flow_runs: false,
            capture: None,
            url: None,
            image_name: None,
            img_height_constraint: None,
            img_aspect: None,
            detail: None,
            barcode_type: None,
            barcode_data: None,
            barcode_options: BarcodeOptions::default(),
            barcode_hrt: false,
            barcode_color: None,
            barcode_bg: None,
            table_cols: String::new(),
            table_style: None,
            col_span: 1,
            row_span: 1,
            field_kind: None,
            field_name: None,
            field_value: None,
            field_label: None,
            field_options: vec![],
            field_required: false,
            field_readonly: false,
            field_checked: false,
            field_max_len: None,
            field_group: None,
            field_action_url: None,
            data_attrs: None,
            bookmarks: vec![],
            children: vec![],
        }
    }

    fn text_node(content: &str) -> Node {
        let mut n = bare_node(NodeKind::Text);
        n.text_runs = vec![TextRun {
            text: content.to_owned(),
            leading_space: false,
            font: None,
            color: None,
            href: None,
            underline: false,
            strike: false,
            bold: false,
            background: None,
            footnote: None,
            reference: None,
        }];
        n
    }

    fn make_doc(children: Vec<Node>) -> Document {
        use crate::parse::{Section, SectionChild, LayoutChild, SectionOptions};
        let layout_children: Vec<LayoutChild> = children.into_iter().map(LayoutChild::Content).collect();
        Document {
            meta: Meta::default(),
            output: Default::default(),
            attachments: Vec::new(),
            fonts: HashMap::new(),
            images: HashMap::new(),
            profiles: HashMap::new(),
            page_width: 595.28,
            bleed: 0.0,
            page_height: 841.89,
            background: None,
            gradients: HashMap::new(),
            colors: HashMap::new(),
            spots: HashMap::new(),
            debug: false,
            footnote_counter: None,
            sections: vec![Section {
                children: vec![SectionChild::Layout { margin: [0.0; 4], gap: 0.0, children: layout_children }],
                options: SectionOptions { size: Some((595.28, 841.89)), ..SectionOptions::default() },
                bookmark: None,
            }],
            font_widths: HashMap::new(),
        }
    }

    /// Extract the flat content nodes from the first section's first layout child.
    fn layout_children(doc: &Document) -> Vec<Node> {
        use crate::parse::{SectionChild, LayoutChild};
        if let SectionChild::Layout { children: ref lc_vec, .. } = doc.sections[0].children[0] {
            lc_vec.iter().filter_map(|lc| {
                if let LayoutChild::Content(n) = lc { Some(n.clone()) } else { None }
            }).collect()
        } else {
            Vec::new()
        }
    }

    // ── Tests ──────────────────────────────────────────────────────────────────

    #[test]
    fn data_value_fills_the_text_of_a_code_as_it_is_and_data_if_leaves_the_box_out() {
        let mut doc = crate::parse::parse(
            r#"<lpdf version="1"><document size="A4"><section><layout>
                <code data-value="snippet">fallback</code><code data-if="show">hidden</code>
            </layout></section></document></lpdf>"#,
        )
        .unwrap();
        apply(&mut doc, parse(r#"{"snippet":"a  b\n\tc","show":false}"#).unwrap()).unwrap();
        let nodes = layout_children(&doc);
        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0].children[0].text_runs[0].text, "a  b\n\tc");
        assert!(nodes[0].children[0].pre_tab > 0);
    }

    #[test]
    fn data_value_substitutes_scalar() {
        let mut n = text_node("fallback");
        n.data_attrs = Some(Box::new(DataAttrs { data_value: Some("name".to_owned()), ..DataAttrs::default() }));
        let mut doc = make_doc(vec![n]);
        apply(&mut doc, parse(r#"{"name":"Acme Inc"}"#).unwrap()).unwrap();
        assert_eq!(layout_children(&doc)[0].text_runs[0].text, "Acme Inc");
    }

    #[test]
    fn data_value_nested_dot_path() {
        let mut n = text_node("fallback");
        n.data_attrs = Some(Box::new(DataAttrs { data_value: Some("customer.name".to_owned()), ..DataAttrs::default() }));
        let mut doc = make_doc(vec![n]);
        apply(&mut doc, parse(r#"{"customer":{"name":"Acme Inc"}}"#).unwrap()).unwrap();
        assert_eq!(layout_children(&doc)[0].text_runs[0].text, "Acme Inc");
    }

    #[test]
    fn data_value_missing_path_produces_empty_runs() {
        let mut n = text_node("fallback");
        n.data_attrs = Some(Box::new(DataAttrs { data_value: Some("nonexistent".to_owned()), ..DataAttrs::default() }));
        let mut doc = make_doc(vec![n]);
        apply(&mut doc, parse(r#"{}"#).unwrap()).unwrap();
        assert!(layout_children(&doc)[0].text_runs.is_empty());
    }

    #[test]
    fn data_source_expands_array() {
        let mut child = text_node("item");
        child.data_attrs = Some(Box::new(DataAttrs { data_value: Some("label".to_owned()), ..DataAttrs::default() }));
        let mut container = bare_node(NodeKind::Column);
        container.data_attrs = Some(Box::new(DataAttrs { data_source: Some("items".to_owned()), ..DataAttrs::default() }));
        container.children = vec![child];
        let mut doc = make_doc(vec![container]);
        apply(
            &mut doc,
            parse(r#"{"items":[{"label":"A"},{"label":"B"},{"label":"C"}]}"#).unwrap(),
        )
        .unwrap();
        let ch = layout_children(&doc);
        assert_eq!(ch.len(), 3);
        assert_eq!(ch[0].children[0].text_runs[0].text, "A");
        assert_eq!(ch[1].children[0].text_runs[0].text, "B");
        assert_eq!(ch[2].children[0].text_runs[0].text, "C");
    }

    /// A text whose `data-value` is `path`.
    fn bound_text(fallback: &str, path: &str) -> Node {
        let mut node = text_node(fallback);
        node.data_attrs = Some(Box::new(DataAttrs { data_value: Some(path.to_owned()), ..DataAttrs::default() }));
        node
    }

    #[test]
    fn a_path_with_a_prefix_reads_the_data_bound_under_it_beside_the_callers() {
        let mut row = bound_text("item", "name");
        row.data_attrs.as_mut().unwrap().data_source = Some("invoice:lines".to_owned());
        let mut hidden = bound_text("tax", "invoice:totals.vatInTaxCurrency");
        hidden.data_attrs.as_mut().unwrap().data_if = Some("invoice:totals.vatInTaxCurrency".to_owned());
        let mut doc = make_doc(vec![bound_text("Seller", "invoice:seller.name"), bound_text("note", "note"), row, hidden]);
        let invoice = parse(r#"{"seller":{"name":"Northwind"},"lines":[{"name":"Paper"},{"name":"Ink"}],"totals":{}}"#).unwrap();
        // The caller's data may have a key of the same name: the two don't meet.
        let root = parse(r#"{"note":"Thanks","seller":{"name":"not this one"},"invoice":{"seller":{"name":"nor this"}}}"#).unwrap();
        apply_with(&mut doc, root, Prefixed::one("invoice", invoice)).unwrap();
        let texts: Vec<String> = layout_children(&doc).iter().map(|n| n.text_runs[0].text.clone()).collect();
        assert_eq!(texts, ["Northwind", "Thanks", "Paper", "Ink"]);
    }

    #[test]
    fn a_prefix_with_nothing_bound_under_it_leaves_the_element_as_the_document_wrote_it() {
        let mut row = bound_text("Item", "name");
        row.data_attrs.as_mut().unwrap().data_source = Some("invoice:lines".to_owned());
        let mut shown = bound_text("VAT in", "invoice:totals.vatInTaxCurrency");
        shown.data_attrs.as_mut().unwrap().data_if = Some("invoice:totals.vatInTaxCurrency".to_owned());
        let mut not_hidden = text_node("kept");
        not_hidden.data_attrs = Some(Box::new(DataAttrs { data_if_not: Some("invoice:paid".to_owned()), ..DataAttrs::default() }));
        let mut doc = make_doc(vec![bound_text("Seller", "invoice:seller.name"), row, shown, not_hidden, bound_text("note", "note")]);
        apply(&mut doc, parse(r#"{"note":"Thanks"}"#).unwrap()).unwrap();
        let texts: Vec<String> = layout_children(&doc).iter().map(|n| n.text_runs[0].text.clone()).collect();
        assert_eq!(texts, ["Seller", "Item", "VAT in", "kept", "Thanks"]);
    }

    #[test]
    fn a_prefix_is_a_name_and_a_colon_at_the_start_of_a_path() {
        assert_eq!(split_prefix("invoice:seller.name"), Some(("invoice", "seller.name")));
        assert_eq!(split_prefix("rechnung-2:lines"), Some(("rechnung-2", "lines")));
        for path in ["seller.name", "/invoice:x", "../invoice:x", "$toc", "2x:y", ":x", "a b:c"] {
            assert_eq!(split_prefix(path), None, "{path}");
        }
    }

    #[test]
    fn data_source_empty_array_removes_node() {
        let mut container = bare_node(NodeKind::Column);
        container.data_attrs = Some(Box::new(DataAttrs { data_source: Some("items".to_owned()), ..DataAttrs::default() }));
        container.children = vec![text_node("item")];
        let mut doc = make_doc(vec![container]);
        apply(&mut doc, parse(r#"{"items":[]}"#).unwrap()).unwrap();
        assert_eq!(layout_children(&doc).len(), 0);
    }

    #[test]
    fn data_if_truthy_keeps_node() {
        let mut n = text_node("premium");
        n.data_attrs = Some(Box::new(DataAttrs { data_if: Some("isPremium".to_owned()), ..DataAttrs::default() }));
        let mut doc = make_doc(vec![n]);
        apply(&mut doc, parse(r#"{"isPremium":true}"#).unwrap()).unwrap();
        assert_eq!(layout_children(&doc).len(), 1);
    }

    #[test]
    fn data_if_falsy_removes_node() {
        let mut n = text_node("premium");
        n.data_attrs = Some(Box::new(DataAttrs { data_if: Some("isPremium".to_owned()), ..DataAttrs::default() }));
        let mut doc = make_doc(vec![n]);
        apply(&mut doc, parse(r#"{"isPremium":false}"#).unwrap()).unwrap();
        assert_eq!(layout_children(&doc).len(), 0);
    }

    #[test]
    fn data_if_not_falsy_keeps_node() {
        let mut n = text_node("unpaid");
        n.data_attrs = Some(Box::new(DataAttrs { data_if_not: Some("isPaid".to_owned()), ..DataAttrs::default() }));
        let mut doc = make_doc(vec![n]);
        apply(&mut doc, parse(r#"{"isPaid":false}"#).unwrap()).unwrap();
        assert_eq!(layout_children(&doc).len(), 1);
    }

    #[test]
    fn data_if_not_truthy_removes_node() {
        let mut n = text_node("unpaid");
        n.data_attrs = Some(Box::new(DataAttrs { data_if_not: Some("isPaid".to_owned()), ..DataAttrs::default() }));
        let mut doc = make_doc(vec![n]);
        apply(&mut doc, parse(r#"{"isPaid":true}"#).unwrap()).unwrap();
        assert_eq!(layout_children(&doc).len(), 0);
    }

    #[test]
    fn data_if_inside_source_per_item() {
        let mut flag = text_node("highlighted");
        flag.data_attrs = Some(Box::new(DataAttrs { data_if: Some("isHighlighted".to_owned()), ..DataAttrs::default() }));
        let mut container = bare_node(NodeKind::Column);
        container.data_attrs = Some(Box::new(DataAttrs { data_source: Some("items".to_owned()), ..DataAttrs::default() }));
        container.children = vec![flag];
        let mut doc = make_doc(vec![container]);
        apply(
            &mut doc,
            parse(r#"{"items":[{"isHighlighted":true},{"isHighlighted":false}]}"#).unwrap(),
        )
        .unwrap();
        let ch = layout_children(&doc);
        assert_eq!(ch.len(), 2);
        assert_eq!(ch[0].children.len(), 1); // flag shown
        assert_eq!(ch[1].children.len(), 0); // flag hidden
    }

    #[test]
    fn data_value_inside_source() {
        let mut child = text_node("desc");
        child.data_attrs = Some(Box::new(DataAttrs { data_value: Some("description".to_owned()), ..DataAttrs::default() }));
        let mut container = bare_node(NodeKind::Column);
        container.data_attrs = Some(Box::new(DataAttrs { data_source: Some("items".to_owned()), ..DataAttrs::default() }));
        container.children = vec![child];
        let mut doc = make_doc(vec![container]);
        apply(
            &mut doc,
            parse(r#"{"items":[{"description":"Consulting"},{"description":"Design"}]}"#).unwrap(),
        )
        .unwrap();
        let ch = layout_children(&doc);
        assert_eq!(ch[0].children[0].text_runs[0].text, "Consulting");
        assert_eq!(ch[1].children[0].text_runs[0].text, "Design");
    }

    #[test]
    fn parent_path_from_nested_source() {
        // outer loop: items[].description  inner loop: items[].notes (unused)
        // child references ../description to read from the outer scope
        let mut inner_child = text_node("note");
        inner_child.data_attrs = Some(Box::new(DataAttrs { data_value: Some("../description".to_owned()), ..DataAttrs::default() }));
        let mut inner_template = bare_node(NodeKind::Column);
        inner_template.children = vec![inner_child];
        let mut inner_loop = bare_node(NodeKind::Column);
        inner_loop.data_attrs = Some(Box::new(DataAttrs { data_source: Some("notes".to_owned()), ..DataAttrs::default() }));
        inner_loop.children = vec![inner_template];

        let mut outer_container = bare_node(NodeKind::Column);
        outer_container.children = vec![inner_loop];
        let mut outer_loop = bare_node(NodeKind::Column);
        outer_loop.data_attrs = Some(Box::new(DataAttrs { data_source: Some("items".to_owned()), ..DataAttrs::default() }));
        outer_loop.children = vec![outer_container];

        let mut doc = make_doc(vec![outer_loop]);
        apply(
            &mut doc,
            parse(r#"{"items":[{"description":"Consulting","notes":[{"text":"Note A"}]}]}"#).unwrap(),
        )
        .unwrap();
        // outer_loop → 1 item → outer_container → inner_loop → 1 note → inner_template → inner_child
        let ch = layout_children(&doc);
        let outer_item     = &ch[0]; // outer_loop template (Column)
        let outer_cont     = &outer_item.children[0];   // outer_container
        let inner_expanded = &outer_cont.children[0];   // inner_loop template clone
        let inner_templ    = &inner_expanded.children[0]; // inner_template
        let inner_child    = &inner_templ.children[0];  // inner_child (Text)
        assert_eq!(inner_child.text_runs[0].text, "Consulting");
    }

    #[test]
    fn root_path_anchor_inside_source() {
        let mut child = text_node("company");
        child.data_attrs = Some(Box::new(DataAttrs { data_value: Some("/company".to_owned()), ..DataAttrs::default() }));
        let mut container = bare_node(NodeKind::Column);
        container.data_attrs = Some(Box::new(DataAttrs { data_source: Some("items".to_owned()), ..DataAttrs::default() }));
        container.children = vec![child];
        let mut doc = make_doc(vec![container]);
        apply(
            &mut doc,
            parse(r#"{"company":"Acme Inc","items":[{"id":1}]}"#).unwrap(),
        )
        .unwrap();
        assert_eq!(
            layout_children(&doc)[0].children[0].text_runs[0].text,
            "Acme Inc"
        );
    }

    #[test]
    fn parent_path_beyond_root_is_clamped() {
        // ../../.. from root level — must clamp to root, not panic
        let mut n = text_node("fallback");
        n.data_attrs = Some(Box::new(DataAttrs { data_value: Some("../../../name".to_owned()), ..DataAttrs::default() }));
        let mut doc = make_doc(vec![n]);
        apply(&mut doc, parse(r#"{"name":"Safe"}"#).unwrap()).unwrap();
        assert_eq!(layout_children(&doc)[0].text_runs[0].text, "Safe");
    }

    #[test]
    fn static_node_unchanged_with_data() {
        let n = text_node("Static text");
        let mut doc = make_doc(vec![n]);
        apply(&mut doc, parse(r#"{"name":"Acme"}"#).unwrap()).unwrap();
        assert_eq!(layout_children(&doc)[0].text_runs[0].text, "Static text");
    }

    #[test]
    fn invalid_json_returns_error() {
        assert!(parse("not json").is_err());
    }

    // ── Layers ────────────────────────────────────────────────────────────────

    /// The layers of the first section of `xml`, with `data` bound to them.
    fn bound_layers(layers: &str, data: &str) -> Vec<CanvasLayer> {
        let xml = format!(r#"<lpdf version="1"><document><section>{layers}</section></document></lpdf>"#);
        let mut doc = crate::parse::parse(&xml).unwrap();
        apply(&mut doc, parse(data).unwrap()).unwrap();
        doc.sections.remove(0).children.into_iter().filter_map(|child| match child {
            crate::parse::SectionChild::Layer(layer) => Some(layer),
            _ => None,
        }).collect()
    }

    /// What a layer's `text-at` and `barcode-at` say: their text and their data.
    fn said(layer: &CanvasLayer) -> Vec<String> {
        layer.children.iter().filter_map(|child| match child {
            CanvasPrimitive::Placed(placed) if placed.node.kind == NodeKind::Barcode => placed.node.barcode_data.clone(),
            CanvasPrimitive::Placed(placed) => Some(placed.node.text_runs.iter().map(|r| r.text.as_str()).collect::<Vec<_>>().join(" ")),
            _ => None,
        }).collect()
    }

    #[test]
    fn data_value_fills_a_text_at_and_a_barcode_at_and_reads_arrays_by_index() {
        let layers = bound_layers(
            r#"<layer>
                <text-at x="0pt" y="0pt" data-value="signers[1].name">Name</text-at>
                <text-at x="0pt" y="20pt" data-value="missing">Fallback</text-at>
                <barcode-at type="qr" data="placeholder" x="0pt" y="40pt" width="40pt" data-value="id"/>
            </layer>"#,
            r#"{"signers":[{"name":"Jane Smith"},{"name":"John Roe"}],"id":"A-77"}"#,
        );
        // A path that is missing gives an empty text, as in the layout.
        assert_eq!(said(&layers[0]), vec!["John Roe", "", "A-77"]);
    }

    #[test]
    fn data_if_and_data_if_not_keep_or_drop_a_text_at() {
        let layers = bound_layers(
            r#"<layer>
                <text-at x="0pt" y="0pt" data-if="paid">PAID</text-at>
                <text-at x="0pt" y="20pt" data-if-not="paid">UNPAID</text-at>
                <text-at x="0pt" y="40pt" data-if="notes">NOTES</text-at>
            </layer>"#,
            r#"{"paid":true,"notes":""}"#,
        );
        assert_eq!(said(&layers[0]), vec!["PAID"]);
    }

    #[test]
    fn a_layer_is_drawn_only_when_its_data_if_and_data_if_not_say_so() {
        let xml = r#"<layer data-if="draft"><text-at x="0pt" y="0pt">DRAFT</text-at></layer>
            <layer data-if-not="draft"><text-at x="0pt" y="0pt">FINAL</text-at></layer>
            <layer><text-at x="0pt" y="0pt">ALWAYS</text-at></layer>"#;
        let names = |data: &str| -> Vec<String> {
            bound_layers(xml, data).iter().flat_map(said).collect()
        };
        assert_eq!(names(r#"{"draft":true}"#), vec!["DRAFT", "ALWAYS"]);
        assert_eq!(names(r#"{"draft":false}"#), vec!["FINAL", "ALWAYS"]);
        // A missing value is falsy.
        assert_eq!(names("{}"), vec!["FINAL", "ALWAYS"]);
    }

    #[test]
    fn data_value_sets_the_data_of_a_barcode_in_the_layout() {
        let xml = r#"<lpdf version="1"><document><section><layout>
            <barcode type="qr" data="placeholder" width="40pt" data-value="id"/></layout></section></document></lpdf>"#;
        let mut doc = crate::parse::parse(xml).unwrap();
        apply(&mut doc, parse(r#"{"id":"A-77"}"#).unwrap()).unwrap();
        assert_eq!(layout_children(&doc)[0].barcode_data.as_deref(), Some("A-77"));
    }

    // ── Bound attributes ──────────────────────────────────────────────────────

    const BOUND_HEAD: &str = r##"<assets><image name="logo"/><image name="photo" ref="photo-key"/></assets>
        <tokens><colors><color name="brand" value="#112233"/></colors></tokens>"##;

    fn bound_xml(layout: &str) -> String {
        format!(r#"<lpdf version="1">{BOUND_HEAD}<document><section><layout>{layout}</layout></section></document></lpdf>"#)
    }

    /// The layout of `layout` with `data` bound.
    fn bound_layout(layout: &str, data: &str) -> Result<Vec<Node>, String> {
        let mut doc = crate::parse::parse(&bound_xml(layout))?;
        apply(&mut doc, parse(data)?)?;
        Ok(layout_children(&doc))
    }

    #[test]
    fn data_href_sets_the_target_of_a_link_for_each_row() {
        let nodes = bound_layout(
            r#"<column data-source="items"><link href="https://fallback.example" data-href="url"><text>Go</text></link></column>"#,
            r#"{"items":[{"url":"https://a.example"},{"url":"https://b.example"},{}]}"#,
        )
        .unwrap();
        let urls: Vec<_> = nodes.iter().map(|row| row.children[0].url.as_deref()).collect();
        // A row with no url keeps the href the document wrote.
        assert_eq!(urls, vec![Some("https://a.example"), Some("https://b.example"), Some("https://fallback.example")]);
    }

    #[test]
    fn data_name_picks_a_declared_image_and_keeps_its_registry_key() {
        let nodes = bound_layout(
            r#"<column data-source="items"><img name="logo" data-name="image" width="40pt"/></column>"#,
            r#"{"items":[{"image":"photo"},{"image":"logo"},{}]}"#,
        )
        .unwrap();
        let keys: Vec<_> = nodes.iter().map(|row| row.children[0].image_name.as_deref()).collect();
        assert_eq!(keys, vec![Some("photo-key"), Some("logo"), Some("logo")]);
    }

    #[test]
    fn data_name_names_the_data_path_of_an_image_that_is_not_declared() {
        let error = bound_layout(
            r#"<img name="logo" data-name="item.image" width="40pt"/>"#,
            r#"{"item":{"image":"nope"}}"#,
        )
        .unwrap_err();
        assert_eq!(error, r#"data-name="item.image": 'nope' is not an image declared in <assets>"#);
    }

    #[test]
    fn data_name_picks_the_image_of_an_img_at() {
        let xml = bound_xml(r#"<layer><img-at x="0pt" y="0pt" width="40pt" name="logo" data-name="image"/></layer>"#)
            .replace("<layout>", "").replace("</layout>", "");
        let mut doc = crate::parse::parse(&xml).unwrap();
        apply(&mut doc, parse(r#"{"image":"photo"}"#).unwrap()).unwrap();
        let layer = doc.sections.remove(0).children.into_iter().find_map(|child| match child {
            crate::parse::SectionChild::Layer(layer) => Some(layer),
            _ => None,
        });
        let key = layer.unwrap().children.into_iter().find_map(|child| match child {
            CanvasPrimitive::Placed(placed) => placed.node.image_name,
            _ => None,
        });
        assert_eq!(key.as_deref(), Some("photo-key"));
    }

    #[test]
    fn data_color_sets_the_text_color_of_a_text_a_divider_and_a_barcode() {
        let nodes = bound_layout(
            r##"<text color="#000000" data-color="status">Late</text>
               <divider data-color="status"/>
               <barcode type="qr" data="x" width="40pt" data-color="status"/>"##,
            r##"{"status":"brand"}"##,
        )
        .unwrap();
        assert_eq!(nodes[0].text_color.as_deref(), Some("#112233"));
        assert_eq!(nodes[1].color.as_deref(), Some("#112233"));
        assert_eq!(nodes[2].barcode_color.as_deref(), Some("#112233"));
    }

    #[test]
    fn data_color_takes_a_hex_value_from_the_data() {
        let nodes = bound_layout(r#"<column data-color="c"/>"#, r##"{"c":"#ABCDEF"}"##).unwrap();
        assert_eq!(nodes[0].text_color.as_deref(), Some("#abcdef"));
    }

    #[test]
    fn data_color_takes_cmyk_rgb_and_hsl_from_the_data() {
        let nodes = bound_layout(
            r#"<column data-color="a"/><column data-color="b"/><column data-background="c"/>"#,
            r#"{"a":"cmyk(0 0 0 100)","b":"hsl(215, 80%, 45%)","c":"rgb(23 99 207)"}"#,
        )
        .unwrap();
        assert_eq!(nodes[0].text_color.as_deref(), Some("cmyk(0, 0, 0, 100)"));
        assert_eq!(nodes[1].text_color.as_deref(), Some("#1763cf"));
        assert_eq!(nodes[2].background.as_deref(), Some("#1763cf"));
    }

    #[test]
    fn data_background_sets_the_fill_of_a_box_and_the_background_of_a_barcode() {
        let nodes = bound_layout(
            r#"<column data-background="fill"/>
               <barcode type="qr" data="x" width="40pt" data-background="fill"/>"#,
            r##"{"fill":"brand"}"##,
        )
        .unwrap();
        assert_eq!(nodes[0].background.as_deref(), Some("#112233"));
        assert_eq!(nodes[1].barcode_bg.as_deref(), Some("#112233"));
    }

    #[test]
    fn data_fill_sets_the_fill_of_a_shape_and_keeps_the_written_one_for_a_missing_path() {
        let nodes = bound_layout(
            r##"<column data-source="items"><shape type="rect" width="20pt" height="6pt" fill="#999999" data-fill="color"/></column>"##,
            r##"{"items":[{"color":"#FF0000"},{}]}"##,
        )
        .unwrap();
        let fills: Vec<_> = nodes.iter().map(|row| row.children[0].shape().and_then(|s| s.fill.clone())).collect();
        assert_eq!(fills, vec![Some("#ff0000".to_owned()), Some("#999999".to_owned())]);
    }

    #[test]
    fn a_bound_attribute_reads_a_loop_scope_the_parent_and_the_root() {
        let nodes = bound_layout(
            r#"<column data-source="groups">
                 <column data-source="items">
                   <text data-color="color">in item</text>
                   <text data-color="../tint">in group</text>
                   <text data-color="/all">in root</text>
                 </column>
               </column>"#,
            r##"{"all":"#000001","groups":[{"tint":"#000002","items":[{"color":"#000003"}]}]}"##,
        )
        .unwrap();
        let texts = &nodes[0].children[0].children;
        let colors: Vec<_> = texts.iter().map(|t| t.text_color.as_deref()).collect();
        assert_eq!(colors, vec![Some("#000003"), Some("#000002"), Some("#000001")]);
    }

    #[test]
    fn a_bound_color_that_is_not_a_color_names_the_attribute_and_the_data_path() {
        let error = bound_layout(r#"<text data-color="item.status">Late</text>"#, r#"{"item":{"status":"chartreuse"}}"#).unwrap_err();
        assert_eq!(error, r#"data-color="item.status": unknown color token: 'chartreuse'"#);
    }

    #[test]
    fn a_bound_value_that_is_not_a_string_is_an_error() {
        let error = bound_layout(r#"<text data-color="n">Late</text>"#, r#"{"n":7}"#).unwrap_err();
        assert_eq!(error, r#"data-color="n": expected a string, found a number"#);
    }

    #[test]
    fn a_gradient_can_fill_a_background_but_not_color_a_text() {
        let xml = r##"<lpdf version="1"><tokens><colors><color name="a" value="#000000"/><color name="b" value="#ffffff"/></colors>
            <gradients><gradient name="fade" type="linear" from="a" to="b"/></gradients></tokens>
            <document><section><layout><column data-background="g"/><text data-color="g">x</text></layout></section></document></lpdf>"##;
        let mut doc = crate::parse::parse(xml).unwrap();
        let error = apply(&mut doc, parse(r#"{"g":"gradient:fade"}"#).unwrap()).unwrap_err();
        assert!(error.starts_with(r#"data-color="g": "#), "{error}");
    }

    #[test]
    fn a_data_attribute_on_an_element_without_that_attribute_is_refused_when_the_document_is_read() {
        let error = crate::parse::parse(&bound_xml(r#"<divider data-background="c"/>"#)).unwrap_err();
        assert!(error.ends_with("unknown attribute 'data-background' — expected data-source, data-if, data-if-not, data-color"), "{error}");
    }

    #[test]
    fn a_table_of_contents_section_refuses_a_bound_attribute() {
        let xml = r#"<lpdf version="1"><document><section type="toc"><layout>
            <column data-source="$toc"><text data-color="c" data-value="label">x</text></column></layout></section></document></lpdf>"#;
        let mut doc = crate::parse::parse(xml).unwrap();
        let error = apply(&mut doc, parse("{}").unwrap()).unwrap_err();
        assert_eq!(error, "'data-color' is not supported in a table of contents section");
    }
}
