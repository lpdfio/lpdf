//! # codegen
//!
//! XML → SDK code generator. Walks an Lpdf XML document and emits idiomatic
//! source code for the requested target language.
//!
//! ## Supported targets
//!
//! | ID       | Language   | Style      |
//! |----------|------------|------------|
//! | `js`     | TypeScript | camelCase  |
//! | `dotnet` | C#         | PascalCase |
//! | `php`    | PHP        | camelCase  |
//! | `python` | Python     | snake_case |
//! | `java`   | Java       | camelCase  |

use std::cell::RefCell;
use std::collections::HashMap;

use roxmltree::{Document, Node, NodeType};

use crate::attr_types::{Constant, Kind, Member};
use crate::schema_attrs::CONSTANTS;
use crate::tokens::{collapse_spaces, is_breaking_space};

// ── Public API ────────────────────────────────────────────────────────────────

/// Options for the code generator.
#[derive(Debug, Clone)]
pub struct CodegenOptions {
    /// Target language/SDK: `"js"`, `"dotnet"`, `"php"`, `"python"` or `"java"`.
    pub target: String,
    /// Indentation size in spaces (2 or 4). Default: 4.
    pub indent: u8,
}

impl Default for CodegenOptions {
    fn default() -> Self {
        CodegenOptions { target: "js".into(), indent: 4 }
    }
}

/// Generate SDK source code from an Lpdf XML string.
///
/// Returns the generated source as a `String`, or an error message.
pub fn codegen(xml: &str, options: &CodegenOptions) -> Result<String, String> {
    let doc = Document::parse(xml).map_err(|e| format!("XML parse error: {e}"))?;
    // A value the engine refuses has no literal of its type to be written as.
    crate::attr_types::check_xml(doc.root_element())?;
    CONSTANTS_WRITTEN.with(|used| used.borrow_mut().clear());

    match options.target.as_str() {
        "js" => {
            let emitter = JsEmitter { indent: options.indent };
            Ok(emitter.emit_document(&doc))
        }
        "dotnet" => {
            let emitter = DotnetEmitter { indent: options.indent };
            Ok(emitter.emit_document(&doc))
        }
        "php" => {
            let emitter = PhpEmitter { indent: options.indent };
            Ok(emitter.emit_document(&doc))
        }
        "python" => {
            let emitter = PythonEmitter { indent: options.indent };
            Ok(emitter.emit_document(&doc))
        }
        "java" => {
            check_java_strings(doc.root_element())?;
            let emitter = JavaEmitter::new(options.indent, true);
            Ok(emitter.emit_document(&doc))
        }
        other => Err(format!("Unknown target: '{other}'. Supported: js, dotnet, php, python, java")),
    }
}

/// Generate SDK source code from one or more Lpdf XML element nodes (a fragment).
///
/// Unlike [`codegen`], this accepts a bare snippet — one or more lpdf elements
/// **without** the `<lpdf>` wrapper.  The output is just the node expression(s)
/// with no imports, no engine setup, and no boilerplate, making it suitable for
/// inline documentation code examples.
///
/// Multiple top-level elements are emitted one per line.
/// Returns an error if the XML is malformed or the target is unsupported.
pub fn codegen_fragment(xml: &str, options: &CodegenOptions) -> Result<String, String> {
    // Wrap in a synthetic root so the parser gets a single-root document.
    let wrapped = format!("<_f_>{xml}</_f_>");
    let doc = Document::parse(&wrapped).map_err(|e| format!("XML parse error: {e}"))?;
    let root = doc.root_element();
    crate::attr_types::check_xml(root)?;
    CONSTANTS_WRITTEN.with(|used| used.borrow_mut().clear());

    let elements: Vec<Node> = root.children().filter(|n| n.is_element()).collect();
    if elements.is_empty() {
        return Err("no elements found in fragment".into());
    }

    let lines: Vec<String> = match options.target.as_str() {
        "js" => {
            let emitter = JsEmitter { indent: options.indent };
            elements.iter().map(|n| emitter.emit_node(n, 0)).collect()
        }
        "dotnet" => {
            let emitter = DotnetEmitter { indent: options.indent };
            elements.iter().map(|n| emitter.emit_node(n, 0)).collect()
        }
        "php" => {
            let emitter = PhpEmitter { indent: options.indent };
            elements.iter().map(|n| emitter.emit_node(n, 0)).collect()
        }
        "python" => {
            let emitter = PythonEmitter { indent: options.indent };
            elements.iter().map(|n| emitter.emit_node(n, 0)).collect()
        }
        "java" => {
            check_java_strings(root)?;
            // A fragment has no class to hold a method, and the docs' fragments are small.
            let emitter = JavaEmitter::new(options.indent, false);
            elements.iter().map(|n| emitter.emit_node(n, 0)).collect()
        }
        other => return Err(format!("Unknown target: '{other}'. Supported: js, dotnet, php, python, java")),
    };

    Ok(lines.join("\n"))
}

// ── Name conversion helpers ───────────────────────────────────────────────────

/// Convert a kebab-case XML attribute name to camelCase (JS/PHP style).
fn to_camel_case(s: &str) -> String {
    let mut result = String::new();
    let mut upper_next = false;
    for ch in s.chars() {
        if ch == '-' {
            upper_next = true;
        } else if upper_next {
            result.push(ch.to_ascii_uppercase());
            upper_next = false;
        } else {
            result.push(ch);
        }
    }
    result
}

/// Convert a kebab-case XML attribute name to snake_case (Python style).
fn to_snake_case(s: &str) -> String {
    s.replace('-', "_")
}

/// Convert a kebab-case XML attribute name to PascalCase (C# style). The name of a standard keeps its letters
/// capitals, as the standard writes it: `pdfa` is `PdfA`, for PDF/A, `pdfua` is `PdfUa`, for PDF/UA, `pdfx` is
/// `PdfX`, for PDF/X, and `facturx` is `FacturX`, for Factur-X, so `facturx-strict` is `FacturXStrict`.
fn to_pascal_case(s: &str) -> String {
    s.split('-')
        .map(|part| match part {
            "pdfa" => "PdfA".to_string(),
            "pdfua" => "PdfUa".to_string(),
            "pdfx" => "PdfX".to_string(),
            "facturx" => "FacturX".to_string(),
            _ => {
                let mut chars = part.chars();
                match chars.next() {
                    None    => String::new(),
                    Some(c) => c.to_ascii_uppercase().to_string() + chars.as_str(),
                }
            }
        })
        .collect()
}

/// Whether an element holds text and `span` children: the layout's `text` and `code` and the layer's `text-at`.
fn is_text_tag(tag: &str) -> bool {
    matches!(tag, "text" | "text-at" | "code" | "markdown-content")
}

/// The elements that stand inside the words of a text: a `span` and a `code-span`, and a `fn`, whose own words
/// are inline too.
fn is_inline_tag(tag: &str) -> bool {
    matches!(tag, "span" | "code-span" | "fn")
}

/// The rules a `<markdown-styles>` holds.
const MARKDOWN_RULES: [&str; 19] = [
    "h1", "h2", "h3", "h4", "h5", "h6", "p", "code", "quote", "li", "hr", "a", "strong", "em", "del", "table", "th", "td",
    "markdown-styles",
];

/// The element a node is. A rule of a `<markdown-styles>` shares its name with an element of the layout (`code`,
/// `li`, `td`, `table`), so it is told apart as `markdown-` and its name: `markdown-code`. A part of a `<chart>` is
/// `chart-` and its name, `chart-series`, as its attribute class is `ChartSeriesAttr`.
fn family_tag(node: &Node) -> String {
    let tag = node.tag_name().name();
    let parent = node.parent_element();
    let in_styles = parent.is_some_and(|parent| parent.has_tag_name("markdown-styles"));
    let in_chart = match tag {
        "series" | "category" => parent.is_some_and(|parent| parent.has_tag_name("chart")),
        "value" => parent.is_some_and(|parent| parent.has_tag_name("category")),
        _ => false,
    };
    if in_styles && MARKDOWN_RULES.contains(&tag) {
        format!("markdown-{tag}")
    } else if in_chart {
        format!("chart-{tag}")
    } else {
        tag.to_string()
    }
}

/// The name a part of a `<chart>` has in `LChart`: `series`, `category` or `value`. `None` for `chart` itself, which
/// `L` holds, and for every other element.
fn chart_member(family: &str) -> Option<&str> {
    family.strip_prefix("chart-")
}

/// A chart's value as code: a number where the SDK writes it back as the same text, `41200` or `-3.5`, and else the
/// text as a string, `'0.250'`, so its decimals, which its label keeps, stay as written. `None` for no value. A whole
/// number past 2^53 is a string too: Java and C# have no integer literal for it past a long, and none reads it
/// exactly as a double.
fn chart_value_literal(node: &Node, target: Target) -> Option<String> {
    const EXACT: f64 = 9_007_199_254_740_992.0;
    let text: String = node.children().filter(|n| n.is_text()).filter_map(|n| n.text()).collect();
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    let number = text.parse::<f64>().ok()
        .filter(|n| n.is_finite() && n.to_string() == text && text != "-0" && n.abs() <= EXACT);
    Some(match number {
        // A whole number past what an int holds is a long in Java, which says so.
        Some(n) if target == Target::Java && n.fract() == 0.0 && !(f64::from(i32::MIN)..=f64::from(i32::MAX)).contains(&n) => {
            format!("{text}L")
        }
        Some(_) => text.to_string(),
        None => piece_literal(target, text),
    })
}

/// The call of a chart's `<value>`: its value as a list of one, or no list for no value.
fn chart_value_call(node: &Node, target: Target, method: &str, attrs: &str) -> String {
    match chart_value_literal(node, target) {
        Some(literal) => format!("{method}({attrs}, {})", target.list(&[literal])),
        None => format!("{method}({attrs})"),
    }
}

/// The name a part of a `<markdown>` has in `LMarkdown`: `styles`, `content` or a rule such as `h1`. `None` for
/// `markdown` itself, which `L` holds, and for every other element.
fn markdown_member(family: &str) -> Option<&str> {
    match family {
        "markdown-styles"  => Some("styles"),
        "markdown-content" => Some("content"),
        other              => other.strip_prefix("markdown-"),
    }
}

/// Return the canonical JS method name for an XML element tag.
fn js_method(tag: &str) -> &'static str {
    match tag {
        "document" => "document",
        "section"  => "section",
        "layout"   => "layout",
        "layer"    => "layer",
        "tokens"   => "tokens",
        "column"   => "column",
        "row"      => "row",
        "grid"     => "grid",
        "list"     => "list",
        "li"       => "li",
        "frame"    => "frame",
        "link"     => "link",
        "bookmark" => "bookmark",
        "text"     => "text",
        "code"     => "code",
        "img"      => "img",
        "shape"    => "shape",
        "divider"  => "divider",
        "table"    => "table",
        "thead"    => "thead",
        "tr"       => "tr",
        "td"       => "td",
        "barcode"  => "barcode",
        "chart"    => "chart",
        "field"    => "field",
        "region"   => "region",
        "span"     => "span",
        "code-span" => "codeSpan",
        "fn"       => "fn",
        "rect"     => "rect",
        "circle"   => "circle",
        "ellipse"  => "ellipse",
        "line"     => "line",
        "path"     => "path",
        "text-at"    => "textAt",
        "img-at"     => "imgAt",
        "barcode-at" => "barcodeAt",
        _          => "element",
    }
}

/// What a JS or Python call for a node is called: `L.text`, and for the parts of a markdown `L.markdown` and
/// `LMarkdown.styles`.
fn js_callee(tag: &str, family: &str) -> String {
    if let Some(member) = chart_member(family) {
        return format!("LChart.{member}");
    }
    match (tag, markdown_member(family)) {
        ("markdown", _)   => "L.markdown".to_string(),
        (_, Some(member)) => format!("LMarkdown.{member}"),
        _                 => format!("L.{}", js_method(tag)),
    }
}

/// What a C# call for a node is called.
fn dotnet_callee(tag: &str, family: &str) -> String {
    if let Some(member) = chart_member(family) {
        return format!("LChart.{}", to_pascal_case(member));
    }
    match (tag, markdown_member(family)) {
        ("markdown", _)   => "L.Markdown".to_string(),
        (_, Some(member)) => format!("LMarkdown.{}", to_pascal_case(member)),
        _                 => format!("L.{}", dotnet_method(tag)),
    }
}

/// What a PHP call for a node is called.
fn php_callee(tag: &str, family: &str) -> String {
    if let Some(member) = chart_member(family) {
        return format!("LChart::{member}");
    }
    match (tag, markdown_member(family)) {
        ("markdown", _)   => "L::markdown".to_string(),
        (_, Some(member)) => format!("LMarkdown::{member}"),
        _                 => format!("L::{}", js_method(tag)),
    }
}

/// What a Python call for a node is called.
fn python_callee(tag: &str, family: &str) -> String {
    if let Some(member) = chart_member(family) {
        return format!("LChart.{member}");
    }
    match (tag, markdown_member(family)) {
        ("markdown", _)   => "L.markdown".to_string(),
        // `del` is a keyword in Python, so the SDK names the rule of struck-through text `del_`.
        (_, Some("del"))  => "LMarkdown.del_".to_string(),
        (_, Some(member)) => format!("LMarkdown.{member}"),
        _                 => format!("L.{}", python_method(tag)),
    }
}

/// What a Java call for a node is called: the JS names, on `L`, `LMarkdown` and `LChart`.
fn java_callee(tag: &str, family: &str) -> String {
    if let Some(member) = chart_member(family) {
        return format!("LChart.{member}");
    }
    match (tag, markdown_member(family)) {
        ("markdown", _)   => "L.markdown".to_string(),
        (_, Some(member)) => format!("LMarkdown.{member}"),
        _                 => format!("L.{}", js_method(tag)),
    }
}

/// Whether the Java builder of an element takes no list of children: the elements that hold none, and the rules of
/// a `<markdown-styles>`. Every other builder takes one, empty for an element with no children.
fn java_takes_no_children(family: &str) -> bool {
    matches!(
        family,
        "divider" | "img" | "shape" | "barcode" | "field" | "bookmark" | "rect" | "line" | "ellipse" | "circle" | "path"
            | "img-at" | "barcode-at" | "chart-series"
    ) || markdown_member(family).is_some_and(|member| member != "styles" && member != "content")
}

/// Return the canonical C# method name for an XML element tag.
fn dotnet_method(tag: &str) -> &'static str {
    match tag {
        "document" => "Document",
        "section"  => "Section",
        "layout"   => "Layout",
        "layer"    => "Layer",
        "tokens"   => "Tokens",
        "column"   => "Column",
        "row"      => "Row",
        "grid"     => "Grid",
        "list"     => "List",
        "li"       => "Li",
        "frame"    => "Frame",
        "link"     => "Link",
        "bookmark" => "Bookmark",
        "text"     => "Text",
        "code"     => "Code",
        "img"      => "Img",
        "shape"    => "Shape",
        "divider"  => "Divider",
        "table"    => "Table",
        "thead"    => "Thead",
        "tr"       => "Tr",
        "td"       => "Td",
        "barcode"  => "Barcode",
        "chart"    => "Chart",
        "field"    => "Field",
        "region"   => "Region",
        "span"     => "Span",
        "code-span" => "CodeSpan",
        "fn"       => "Fn",
        "rect"     => "Rect",
        "circle"   => "Circle",
        "ellipse"  => "Ellipse",
        "line"     => "Line",
        "path"     => "Path",
        "text-at"    => "TextAt",
        "img-at"     => "ImgAt",
        "barcode-at" => "BarcodeAt",
        _          => "Element",
    }
}

// ── Attribute emission ────────────────────────────────────────────────────────

/// A single-quoted string literal, as JS, PHP and Python write one.
fn single_quoted(val: &str) -> String {
    format!("'{}'", val.replace('\\', "\\\\").replace('\'', "\\'"))
}

/// A double-quoted string literal, as C# and Java write one. A line break or a tab in it is written as its escape.
fn double_quoted(val: &str) -> String {
    format!("\"{}\"", escape_controls(&val.replace('\\', "\\\\").replace('"', "\\\"")))
}

/// A line break, a carriage return or a tab as its escape, which JS, C# and Python read in a string.
fn escape_controls(val: &str) -> String {
    val.replace('\n', "\\n").replace('\r', "\\r").replace('\t', "\\t")
}

/// A string literal for a piece of the content of a text or a code, in the language of `target`. The content of
/// a code has lines and tabs, which a single-quoted string reads as they are only in PHP, and not in the way a
/// PHP double-quoted string reads them; so PHP gets the double-quoted one when the piece has any.
fn piece_literal(target: Target, text: &str) -> String {
    match target {
        Target::Dotnet | Target::Java => double_quoted(text),
        Target::Js | Target::Python => escape_controls(&single_quoted(text)),
        Target::Php if text.contains(['\n', '\r', '\t']) => {
            let escaped = text.replace('\\', "\\\\").replace('"', "\\\"").replace('$', "\\$");
            format!("\"{}\"", escape_controls(&escaped))
        }
        Target::Php => single_quoted(text),
    }
}

/// A piece of the content of a `text`, `text-at`, `code`, `span`, `code-span` or `fn`, as the generators write it.
enum TextPiece<'a, 'i> {
    /// A string, with the space that separates it from its neighbour at its edge.
    Str(String),
    /// A `span` or `code-span` element, or an `fn`.
    Span(Node<'a, 'i>),
}

/// The content of a `code`, split as the engine reads it (`parse_code` in `parse.rs`): the text between the
/// spans as it is written, except the line break after the start tag and the indent of the line the end tag
/// stands on. A string has its lines and tabs, and the code the generators write escapes them.
fn code_pieces<'a, 'i>(node: &Node<'a, 'i>) -> Vec<TextPiece<'a, 'i>> {
    let kids: Vec<Node<'a, 'i>> = node.children().filter(|c| c.is_text() || c.is_element()).collect();
    let last = kids.len().saturating_sub(1);
    let mut pieces = Vec::new();
    for (i, child) in kids.into_iter().enumerate() {
        if child.is_text() {
            let mut text = child.text().unwrap_or("");
            if i == 0    { text = crate::parse::without_first_newline(text); }
            if i == last { text = crate::parse::without_last_indent(text); }
            if !text.is_empty() { pieces.push(TextPiece::Str(text.to_string())); }
        } else if child.tag_name().name() == "span" {
            let raw: String = child.children().filter(|n| n.is_text()).filter_map(|n| n.text()).collect();
            if !raw.is_empty() { pieces.push(TextPiece::Span(child)); }
        }
    }
    pieces
}

/// The content of a `text`, `text-at`, `span` or `fn`, split as the engine reads it (`read_text_runs` in `parse.rs`).
///
/// The words of each stretch of text are one string, and a space falls between two runs where the XML has
/// whitespace there, inside a span's edge or outside it: at the end of a string before a span, at the start of
/// one after a span, or as a string of its own between two spans. The SDKs read the strings and spans of a built
/// text the same way, so the code renders the PDF of the XML. Whitespace at either end of the content is dropped.
fn text_pieces<'a, 'i>(node: &Node<'a, 'i>) -> Vec<TextPiece<'a, 'i>> {
    enum Run<'a, 'i> {
        Plain(String),
        Span(Node<'a, 'i>),
    }

    // The Markdown is one string, which keeps its lines and its indent beyond the one all its lines share.
    if node.has_tag_name("markdown-content") {
        let raw: String = node.children().filter(|n| n.is_text()).filter_map(|n| n.text()).collect();
        // The blank lines around it are the XML's layout, not the Markdown's.
        let dedented = crate::markdown::dedent(&raw);
        let text = dedented.trim_start_matches('\n').trim_end();
        return if text.is_empty() { Vec::new() } else { vec![TextPiece::Str(text.to_string())] };
    }
    // What is written in a code keeps its white space, in the code and in the spans of it.
    if node.has_tag_name("code") {
        return code_pieces(node);
    }
    if node.has_tag_name("span") && node.parent_element().is_some_and(|parent| parent.has_tag_name("code")) {
        let raw: String = node.children().filter(|n| n.is_text()).filter_map(|n| n.text()).collect();
        return if raw.is_empty() { Vec::new() } else { vec![TextPiece::Str(raw)] };
    }

    // Each run, with whether whitespace comes before it.
    let mut runs: Vec<(Run<'a, 'i>, bool)> = Vec::new();
    let mut prev_ended_space = false;
    for child in node.children() {
        match child.node_type() {
            NodeType::Text => {
                let raw = child.text().unwrap_or("");
                let words = collapse_spaces(raw);
                if !words.is_empty() {
                    let space = raw.starts_with(is_breaking_space) || prev_ended_space;
                    runs.push((Run::Plain(words), space));
                }
                prev_ended_space = raw.ends_with(is_breaking_space);
            }
            NodeType::Element if matches!(child.tag_name().name(), "span" | "code-span") => {
                let raw: String = child.children().filter(|n| n.is_text()).filter_map(|n| n.text()).collect();
                if !collapse_spaces(&raw).is_empty() {
                    runs.push((Run::Span(child), raw.starts_with(is_breaking_space) || prev_ended_space));
                }
                prev_ended_space = raw.ends_with(is_breaking_space);
            }
            // A footnote has words of its own, in text and spans, and no whitespace of its own reaches the text.
            NodeType::Element if child.tag_name().name() == "fn" => {
                if child.descendants().any(|n| n.is_text() && !collapse_spaces(n.text().unwrap_or("")).is_empty()) {
                    runs.push((Run::Span(child), prev_ended_space));
                }
                prev_ended_space = false;
            }
            _ => {}
        }
    }

    let mut pieces: Vec<TextPiece<'a, 'i>> = Vec::new();
    for (i, (run, space)) in runs.into_iter().enumerate() {
        let space = space && i > 0;
        match run {
            Run::Plain(text) => pieces.push(TextPiece::Str(if space { format!(" {text}") } else { text })),
            Run::Span(span) => {
                if space {
                    match pieces.last_mut() {
                        Some(TextPiece::Str(text)) => text.push(' '),
                        _ => pieces.push(TextPiece::Str(" ".into())),
                    }
                }
                pieces.push(TextPiece::Span(span));
            }
        }
    }
    pieces
}

// ── The assets and tokens of a document ───────────────────────────────────────

/// The language a generator writes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Target {
    Js,
    Dotnet,
    Php,
    Python,
    Java,
}

impl Target {
    fn literal(self, value: &str) -> String {
        match self {
            Target::Dotnet | Target::Java => double_quoted(value),
            _                             => single_quoted(value),
        }
    }

    /// An XML attribute name as the language names the matching member of an attribute object.
    fn member_name(self, xml_name: &str) -> String {
        match self {
            Target::Js | Target::Php | Target::Java => to_camel_case(xml_name),
            Target::Python                          => to_snake_case(xml_name),
            Target::Dotnet                          => to_pascal_case(xml_name),
        }
    }

    /// One member of an attribute object: `name: value`, `name=value`, `Name = value`, or Java's setter `.name(value)`.
    fn member(self, xml_name: &str, value: &str) -> String {
        let name = self.member_name(xml_name);
        match self {
            Target::Js | Target::Php => format!("{name}: {value}"),
            Target::Python           => format!("{name}={value}"),
            Target::Dotnet           => format!("{name} = {value}"),
            Target::Java             => format!(".{name}({value})"),
        }
    }

    /// The value of the attribute `name` of `element`, written as a literal of its type: `true` (`True` in Python) for
    /// a boolean, a number for a number, and a string for the rest, a name for `line-height` included.
    fn attribute(self, element: &Node, name: &str, value: &str) -> String {
        let parent = element.parent_element().map_or("", |p| p.tag_name().name());
        let kind = crate::attr_types::kind_of(parent, element.tag_name().name(), name);
        self.typed(kind, value)
    }

    /// `value` written as a literal of `kind`. A decimal is a `double` in Java, `1.0` and not `1`, which Java would
    /// read as an `int` in a map of the tokens.
    fn typed(self, kind: Kind, value: &str) -> String {
        if let Kind::Constants(names) = kind {
            return match constant_member(names, value) {
                Some((constant, member)) => self.constant_reference(constant, member),
                None => self.literal(value),
            };
        }
        if kind == Kind::Boolean {
            return match (self, value) {
                (Target::Python, "true") => "True".to_string(),
                (Target::Python, _) => "False".to_string(),
                _ => value.to_string(),
            };
        }
        match crate::attr_types::number_text(kind, value) {
            Some(number) if self == Target::Java && !matches!(kind, Kind::Integer { .. }) && !number.contains('.') => {
                format!("{number}.0")
            }
            Some(number) => number,
            None => self.literal(value),
        }
    }

    /// A member of a constant as the language writes it: `Orientation.Landscape`, `Orientation::Landscape` in PHP, and
    /// `Orientation.LANDSCAPE` in Python and Java.
    fn constant_reference(self, constant: &'static Constant, member: &Member) -> String {
        CONSTANTS_WRITTEN.with(|used| used.borrow_mut().push(constant));
        let Member { pascal, snake, .. } = member;
        match self {
            Target::Js | Target::Dotnet => format!("{}.{pascal}", constant.name),
            Target::Php                 => format!("{}::{pascal}", constant.name),
            Target::Python | Target::Java => format!("{}.{snake}", constant.name),
        }
    }

    /// A map from names to values written in the language: `{ a: 'b' }`, `{'a': 'b'}`, `['a' => 'b']`,
    /// `new() { ["a"] = "b" }` or `Map.of("a", "b")`. Java's `Map.of` takes at most ten entries, so a longer map is
    /// `Map.ofEntries(Map.entry("a", "b"), …)`.
    ///
    /// A name given twice keeps only its last entry. The engine takes a `<color>`, a `<gradient>` or a `<ruling>`
    /// named twice and keeps the last, and so do the maps of the other languages, but Java's `Map.of` and
    /// `Map.ofEntries` throw on a repeated name when the program runs.
    fn map(self, entries: &[(String, String)]) -> String {
        let last: Vec<&(String, String)> = entries
            .iter()
            .enumerate()
            .filter(|(i, (key, _))| !entries[i + 1..].iter().any(|(later, _)| later == key))
            .map(|(_, entry)| entry)
            .collect();
        let items: Vec<String> = last
            .iter()
            .map(|(key, value)| match self {
                Target::Js     => format!("{}: {value}", js_key(key)),
                Target::Python => format!("{}: {value}", single_quoted(key)),
                Target::Php    => format!("{} => {value}", single_quoted(key)),
                Target::Dotnet => format!("[{}] = {value}", double_quoted(key)),
                Target::Java if last.len() > 10 => format!("Map.entry({}, {value})", double_quoted(key)),
                Target::Java   => format!("{}, {value}", double_quoted(key)),
            })
            .collect();
        let items = items.join(", ");
        match self {
            Target::Js     => format!("{{ {items} }}"),
            Target::Python => format!("{{{items}}}"),
            Target::Php    => format!("[{items}]"),
            Target::Dotnet => format!("new() {{ {items} }}"),
            Target::Java if last.len() > 10 => format!("Map.ofEntries({items})"),
            Target::Java   => format!("Map.of({items})"),
        }
    }

    /// A list written in the language: `[a, b]`, or `List.of(a, b)` in Java, which has no list literal.
    fn list(self, items: &[String]) -> String {
        match self {
            Target::Java => format!("List.of({})", items.join(", ")),
            _            => format!("[{}]", items.join(", ")),
        }
    }

    /// A gradient or one of its stops, with members written in the language: an object in JS, a dictionary in
    /// Python, where a `from` can't be a field, and an object of `class` in PHP, C# and Java.
    fn record(self, class: &str, members: &[(String, String)]) -> String {
        match self {
            Target::Python => self.map(members),
            _ => self.object(class, members, false),
        }
    }

    /// An object of `class` with the given members, each an XML attribute name and the value written for
    /// it. A JS object has no class. In C# a record such as `DocumentTokens` takes its members as arguments
    /// (`constructor`), where an attribute class takes them in an initializer. A Java object takes each in a setter.
    fn object(self, class: &str, members: &[(String, String)], constructor: bool) -> String {
        let written: Vec<String> = members
            .iter()
            .map(|(name, value)| match (self, constructor) {
                (Target::Dotnet, true) => format!("{}: {value}", self.member_name(name)),
                _                      => self.member(name, value),
            })
            .collect();
        match (self, constructor) {
            (Target::Java, _)         => format!("new {class}(){}", written.concat()),
            (Target::Js, _)           => format!("{{ {} }}", written.join(", ")),
            (Target::Python, _)       => format!("{class}({})", written.join(", ")),
            (Target::Php, _)          => format!("new {class}({})", written.join(", ")),
            (Target::Dotnet, true)    => format!("new {class}({})", written.join(", ")),
            (Target::Dotnet, false)   => format!("new {class} {{ {} }}", written.join(", ")),
        }
    }
}

/// The attributes of an element, each written as a literal of its type, leaving out the ones named in `skip`.
fn written_attributes(target: Target, element: &Node, skip: &[&str]) -> Vec<(String, String)> {
    element
        .attributes()
        .filter(|a| !skip.contains(&a.name()))
        .map(|a| (a.name().to_string(), target.attribute(element, a.name(), a.value())))
        .collect()
}

/// The `<gradients>` of the tokens as the map the SDKs take: each gradient's name to its attributes, and its
/// `stops` as a list. PHP, C# and Java have a `Gradient` and a `GradientStop` class, JS and Python plain objects.
fn gradients_expression(target: Target, gradients: &Node) -> String {
    let entries: Vec<(String, String)> = gradients
        .children()
        .filter(|n| n.is_element() && n.tag_name().name() == "gradient")
        .map(|gradient| {
            let mut members = written_attributes(target, &gradient, &["name"]);
            let stops: Vec<String> = gradient
                .children()
                .filter(|n| n.is_element() && n.tag_name().name() == "stop")
                .map(|stop| target.record("GradientStop", &written_attributes(target, &stop, &[])))
                .collect();
            if !stops.is_empty() {
                members.push(("stops".to_string(), target.list(&stops)));
            }
            (gradient.attribute("name").unwrap_or("").to_string(), target.record("Gradient", &members))
        })
        .collect();
    target.map(&entries)
}

/// The `<spots>` of the tokens as the map the SDKs take: each spot color's name to its ink, its stand-in and whether
/// it overprints. PHP, C# and Java have a `Spot` class, JS and Python plain objects.
fn spots_expression(target: Target, spots: &Node) -> String {
    let entries: Vec<(String, String)> = spots
        .children()
        .filter(|n| n.is_element() && n.tag_name().name() == "spot")
        .map(|spot| {
            let members = written_attributes(target, &spot, &["name"]);
            (spot.attribute("name").unwrap_or("").to_string(), target.record("Spot", &members))
        })
        .collect();
    target.map(&entries)
}

/// The `<rulings>` of the tokens as the map the SDKs take: each ruling's name to its attributes, and its `<lines>` as
/// `lines`, a list. PHP, C# and Java have a `Ruling` and a `RulingLines` class, JS and Python plain objects.
fn rulings_expression(target: Target, rulings: &Node) -> String {
    let entries: Vec<(String, String)> = rulings
        .children()
        .filter(|n| n.is_element() && n.tag_name().name() == "ruling")
        .map(|ruling| {
            let mut members = written_attributes(target, &ruling, &["name"]);
            let lines: Vec<String> = ruling
                .children()
                .filter(|n| n.is_element() && n.tag_name().name() == "lines")
                .map(|lines| target.record("RulingLines", &written_attributes(target, &lines, &[])))
                .collect();
            members.push(("lines".to_string(), target.list(&lines)));
            (ruling.attribute("name").unwrap_or("").to_string(), target.record("Ruling", &members))
        })
        .collect();
    target.map(&entries)
}

/// A key of a JS object literal: bare when it is an identifier, such as `primary`, quoted when it is not,
/// such as `'surface-alt'`.
fn js_key(name: &str) -> String {
    if name.chars().all(|c| c.is_alphanumeric() || c == '_') {
        name.to_string()
    } else {
        single_quoted(name)
    }
}

/// The `assets` of a document as the object the SDK takes: the fonts, images and colour profiles the `<assets>`
/// element declares, each with the attributes of its element. `None` when it declares none.
fn assets_expression(target: Target, assets: &Node) -> Option<String> {
    let mut members: Vec<(String, String)> = Vec::new();
    for (list, tag, class) in [("fonts", "font", "FontAttr"), ("images", "image", "ImageAttr"), ("profiles", "profile", "ProfileAttr")] {
        let declared: Vec<String> = assets
            .children()
            .filter(|n| n.is_element() && n.tag_name().name() == tag)
            .map(|asset| {
                target.object(class, &written_attributes(target, &asset, &[]), false)
            })
            .collect();
        if !declared.is_empty() {
            members.push((list.to_string(), target.list(&declared)));
        }
    }
    (!members.is_empty()).then(|| target.object("DocumentAssets", &members, true))
}

/// Whether any font, image or colour profile of an `<assets>` element has a `src` the SDK has to read.
fn assets_have_src(assets: &Node) -> bool {
    assets
        .children()
        .any(|n| n.is_element() && n.has_attribute("src"))
}

/// The `<file>` elements of a document's `<attachments>`.
fn attached_files<'a, 'i>(document: &Node<'a, 'i>) -> Vec<Node<'a, 'i>> {
    document
        .children()
        .filter(|n| n.is_element() && n.tag_name().name() == "attachments")
        .flat_map(|attachments| attachments.children())
        .filter(|n| n.is_element() && n.tag_name().name() == "file")
        .collect()
}

/// The `attachments` of a document as the list the SDK takes: a `FileAttr` for each `<file>` of its `<attachments>`,
/// with the attributes of the element. `None` when it carries no file.
fn attachments_expression(target: Target, document: &Node) -> Option<String> {
    let files: Vec<String> = attached_files(document)
        .iter()
        .map(|file| target.object("FileAttr", &written_attributes(target, file, &[]), false))
        .collect();
    (!files.is_empty()).then(|| target.list(&files))
}

/// The `tokens` of a document as the object the SDK takes: the colours, the aliases and the scales of the
/// `<tokens>` element. `None` when it has none.
fn tokens_expression(target: Target, tokens: &Node) -> Option<String> {
    let mut members: Vec<(String, String)> = Vec::new();
    for child in tokens.children().filter(|n| n.is_element()) {
        let tag = child.tag_name().name();
        if tag == "spots" || tag == "gradients" || tag == "rulings" {
            if child.children().any(|n| n.is_element()) {
                let expression = match tag {
                    "spots"     => spots_expression(target, &child),
                    "gradients" => gradients_expression(target, &child),
                    _           => rulings_expression(target, &child),
                };
                members.push((tag.to_string(), expression));
            }
            continue;
        }
        // The colours and the aliases are lists of `name` and `value`; the SDK takes each as a map.
        let named = match tag {
            "colors"  => Some("color"),
            "aliases" => Some("alias"),
            _         => None,
        };
        let entries: Vec<(String, String)> = if let Some(entry) = named {
            child
                .children()
                .filter(|n| n.is_element() && n.tag_name().name() == entry)
                .map(|c| {
                    (
                        c.attribute("name").unwrap_or("").to_string(),
                        target.literal(c.attribute("value").unwrap_or("")),
                    )
                })
                .collect()
        } else {
            // A row of slots, each a length, or a factor in the line-height row.
            written_attributes(target, &child, &[])
        };
        if !entries.is_empty() {
            members.push((tag.to_string(), target.map(&entries)));
        }
    }
    (!members.is_empty()).then(|| target.object("DocumentTokens", &members, true))
}

/// The constant that has `value` among the ones in `names`, and its member: `Orientation` and `landscape` give
/// `Orientation` and its `Landscape`. A custom `size`, which no constant has, is `None`.
fn constant_member(names: &[&str], value: &str) -> Option<(&'static Constant, &'static Member)> {
    names.iter().find_map(|name| {
        let constant = CONSTANTS.iter().find(|c| c.name == *name)?;
        let member = constant.members.iter().find(|m| m.value == value)?;
        Some((constant, member))
    })
}

thread_local! {
    /// The constants the code being written names, for its imports: each one `constant_reference` writes.
    static CONSTANTS_WRITTEN: RefCell<Vec<&'static Constant>> = const { RefCell::new(Vec::new()) };
}

/// The constants the code written since `codegen` began names, once each, by name.
fn constants_written() -> Vec<&'static Constant> {
    let mut written = CONSTANTS_WRITTEN.with(|used| used.borrow().clone());
    written.sort_by_key(|constant| constant.name);
    written.dedup_by_key(|constant| constant.name);
    written
}

/// The PHP and .NET namespace of the constants of an area: `Lpdf\Layout`, `Lpdf.Layout`.
fn area_namespace(area: &str, separator: &str) -> String {
    let mut name = area.to_string();
    name[..1].make_ascii_uppercase();
    format!("Lpdf{separator}{name}")
}

/// The SDK classes that generated code uses, once each and in the order they first appear: the attribute
/// classes and the document's meta, output, assets and tokens.
fn classes_used(code: &str) -> Vec<String> {
    let mut used: Vec<String> = Vec::new();
    for word in code.split(|c: char| !c.is_ascii_alphanumeric()) {
        let is_class = word.starts_with(|c: char| c.is_ascii_uppercase())
            && word != "NoAttr"
            && (word.ends_with("Attr")
                || matches!(
                    word,
                    "DocumentMeta" | "DocumentOutput" | "DocumentAssets" | "DocumentTokens" | "Spot" | "Gradient" | "GradientStop"
                        | "Ruling" | "RulingLines"
                ));
        if is_class && !used.iter().any(|u| u == word) {
            used.push(word.to_string());
        }
    }
    used
}

/// The PHP namespace of an SDK class.
fn php_namespace(class: &str) -> &'static str {
    match class {
        "DocumentAttr" | "DocumentMeta" | "DocumentOutput" | "DocumentAssets" | "DocumentTokens" | "SectionAttr" | "LayoutAttr"
        | "FontAttr" | "ImageAttr" | "FileAttr" | "ProfileAttr" | "Spot" | "Gradient" | "GradientStop" | "Ruling" | "RulingLines"
            => "Lpdf\\Kit",
        "LayerAttr" | "RectAttr" | "CircleAttr" | "EllipseAttr" | "LineAttr" | "PathAttr" | "TextAtAttr"
        | "ImgAtAttr" | "BarcodeAtAttr" => "Lpdf\\Canvas",
        markdown if markdown.starts_with("Markdown") => "Lpdf\\Markdown",
        _ => "Lpdf\\Layout",
    }
}


/// The elements of attributes alone that a document folds into its own attributes, `<meta>` then `<output>`: each
/// one that has attributes, written by `write` from its name and its attributes as members of `target`, each a literal
/// of its type, as `linearize: true`.
fn folded_elements(document: &Node, target: Target, write: impl Fn(&str, &[String]) -> String) -> Vec<String> {
    ["meta", "output"]
        .into_iter()
        .filter_map(|name| {
            let element = document.children().find(|n| n.is_element() && n.tag_name().name() == name)?;
            let members: Vec<String> = element
                .attributes()
                .map(|a| target.member(a.name(), &target.attribute(&element, a.name(), a.value())))
                .collect();
            (!members.is_empty()).then(|| write(name, &members))
        })
        .collect()
}

/// Emit JS object literal for the attributes of a node.
///
/// `extra_attrs` are additional key/value pairs injected by the caller
/// (used for folding `<meta>` into `document`).
///
/// Returns `"NoAttr"` when there are no attributes at all.
fn js_attrs(node: &Node, extra_attrs: Option<&[(&str, String)]>) -> String {
    let mut parts: Vec<String> = node
        .attributes()
        .filter(|a| !is_data_binding(a.name()))
        .map(|a| format!("{}: {}", to_camel_case(a.name()), Target::Js.attribute(node, a.name(), a.value())))
        .collect();

    if let Some(extras) = extra_attrs {
        for (k, v) in extras {
            parts.push(format!("{k}: {v}"));
        }
    }

    if parts.is_empty() {
        "NoAttr".into()
    } else {
        format!("{{ {} }}", parts.join(", "))
    }
}

/// Whether an attribute reads the data (`data-value`, `data-source`, `data-if`, `data-if-not`, `data-href`,
/// `data-color`…). The builders have no such attributes, so codegen leaves them out of the code it writes and
/// notes them in a TODO comment.
fn is_data_binding(name: &str) -> bool {
    name.starts_with("data-")
}

/// The TODO comment for one data-binding attribute, after `marker` (`//` or `#`).
fn data_binding_comment(marker: &str, indent_str: &str, attr: &roxmltree::Attribute) -> String {
    let note = if attr.name() == "data-source" { " — loop" } else { "" };
    format!("{indent_str}{marker} TODO (Lpdf) {}: {}{note}\n", attr.name(), attr.value())
}

/// Collect data-binding attributes for TODO comment generation (// style).
fn data_binding_comments(node: &Node, indent_str: &str) -> String {
    node.attributes()
        .filter(|a| is_data_binding(a.name()))
        .map(|a| data_binding_comment("//", indent_str, &a))
        .collect()
}

/// Collect data-binding attributes for TODO comment generation (# style, Python).
fn data_binding_comments_hash(node: &Node, indent_str: &str) -> String {
    node.attributes()
        .filter(|a| is_data_binding(a.name()))
        .map(|a| data_binding_comment("#", indent_str, &a))
        .collect()
}

/// Emit a PHP named-arg constructor call for the attributes of a node.
///
/// Returns `"NoAttr"` when there are no attributes.
fn php_attrs(node: &Node, tag: &str, extra_attrs: Option<&[(&str, String)]>) -> String {
    let mut parts: Vec<String> = node
        .attributes()
        .filter(|a| !is_data_binding(a.name()))
        .map(|a| format!("{}: {}", to_camel_case(a.name()), Target::Php.attribute(node, a.name(), a.value())))
        .collect();

    if let Some(extras) = extra_attrs {
        for (k, v) in extras {
            parts.push(format!("{k}: {v}"));
        }
    }

    if parts.is_empty() {
        "NoAttr".into()
    } else {
        let class = attr_class(tag);
        format!("new {class}({})", parts.join(", "))
    }
}

/// The attribute class of an element: `{Element}Attr`, as the schema's element names give them (`TextAtAttr`
/// for `text-at`).
fn attr_class(tag: &str) -> String {
    format!("{}Attr", to_pascal_case(tag))
}

/// Emit a Python keyword-arg constructor for the attributes of a node.
///
/// Returns `"NoAttr"` when there are no attributes.
fn python_attrs(node: &Node, tag: &str, extra_attrs: Option<&[(&str, String)]>) -> String {
    let mut parts: Vec<String> = node
        .attributes()
        .filter(|a| !is_data_binding(a.name()))
        .map(|a| format!("{}={}", to_snake_case(a.name()), Target::Python.attribute(node, a.name(), a.value())))
        .collect();

    if let Some(extras) = extra_attrs {
        for (k, v) in extras {
            parts.push(format!("{k}={v}"));
        }
    }

    if parts.is_empty() {
        "NoAttr".into()
    } else {
        let class = attr_class(tag);
        format!("{class}({})", parts.join(", "))
    }
}

/// Emit a C# `new() { ... }` initializer for the attributes of a node.
///
/// Returns `"NoAttr"` when there are no attributes.
fn dotnet_attrs(node: &Node, extra_attrs: Option<&[(&str, String)]>) -> String {
    let mut parts: Vec<String> = node
        .attributes()
        .filter(|a| !is_data_binding(a.name()))
        .map(|a| format!("{} = {}", to_pascal_case(a.name()), Target::Dotnet.attribute(node, a.name(), a.value())))
        .collect();

    if let Some(extras) = extra_attrs {
        for (k, v) in extras {
            parts.push(format!("{k} = {v}"));
        }
    }

    if parts.is_empty() {
        "NoAttr".into()
    } else {
        format!("new() {{ {} }}", parts.join(", "))
    }
}

/// Java setters on a new object of the node's attribute class, `new TextAttr().fontSize("12pt")`.
///
/// Returns `"NoAttr"` when there are no attributes.
fn java_attrs(node: &Node, family: &str) -> String {
    let setters: Vec<String> = node
        .attributes()
        .filter(|a| !is_data_binding(a.name()))
        .map(|a| Target::Java.member(a.name(), &Target::Java.attribute(node, a.name(), a.value())))
        .collect();

    if setters.is_empty() {
        "NoAttr".into()
    } else {
        format!("new {}(){}", attr_class(family), setters.concat())
    }
}

// ── JS emitter ────────────────────────────────────────────────────────────────

struct JsEmitter {
    indent: u8,
}

impl JsEmitter {
    fn ind(&self, level: usize) -> String {
        " ".repeat(self.indent as usize * level)
    }

    fn emit_document(&self, doc: &Document) -> String {
        let root = doc.root_element(); // <lpdf>

        let mut assets_node:   Option<Node> = None;
        let mut tokens_node:   Option<Node> = None;
        let mut document_node: Option<Node> = None;

        for child in root.children().filter(|n| n.is_element()) {
            match child.tag_name().name() {
                "assets"   => assets_node   = Some(child),
                "tokens"   => tokens_node   = Some(child),
                "document" => document_node = Some(child),
                _ => {}
            }
        }

        // The assets and tokens are attributes of the document. The SDK reads the fonts and images that
        // have a src from there.
        let doc_expr = document_node.map(|doc_node| self.emit_document_node(&doc_node, 0, assets_node, tokens_node));

        let mut out = String::new();

        let markdown = if doc_expr.as_deref().is_some_and(|code| code.contains("LMarkdown.")) { ", LMarkdown" } else { "" };
        let chart = if doc_expr.as_deref().is_some_and(|code| code.contains("LChart.")) { ", LChart" } else { "" };
        let mut constants: Vec<&str> = constants_written().iter().map(|c| c.name).collect();
        constants.sort_unstable();
        let constants: String = constants.iter().map(|name| format!(", {name}")).collect();
        out.push_str(&format!("import {{ L{chart}{markdown}, NoAttr{constants} }} from '@lpdfio/lpdf'\n"));
        out.push('\n');

        out.push_str("const engine = L.engine()\n");
        out.push('\n');

        if let Some(doc_expr) = doc_expr {
            out.push_str(&format!("const doc = {doc_expr}\n"));
        }

        out.push('\n');
        out.push_str("const pdf = await engine.render(doc)\n");

        out
    }

    /// The document an `<lpdf>` element holds, with its assets and tokens as attributes of the document.
    fn emit_lpdf(&self, lpdf: &Node, level: usize) -> String {
        let child = |tag: &str| lpdf.children().find(|n| n.is_element() && n.tag_name().name() == tag);
        match child("document") {
            Some(document) => self.emit_document_node(&document, level, child("assets"), child("tokens")),
            None => String::new(),
        }
    }

    fn emit_node(&self, node: &Node, level: usize) -> String {
        let tag = node.tag_name().name();

        // Special cases
        match tag {
            "lpdf"     => return self.emit_lpdf(node, level),
            "document" => return self.emit_document_node(node, level, None, None),
            "meta" | "output" | "attachments" => return String::new(), // folded into document
            _ => {}
        }
        let family    = family_tag(node);
        let method    = js_callee(tag, &family);
        let ind0      = self.ind(level);
        let ind1      = self.ind(level + 1);

        // Data-binding TODO comments
        let binding_comments = data_binding_comments(node, &ind0);

        // Build attrs
        let data_value = node.attribute("data-value");
        let attrs = js_attrs(node, None);
        if family == "chart-value" {
            return format!("{binding_comments}{ind0}{}", chart_value_call(node, Target::Js, &method, &attrs));
        }

        // Special: <text> with data-value override
        let text_content_override: Option<String> = data_value.map(|p| format!("{{{p}}}"));

        // Determine children
        let children = self.collect_children(node, tag, level, text_content_override.as_deref());

        let call = if children.is_empty() {
            // Leaf — no children arg
            format!("{binding_comments}{ind0}{method}({attrs})")
        } else if is_text_tag(tag) {
            format!("{binding_comments}{}", self.emit_text_call(&ind0, &ind1, &method, &attrs, &children))
        } else if is_inline_tag(tag) {
            // span always inline: L.span({...}, ['content'])
            format!("{binding_comments}{ind0}{method}({attrs}, [{}])", children.join(", "))
        } else {
            format!("{binding_comments}{}", self.emit_block_call(&ind0, &ind1, &method, &attrs, &children))
        };

        call
    }

    fn emit_document_node(&self, node: &Node, level: usize, assets: Option<Node>, tokens: Option<Node>) -> String {
        let ind0 = self.ind(level);
        let ind1 = self.ind(level + 1);
        let method = "L.document";

        // Fold the attributes of <meta> and <output> in, each as an object under its name
        let folded = folded_elements(node, Target::Js, |element, members| format!("{element}: {{ {} }}", members.join(", ")));

        // Build document attrs with the folded meta and output
        let mut doc_parts: Vec<String> = node
            .attributes()
            .map(|a| format!("{}: {}", to_camel_case(a.name()), Target::Js.attribute(node, a.name(), a.value())))
            .collect();

        if let Some(assets) = assets.and_then(|a| assets_expression(Target::Js, &a)) {
            doc_parts.push(Target::Js.member("assets", &assets));
        }
        if let Some(tokens) = tokens.and_then(|t| tokens_expression(Target::Js, &t)) {
            doc_parts.push(Target::Js.member("tokens", &tokens));
        }
        doc_parts.extend(folded);
        if let Some(files) = attachments_expression(Target::Js, node) {
            doc_parts.push(Target::Js.member("attachments", &files));
        }

        let attrs = if doc_parts.is_empty() {
            "NoAttr".into()
        } else {
            format!("{{ {} }}", doc_parts.join(", "))
        };

        // Emit children (skip meta and output)
        let mut children: Vec<String> = Vec::new();
        children.extend(
            node.children()
                .filter(|n| n.is_element() && !matches!(n.tag_name().name(), "meta" | "output" | "attachments"))
                .map(|n| self.emit_node(&n, level + 1))
                .filter(|s| !s.is_empty()),
        );

        self.emit_block_call(&ind0, &ind1, &method, &attrs, &children)
    }

    /// Collect children of a node as emitted strings.
    fn collect_children(
        &self,
        node: &Node,
        tag: &str,
        level: usize,
        text_content_override: Option<&str>,
    ) -> Vec<String> {
        let mut children: Vec<String> = Vec::new();

        if is_text_tag(tag) || is_inline_tag(tag) {
            // Mixed text + <span> children
            let override_text = text_content_override;

            if let Some(placeholder) = override_text {
                // data-value replaces all content
                children.push(format!("'{placeholder}'"));
            } else {
                for piece in text_pieces(node) {
                    match piece {
                        TextPiece::Str(text) => children.push(piece_literal(Target::Js, &text)),
                        // Emit span at level 0 — parent handles indentation
                        TextPiece::Span(span) => children.push(self.emit_node(&span, 0)),
                    }
                }
            }
        } else {
            for child in node.children().filter(|n| n.is_element()) {
                let s = self.emit_node(&child, level + 1);
                if !s.is_empty() {
                    children.push(s);
                }
            }
        }

        children
    }

    fn emit_text_call(
        &self,
        ind0: &str,
        ind1: &str,
        method: &str,
        attrs: &str,
        children: &[String],
    ) -> String {
        if children.len() == 1 {
            // Inline form
            format!("{ind0}{method}({attrs}, [{}])", children[0])
        } else {
            // Multi-line form — children are plain values (strings/inline spans), add indent
            let items: Vec<String> = children.iter().map(|c| format!("{ind1}{c},")).collect();
            format!("{ind0}{method}({attrs}, [\n{}\n{ind0}])", items.join("\n"))
        }
    }

    /// Emit a generic block element with children on separate lines.
    fn emit_block_call(
        &self,
        ind0: &str,
        _ind1: &str,
        method: &str,
        attrs: &str,
        children: &[String],
    ) -> String {
        if children.is_empty() {
            return format!("{ind0}{method}({attrs})");
        }
        // Children already carry their own leading indentation from emit_node.
        let items: Vec<String> = children.iter().map(|c| format!("{c},")).collect();
        format!("{ind0}{method}({attrs}, [\n{}\n{ind0}])", items.join("\n"))
    }
}

// ── C# emitter ────────────────────────────────────────────────────────────────

struct DotnetEmitter {
    indent: u8,
}

impl DotnetEmitter {
    fn ind(&self, level: usize) -> String {
        " ".repeat(self.indent as usize * level)
    }

    fn emit_document(&self, doc: &Document) -> String {
        let root = doc.root_element(); // <lpdf>

        let mut assets_node:   Option<Node> = None;
        let mut tokens_node:   Option<Node> = None;
        let mut document_node: Option<Node> = None;

        for child in root.children().filter(|n| n.is_element()) {
            match child.tag_name().name() {
                "assets"   => assets_node   = Some(child),
                "tokens"   => tokens_node   = Some(child),
                "document" => document_node = Some(child),
                _ => {}
            }
        }

        let body = document_node
            .map(|doc_node| {
                let doc_expr = self.emit_document_node(&doc_node, 0, assets_node, tokens_node);
                format!("var doc = {doc_expr};\n")
            })
            .unwrap_or_default();

        let mut out = String::new();

        out.push_str("using Lpdf;\n");
        // C# writes the attribute classes as `new()`; the ones named are those of the assets and tokens. A constant is
        // in the namespace of its area.
        let mut namespaces: Vec<String> = constants_written().iter().map(|c| area_namespace(c.area, ".")).collect();
        if !classes_used(&body).is_empty() {
            namespaces.push("Lpdf.Kit".to_string());
        }
        namespaces.sort();
        namespaces.dedup();
        for namespace in namespaces {
            out.push_str(&format!("using {namespace};\n"));
        }
        // `NoAttr` is a static member of `L`, written bare as the other targets write it.
        out.push_str("using static Lpdf.L;\n");
        out.push('\n');

        // .NET reads the src of a font, an image or a file through the engine's SrcFallback.
        let files_have_src = document_node.is_some_and(|d| attached_files(&d).iter().any(|f| f.has_attribute("src")));
        if assets_node.is_some_and(|assets| assets_have_src(&assets)) || files_have_src {
            out.push_str("var engine = L.Engine(new() { SrcFallback = File.ReadAllBytes });\n");
        } else {
            out.push_str("var engine = L.Engine();\n");
        }
        out.push('\n');

        out.push_str(&body);
        out.push('\n');
        out.push_str("var pdf = engine.Render(doc);\n");

        out
    }

    /// The document an `<lpdf>` element holds, with its assets and tokens as attributes of the document.
    fn emit_lpdf(&self, lpdf: &Node, level: usize) -> String {
        let child = |tag: &str| lpdf.children().find(|n| n.is_element() && n.tag_name().name() == tag);
        match child("document") {
            Some(document) => self.emit_document_node(&document, level, child("assets"), child("tokens")),
            None => String::new(),
        }
    }

    fn emit_node(&self, node: &Node, level: usize) -> String {
        let tag = node.tag_name().name();

        match tag {
            "lpdf"     => return self.emit_lpdf(node, level),
            "document" => return self.emit_document_node(node, level, None, None),
            "meta" | "output" | "attachments" => return String::new(),
            _ => {}
        }
        let family    = family_tag(node);
        let method    = dotnet_callee(tag, &family);
        let ind0      = self.ind(level);
        let ind1      = self.ind(level + 1);

        let binding_comments = data_binding_comments(node, &ind0);
        let data_value = node.attribute("data-value");
        let attrs = dotnet_attrs(node, None);
        if family == "chart-value" {
            return format!("{binding_comments}{ind0}{}", chart_value_call(node, Target::Dotnet, &method, &attrs));
        }
        let text_content_override: Option<String> = data_value.map(|p| format!("{{{p}}}"));

        let children = self.collect_children(node, tag, level, text_content_override.as_deref());

        if children.is_empty() {
            format!("{binding_comments}{ind0}{method}({attrs})")
        } else if is_text_tag(tag) {
            format!("{binding_comments}{}", self.emit_text_call(&ind0, &ind1, &method, &attrs, &children))
        } else if is_inline_tag(tag) {
            format!("{binding_comments}{ind0}{method}({attrs}, [{}])", children.join(", "))
        } else {
            format!("{binding_comments}{}", self.emit_block_call(&ind0, &method, &attrs, &children))
        }
    }

    fn emit_document_node(&self, node: &Node, level: usize, assets: Option<Node>, tokens: Option<Node>) -> String {
        let ind0   = self.ind(level);
        let method = "L.Document";

        let folded = folded_elements(node, Target::Dotnet, |element, members| {
            format!("{} = new() {{ {} }}", to_pascal_case(element), members.join(", "))
        });

        let mut doc_parts: Vec<String> = node
            .attributes()
            .map(|a| format!("{} = {}", to_pascal_case(a.name()), Target::Dotnet.attribute(node, a.name(), a.value())))
            .collect();

        if let Some(assets) = assets.and_then(|a| assets_expression(Target::Dotnet, &a)) {
            doc_parts.push(Target::Dotnet.member("assets", &assets));
        }
        if let Some(tokens) = tokens.and_then(|t| tokens_expression(Target::Dotnet, &t)) {
            doc_parts.push(Target::Dotnet.member("tokens", &tokens));
        }
        doc_parts.extend(folded);
        if let Some(files) = attachments_expression(Target::Dotnet, node) {
            doc_parts.push(Target::Dotnet.member("attachments", &files));
        }

        let attrs = if doc_parts.is_empty() {
            "NoAttr".into()
        } else {
            format!("new() {{ {} }}", doc_parts.join(", "))
        };

        let mut children: Vec<String> = Vec::new();
        children.extend(
            node.children()
                .filter(|n| n.is_element() && !matches!(n.tag_name().name(), "meta" | "output" | "attachments"))
                .map(|n| self.emit_node(&n, level + 1))
                .filter(|s| !s.is_empty()),
        );

        self.emit_block_call(&ind0, &method, &attrs, &children)
    }

    fn collect_children(
        &self,
        node: &Node,
        tag: &str,
        level: usize,
        text_content_override: Option<&str>,
    ) -> Vec<String> {
        let mut children: Vec<String> = Vec::new();

        if is_text_tag(tag) || is_inline_tag(tag) {
            if let Some(placeholder) = text_content_override {
                children.push(format!("\"{placeholder}\""));
            } else {
                for piece in text_pieces(node) {
                    match piece {
                        TextPiece::Str(text) => children.push(double_quoted(&text)),
                        // Emit span at level 0 — parent handles indentation
                        TextPiece::Span(span) => children.push(self.emit_node(&span, 0)),
                    }
                }
            }
        } else {
            for child in node.children().filter(|n| n.is_element()) {
                let s = self.emit_node(&child, level + 1);
                if !s.is_empty() {
                    children.push(s);
                }
            }
        }

        children
    }

    fn emit_text_call(
        &self,
        ind0: &str,
        ind1: &str,
        method: &str,
        attrs: &str,
        children: &[String],
    ) -> String {
        if children.len() == 1 {
            format!("{ind0}{method}({attrs}, [{}])", children[0])
        } else {
            let items: Vec<String> = children.iter().map(|c| format!("{ind1}{c},")).collect();
            format!("{ind0}{method}({attrs}, [\n{}\n{ind0}])", items.join("\n"))
        }
    }

    fn emit_block_call(
        &self,
        ind0: &str,
        method: &str,
        attrs: &str,
        children: &[String],
    ) -> String {
        if children.is_empty() {
            return format!("{ind0}{method}({attrs})");
        }
        let items: Vec<String> = children.iter().map(|c| format!("{c},")).collect();
        format!("{ind0}{method}({attrs}, [\n{}\n{ind0}])", items.join("\n"))
    }
}

// ── PHP emitter ───────────────────────────────────────────────────────────────

struct PhpEmitter {
    indent: u8,
}

impl PhpEmitter {
    fn ind(&self, level: usize) -> String {
        " ".repeat(self.indent as usize * level)
    }

    fn emit_document(&self, doc: &Document) -> String {
        let root = doc.root_element();

        let mut assets_node:   Option<Node> = None;
        let mut tokens_node:   Option<Node> = None;
        let mut document_node: Option<Node> = None;

        for child in root.children().filter(|n| n.is_element()) {
            match child.tag_name().name() {
                "assets"   => assets_node   = Some(child),
                "tokens"   => tokens_node   = Some(child),
                "document" => document_node = Some(child),
                _ => {}
            }
        }

        let body = document_node
            .map(|doc_node| {
                let doc_expr = self.emit_document_node(&doc_node, 0, assets_node, tokens_node);
                format!("$doc = {doc_expr};\n")
            })
            .unwrap_or_default();

        let mut out = String::new();

        out.push_str("<?php\n\n");
        out.push_str("require_once 'vendor/autoload.php';\n\n");
        out.push_str("use Lpdf\\L;\n");
        if body.contains("LChart::") {
            out.push_str("use Lpdf\\LChart;\n");
        }
        if body.contains("LMarkdown::") {
            out.push_str("use Lpdf\\LMarkdown;\n");
        }
        out.push_str("use const Lpdf\\NoAttr;\n");
        let mut classes: Vec<String> = classes_used(&body)
            .iter()
            .map(|class| format!("{}\\{class}", php_namespace(class)))
            .chain(constants_written().iter().map(|c| format!("{}\\{}", area_namespace(c.area, "\\"), c.name)))
            .collect();
        classes.sort();
        for class in classes {
            out.push_str(&format!("use {class};\n"));
        }
        out.push('\n');

        out.push_str("$engine = L::engine();\n");
        out.push('\n');

        out.push_str(&body);
        out.push('\n');
        out.push_str("$pdf = $engine->render($doc);\n");

        out
    }

    /// The document an `<lpdf>` element holds, with its assets and tokens as attributes of the document.
    fn emit_lpdf(&self, lpdf: &Node, level: usize) -> String {
        let child = |tag: &str| lpdf.children().find(|n| n.is_element() && n.tag_name().name() == tag);
        match child("document") {
            Some(document) => self.emit_document_node(&document, level, child("assets"), child("tokens")),
            None => String::new(),
        }
    }

    fn emit_node(&self, node: &Node, level: usize) -> String {
        let tag = node.tag_name().name();

        match tag {
            "lpdf"     => return self.emit_lpdf(node, level),
            "document" => return self.emit_document_node(node, level, None, None),
            "meta" | "output" | "attachments" => return String::new(),
            _ => {}
        }
        // PHP uses same method names as JS (camelCase)
        let family    = family_tag(node);
        let method    = php_callee(tag, &family);
        let ind0      = self.ind(level);
        let ind1      = self.ind(level + 1);

        let binding_comments = data_binding_comments(node, &ind0);
        let data_value = node.attribute("data-value");
        let attrs = php_attrs(node, &family, None);
        if family == "chart-value" {
            return format!("{binding_comments}{ind0}{}", chart_value_call(node, Target::Php, &method, &attrs));
        }
        let text_content_override: Option<String> = data_value.map(|p| format!("{{{p}}}"));

        let children = self.collect_children(node, tag, level, text_content_override.as_deref());

        if children.is_empty() {
            format!("{binding_comments}{ind0}{method}({attrs})")
        } else if is_text_tag(tag) {
            format!("{binding_comments}{}", self.emit_text_call(&ind0, &ind1, &method, &attrs, &children))
        } else if is_inline_tag(tag) {
            format!("{binding_comments}{ind0}{method}({attrs}, [{}])", children.join(", "))
        } else {
            format!("{binding_comments}{}", self.emit_block_call(&ind0, &method, &attrs, &children))
        }
    }

    fn emit_document_node(&self, node: &Node, level: usize, assets: Option<Node>, tokens: Option<Node>) -> String {
        let ind0   = self.ind(level);
        let method = "L::document";

        let folded = folded_elements(node, Target::Php, |element, members| {
            format!("{element}: new Document{}({})", to_pascal_case(element), members.join(", "))
        });

        let mut doc_parts: Vec<String> = node
            .attributes()
            .map(|a| format!("{}: {}", to_camel_case(a.name()), Target::Php.attribute(node, a.name(), a.value())))
            .collect();

        if let Some(assets) = assets.and_then(|a| assets_expression(Target::Php, &a)) {
            doc_parts.push(Target::Php.member("assets", &assets));
        }
        if let Some(tokens) = tokens.and_then(|t| tokens_expression(Target::Php, &t)) {
            doc_parts.push(Target::Php.member("tokens", &tokens));
        }
        doc_parts.extend(folded);
        if let Some(files) = attachments_expression(Target::Php, node) {
            doc_parts.push(Target::Php.member("attachments", &files));
        }

        let attrs = if doc_parts.is_empty() {
            "NoAttr".into()
        } else {
            format!("new DocumentAttr({})", doc_parts.join(", "))
        };

        let mut children: Vec<String> = Vec::new();
        children.extend(
            node.children()
                .filter(|n| n.is_element() && !matches!(n.tag_name().name(), "meta" | "output" | "attachments"))
                .map(|n| self.emit_node(&n, level + 1))
                .filter(|s| !s.is_empty()),
        );

        self.emit_block_call(&ind0, &method, &attrs, &children)
    }

    fn collect_children(
        &self,
        node: &Node,
        tag: &str,
        level: usize,
        text_content_override: Option<&str>,
    ) -> Vec<String> {
        let mut children: Vec<String> = Vec::new();

        if is_text_tag(tag) || is_inline_tag(tag) {
            if let Some(placeholder) = text_content_override {
                children.push(format!("'{placeholder}'"));
            } else {
                for piece in text_pieces(node) {
                    match piece {
                        TextPiece::Str(text) => children.push(piece_literal(Target::Php, &text)),
                        // Emit span at level 0 — parent handles indentation
                        TextPiece::Span(span) => children.push(self.emit_node(&span, 0)),
                    }
                }
            }
        } else {
            for child in node.children().filter(|n| n.is_element()) {
                let s = self.emit_node(&child, level + 1);
                if !s.is_empty() {
                    children.push(s);
                }
            }
        }

        children
    }

    fn emit_text_call(
        &self,
        ind0: &str,
        ind1: &str,
        method: &str,
        attrs: &str,
        children: &[String],
    ) -> String {
        if children.len() == 1 {
            format!("{ind0}{method}({attrs}, [{}])", children[0])
        } else {
            let items: Vec<String> = children.iter().map(|c| format!("{ind1}{c},")).collect();
            format!("{ind0}{method}({attrs}, [\n{}\n{ind0}])", items.join("\n"))
        }
    }

    fn emit_block_call(
        &self,
        ind0: &str,
        method: &str,
        attrs: &str,
        children: &[String],
    ) -> String {
        if children.is_empty() {
            return format!("{ind0}{method}({attrs})");
        }
        let items: Vec<String> = children.iter().map(|c| format!("{c},")).collect();
        format!("{ind0}{method}({attrs}, [\n{}\n{ind0}])", items.join("\n"))
    }
}

// ── Python emitter ────────────────────────────────────────────────────────────

struct PythonEmitter {
    indent: u8,
}

impl PythonEmitter {
    fn ind(&self, level: usize) -> String {
        " ".repeat(self.indent as usize * level)
    }

    fn emit_document(&self, doc: &Document) -> String {
        let root = doc.root_element();

        let mut assets_node:   Option<Node> = None;
        let mut tokens_node:   Option<Node> = None;
        let mut document_node: Option<Node> = None;

        for child in root.children().filter(|n| n.is_element()) {
            match child.tag_name().name() {
                "assets"   => assets_node   = Some(child),
                "tokens"   => tokens_node   = Some(child),
                "document" => document_node = Some(child),
                _ => {}
            }
        }

        let body = document_node
            .map(|doc_node| {
                let doc_expr = self.emit_document_node(&doc_node, 0, assets_node, tokens_node);
                format!("doc = {doc_expr}\n")
            })
            .unwrap_or_default();

        let mut out = String::new();

        let mut imports = vec!["L".to_string(), "NoAttr".to_string()];
        if body.contains("LMarkdown.") {
            imports.insert(1, "LMarkdown".to_string());
        }
        if body.contains("LChart.") {
            imports.insert(1, "LChart".to_string());
        }
        let mut classes = classes_used(&body);
        classes.extend(constants_written().iter().map(|c| c.name.to_string()));
        classes.sort();
        imports.extend(classes);
        out.push_str(&format!("from lpdf import {}\n", imports.join(", ")));
        out.push('\n');

        out.push_str("engine = L.engine()\n");
        out.push('\n');

        out.push_str(&body);
        out.push('\n');
        out.push_str("pdf = engine.render(doc)\n");

        out
    }

    /// The document an `<lpdf>` element holds, with its assets and tokens as attributes of the document.
    fn emit_lpdf(&self, lpdf: &Node, level: usize) -> String {
        let child = |tag: &str| lpdf.children().find(|n| n.is_element() && n.tag_name().name() == tag);
        match child("document") {
            Some(document) => self.emit_document_node(&document, level, child("assets"), child("tokens")),
            None => String::new(),
        }
    }

    fn emit_node(&self, node: &Node, level: usize) -> String {
        let tag = node.tag_name().name();

        match tag {
            "lpdf"     => return self.emit_lpdf(node, level),
            "document" => return self.emit_document_node(node, level, None, None),
            "meta" | "output" | "attachments" => return String::new(),
            _ => {}
        }
        // Python uses same method names as JS (snake_case only for multi-word: textAt → text_at)
        let family    = family_tag(node);
        let method    = python_callee(tag, &family);
        let ind0      = self.ind(level);
        let ind1      = self.ind(level + 1);

        let binding_comments = data_binding_comments_hash(node, &ind0);
        let data_value = node.attribute("data-value");
        let attrs = python_attrs(node, &family, None);
        if family == "chart-value" {
            return format!("{binding_comments}{ind0}{}", chart_value_call(node, Target::Python, &method, &attrs));
        }
        let text_content_override: Option<String> = data_value.map(|p| format!("{{{p}}}"));

        let children = self.collect_children(node, tag, level, text_content_override.as_deref());

        if children.is_empty() {
            format!("{binding_comments}{ind0}{method}({attrs})")
        } else if is_text_tag(tag) {
            format!("{binding_comments}{}", self.emit_text_call(&ind0, &ind1, &method, &attrs, &children))
        } else if is_inline_tag(tag) {
            format!("{binding_comments}{ind0}{method}({attrs}, [{}])", children.join(", "))
        } else {
            format!("{binding_comments}{}", self.emit_block_call(&ind0, &method, &attrs, &children))
        }
    }

    fn emit_document_node(&self, node: &Node, level: usize, assets: Option<Node>, tokens: Option<Node>) -> String {
        let ind0   = self.ind(level);
        let method = "L.document";

        let folded = folded_elements(node, Target::Python, |element, members| {
            format!("{element}=Document{}({})", to_pascal_case(element), members.join(", "))
        });

        let mut doc_parts: Vec<String> = node
            .attributes()
            .map(|a| format!("{}={}", to_snake_case(a.name()), Target::Python.attribute(node, a.name(), a.value())))
            .collect();

        if let Some(assets) = assets.and_then(|a| assets_expression(Target::Python, &a)) {
            doc_parts.push(Target::Python.member("assets", &assets));
        }
        if let Some(tokens) = tokens.and_then(|t| tokens_expression(Target::Python, &t)) {
            doc_parts.push(Target::Python.member("tokens", &tokens));
        }
        doc_parts.extend(folded);
        if let Some(files) = attachments_expression(Target::Python, node) {
            doc_parts.push(Target::Python.member("attachments", &files));
        }

        let attrs = if doc_parts.is_empty() {
            "NoAttr".into()
        } else {
            format!("DocumentAttr({})", doc_parts.join(", "))
        };

        let mut children: Vec<String> = Vec::new();
        children.extend(
            node.children()
                .filter(|n| n.is_element() && !matches!(n.tag_name().name(), "meta" | "output" | "attachments"))
                .map(|n| self.emit_node(&n, level + 1))
                .filter(|s| !s.is_empty()),
        );

        self.emit_block_call(&ind0, &method, &attrs, &children)
    }

    fn collect_children(
        &self,
        node: &Node,
        tag: &str,
        level: usize,
        text_content_override: Option<&str>,
    ) -> Vec<String> {
        let mut children: Vec<String> = Vec::new();

        if is_text_tag(tag) || is_inline_tag(tag) {
            if let Some(placeholder) = text_content_override {
                children.push(format!("'{placeholder}'"));
            } else {
                for piece in text_pieces(node) {
                    match piece {
                        TextPiece::Str(text) => children.push(piece_literal(Target::Python, &text)),
                        // Emit span at level 0 — parent handles indentation
                        TextPiece::Span(span) => children.push(self.emit_node(&span, 0)),
                    }
                }
            }
        } else {
            for child in node.children().filter(|n| n.is_element()) {
                let s = self.emit_node(&child, level + 1);
                if !s.is_empty() {
                    children.push(s);
                }
            }
        }

        children
    }

    fn emit_text_call(
        &self,
        ind0: &str,
        ind1: &str,
        method: &str,
        attrs: &str,
        children: &[String],
    ) -> String {
        if children.len() == 1 {
            format!("{ind0}{method}({attrs}, [{}])", children[0])
        } else {
            // Python: no trailing comma on last item
            let last = children.len() - 1;
            let items: Vec<String> = children
                .iter()
                .enumerate()
                .map(|(i, c)| if i < last { format!("{ind1}{c},") } else { format!("{ind1}{c}") })
                .collect();
            format!("{ind0}{method}({attrs}, [\n{}\n{ind0}])", items.join("\n"))
        }
    }

    fn emit_block_call(
        &self,
        ind0: &str,
        method: &str,
        attrs: &str,
        children: &[String],
    ) -> String {
        if children.is_empty() {
            return format!("{ind0}{method}({attrs})");
        }
        // Python: no trailing comma on last item
        let last = children.len() - 1;
        let items: Vec<String> = children
            .iter()
            .enumerate()
            .map(|(i, c)| if i < last { format!("{c},") } else { c.clone() })
            .collect();
        format!("{ind0}{method}({attrs}, [\n{}\n{ind0}])", items.join("\n"))
    }
}

/// Return the Python method name for an XML element tag.
fn python_method(tag: &str) -> &'static str {
    match tag {
        "document" => "document",
        "section"  => "section",
        "layout"   => "layout",
        "layer"    => "layer",
        "tokens"   => "tokens",
        "column"   => "column",
        "row"      => "row",
        "grid"     => "grid",
        "list"     => "list",
        "li"       => "li",
        "frame"    => "frame",
        "link"     => "link",
        "bookmark" => "bookmark",
        "text"     => "text",
        "code"     => "code",
        "img"      => "img",
        "shape"    => "shape",
        "divider"  => "divider",
        "table"    => "table",
        "thead"    => "thead",
        "tr"       => "tr",
        "td"       => "td",
        "barcode"  => "barcode",
        "chart"    => "chart",
        "field"    => "field",
        "region"   => "region",
        "span"     => "span",
        "code-span" => "code_span",
        "fn"       => "fn",
        "rect"     => "rect",
        "circle"   => "circle",
        "ellipse"  => "ellipse",
        "line"     => "line",
        "path"     => "path",
        "text-at"    => "text_at",
        "img-at"     => "img_at",
        "barcode-at" => "barcode_at",
        _          => "element",
    }
}

// ── Java emitter ──────────────────────────────────────────────────────────────

/// The most Java source the code of one method holds before its parts move into methods of their own. The JVM holds a
/// method to 64 KB of bytecode, and the bytecode of the fixtures' code came to at most a quarter of its source
/// (2026-11-04), so this stays well under that. The code of a template, and of every docs example, fits in one.
const JAVA_METHOD_SOURCE: usize = 100 * 1024;

/// The most bytes one string of Java code holds. A class file stores a string with a length of two bytes, and javac
/// refuses one of 65,535 characters or more ("constant string too long"), so a text or an attribute value over this
/// can't be written as Java, where the other languages take it.
const JAVA_STRING_BYTES: usize = 65_534;

/// The bytes of `text` as a class file stores it, in modified UTF-8: a NUL takes two bytes, and a character outside
/// the Basic Multilingual Plane six, three for each half of its UTF-16 pair.
fn java_string_bytes(text: &str) -> usize {
    text.chars()
        .map(|c| match c as u32 {
            0               => 2,
            0x01..=0x7f     => 1,
            0x80..=0x7ff    => 2,
            0x800..=0xffff  => 3,
            _               => 6,
        })
        .sum()
}

/// Refuses a document with a text, or an attribute value, of over `JAVA_STRING_BYTES`, whose Java wouldn't compile.
/// The error names the element and the limit, where javac would only fail on the code.
fn check_java_strings(root: Node) -> Result<(), String> {
    for element in root.descendants().filter(Node::is_element) {
        let tag = element.tag_name().name();
        let texts = (is_text_tag(tag) || is_inline_tag(tag))
            .then(|| text_pieces(&element))
            .unwrap_or_default()
            .into_iter()
            .filter_map(|piece| match piece {
                TextPiece::Str(text) => Some(("its text".to_string(), java_string_bytes(&text))),
                TextPiece::Span(_)   => None,
            });
        let values = element
            .attributes()
            .filter(|a| !is_data_binding(a.name()))
            .map(|a| (format!("its {} attribute", a.name()), java_string_bytes(a.value())));
        if let Some((what, bytes)) = texts.chain(values).find(|(_, bytes)| *bytes > JAVA_STRING_BYTES) {
            return Err(format!(
                "<{tag}>{}: {what} is {bytes} bytes, more than the {JAVA_STRING_BYTES} a string holds in Java code",
                crate::parse::node_loc(&element)
            ));
        }
    }
    Ok(())
}

/// The type the Java builder of an element returns, which a method that builds one returns.
fn java_node_type(family: &str) -> &'static str {
    match family {
        "section"          => "SectionNode",
        "layout"           => "SectionLayout",
        "markdown"         => "SectionMarkdown",
        "layer"            => "LayerNode",
        "bookmark"         => "BookmarkNode",
        "region"           => "RegionNode",
        "text"             => "TextNode",
        "code"             => "CodeNode",
        "divider"          => "DividerNode",
        "img"              => "ImgNode",
        "shape"            => "ShapeNode",
        "barcode"          => "BarcodeNode",
        "field"            => "FieldNode",
        "rect"             => "RectNode",
        "line"             => "LineNode",
        "ellipse"          => "EllipseNode",
        "circle"           => "CircleNode",
        "path"             => "PathNode",
        "text-at"          => "TextAtNode",
        "img-at"           => "ImgAtNode",
        "barcode-at"       => "BarcodeAtNode",
        "markdown-styles"  => "MarkdownStylesNode",
        "markdown-content" => "MarkdownContentNode",
        rule if rule.starts_with("markdown-") => "MarkdownRule",
        _                  => "ContainerNode",
    }
}

struct JavaEmitter {
    indent: u8,
    /// Whether a part too large for one method moves into a method of its own: in a program, and not in a fragment,
    /// which has no class to hold one.
    split: bool,
    /// The methods written so far, each one's whole text.
    methods: RefCell<Vec<String>>,
    /// How many methods of each element there are, which names the next: `section1`, `table2`.
    counts: RefCell<HashMap<String, usize>>,
}

impl JavaEmitter {
    fn new(indent: u8, split: bool) -> Self {
        JavaEmitter { indent, split, methods: RefCell::new(Vec::new()), counts: RefCell::new(HashMap::new()) }
    }

    fn ind(&self, level: usize) -> String {
        " ".repeat(self.indent as usize * level)
    }

    /// A program: a class with a `main` method, as Java 17 has no statements outside a class, and after it the methods
    /// that the parts of a large document moved into. The SDK's classes come from one import, and `NoAttr` is imported
    /// statically, written bare as the other targets write it.
    fn emit_document(&self, doc: &Document) -> String {
        let root = doc.root_element(); // <lpdf>

        let mut assets_node:   Option<Node> = None;
        let mut tokens_node:   Option<Node> = None;
        let mut document_node: Option<Node> = None;

        for child in root.children().filter(|n| n.is_element()) {
            match child.tag_name().name() {
                "assets"   => assets_node   = Some(child),
                "tokens"   => tokens_node   = Some(child),
                "document" => document_node = Some(child),
                _ => {}
            }
        }

        let ind1 = self.ind(1);
        let ind2 = self.ind(2);
        let body = document_node
            .map(|doc_node| {
                let doc_expr = self.emit_document_node(&doc_node, 2, assets_node, tokens_node);
                format!("{ind2}var doc = {};\n", doc_expr.trim_start())
            })
            .unwrap_or_default();

        // Java reads the src of a font, an image or a file through the engine's srcFallback, as .NET does.
        let files_have_src = document_node.is_some_and(|d| attached_files(&d).iter().any(|f| f.has_attribute("src")));
        let reads_src = assets_node.is_some_and(|assets| assets_have_src(&assets)) || files_have_src;
        // The tokens are the only maps.
        let has_maps = tokens_node.is_some_and(|tokens| tokens_expression(Target::Java, &tokens).is_some());

        let mut out = String::new();
        out.push_str("import io.lpdf.*;\n");
        if reads_src {
            out.push_str("import java.nio.file.Files;\nimport java.nio.file.Path;\n");
        }
        out.push_str("import java.util.List;\n");
        if has_maps {
            out.push_str("import java.util.Map;\n");
        }
        out.push_str("import static io.lpdf.L.NoAttr;\n");
        out.push('\n');

        out.push_str("public class Main {\n");
        out.push_str(&format!("{ind1}public static void main(String[] args) {{\n"));
        if reads_src {
            out.push_str(&format!("{ind2}var engine = L.engine(new EngineOptions().srcFallback(src -> Files.readAllBytes(Path.of(src))));\n"));
        } else {
            out.push_str(&format!("{ind2}var engine = L.engine();\n"));
        }
        out.push('\n');

        out.push_str(&body);
        out.push('\n');
        out.push_str(&format!("{ind2}byte[] pdf = engine.render(doc);\n"));
        out.push_str(&format!("{ind1}}}\n"));
        for method in self.methods.borrow().iter() {
            out.push('\n');
            out.push_str(method);
        }
        out.push_str("}\n");

        out
    }

    /// The document an `<lpdf>` element holds, with its assets and tokens as attributes of the document.
    fn emit_lpdf(&self, lpdf: &Node, level: usize) -> String {
        let child = |tag: &str| lpdf.children().find(|n| n.is_element() && n.tag_name().name() == tag);
        match child("document") {
            Some(document) => self.emit_document_node(&document, level, child("assets"), child("tokens")),
            None => String::new(),
        }
    }

    fn emit_node(&self, node: &Node, level: usize) -> String {
        let tag = node.tag_name().name();

        match tag {
            "lpdf"     => return self.emit_lpdf(node, level),
            "document" => return self.emit_document_node(node, level, None, None),
            "meta" | "output" | "attachments" => return String::new(),
            _ => {}
        }
        let family    = family_tag(node);
        let method    = java_callee(tag, &family);
        let ind0      = self.ind(level);
        let ind1      = self.ind(level + 1);

        let binding_comments = data_binding_comments(node, &ind0);
        let data_value = node.attribute("data-value");
        let attrs = java_attrs(node, &family);
        if family == "chart-value" {
            return format!("{binding_comments}{ind0}{}", chart_value_call(node, Target::Java, &method, &attrs));
        }
        let text_content_override: Option<String> = data_value.map(|p| format!("{{{p}}}"));

        let children = if is_text_tag(tag) || is_inline_tag(tag) {
            self.text_children(node, text_content_override.as_deref())
        } else {
            let mut children = self.block_children(node, level);
            self.fit(&mut children, method.len() + attrs.len(), level);
            children.into_iter().map(|(_, code)| code).collect()
        };

        if children.is_empty() && java_takes_no_children(&family) {
            format!("{binding_comments}{ind0}{method}({attrs})")
        } else if children.is_empty() {
            format!("{binding_comments}{ind0}{method}({attrs}, List.of())")
        } else if is_text_tag(tag) {
            format!("{binding_comments}{}", self.emit_text_call(&ind0, &ind1, &method, &attrs, &children))
        } else if is_inline_tag(tag) {
            format!("{binding_comments}{ind0}{method}({attrs}, List.of({}))", children.join(", "))
        } else {
            format!("{binding_comments}{}", self.emit_block_call(&ind0, &method, &attrs, &children))
        }
    }

    /// The document, and when its code is too large for one method, each section in a method of its own.
    fn emit_document_node(&self, node: &Node, level: usize, assets: Option<Node>, tokens: Option<Node>) -> String {
        let ind0   = self.ind(level);
        let method = "L.document";

        let folded = folded_elements(node, Target::Java, |element, setters| {
            let class = if element == "meta" { "DocumentMeta" } else { "DocumentOutput" };
            Target::Java.member(element, &format!("new {class}(){}", setters.concat()))
        });

        let mut setters: Vec<String> = node
            .attributes()
            .map(|a| Target::Java.member(a.name(), &Target::Java.attribute(node, a.name(), a.value())))
            .collect();

        if let Some(assets) = assets.and_then(|a| assets_expression(Target::Java, &a)) {
            setters.push(Target::Java.member("assets", &assets));
        }
        if let Some(tokens) = tokens.and_then(|t| tokens_expression(Target::Java, &t)) {
            setters.push(Target::Java.member("tokens", &tokens));
        }
        setters.extend(folded);
        if let Some(files) = attachments_expression(Target::Java, node) {
            setters.push(Target::Java.member("attachments", &files));
        }

        let attrs = if setters.is_empty() {
            "NoAttr".into()
        } else {
            format!("new DocumentAttr(){}", setters.concat())
        };

        let mut children: Vec<(Node, String)> = node
            .children()
            .filter(|n| n.is_element() && !matches!(n.tag_name().name(), "meta" | "output" | "attachments"))
            .map(|n| (n, self.emit_node(&n, level + 1)))
            .filter(|(_, code)| !code.is_empty())
            .collect();
        if self.split && attrs.len() + children.iter().map(|(_, code)| code.len()).sum::<usize>() > JAVA_METHOD_SOURCE {
            for (section, code) in children.iter_mut() {
                *code = self.method(section, code, level + 1);
            }
        }
        let children: Vec<String> = children.into_iter().map(|(_, code)| code).collect();

        self.emit_block_call(&ind0, method, &attrs, &children)
    }

    /// The strings and inline pieces of a text, a code or an inline element.
    fn text_children(&self, node: &Node, text_content_override: Option<&str>) -> Vec<String> {
        let mut children: Vec<String> = Vec::new();
        if let Some(placeholder) = text_content_override {
            children.push(format!("\"{placeholder}\""));
        } else {
            for piece in text_pieces(node) {
                match piece {
                    TextPiece::Str(text) => children.push(double_quoted(&text)),
                    // Emit span at level 0 — parent handles indentation
                    TextPiece::Span(span) => children.push(self.emit_node(&span, 0)),
                }
            }
        }
        children
    }

    /// The child elements of a block, each with its code at `level + 1`.
    fn block_children<'a, 'i>(&self, node: &Node<'a, 'i>, level: usize) -> Vec<(Node<'a, 'i>, String)> {
        node.children()
            .filter(|n| n.is_element())
            .map(|child| (child, self.emit_node(&child, level + 1)))
            .filter(|(_, code)| !code.is_empty())
            .collect()
    }

    /// Moves the largest of `children` into methods of their own until the code of their element, `overhead` and
    /// theirs, fits in one method: a part of a document too large for one method compiles as several. Their code is
    /// at `level + 1`.
    fn fit(&self, children: &mut [(Node, String)], overhead: usize, level: usize) {
        let mut size = overhead + children.iter().map(|(_, code)| code.len()).sum::<usize>();
        if !self.split || size <= JAVA_METHOD_SOURCE {
            return;
        }
        let mut largest_first: Vec<usize> = (0..children.len()).collect();
        largest_first.sort_by_key(|&i| std::cmp::Reverse(children[i].1.len()));
        for i in largest_first {
            if size <= JAVA_METHOD_SOURCE {
                break;
            }
            let (child, code) = &children[i];
            let call = self.method(child, code, level + 1);
            size = size - code.len() + call.len();
            children[i].1 = call;
        }
    }

    /// Moves `code`, the code of `node` at `level`, into a method of its own named after the element, and returns
    /// the call that takes its place: `section1()`.
    fn method(&self, node: &Node, code: &str, level: usize) -> String {
        let family = family_tag(node);
        let name = {
            let mut counts = self.counts.borrow_mut();
            let count = counts.entry(family.clone()).or_insert(0);
            *count += 1;
            format!("{}{count}", to_camel_case(&family))
        };
        let (ind1, ind2, from) = (self.ind(1), self.ind(2), self.ind(level));
        let lines: Vec<String> = code
            .lines()
            .map(|line| format!("{ind2}{}", line.strip_prefix(from.as_str()).unwrap_or(line)))
            .collect();
        // The TODO comments of its data-bound attributes stay above the code they are about.
        let comments = lines.iter().take_while(|line| line.trim_start().starts_with("//")).count();

        let mut method = format!("{ind1}static {} {name}() {{\n", java_node_type(&family));
        for comment in &lines[..comments] {
            method.push_str(comment);
            method.push('\n');
        }
        method.push_str(&format!("{ind2}return {};\n{ind1}}}\n", lines[comments..].join("\n").trim_start()));
        self.methods.borrow_mut().push(method);
        format!("{from}{name}()")
    }

    /// `List.of` takes no comma after its last item.
    fn emit_text_call(
        &self,
        ind0: &str,
        ind1: &str,
        method: &str,
        attrs: &str,
        children: &[String],
    ) -> String {
        if children.len() == 1 {
            format!("{ind0}{method}({attrs}, List.of({}))", children[0])
        } else {
            let items: Vec<String> = children.iter().map(|c| format!("{ind1}{c}")).collect();
            format!("{ind0}{method}({attrs}, List.of(\n{}\n{ind0}))", items.join(",\n"))
        }
    }

    fn emit_block_call(
        &self,
        ind0: &str,
        method: &str,
        attrs: &str,
        children: &[String],
    ) -> String {
        if children.is_empty() {
            return format!("{ind0}{method}({attrs}, List.of())");
        }
        format!("{ind0}{method}({attrs}, List.of(\n{}\n{ind0}))", children.join(",\n"))
    }
}

// ── Tests ─────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_the_python_rule_for_struck_through_text_is_not_a_keyword() {
        let xml = r#"<lpdf version="1"><document><section><markdown><markdown-styles><del strike="true"/></markdown-styles><markdown-content>x</markdown-content></markdown></section></document></lpdf>"#;
        let python = codegen(xml, &CodegenOptions { target: "python".into(), indent: 4 }).unwrap();
        assert!(python.contains("LMarkdown.del_(MarkdownDelAttr(strike=True))"), "{python}");
        let js = codegen(xml, &CodegenOptions { target: "js".into(), indent: 4 }).unwrap();
        assert!(js.contains("LMarkdown.del({ strike: true })"), "{js}");
    }

    #[test]
    fn test_a_chart_value_is_a_number_where_every_language_reads_it_and_else_a_string() {
        let xml = r#"<lpdf version="1"><document><section><layout><chart type="bar" height="100pt"><category><value>41200</value></category><category><value>3000000000</value></category><category><value>0.250</value></category><category><value>10000000000000000000</value></category></chart></layout></section></document></lpdf>"#;
        let code = |target: &str| codegen(xml, &CodegenOptions { target: target.into(), indent: 4 }).unwrap();
        for (target, written) in [
            ("js", ["[41200]", "[3000000000]", "['0.250']", "['10000000000000000000']"]),
            ("dotnet", ["[41200]", "[3000000000]", r#"["0.250"]"#, r#"["10000000000000000000"]"#]),
            ("java", ["List.of(41200)", "List.of(3000000000L)", r#"List.of("0.250")"#, r#"List.of("10000000000000000000")"#]),
        ] {
            let code = code(target);
            for literal in written {
                assert!(code.contains(literal), "{target}: {literal} in {code}");
            }
        }
    }

    #[test]
    fn test_the_rule_for_a_thematic_break_is_written_in_every_language() {
        let xml = r##"<lpdf version="1"><document><section><markdown><markdown-styles><hr color="#ff0000" thickness="xs"/></markdown-styles><markdown-content>x</markdown-content></markdown></section></document></lpdf>"##;
        let code = |target: &str| codegen(xml, &CodegenOptions { target: target.into(), indent: 4 }).unwrap();
        let js = code("js");
        assert!(js.contains("LMarkdown.hr({ color: '#ff0000', thickness: 'xs' })"), "{js}");
        let dotnet = code("dotnet");
        assert!(dotnet.contains(r##"LMarkdown.Hr(new() { Color = "#ff0000", Thickness = "xs" })"##), "{dotnet}");
        let php = code("php");
        assert!(php.contains("LMarkdown::hr(new MarkdownHrAttr(color: '#ff0000', thickness: 'xs'))"), "{php}");
        assert!(php.contains("use Lpdf\\Markdown\\MarkdownHrAttr;"), "{php}");
        let python = code("python");
        assert!(python.contains("LMarkdown.hr(MarkdownHrAttr(color='#ff0000', thickness='xs'))"), "{python}");
        assert!(python.contains("from lpdf import L, LMarkdown, NoAttr, MarkdownHrAttr"), "{python}");
        let java = code("java");
        assert!(java.contains(r##"LMarkdown.hr(new MarkdownHrAttr().color("#ff0000").thickness("xs"))"##), "{java}");
    }

    #[test]
    fn test_the_rule_for_a_thematic_break_with_no_attributes_is_written_with_no_attributes() {
        let xml = r#"<lpdf version="1"><document><section><markdown><markdown-styles><hr/></markdown-styles><markdown-content>x</markdown-content></markdown></section></document></lpdf>"#;
        let code = |target: &str| codegen(xml, &CodegenOptions { target: target.into(), indent: 4 }).unwrap();
        for (target, call) in [
            ("js", "LMarkdown.hr(NoAttr)"),
            ("dotnet", "LMarkdown.Hr(NoAttr)"),
            ("php", "LMarkdown::hr(NoAttr)"),
            ("python", "LMarkdown.hr(NoAttr)"),
            ("java", "LMarkdown.hr(NoAttr)"),
        ] {
            let written = code(target);
            assert!(written.contains(call), "{target}: {written}");
        }
    }

    /// The elements of the schema that have no entry in the method tables, and what writes each instead. Each has to
    /// stay without one: when an element gets an entry, it goes off this list.
    const WITHOUT_A_METHOD: &[(&str, &str)] = &[
        ("lpdf", "the root: the program builds the `document` inside it"),
        ("meta", "written with the attributes of the `document`"),
        ("output", "written with the attributes of the `document`"),
        ("assets", "`assets_expression`"),
        ("font", "`assets_expression`"),
        ("image", "`assets_expression`"),
        ("profile", "`assets_expression`"),
        ("attachments", "`attachments_expression`"),
        ("file", "`attachments_expression`"),
        ("colors", "`tokens_expression`"),
        ("color", "`tokens_expression`"),
        ("aliases", "`tokens_expression`"),
        ("alias", "`tokens_expression`"),
        ("space", "`tokens_expression`"),
        ("border", "`tokens_expression`"),
        ("radius", "`tokens_expression`"),
        ("width", "`tokens_expression`"),
        ("height", "`tokens_expression`"),
        ("text-size", "`tokens_expression`"),
        ("line-height", "`tokens_expression`"),
        ("spots", "`spots_expression`"),
        ("spot", "`spots_expression`"),
        ("gradients", "`gradients_expression`"),
        ("gradient", "`gradients_expression`"),
        ("stop", "`gradients_expression`"),
        ("rulings", "`rulings_expression`"),
        ("ruling", "`rulings_expression`"),
        ("lines", "`rulings_expression`"),
        ("markdown", "`js_callee` and the callees of the other targets: `L.markdown`"),
        ("markdown-content", "`markdown_member`: `LMarkdown.content`"),
        ("series", "`chart_member`: `LChart.series`"),
        ("category", "`chart_member`: `LChart.category`"),
        ("value", "`chart_member` and `chart_value_call`: `LChart.value`"),
    ];

    /// Every element the schema declares is a node with an entry in the method tables, a rule of a markdown, or
    /// written by a function of its own (WITHOUT_A_METHOD). Without one, the code is `L.element(...)`, which no SDK has.
    #[test]
    fn every_element_of_the_schema_has_an_entry_in_the_method_tables() {
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../schema/lpdf.xsd")).expect("schema/lpdf.xsd");
        let schema = Document::parse(&text).expect("the schema is XML");
        let elements: std::collections::BTreeSet<&str> =
            schema.descendants().filter(|n| n.has_tag_name("element")).filter_map(|n| n.attribute("name")).collect();

        let mut problems: Vec<String> = Vec::new();
        for (name, _) in WITHOUT_A_METHOD {
            if !elements.contains(name) {
                problems.push(format!("{name} is listed in WITHOUT_A_METHOD and is not in the schema"));
            }
        }
        for element in &elements {
            let tabled = [js_method(element) != "element", dotnet_method(element) != "Element", python_method(element) != "element"];
            let listed = WITHOUT_A_METHOD.iter().any(|(name, _)| name == element);
            if tabled.iter().any(|&t| t) && !tabled.iter().all(|&t| t) {
                problems.push(format!("{element}: the method tables disagree (js, dotnet, python: {tabled:?})"));
            } else if listed && (tabled[0] || MARKDOWN_RULES.contains(element)) {
                problems.push(format!("{element} has an entry now; remove it from WITHOUT_A_METHOD"));
            } else if !listed && !tabled[0] && !MARKDOWN_RULES.contains(element) {
                problems.push(format!("{element} has no entry in the method tables, so its code is L.element(...): add one, or list it in WITHOUT_A_METHOD"));
            }
        }
        assert!(problems.is_empty(), "\n{}\n", problems.join("\n"));
    }

    #[test]
    fn test_camel_case() {
        assert_eq!(to_camel_case("font-size"),    "fontSize");
        assert_eq!(to_camel_case("stroke-width"), "strokeWidth");
        assert_eq!(to_camel_case("data-value"),   "dataValue");
        assert_eq!(to_camel_case("hrt"),           "hrt");
        assert_eq!(to_camel_case("col-width"),    "colWidth");
    }

    const TYPED: &str = r#"<lpdf version="1"><document debug="false"><section><layout>
<grid cols="3" opacity=".5"><text bold="true" line-height="1.5">a</text><text line-height="m">b</text></grid>
</layout></section></document></lpdf>"#;

    #[test]
    fn test_typed_attributes_are_written_as_literals_of_their_type() {
        let code = |target: &str| codegen(TYPED, &CodegenOptions { target: target.into(), indent: 4 }).unwrap();
        let js = code("js");
        for written in ["{ debug: false }", "L.grid({ cols: 3, opacity: 0.5 }", "L.text({ bold: true, lineHeight: 1.5 }", "{ lineHeight: 'm' }"] {
            assert!(js.contains(written), "{written}: {js}");
        }
        let python = code("python");
        for written in ["debug=False", "GridAttr(cols=3, opacity=0.5)", "TextAttr(bold=True, line_height=1.5)", "line_height='m'"] {
            assert!(python.contains(written), "{written}: {python}");
        }
        let php = code("php");
        for written in ["debug: false", "new GridAttr(cols: 3, opacity: 0.5)", "new TextAttr(bold: true, lineHeight: 1.5)", "lineHeight: 'm'"] {
            assert!(php.contains(written), "{written}: {php}");
        }
        let dotnet = code("dotnet");
        for written in ["Debug = false", "new() { Cols = 3, Opacity = 0.5 }", "new() { Bold = true, LineHeight = 1.5 }", "LineHeight = \"m\""] {
            assert!(dotnet.contains(written), "{written}: {dotnet}");
        }
        let java = code("java");
        for written in ["new DocumentAttr().debug(false)", "new GridAttr().cols(3).opacity(0.5)", "new TextAttr().bold(true).lineHeight(1.5)", ".lineHeight(\"m\")"] {
            assert!(java.contains(written), "{written}: {java}");
        }
    }

    #[test]
    fn test_a_value_the_engine_refuses_is_refused_with_the_engine_s_error() {
        let xml = TYPED.replace(r#"bold="true""#, r#"bold="1""#);
        let error = codegen(&xml, &CodegenOptions { target: "js".into(), indent: 4 }).unwrap_err();
        assert!(error.contains("bold must be true or false, not \"1\""), "{error}");
        let error = codegen_fragment(r#"<grid cols="x"/>"#, &CodegenOptions { target: "js".into(), indent: 4 }).unwrap_err();
        assert!(error.contains("cols must be a whole number from 1 to 12"), "{error}");
    }

    #[test]
    fn test_string_literals_escape_backslashes_and_quotes() {
        assert_eq!(single_quoted(r"a\b'c"), r"'a\\b\'c'");
        assert_eq!(double_quoted(r#"a\b"c"#), r#""a\\b\"c""#);
    }

    #[test]
    fn test_minimal_document() {
        let xml = r#"<?xml version="1.0"?>
<lpdf version="1">
  <document size="A4">
    <section>
      <layout margin="48pt">
        <text font-size="12pt">Hello</text>
      </layout>
    </section>
  </document>
</lpdf>"#;
        let opts = CodegenOptions { target: "js".into(), indent: 4 };
        let out  = codegen(xml, &opts).unwrap();
        assert!(out.contains("L.document("));
        assert!(out.contains("L.section("));
        assert!(out.contains("L.text({ fontSize: '12pt' }, ['Hello'])"));
        assert!(out.contains("const pdf = await engine.render(doc)"));
    }

    #[test]
    fn test_no_attr() {
        let xml = r#"<?xml version="1.0"?>
<lpdf version="1">
  <document>
    <section>
      <layout>
        <column>
          <text>Hi</text>
        </column>
      </layout>
    </section>
  </document>
</lpdf>"#;
        let opts = CodegenOptions { target: "js".into(), indent: 4 };
        let out  = codegen(xml, &opts).unwrap();
        assert!(out.contains("L.column(NoAttr, ["));
    }

    #[test]
    fn test_tokens_are_an_attribute_of_the_document() {
        let xml = r##"<?xml version="1.0"?>
<lpdf version="1">
  <tokens>
    <text-size xs="7pt" m="11pt"/>
    <colors>
      <color name="primary" value="#1763cf"/>
    </colors>
  </tokens>
  <document>
    <section><layout><text>x</text></layout></section>
  </document>
</lpdf>"##;
        let opts = CodegenOptions { target: "js".into(), indent: 4 };
        let out  = codegen(xml, &opts).unwrap();
        assert!(out.contains("const doc = L.document({ tokens: { textSize: { xs: '7pt', m: '11pt' }, colors: { primary: '#1763cf' } } }, ["), "{out}");
        assert!(!out.contains("const tokens"), "{out}");
    }

    #[test]
    fn attributes_bound_to_data_become_todo_comments_in_every_target() {
        let xml = r##"<?xml version="1.0"?>
<lpdf version="1">
  <assets><image name="logo"/></assets>
  <document>
    <section><layout>
      <link href="https://x.example" data-href="url"><img name="logo" data-name="photo" width="40pt"/></link>
      <shape type="rect" width="10pt" height="10pt" fill="#999999" data-fill="status.color"/>
      <text color="#000000" data-color="tone">Late</text>
    </layout></section>
  </document>
</lpdf>"##;
        for (target, marker, bound, builder_name) in [
            ("js", "//", "dataHref", "dataFill"),
            ("dotnet", "//", "DataHref", "DataColor"),
            ("php", "//", "dataColor", "dataName"),
            ("python", "#", "data_href", "data_fill"),
            ("java", "//", "dataHref", "dataColor"),
        ] {
            let out = codegen(xml, &CodegenOptions { target: target.into(), indent: 4 }).unwrap();
            for line in ["data-href: url", "data-name: photo", "data-fill: status.color", "data-color: tone"] {
                assert!(out.contains(&format!("{marker} TODO (Lpdf) {line}")), "{target}: {line}\n{out}");
            }
            assert!(!out.contains(bound) && !out.contains(builder_name), "{target} writes a bound attribute as code\n{out}");
        }
    }

    #[test]
    fn test_data_binding_comment() {
        let xml = r#"<?xml version="1.0"?>
<lpdf version="1">
  <document>
    <section><layout>
      <text data-value="invoice.number"/>
    </layout></section>
  </document>
</lpdf>"#;
        let opts = CodegenOptions { target: "js".into(), indent: 4 };
        let out  = codegen(xml, &opts).unwrap();
        assert!(out.contains("// TODO (Lpdf) data-value: invoice.number"));
        assert!(out.contains("'{invoice.number}'"));
    }

    #[test]
    fn test_assets_are_attributes_of_the_document() {
        let xml = r#"<?xml version="1.0"?>
<lpdf version="1">
  <assets>
    <font name="heading" core="Times-Bold"/>
    <font name="body" ref="body-font" src="./fonts/Body.ttf"/>
    <image name="logo" src="./assets/logo.png"/>
  </assets>
  <document>
    <section><layout><text>x</text></layout></section>
  </document>
</lpdf>"#;
        let opts = CodegenOptions { target: "js".into(), indent: 4 };
        let out  = codegen(xml, &opts).unwrap();
        assert!(out.contains("assets: { fonts: [{ name: 'heading', core: BuiltinFont.TimesBold }, { name: 'body', ref: 'body-font', src: './fonts/Body.ttf' }], images: [{ name: 'logo', src: './assets/logo.png' }] }"), "{out}");
        assert!(!out.contains("loadFont") && !out.contains("loadImage"), "{out}");
    }

    #[test]
    fn test_gradients_are_a_map_of_tokens_in_every_language() {
        let xml = r##"<?xml version="1.0"?>
<lpdf version="1">
  <tokens>
    <colors><color name="brand" value="#336699"/></colors>
    <gradients>
      <gradient name="fade" type="linear" from="brand" to="#ffffff" angle="90"/>
      <gradient name="sunset" type="radial">
        <stop offset="0%" color="#f97316"/>
        <stop offset="100%" color="#8b5cf6"/>
      </gradient>
    </gradients>
  </tokens>
  <document>
    <section><layout><column background="gradient:fade"><text>x</text></column></layout></section>
  </document>
</lpdf>"##;
        let code = |target: &str| codegen(xml, &CodegenOptions { target: target.into(), indent: 4 }).unwrap();

        assert!(code("js").contains(
            "gradients: { fade: { type: GradientType.Linear, from: 'brand', to: '#ffffff', angle: 90 }, sunset: { type: GradientType.Radial, stops: [{ offset: '0%', color: '#f97316' }, { offset: '100%', color: '#8b5cf6' }] } }"
        ), "{}", code("js"));
        assert!(code("python").contains(
            "gradients={'fade': {'type': GradientType.LINEAR, 'from': 'brand', 'to': '#ffffff', 'angle': 90}, 'sunset': {'type': GradientType.RADIAL, 'stops': [{'offset': '0%', 'color': '#f97316'}, {'offset': '100%', 'color': '#8b5cf6'}]}}"
        ), "{}", code("python"));
        assert!(code("php").contains(
            "gradients: ['fade' => new Gradient(type: GradientType::Linear, from: 'brand', to: '#ffffff', angle: 90), 'sunset' => new Gradient(type: GradientType::Radial, stops: [new GradientStop(offset: '0%', color: '#f97316'), new GradientStop(offset: '100%', color: '#8b5cf6')])]"
        ), "{}", code("php"));
        assert!(code("php").contains("use Lpdf\\Kit\\Gradient;") && code("php").contains("use Lpdf\\Kit\\GradientStop;"), "{}", code("php"));
        assert!(code("dotnet").contains(
            "Gradients: new() { [\"fade\"] = new Gradient { Type = GradientType.Linear, From = \"brand\", To = \"#ffffff\", Angle = 90 }, [\"sunset\"] = new Gradient { Type = GradientType.Radial, Stops = [new GradientStop { Offset = \"0%\", Color = \"#f97316\" }, new GradientStop { Offset = \"100%\", Color = \"#8b5cf6\" }] } }"
        ), "{}", code("dotnet"));
        assert!(code("java").contains(
            ".gradients(Map.of(\"fade\", new Gradient().type(GradientType.LINEAR).from(\"brand\").to(\"#ffffff\").angle(90.0), \"sunset\", new Gradient().type(GradientType.RADIAL).stops(List.of(new GradientStop().offset(\"0%\").color(\"#f97316\"), new GradientStop().offset(\"100%\").color(\"#8b5cf6\")))))"
        ), "{}", code("java"));
    }

    #[test]
    fn test_rulings_are_a_map_of_tokens_in_every_language() {
        let xml = r##"<?xml version="1.0"?>
<lpdf version="1">
  <tokens>
    <rulings>
      <ruling name="graph" origin="margin" edges="false">
        <lines step="5mm"/>
        <lines count-x="12" step-y="25mm" color="#b5c4d6" thickness="s"/>
      </ruling>
    </rulings>
  </tokens>
  <document>
    <section ruling="graph"><layout><text>x</text></layout></section>
  </document>
</lpdf>"##;
        let code = |target: &str| codegen(xml, &CodegenOptions { target: target.into(), indent: 4 }).unwrap();

        assert!(code("js").contains(
            "rulings: { graph: { origin: RulingOrigin.Margin, edges: false, lines: [{ step: '5mm' }, { countX: 12, stepY: '25mm', color: '#b5c4d6', thickness: 's' }] } }"
        ), "{}", code("js"));
        assert!(code("js").contains("ruling: 'graph'"), "{}", code("js"));
        assert!(code("python").contains(
            "rulings={'graph': {'origin': RulingOrigin.MARGIN, 'edges': False, 'lines': [{'step': '5mm'}, {'count-x': 12, 'step-y': '25mm', 'color': '#b5c4d6', 'thickness': 's'}]}}"
        ), "{}", code("python"));
        assert!(code("php").contains(
            "rulings: ['graph' => new Ruling(origin: RulingOrigin::Margin, edges: false, lines: [new RulingLines(step: '5mm'), new RulingLines(countX: 12, stepY: '25mm', color: '#b5c4d6', thickness: 's')])]"
        ), "{}", code("php"));
        assert!(code("php").contains("use Lpdf\\Kit\\Ruling;") && code("php").contains("use Lpdf\\Kit\\RulingLines;"), "{}", code("php"));
        assert!(code("dotnet").contains(
            "Rulings: new() { [\"graph\"] = new Ruling { Origin = RulingOrigin.Margin, Edges = false, Lines = [new RulingLines { Step = \"5mm\" }, new RulingLines { CountX = 12, StepY = \"25mm\", Color = \"#b5c4d6\", Thickness = \"s\" }] } }"
        ), "{}", code("dotnet"));
        assert!(code("java").contains(
            ".rulings(Map.of(\"graph\", new Ruling().origin(RulingOrigin.MARGIN).edges(false).lines(List.of(new RulingLines().step(\"5mm\"), new RulingLines().countX(12).stepY(\"25mm\").color(\"#b5c4d6\").thickness(\"s\")))))"
        ), "{}", code("java"));
        assert!(code("java").contains("new SectionAttr().ruling(\"graph\")"), "{}", code("java"));
    }

    #[test]
    fn test_a_token_named_twice_keeps_its_last_value_in_every_language() {
        let xml = r##"<lpdf version="1">
            <tokens>
                <colors><color name="brand" value="#111111"/><color name="muted" value="#666666"/><color name="brand" value="#222222"/></colors>
                <gradients><gradient name="fade" type="linear" from="brand" to="#ffffff"/><gradient name="fade" type="radial" from="brand" to="#000000"/></gradients>
            </tokens>
            <document><section><layout><text>x</text></layout></section></document>
        </lpdf>"##;
        for (target, colors, gradients) in [
            ("js", "colors: { muted: '#666666', brand: '#222222' }", "gradients: { fade: { type: GradientType.Radial, from: 'brand', to: '#000000' } }"),
            ("python", "colors={'muted': '#666666', 'brand': '#222222'}", "gradients={'fade': {'type': GradientType.RADIAL, 'from': 'brand', 'to': '#000000'}}"),
            ("php", "colors: ['muted' => '#666666', 'brand' => '#222222']", "gradients: ['fade' => new Gradient(type: GradientType::Radial, from: 'brand', to: '#000000')]"),
            ("dotnet", "Colors: new() { [\"muted\"] = \"#666666\", [\"brand\"] = \"#222222\" }", "Gradients: new() { [\"fade\"] = new Gradient { Type = GradientType.Radial, From = \"brand\", To = \"#000000\" } }"),
            ("java", ".colors(Map.of(\"muted\", \"#666666\", \"brand\", \"#222222\"))", ".gradients(Map.of(\"fade\", new Gradient().type(GradientType.RADIAL).from(\"brand\").to(\"#000000\")))"),
        ] {
            let out = codegen(xml, &CodegenOptions { target: target.into(), indent: 4 }).unwrap();
            assert!(out.contains(colors), "{target}: the colors are not written as {colors}\n{out}");
            assert!(out.contains(gradients), "{target}: the gradients are not written as {gradients}\n{out}");
            assert!(!out.contains("#111111") && !out.contains("linear"), "{target}: an entry named again is written\n{out}");
        }
    }

    const FULL_DOCUMENT: &str = r##"<lpdf version="1">
  <assets><image name="logo" src="logo.png"/></assets>
  <tokens><colors><color name="brand" value="#336699"/></colors></tokens>
  <document size="A4">
    <section><layout><text color="brand">Hi</text></layout></section>
  </document>
</lpdf>"##;

    fn fragment(target: &str) -> String {
        codegen_fragment(FULL_DOCUMENT, &CodegenOptions { target: target.into(), indent: 4 }).unwrap()
    }

    #[test]
    fn test_fragment_of_a_whole_document_is_the_document_with_its_assets_and_tokens() {
        let js = fragment("js");
        assert!(js.starts_with("L.document({ size: PageSize.A4, assets: { images: [{ name: 'logo', src: 'logo.png' }] }, tokens: { colors: { brand: '#336699' } } }, ["), "{js}");
        assert!(!js.contains("L.element"), "{js}");

        let python = fragment("python");
        assert!(python.starts_with("L.document(DocumentAttr(size=PageSize.A4, assets=DocumentAssets(images=[ImageAttr(name='logo', src='logo.png')]), tokens=DocumentTokens(colors={'brand': '#336699'})), ["), "{python}");

        let php = fragment("php");
        assert!(php.starts_with("L::document(new DocumentAttr(size: PageSize::A4, assets: new DocumentAssets(images: [new ImageAttr(name: 'logo', src: 'logo.png')]), tokens: new DocumentTokens(colors: ['brand' => '#336699'])), ["), "{php}");

        let dotnet = fragment("dotnet");
        assert!(dotnet.starts_with("L.Document(new() { Size = PageSize.A4, Assets = new DocumentAssets(Images: [new ImageAttr { Name = \"logo\", Src = \"logo.png\" }]), Tokens = new DocumentTokens(Colors: new() { [\"brand\"] = \"#336699\" }) }, ["), "{dotnet}");

        let java = fragment("java");
        assert!(java.starts_with("L.document(new DocumentAttr().size(PageSize.A4).assets(new DocumentAssets().images(List.of(new ImageAttr().name(\"logo\").src(\"logo.png\")))).tokens(new DocumentTokens().colors(Map.of(\"brand\", \"#336699\"))), List.of("), "{java}");
    }

    #[test]
    fn test_program_imports_the_classes_it_uses() {
        let opts = |target: &str| CodegenOptions { target: target.into(), indent: 4 };
        let python = codegen(FULL_DOCUMENT, &opts("python")).unwrap();
        assert!(python.contains("from lpdf import L, NoAttr, DocumentAssets, DocumentAttr, DocumentTokens, ImageAttr, PageSize, TextAttr\n"), "{python}");

        let php = codegen(FULL_DOCUMENT, &opts("php")).unwrap();
        for class in ["DocumentAssets", "DocumentAttr", "DocumentTokens", "ImageAttr"] {
            assert!(php.contains(&format!("use Lpdf\\Kit\\{class};\n")), "{class}: {php}");
        }
        assert!(php.contains("use Lpdf\\Layout\\TextAttr;\n"), "{php}");
    }

    #[test]
    fn test_unknown_target() {
        let xml = "<lpdf version=\"1\"><document><section><layout></layout></section></document></lpdf>";
        let opts = CodegenOptions { target: "ruby".into(), indent: 4 };
        let error = codegen(xml, &opts).unwrap_err();
        assert!(error.contains("Supported: js, dotnet, php, python, java"), "{error}");
    }

    #[test]
    fn test_meta_folded() {
        let xml = r#"<?xml version="1.0"?>
<lpdf version="1">
  <document size="A4">
    <meta title="My Doc" author="Alice"/>
    <section><layout><text>x</text></layout></section>
  </document>
</lpdf>"#;
        let opts = CodegenOptions { target: "js".into(), indent: 4 };
        let out  = codegen(xml, &opts).unwrap();
        assert!(out.contains("meta: { title: 'My Doc', author: 'Alice' }"));
        // meta should NOT appear as its own L.meta() call
        assert!(!out.contains("L.meta("));
    }

    #[test]
    fn facturx_strict_is_written_in_each_language_s_case() {
        let xml = r#"<lpdf version="1"><document><output pdfa="3b" facturx-strict="true"/><section><layout><text>x</text></layout></section></document></lpdf>"#;
        for (target, expected) in [
            ("js", "output: { pdfa: PdfALevel.Level3b, facturxStrict: true }"),
            ("dotnet", "Output = new() { PdfA = PdfALevel.Level3b, FacturXStrict = true }"),
            ("php", "output: new DocumentOutput(pdfa: PdfALevel::Level3b, facturxStrict: true)"),
            ("python", "output=DocumentOutput(pdfa=PdfALevel.LEVEL_3B, facturx_strict=True)"),
            ("java", ".output(new DocumentOutput().pdfa(PdfALevel.LEVEL_3B).facturxStrict(true))"),
        ] {
            let out = codegen(xml, &CodegenOptions { target: target.into(), indent: 4 }).unwrap();
            assert!(out.contains(expected), "{target}: {out}");
        }
    }

    /// A value of a closed enumeration is written as its constant, in the language's case, with the import of each
    /// constant the code names; a value no constant has, such as a custom page size, stays a literal; and an `ec` takes
    /// the constant its value is in, which depends on the barcode.
    #[test]
    fn a_value_of_a_closed_enumeration_is_written_as_its_constant_in_each_language() {
        let xml = r#"<lpdf><document size="A4" orientation="landscape"><section size="100pt 200pt"><layout>
            <text align="center" paginate="keep-next">x</text>
            <barcode type="qr" data="x" ec="H"/><barcode type="pdf417" data="y" ec="3"/>
            <table cols="1fr"><tr><td valign="middle" align="end">c</td></tr></table>
        </layout></section></document></lpdf>"#;
        let cases: [(&str, &[&str]); 5] = [
            ("js", &[
                "import { L, NoAttr, Align, BarcodeType, CellVAlign, Orientation, PageSize, Paginate, Pdf417EcLevel, QrEcLevel, TextAlign } from '@lpdfio/lpdf'",
                "L.document({ size: PageSize.A4, orientation: Orientation.Landscape }",
                "L.section({ size: '100pt 200pt' }",
                "L.text({ align: TextAlign.Center, paginate: Paginate.KeepNext }",
                "L.barcode({ type: BarcodeType.Qr, data: 'x', ec: QrEcLevel.H })",
                "L.barcode({ type: BarcodeType.Pdf417, data: 'y', ec: Pdf417EcLevel.Level3 })",
                "L.td({ valign: CellVAlign.Middle, align: Align.End })",
            ]),
            ("dotnet", &[
                "using Lpdf.Kit;\nusing Lpdf.Layout;\nusing Lpdf.Shared;\nusing static Lpdf.L;",
                "L.Document(new() { Size = PageSize.A4, Orientation = Orientation.Landscape }",
                "L.Section(new() { Size = \"100pt 200pt\" }",
                "L.Text(new() { Align = TextAlign.Center, Paginate = Paginate.KeepNext }",
                "L.Barcode(new() { Type = BarcodeType.Qr, Data = \"x\", Ec = QrEcLevel.H })",
                "Ec = Pdf417EcLevel.Level3",
                "L.Td(new() { Valign = CellVAlign.Middle, Align = Align.End })",
            ]),
            ("php", &[
                "use Lpdf\\Kit\\Orientation;\nuse Lpdf\\Kit\\PageSize;",
                "use Lpdf\\Layout\\Align;",
                "use Lpdf\\Shared\\BarcodeType;\nuse Lpdf\\Shared\\Pdf417EcLevel;\nuse Lpdf\\Shared\\QrEcLevel;\nuse Lpdf\\Shared\\TextAlign;",
                "new DocumentAttr(size: PageSize::A4, orientation: Orientation::Landscape)",
                "new SectionAttr(size: '100pt 200pt')",
                "new TextAttr(align: TextAlign::Center, paginate: Paginate::KeepNext)",
                "new BarcodeAttr(type: BarcodeType::Qr, data: 'x', ec: QrEcLevel::H)",
                "ec: Pdf417EcLevel::Level3",
                "new TdAttr(valign: CellVAlign::Middle, align: Align::End)",
            ]),
            ("python", &[
                "from lpdf import L, NoAttr, Align, BarcodeAttr, BarcodeType, CellVAlign, DocumentAttr, Orientation, PageSize, Paginate, Pdf417EcLevel, QrEcLevel, SectionAttr, TableAttr, TdAttr, TextAlign, TextAttr\n",
                "DocumentAttr(size=PageSize.A4, orientation=Orientation.LANDSCAPE)",
                "SectionAttr(size='100pt 200pt')",
                "TextAttr(align=TextAlign.CENTER, paginate=Paginate.KEEP_NEXT)",
                "BarcodeAttr(type=BarcodeType.QR, data='x', ec=QrEcLevel.H)",
                "ec=Pdf417EcLevel.LEVEL_3",
                "TdAttr(valign=CellVAlign.MIDDLE, align=Align.END)",
            ]),
            ("java", &[
                "import io.lpdf.*;",
                "new DocumentAttr().size(PageSize.A4).orientation(Orientation.LANDSCAPE)",
                "new SectionAttr().size(\"100pt 200pt\")",
                "new TextAttr().align(TextAlign.CENTER).paginate(Paginate.KEEP_NEXT)",
                "new BarcodeAttr().type(BarcodeType.QR).data(\"x\").ec(QrEcLevel.H)",
                ".ec(Pdf417EcLevel.LEVEL_3)",
                "new TdAttr().valign(CellVAlign.MIDDLE).align(Align.END)",
            ]),
        ];
        for (target, expected) in cases {
            let out = codegen(xml, &CodegenOptions { target: target.into(), indent: 4 }).unwrap();
            for piece in expected {
                assert!(out.contains(piece), "{target}: {piece}\n{out}");
            }
        }
    }

    /// A text that happens to hold the name of a constant is not a use of it, so it brings no import.
    #[test]
    fn the_name_of_a_constant_in_a_text_is_not_imported() {
        let xml = r#"<lpdf><document><section><layout><text>Anchor.Top and Paginate::No</text></layout></section></document></lpdf>"#;
        for target in ["js", "dotnet", "php", "python"] {
            let out = codegen(xml, &CodegenOptions { target: target.into(), indent: 4 }).unwrap();
            assert!(!out.contains("import { L, NoAttr, ") && !out.contains("using Lpdf.Layout") && !out.contains("\\Layout\\Anchor")
                && !out.contains("NoAttr, Anchor"), "{target}: {out}");
        }
    }

    #[test]
    fn pdfa_is_written_in_each_language_s_case() {
        let xml = r#"<lpdf version="1"><document><output pdfa="2u"/><section><layout><text>x</text></layout></section></document></lpdf>"#;
        for (target, expected) in [
            ("js", "output: { pdfa: PdfALevel.Level2u }"),
            ("dotnet", "Output = new() { PdfA = PdfALevel.Level2u }"),
            ("php", "output: new DocumentOutput(pdfa: PdfALevel::Level2u)"),
            ("python", "output=DocumentOutput(pdfa=PdfALevel.LEVEL_2U)"),
            ("java", ".output(new DocumentOutput().pdfa(PdfALevel.LEVEL_2U))"),
        ] {
            let out = codegen(xml, &CodegenOptions { target: target.into(), indent: 4 }).unwrap();
            assert!(out.contains(expected), "{target}: {out}");
        }
    }

    #[test]
    fn attachments_are_a_list_of_files_in_each_language() {
        let xml = r#"<lpdf version="1"><document><output encrypt="aes-256"/><attachments>
            <file name="invoice.xml" src="invoice.xml" mime="text/xml" relationship="data"/><file name="terms.txt" ref="terms"/>
        </attachments><section><layout><text>x</text></layout></section></document></lpdf>"#;
        for (target, expected) in [
            ("js", "output: { encrypt: Cipher.Aes256 }, attachments: [{ name: 'invoice.xml', src: 'invoice.xml', mime: 'text/xml', relationship: FileRelationship.Data }, { name: 'terms.txt', ref: 'terms' }] }"),
            ("dotnet", "Attachments = [new FileAttr { Name = \"invoice.xml\", Src = \"invoice.xml\", Mime = \"text/xml\", Relationship = FileRelationship.Data }, new FileAttr { Name = \"terms.txt\", Ref = \"terms\" }] }"),
            ("php", "attachments: [new FileAttr(name: 'invoice.xml', src: 'invoice.xml', mime: 'text/xml', relationship: FileRelationship::Data), new FileAttr(name: 'terms.txt', ref: 'terms')])"),
            ("python", "attachments=[FileAttr(name='invoice.xml', src='invoice.xml', mime='text/xml', relationship=FileRelationship.DATA), FileAttr(name='terms.txt', ref='terms')])"),
            ("java", ".attachments(List.of(new FileAttr().name(\"invoice.xml\").src(\"invoice.xml\").mime(\"text/xml\").relationship(FileRelationship.DATA), new FileAttr().name(\"terms.txt\").ref(\"terms\")))"),
        ] {
            let out = codegen(xml, &CodegenOptions { target: target.into(), indent: 4 }).unwrap();
            assert!(out.contains(expected), "{target}: {out}");
            assert!(!out.contains("L.attachments") && !out.contains("L.file"), "{target}: {out}");
        }
        let dotnet = codegen(xml, &CodegenOptions { target: "dotnet".into(), indent: 4 }).unwrap();
        assert!(dotnet.contains("SrcFallback = File.ReadAllBytes"), "the file's src is read as an image's is: {dotnet}");
        let php = codegen(xml, &CodegenOptions { target: "php".into(), indent: 4 }).unwrap();
        assert!(php.contains("use Lpdf\\Kit\\FileAttr;"), "{php}");
        let python = codegen(xml, &CodegenOptions { target: "python".into(), indent: 4 }).unwrap();
        assert!(python.contains("FileAttr"), "{python}");
        let java = codegen(xml, &CodegenOptions { target: "java".into(), indent: 4 }).unwrap();
        assert!(java.contains("srcFallback(src -> Files.readAllBytes(Path.of(src)))"), "the file's src is read as an image's is: {java}");
    }

    #[test]
    fn pdfx_its_profile_and_bleed_are_written_in_each_language() {
        let xml = r#"<lpdf version="1"><assets><profile name="press" src="press.icc"/></assets><document bleed="3mm"><meta title="T"/><output pdfx="4" profile="press"/><section bleed="5mm"><layout><text>x</text></layout></section></document></lpdf>"#;
        for (target, expected) in [
            ("js", ["assets: { profiles: [{ name: 'press', src: 'press.icc' }] }", "output: { pdfx: PdfXVersion.Version4, profile: 'press' }", "bleed: '3mm'", "bleed: '5mm'"]),
            ("dotnet", ["Assets = new DocumentAssets(Profiles: [new ProfileAttr { Name = \"press\", Src = \"press.icc\" }])", "PdfX = PdfXVersion.Version4, Profile = \"press\"", "Bleed = \"3mm\"", "Bleed = \"5mm\""]),
            ("php", ["assets: new DocumentAssets(profiles: [new ProfileAttr(name: 'press', src: 'press.icc')])", "output: new DocumentOutput(pdfx: PdfXVersion::Version4, profile: 'press')", "bleed: '3mm'", "bleed: '5mm'"]),
            ("python", ["assets=DocumentAssets(profiles=[ProfileAttr(name='press', src='press.icc')])", "output=DocumentOutput(pdfx=PdfXVersion.VERSION_4, profile='press')", "bleed='3mm'", "bleed='5mm'"]),
            ("java", [".assets(new DocumentAssets().profiles(List.of(new ProfileAttr().name(\"press\").src(\"press.icc\"))))", ".output(new DocumentOutput().pdfx(PdfXVersion.VERSION_4).profile(\"press\"))", ".bleed(\"3mm\")", ".bleed(\"5mm\")"]),
        ] {
            let out = codegen(xml, &CodegenOptions { target: target.into(), indent: 4 }).unwrap();
            for part in expected {
                assert!(out.contains(part), "{target}: {part}\n{out}");
            }
        }
        let php = codegen(xml, &CodegenOptions { target: "php".into(), indent: 4 }).unwrap();
        assert!(php.contains("use Lpdf\\Kit\\ProfileAttr;"), "{php}");
        let python = codegen(xml, &CodegenOptions { target: "python".into(), indent: 4 }).unwrap();
        assert!(python.contains("ProfileAttr"), "{python}");
    }

    #[test]
    fn a_boolean_of_output_is_written_as_a_boolean_and_its_text_as_a_string() {
        let xml = r#"<lpdf version="1"><document><output encrypt="aes-256" linearize="true"/><section><layout><text>x</text></layout></section></document></lpdf>"#;
        for (target, expected) in [
            ("js", "output: { encrypt: Cipher.Aes256, linearize: true }"),
            ("dotnet", "Output = new() { Encrypt = Cipher.Aes256, Linearize = true }"),
            ("php", "output: new DocumentOutput(encrypt: Cipher::Aes256, linearize: true)"),
            ("python", "output=DocumentOutput(encrypt=Cipher.AES_256, linearize=True)"),
            ("java", ".output(new DocumentOutput().encrypt(Cipher.AES_256).linearize(true))"),
        ] {
            let out = codegen(xml, &CodegenOptions { target: target.into(), indent: 4 }).unwrap();
            assert!(out.contains(expected), "{target}: {expected}\n{out}");
        }
    }

    #[test]
    fn pdfua_lang_alt_and_role_are_written_in_each_language_s_case() {
        let xml = r#"<lpdf version="1"><assets><image name="logo" src="logo.png"/></assets><document><meta title="T" lang="en"/><output pdfua="1"/><section><layout><text role="h1">x</text><img name="logo" alt="Logo"/></layout></section></document></lpdf>"#;
        for (target, expected) in [
            ("js", ["pdfua: PdfUaPart.Part1", "lang: 'en'", "role: TextRole.H1", "alt: 'Logo'"]),
            ("dotnet", ["PdfUa = PdfUaPart.Part1", "Lang = \"en\"", "Role = TextRole.H1", "Alt = \"Logo\""]),
            ("php", ["pdfua: PdfUaPart::Part1", "lang: 'en'", "role: TextRole::H1", "alt: 'Logo'"]),
            ("python", ["pdfua=PdfUaPart.PART_1", "lang='en'", "role=TextRole.H1", "alt='Logo'"]),
            ("java", [".pdfua(PdfUaPart.PART_1)", ".lang(\"en\")", ".role(TextRole.H1)", ".alt(\"Logo\")"]),
        ] {
            let out = codegen(xml, &CodegenOptions { target: target.into(), indent: 4 }).unwrap();
            for piece in expected {
                assert!(out.contains(piece), "{target}: {piece}\n{out}");
            }
        }
    }

    #[test]
    fn test_output_folded_after_meta() {
        let xml = r#"<?xml version="1.0"?>
<lpdf version="1">
  <document size="A4">
    <meta title="My Doc"/>
    <output encrypt="aes-256" allow="print fill-forms"/>
    <section><layout><text>x</text></layout></section>
  </document>
</lpdf>"#;
        let opts = CodegenOptions { target: "js".into(), indent: 4 };
        let out  = codegen(xml, &opts).unwrap();
        assert!(out.contains("meta: { title: 'My Doc' }, output: { encrypt: Cipher.Aes256, allow: 'print fill-forms' }"), "{out}");
        assert!(!out.contains("L.output("));
    }

    #[test]
    fn test_span_mixed_content() {
        let xml = r##"<?xml version="1.0"?>
<lpdf version="1">
  <document>
    <section><layout>
      <text font-size="13pt">Hello <span color="#f00">world</span></text>
    </layout></section>
  </document>
</lpdf>"##;
        let opts = CodegenOptions { target: "js".into(), indent: 4 };
        let out  = codegen(xml, &opts).unwrap();
        assert!(out.contains("L.span({ color: '#f00' }, ['world'])"));
        // Multiple children → multi-line text (children on separate indented lines)
        assert!(out.contains("L.text({ fontSize: '13pt' }, ["));
        assert!(out.contains("'Hello ',"));
    }

    /// The code a text of this XML content makes in a target.
    fn text_code(target: &str, tag: &str, content: &str) -> String {
        let xml = format!(
            "<lpdf version=\"1\"><document><section>{}</section></document></lpdf>",
            if tag == "text-at" {
                format!("<layer><text-at x=\"0pt\" y=\"0pt\">{content}</text-at></layer>")
            } else {
                format!("<layout><text>{content}</text></layout>")
            }
        );
        codegen(&xml, &CodegenOptions { target: target.into(), indent: 4 }).unwrap()
    }

    /// The code a `code` of this XML content makes in a target.
    fn code_code(target: &str, content: &str) -> String {
        let xml = format!(
            "<lpdf version=\"1\"><document><section><layout><code tab-size=\"2\">{content}</code></layout></section></document></lpdf>"
        );
        codegen(&xml, &CodegenOptions { target: target.into(), indent: 4 }).unwrap()
    }

    #[test]
    fn test_a_code_is_written_with_its_lines_and_tabs_escaped_in_every_language() {
        let content = "\nfn a() {\n\tb(\"x\", '$y');\n}\n";
        let js = code_code("js", content);
        assert!(js.contains(r#"L.code({ tabSize: 2 }, ['fn a() {\n\tb("x", \'$y\');\n}\n'])"#), "{js}");
        let python = code_code("python", content);
        assert!(python.contains(r#"L.code(CodeAttr(tab_size=2), ['fn a() {\n\tb("x", \'$y\');\n}\n'])"#), "{python}");
        let dotnet = code_code("dotnet", content);
        assert!(dotnet.contains(r#"L.Code("#) && dotnet.contains(r#""fn a() {\n\tb(\"x\", '$y');\n}\n""#), "{dotnet}");
        let php = code_code("php", content);
        assert!(php.contains("L::code(") && php.contains(r#""fn a() {\n\tb(\"x\", '\$y');\n}\n""#), "{php}");
        let java = code_code("java", content);
        assert!(java.contains(r#"L.code(new CodeAttr().tabSize(2), List.of("fn a() {\n\tb(\"x\", '$y');\n}\n"))"#), "{java}");
    }

    #[test]
    fn test_a_code_with_no_line_or_tab_is_a_plain_string_in_php() {
        let php = code_code("php", "x = 1");
        assert!(php.contains("['x = 1']"), "{php}");
    }

    #[test]
    fn test_a_span_in_a_code_keeps_its_white_space_and_a_code_span_is_written_inline() {
        let js = code_code("js", "let <span color=\"#c0392b\">  x  </span> = 1;");
        assert!(js.contains("L.span({ color: '#c0392b' }, ['  x  '])"), "{js}");
        let xml = "<lpdf version=\"1\"><document><section><layout><text>Run <code-span background=\"#ffff00\">cargo test</code-span> now</text></layout></section></document></lpdf>";
        let js = codegen(xml, &CodegenOptions { target: "js".into(), indent: 4 }).unwrap();
        assert!(js.contains("L.codeSpan({ background: '#ffff00' }, ['cargo test'])"), "{js}");
        assert!(js.contains("'Run ',") && js.contains("' now'"), "{js}");
        for (target, call) in [("dotnet", "L.CodeSpan("), ("php", "L::codeSpan("), ("python", "L.code_span("), ("java", "L.codeSpan(")] {
            let out = codegen(xml, &CodegenOptions { target: target.into(), indent: 4 }).unwrap();
            assert!(out.contains(call), "{target}: {out}");
        }
    }

    /// An attribute as the SDKs put it in a tree: a boolean as `true` or `false`, the rest as text, as the spans have
    /// no number.
    fn tree_value(element: &Node, attribute: roxmltree::Attribute) -> serde_json::Value {
        let parent = element.parent_element().map_or("", |p| p.tag_name().name());
        match crate::attr_types::kind_of(parent, element.tag_name().name(), attribute.name()) {
            Kind::Boolean => serde_json::Value::Bool(attribute.value() == "true"),
            _ => serde_json::Value::String(attribute.value().to_string()),
        }
    }

    /// The code's XML, and the tree the SDKs would build from the strings and spans the generator writes for it.
    fn code_xml_and_tree_pdfs(content: &str) -> (Vec<u8>, Vec<u8>) {
        let xml = format!(
            "<lpdf version=\"1\"><document><section><layout><code tab-size=\"3\">{content}</code></layout></section></document></lpdf>"
        );
        let parsed = Document::parse(&xml).unwrap();
        let code = parsed.descendants().find(|n| n.has_tag_name("code")).unwrap();
        let nodes: Vec<serde_json::Value> = text_pieces(&code)
            .into_iter()
            .map(|piece| match piece {
                TextPiece::Str(s) => serde_json::Value::String(s),
                TextPiece::Span(span) => {
                    let attrs: serde_json::Map<String, serde_json::Value> =
                        span.attributes().map(|a| (a.name().to_string(), tree_value(&span, a))).collect();
                    let inner: Vec<serde_json::Value> = text_pieces(&span)
                        .into_iter()
                        .filter_map(|p| if let TextPiece::Str(s) = p { Some(serde_json::Value::String(s)) } else { None })
                        .collect();
                    serde_json::json!({ "type": "span", "attrs": attrs, "nodes": inner })
                }
            })
            .collect();
        let tree = serde_json::json!({
            "version": 1, "type": "document", "attrs": {},
            "nodes": [{ "type": "section", "attrs": {}, "nodes": [{
                "type": "layout", "nodes": [{ "type": "code", "attrs": { "tab-size": 3 }, "nodes": nodes }]
            }]}]
        });
        (
            pdf_of(crate::parse::parse(&xml).unwrap()),
            pdf_of(crate::parse::parse_tree(&tree.to_string()).unwrap()),
        )
    }

    #[test]
    fn test_the_strings_and_spans_written_for_a_code_render_the_pdf_of_the_xml() {
        for content in [
            "fn a() {\n\tb();\n}",
            "\nfn a() {\n    b();\n}\n",
            "\n    indented\n      more\n    ",
            "let <span color=\"#c0392b\">  x  </span> = 1;\n  // done",
            "<span bold=\"true\">a</span> b\n\n\nc",
        ] {
            let (from_xml, from_tree) = code_xml_and_tree_pdfs(content);
            assert_eq!(from_xml, from_tree, "{content:?}");
        }
    }

    #[test]
    fn test_a_footnote_is_written_as_an_inline_call_holding_its_words() {
        let content = r#"Total<fn>The <span bold="true">note</span>.</fn> here"#;
        let js = text_code("js", "text", content);
        assert!(js.contains("L.fn(NoAttr, ['The ', L.span({ bold: true }, ['note']), '.'])"), "{js}");
        let dotnet = text_code("dotnet", "text", content);
        assert!(dotnet.contains("L.Fn(") && dotnet.contains("\"The \""), "{dotnet}");
        let php = text_code("php", "text", content);
        assert!(php.contains("L::fn(") && php.contains("'The '"), "{php}");
        let python = text_code("python", "text", content);
        assert!(python.contains("L.fn(") && python.contains("'The '"), "{python}");
        let java = text_code("java", "text", content);
        assert!(java.contains("L.fn(NoAttr, List.of(\"The \", L.span(new SpanAttr().bold(true), List.of(\"note\")), \".\"))"), "{java}");
    }

    #[test]
    fn test_space_before_a_span_stays_on_its_string() {
        let out = text_code("js", "text", r#"See the <span bold="true">docs</span>"#);
        assert!(out.contains("'See the ',\n"), "{out}");
        assert!(out.contains("L.span({ bold: true }, ['docs'])"), "{out}");
    }

    #[test]
    fn test_space_after_a_span_stays_on_its_string() {
        let out = text_code("js", "text", r#"<span bold="true">5</span> units"#);
        assert!(out.contains("' units',"), "{out}");
    }

    #[test]
    fn test_space_on_both_sides_of_a_span() {
        let out = text_code("js", "text", r#"Read <span bold="true">this</span> twice"#);
        assert!(out.contains("'Read ',"), "{out}");
        assert!(out.contains("' twice',"), "{out}");
    }

    #[test]
    fn test_no_space_beside_a_span_where_the_xml_has_none() {
        let out = text_code("js", "text", r#"Tight<span bold="true">er</span>run"#);
        assert!(out.contains("'Tight',"), "{out}");
        assert!(out.contains("'run',"), "{out}");
    }

    #[test]
    fn test_space_between_two_spans_is_a_string_of_its_own() {
        let out = text_code("js", "text", r#"<span bold="true">a</span> <span underline="true">b</span>"#);
        assert!(out.contains("' ',"), "{out}");
        let out = text_code("js", "text", r#"<span bold="true">a</span><span underline="true">b</span>"#);
        assert!(!out.contains("' '"), "{out}");
    }

    #[test]
    fn test_the_whitespace_at_a_spans_edges_is_written_beside_it() {
        // The engine reads whitespace at either edge of a span as a space between the span and its neighbour.
        let out = text_code("js", "text", r#"Total:<span bold="true"> 5</span>"#);
        assert!(out.contains("'Total: ',"), "{out}");
        assert!(out.contains("['5']"), "{out}");
        let out = text_code("js", "text", r#"<span bold="true">a </span>b"#);
        assert!(out.contains("['a']"), "{out}");
        assert!(out.contains("' b',"), "{out}");
    }

    #[test]
    fn test_text_edges_and_line_breaks_make_no_spaces() {
        let out = text_code("js", "text", "\n      Read the\n      <span bold=\"true\">docs</span>\n      first.\n    ");
        assert!(out.contains("'Read the ',"), "{out}");
        assert!(out.contains("' first.',"), "{out}");
        let out = text_code("js", "text", r#"  <span bold="true">docs</span>  "#);
        assert!(!out.contains("' '"), "{out}");
    }

    #[test]
    fn test_text_at_keeps_the_space_beside_a_span() {
        let out = text_code("js", "text-at", r#"Invoice <span bold="true">#1042</span>"#);
        assert!(out.contains("'Invoice ',"), "{out}");
    }

    #[test]
    fn test_every_target_keeps_the_space_beside_a_span() {
        let content = r#"See the <span bold="true">docs</span> now"#;
        let out = text_code("dotnet", "text", content);
        assert!(out.contains("\"See the \","), "{out}");
        assert!(out.contains("\" now\","), "{out}");
        let out = text_code("java", "text", content);
        assert!(out.contains("\"See the \","), "{out}");
        assert!(out.contains("\" now\"\n"), "{out}");
        for target in ["php", "python"] {
            let out = text_code(target, "text", content);
            assert!(out.contains("'See the ',"), "{target}: {out}");
            assert!(out.contains("' now'"), "{target}: {out}");
        }
    }

    /// The PDF the engine makes of a parsed document.
    fn pdf_of(mut doc: crate::parse::Document) -> Vec<u8> {
        let layouts = doc.section_layouts();
        let pages: Vec<crate::render::RenderPage> = crate::layout::layout_document(&layouts).unwrap();
        let fonts = crate::pdf::FontRegistry::new();
        let images = crate::pdf::ImageRegistry::new();
        crate::pdf::render_pdf(&pages, &doc.fonts, &fonts, &images, &doc.meta, doc.paints(), None, false, &doc.output, &[], None).unwrap()
    }

    /// The text's XML, and the tree the SDKs would build from the strings and spans the generator writes for it.
    fn xml_and_tree_pdfs(content: &str) -> (Vec<u8>, Vec<u8>) {
        let xml = format!(
            "<lpdf version=\"1\"><document><section><layout><text>{content}</text></layout></section></document></lpdf>"
        );
        let parsed = Document::parse(&xml).unwrap();
        let text = parsed.descendants().find(|n| n.has_tag_name("text")).unwrap();

        fn inline_nodes(parent: &Node) -> Vec<serde_json::Value> {
            text_pieces(parent)
                .into_iter()
                .map(|piece| match piece {
                    TextPiece::Str(s) => serde_json::Value::String(s),
                    TextPiece::Span(inline) => {
                        let attrs: serde_json::Map<String, serde_json::Value> =
                            inline.attributes().map(|a| (a.name().to_string(), tree_value(&inline, a))).collect();
                        serde_json::json!({ "type": inline.tag_name().name(), "attrs": attrs, "nodes": inline_nodes(&inline) })
                    }
                })
                .collect()
        }
        let nodes = inline_nodes(&text);
        let tree = serde_json::json!({
            "version": 1, "type": "document", "attrs": {},
            "nodes": [{ "type": "section", "attrs": {}, "nodes": [{
                "type": "layout", "nodes": [{ "type": "text", "attrs": {}, "nodes": nodes }]
            }]}]
        });
        (
            pdf_of(crate::parse::parse(&xml).unwrap()),
            pdf_of(crate::parse::parse_tree(&tree.to_string()).unwrap()),
        )
    }

    #[test]
    fn test_the_strings_and_spans_written_render_the_pdf_of_the_xml() {
        for content in [
            r#"Total: <span bold="true">5</span>"#,
            r#"<span bold="true">5</span> units"#,
            r#"Read <span bold="true">this</span> twice"#,
            r#"Tight<span bold="true">er</span>run"#,
            r#"<span bold="true">a</span> <span underline="true">b</span>"#,
            r#"<span bold="true">a</span><span underline="true">b</span>"#,
            r#"<span bold="true">a </span><span underline="true">b</span>"#,
            r#"<span bold="true">a </span>b"#,
            r#"Total:<span bold="true"> 5</span>"#,
            r#"<span bold="true">a</span><span underline="true"> b</span>"#,
            r#"<span bold="true">per </span><code-span>x</code-span><span bold="true"> call</span>"#,
            r#"Total<fn>The note.</fn> is five."#,
            r#"Total <fn>The <span bold="true">note</span> here.</fn>and more"#,
            r#"A<fn>One.</fn><fn>Two.</fn> b"#,
            "\n      Read the\n      <span bold=\"true\">docs</span>\n      first.\n    ",
            r#"  <span bold="true">docs</span> and <span underline="true">more</span>  "#,
        ] {
            let (from_xml, from_tree) = xml_and_tree_pdfs(content);
            assert!(from_xml == from_tree, "the tree of {content:?} renders another PDF than its XML");
        }
    }

    #[test]
    fn test_the_pdf_shows_the_space_the_xml_has_beside_a_span() {
        // The check above proves nothing unless the space changes the PDF.
        let (spaced, _) = xml_and_tree_pdfs(r#"Total: <span bold="true">5</span>"#);
        let (tight, _) = xml_and_tree_pdfs(r#"Total:<span bold="true">5</span>"#);
        assert!(spaced != tight);
    }

    #[test]
    fn test_text_over_several_lines_is_one_string() {
        let xml = "<lpdf version=\"1\"><document><section><layout>\
            <text>First line\n          second line</text>\
            </layout></section></document></lpdf>";
        for (target, quote) in [("js", '\''), ("python", '\''), ("php", '\''), ("dotnet", '"'), ("java", '"')] {
            let opts = CodegenOptions { target: target.into(), indent: 4 };
            let out  = codegen(xml, &opts).unwrap();
            let expected = format!("{quote}First line second line{quote}");
            assert!(out.contains(&expected), "{target}: {out}");
        }
    }

    #[test]
    fn test_layers_are_section_children_before_and_after_the_layout() {
        let xml = r##"<lpdf version="1"><document><section>
            <layer page="first"><rect width="10pt" height="10pt"/></layer>
            <layout><text>Body</text></layout>
            <layer page="last"><rect width="10pt" height="10pt"/></layer>
        </section></document></lpdf>"##;
        for (target, layer, layout, section, canvas) in [
            ("js", "L.layer(", "L.layout(", "L.section(", "L.canvas("),
            ("python", "L.layer(", "L.layout(", "L.section(", "L.canvas("),
            ("php", "L::layer(", "L::layout(", "L::section(", "L::canvas("),
            ("dotnet", "L.Layer(", "L.Layout(", "L.Section(", "L.Canvas("),
            ("java", "L.layer(", "L.layout(", "L.section(", "L.canvas("),
        ] {
            let opts = CodegenOptions { target: target.into(), indent: 4 };
            let out  = codegen(xml, &opts).unwrap();
            let at = |call: &str| out.find(call).unwrap_or_else(|| panic!("{target}: no {call} in {out}"));
            let first_layer = at(layer);
            assert!(at(section) < first_layer, "{target}: {out}");
            assert!(first_layer < at(layout), "{target}: {out}");
            assert!(at(layout) < out.rfind(layer).unwrap(), "{target}: {out}");
            assert!(!out.contains(canvas), "{target}: {out}");
        }
    }

    #[test]
    fn test_the_margin_is_an_attribute_of_the_layout() {
        let xml = r#"<lpdf version="1"><document size="A4"><section>
            <layout margin="48pt"><text>Body</text></layout>
        </section></document></lpdf>"#;
        for (target, layout, import) in [
            ("js", "L.layout({ margin: '48pt' }, [", None),
            ("python", "L.layout(LayoutAttr(margin='48pt'), [", Some("from lpdf import L, NoAttr, DocumentAttr, LayoutAttr, PageSize\n")),
            ("php", "L::layout(new LayoutAttr(margin: '48pt'), [", Some("use Lpdf\\Kit\\LayoutAttr;\n")),
            ("dotnet", "L.Layout(new() { Margin = \"48pt\" }, [", None),
            ("java", "L.layout(new LayoutAttr().margin(\"48pt\"), List.of(", None),
        ] {
            let opts = CodegenOptions { target: target.into(), indent: 4 };
            let out  = codegen(xml, &opts).unwrap();
            assert!(out.contains(layout), "{target}: {out}");
            if let Some(import) = import {
                assert!(out.contains(import), "{target}: {out}");
            }
        }
    }

    #[test]
    fn test_layer_text_image_and_barcode_have_their_own_elements_and_attribute_classes() {
        let xml = r##"<lpdf version="1"><document><section><layer>
            <text-at x="10pt" y="20pt">Hi</text-at>
            <img-at name="logo" x="0pt" y="0pt" width="10pt" height="10pt"/>
            <barcode-at type="qr" data="x" x="0pt" y="0pt" width="40pt"/>
        </layer></section></document></lpdf>"##;
        for (target, builders, classes) in [
            ("js",     ["L.textAt(", "L.imgAt(", "L.barcodeAt("],   [None, None, None]),
            ("python", ["L.text_at(", "L.img_at(", "L.barcode_at("], [Some("TextAtAttr("), Some("ImgAtAttr("), Some("BarcodeAtAttr(")]),
            ("php",    ["L::textAt(", "L::imgAt(", "L::barcodeAt("], [Some("TextAtAttr("), Some("ImgAtAttr("), Some("BarcodeAtAttr(")]),
            ("dotnet", ["L.TextAt(", "L.ImgAt(", "L.BarcodeAt("],   [None, None, None]),
            ("java",   ["L.textAt(", "L.imgAt(", "L.barcodeAt("],   [Some("new TextAtAttr()"), Some("new ImgAtAttr()"), Some("new BarcodeAtAttr()")]),
        ] {
            let opts = CodegenOptions { target: target.into(), indent: 4 };
            let out  = codegen(xml, &opts).unwrap();
            for builder in builders {
                assert!(out.contains(builder), "{target}: no {builder} in {out}");
            }
            for class in classes.into_iter().flatten() {
                assert!(out.contains(class), "{target}: no {class} in {out}");
            }
            assert!(out.contains("['Hi']") || out.contains("[\"Hi\"]") || out.contains("List.of(\"Hi\")"), "{target}: the text is lost in {out}");
            assert!(!out.contains("CanvasText") && !out.contains("CanvasImg"), "{target}: {out}");
        }
        // PHP imports the classes from the namespace of the layer's elements.
        let opts = CodegenOptions { target: "php".into(), indent: 4 };
        let out  = codegen(xml, &opts).unwrap();
        assert!(out.contains("use Lpdf\\Canvas\\TextAtAttr;"), "{out}");
        assert!(out.contains("use Lpdf\\Canvas\\BarcodeAtAttr;"), "{out}");
    }

    #[test]
    fn test_a_shape_of_the_layout_is_a_shape_with_a_shape_attribute_class() {
        let xml = r##"<lpdf version="1"><document><section><layout>
            <row><shape type="circle" r="5pt" fill="primary"/><text>Active</text></row>
        </layout></section></document></lpdf>"##;
        for (target, builder, class) in [
            ("js",     "L.shape(",  None),
            ("python", "L.shape(",  Some("ShapeAttr(type=ShapeType.CIRCLE, r='5pt', fill='primary')")),
            ("php",    "L::shape(", Some("new ShapeAttr(type: ShapeType::Circle, r: '5pt', fill: 'primary')")),
            ("dotnet", "L.Shape(",  Some("new() { Type = ShapeType.Circle, R = \"5pt\", Fill = \"primary\" }")),
            ("java",   "L.shape(",  Some("L.shape(new ShapeAttr().type(ShapeType.CIRCLE).r(\"5pt\").fill(\"primary\"))")),
        ] {
            let opts = CodegenOptions { target: target.into(), indent: 4 };
            let out  = codegen(xml, &opts).unwrap();
            assert!(out.contains(builder), "{target}: no {builder} in {out}");
            if let Some(class) = class {
                assert!(out.contains(class), "{target}: no {class} in {out}");
            }
            assert!(!out.contains("element("), "{target}: {out}");
        }
        let opts = CodegenOptions { target: "js".into(), indent: 4 };
        let out  = codegen(xml, &opts).unwrap();
        assert!(out.contains("L.shape({ type: ShapeType.Circle, r: '5pt', fill: 'primary' })"), "{out}");
        // PHP imports the class from the namespace of the layout's elements.
        let opts = CodegenOptions { target: "php".into(), indent: 4 };
        let out  = codegen(xml, &opts).unwrap();
        assert!(out.contains("use Lpdf\\Layout\\ShapeAttr;"), "{out}");
    }

    #[test]
    fn test_a_list_is_a_list_of_items_with_list_and_li_attribute_classes() {
        let xml = r##"<lpdf version="1"><document><section><layout>
            <list type="number" format="lower-alpha" suffix=")"><li><text>One</text><list bullet="dash"><li><text>Two</text></li></list></li></list>
        </layout></section></document></lpdf>"##;
        for (target, list, item, class) in [
            ("js",     "L.list(",  "L.li(",  "L.list({ type: ListType.Number, format: ListFormat.LowerAlpha, suffix: ')' }, ["),
            ("python", "L.list(",  "L.li(",  "ListAttr(type=ListType.NUMBER, format=ListFormat.LOWER_ALPHA, suffix=')')"),
            ("php",    "L::list(", "L::li(", "new ListAttr(type: ListType::Number, format: ListFormat::LowerAlpha, suffix: ')')"),
            ("dotnet", "L.List(",  "L.Li(",  "new() { Type = ListType.Number, Format = ListFormat.LowerAlpha, Suffix = \")\" }"),
            ("java",   "L.list(",  "L.li(",  "new ListAttr().type(ListType.NUMBER).format(ListFormat.LOWER_ALPHA).suffix(\")\")"),
        ] {
            let opts = CodegenOptions { target: target.into(), indent: 4 };
            let out  = codegen(xml, &opts).unwrap();
            for expected in [list, item, class] {
                assert!(out.contains(expected), "{target}: no {expected} in {out}");
            }
            assert!(!out.contains("element("), "{target}: {out}");
        }
        // PHP imports the classes from the namespace of the layout's elements.
        let opts = CodegenOptions { target: "php".into(), indent: 4 };
        let out  = codegen(xml, &opts).unwrap();
        assert!(out.contains("use Lpdf\\Layout\\ListAttr;"), "{out}");
    }

    #[test]
    fn test_layout_text_and_image_keep_their_attribute_classes() {
        let xml = r##"<lpdf version="1"><document><section><layout>
            <text align="right">Hi</text>
            <img name="logo"/>
        </layout></section></document></lpdf>"##;
        let opts = CodegenOptions { target: "python".into(), indent: 4 };
        let out  = codegen(xml, &opts).unwrap();
        assert!(out.contains("TextAttr(align=TextAlign.RIGHT)"), "{out}");
        assert!(out.contains("ImgAttr(name='logo')"), "{out}");
        assert!(!out.contains("Canvas"), "{out}");
    }

    // ── C# (.NET) tests ───────────────────────────────────────────────────────

    #[test]
    fn test_dotnet_minimal_document() {
        let xml = r#"<?xml version="1.0"?>
<lpdf version="1">
  <document size="A4">
    <section>
      <layout margin="48pt">
        <text font-size="12pt">Hello</text>
      </layout>
    </section>
  </document>
</lpdf>"#;
        let opts = CodegenOptions { target: "dotnet".into(), indent: 4 };
        let out  = codegen(xml, &opts).unwrap();
        assert!(out.contains("using Lpdf;"));
        assert!(out.contains("L.Document("));
        assert!(out.contains("L.Section("));
        assert!(out.contains("L.Text(new() { FontSize = \"12pt\" }, [\"Hello\"])"));
        assert!(out.contains("var pdf = engine.Render(doc);"));
        assert!(!out.contains("await"), "{out}");
    }

    #[test]
    fn test_dotnet_no_attr() {
        let xml = r#"<?xml version="1.0"?>
<lpdf version="1">
  <document>
    <section>
      <layout>
        <column>
          <text>Hi</text>
        </column>
      </layout>
    </section>
  </document>
</lpdf>"#;
        let opts = CodegenOptions { target: "dotnet".into(), indent: 4 };
        let out  = codegen(xml, &opts).unwrap();
        assert!(out.contains("L.Column(NoAttr, ["));
        assert!(out.contains("using static Lpdf.L;\n"), "{out}");
    }

    #[test]
    fn test_dotnet_meta_folded() {
        let xml = r#"<?xml version="1.0"?>
<lpdf version="1">
  <document size="A4">
    <meta title="My Doc" author="Alice"/>
    <section><layout><text>x</text></layout></section>
  </document>
</lpdf>"#;
        let opts = CodegenOptions { target: "dotnet".into(), indent: 4 };
        let out  = codegen(xml, &opts).unwrap();
        assert!(out.contains("Meta = new() { Title = \"My Doc\", Author = \"Alice\" }"));
        assert!(!out.contains("L.Meta("));
    }

    #[test]
    fn test_dotnet_output_folded_after_meta() {
        let xml = r#"<?xml version="1.0"?>
<lpdf version="1">
  <document size="A4">
    <meta title="My Doc"/>
    <output encrypt="aes-256" allow="print fill-forms"/>
    <section><layout><text>x</text></layout></section>
  </document>
</lpdf>"#;
        let opts = CodegenOptions { target: "dotnet".into(), indent: 4 };
        let out  = codegen(xml, &opts).unwrap();
        assert!(out.contains("Meta = new() { Title = \"My Doc\" }, Output = new() { Encrypt = Cipher.Aes256, Allow = \"print fill-forms\" }"), "{out}");
        assert!(!out.contains("L.Output("));
    }

    #[test]
    fn test_dotnet_assets_are_attributes_of_the_document() {
        let xml = r#"<?xml version="1.0"?>
<lpdf version="1">
  <assets>
    <font name="heading" core="Times-Bold"/>
    <font name="body" ref="body-font" src="./fonts/Body.ttf"/>
    <image name="logo" src="./assets/logo.png"/>
  </assets>
  <document>
    <section><layout><text>x</text></layout></section>
  </document>
</lpdf>"#;
        let opts = CodegenOptions { target: "dotnet".into(), indent: 4 };
        let out  = codegen(xml, &opts).unwrap();
        assert!(out.contains("Assets = new DocumentAssets(Fonts: [new FontAttr { Name = \"heading\", Core = BuiltinFont.TimesBold }, new FontAttr { Name = \"body\", Ref = \"body-font\", Src = \"./fonts/Body.ttf\" }], Images: [new ImageAttr { Name = \"logo\", Src = \"./assets/logo.png\" }])"), "{out}");
        assert!(out.contains("using Lpdf.Kit;"), "{out}");
        assert!(out.contains("L.Engine(new() { SrcFallback = File.ReadAllBytes })"), "{out}");
        assert!(!out.contains("LoadFont") && !out.contains("LoadImage"), "{out}");
    }

    #[test]
    fn test_dotnet_data_binding_comment() {
        let xml = r#"<?xml version="1.0"?>
<lpdf version="1">
  <document>
    <section><layout>
      <text data-value="invoice.number"/>
    </layout></section>
  </document>
</lpdf>"#;
        let opts = CodegenOptions { target: "dotnet".into(), indent: 4 };
        let out  = codegen(xml, &opts).unwrap();
        assert!(out.contains("// TODO (Lpdf) data-value: invoice.number"));
        assert!(out.contains("\"{invoice.number}\""));
    }

    #[test]
    fn test_dotnet_tokens_are_an_attribute_of_the_document() {
        let xml = r##"<?xml version="1.0"?>
<lpdf version="1">
  <tokens>
    <text-size xs="7pt" m="11pt"/>
    <colors>
      <color name="primary" value="#1763cf"/>
    </colors>
  </tokens>
  <document>
    <section><layout><text>x</text></layout></section>
  </document>
</lpdf>"##;
        let opts = CodegenOptions { target: "dotnet".into(), indent: 4 };
        let out  = codegen(xml, &opts).unwrap();
        assert!(out.contains("Tokens = new DocumentTokens(TextSize: new() { [\"xs\"] = \"7pt\", [\"m\"] = \"11pt\" }, Colors: new() { [\"primary\"] = \"#1763cf\" })"), "{out}");
        assert!(!out.contains("var tokens"), "{out}");
    }

    #[test]
    fn a_line_height_row_and_a_line_height_token_are_written_in_every_target() {
        let xml = r##"<?xml version="1.0"?>
<lpdf version="1">
  <tokens>
    <line-height xs="1" m="1.2"/>
  </tokens>
  <document>
    <section><layout><text line-height="l">x</text></layout></section>
  </document>
</lpdf>"##;
        for (target, row, attr) in [
            ("js",     "lineHeight: { xs: 1, m: 1.2 }",                       "lineHeight: 'l'"),
            ("dotnet", "LineHeight: new() { [\"xs\"] = 1, [\"m\"] = 1.2 }", "LineHeight = \"l\""),
            ("php",    "lineHeight: ['xs' => 1, 'm' => 1.2]",                  "lineHeight: 'l'"),
            ("python", "line_height={'xs': 1, 'm': 1.2}",                      "line_height='l'"),
            ("java",   ".lineHeight(Map.of(\"xs\", 1.0, \"m\", 1.2))",          ".lineHeight(\"l\")"),
        ] {
            let out = codegen(xml, &CodegenOptions { target: target.into(), indent: 4 }).unwrap();
            assert!(out.contains(row), "{target}: the row is not written as {row}\n{out}");
            assert!(out.contains(attr), "{target}: the attribute is not written as {attr}\n{out}");
        }
    }

    #[test]
    fn aliases_and_a_text_size_that_uses_one_are_written_in_every_target() {
        let xml = r##"<?xml version="1.0"?>
<lpdf version="1">
  <tokens>
    <aliases>
      <alias name="caption" value="xs"/>
      <alias name="sub-title" value="l"/>
    </aliases>
  </tokens>
  <document>
    <section><layout><text font-size="caption">x</text></layout></section>
  </document>
</lpdf>"##;
        for (target, aliases, attr) in [
            ("js",     "aliases: { caption: 'xs', 'sub-title': 'l' }",                          "fontSize: 'caption'"),
            ("dotnet", "Aliases: new() { [\"caption\"] = \"xs\", [\"sub-title\"] = \"l\" }",    "FontSize = \"caption\""),
            ("php",    "aliases: ['caption' => 'xs', 'sub-title' => 'l']",                      "fontSize: 'caption'"),
            ("python", "aliases={'caption': 'xs', 'sub-title': 'l'}",                           "font_size='caption'"),
            ("java",   ".aliases(Map.of(\"caption\", \"xs\", \"sub-title\", \"l\"))",            ".fontSize(\"caption\")"),
        ] {
            let out = codegen(xml, &CodegenOptions { target: target.into(), indent: 4 }).unwrap();
            assert!(out.contains(aliases), "{target}: the aliases are not written as {aliases}\n{out}");
            assert!(out.contains(attr), "{target}: the attribute is not written as {attr}\n{out}");
        }
    }

    #[test]
    fn a_height_row_and_a_height_that_uses_a_slot_are_written_in_every_target() {
        let xml = r##"<?xml version="1.0"?>
<lpdf version="1">
  <tokens>
    <height xs="10pt" s="20pt" m="30pt" l="40pt" xl="50pt" xxl="60pt"/>
  </tokens>
  <document>
    <section><layout><column height="m"/></layout></section>
  </document>
</lpdf>"##;
        for (target, row, attr) in [
            ("js",     "height: { xs: '10pt', s: '20pt', m: '30pt'", "height: 'm'"),
            ("dotnet", "Height: new() { [\"xs\"] = \"10pt\"",       "Height = \"m\""),
            ("php",    "height: ['xs' => '10pt'",                    "height: 'm'"),
            ("python", "height={'xs': '10pt'",                       "height='m'"),
            ("java",   ".height(Map.of(\"xs\", \"10pt\"",             "L.column(new ColumnAttr().height(\"m\"), List.of())"),
        ] {
            let out = codegen(xml, &CodegenOptions { target: target.into(), indent: 4 }).unwrap();
            assert!(out.contains(row), "{target}: the row is not written as {row}\n{out}");
            assert!(out.contains(attr), "{target}: the attribute is not written as {attr}\n{out}");
        }
    }

    #[test]
    fn test_dotnet_pascal_case() {
        assert_eq!(to_pascal_case("font-size"),    "FontSize");
        assert_eq!(to_pascal_case("stroke-width"), "StrokeWidth");
        assert_eq!(to_pascal_case("hrt"),           "Hrt");
        assert_eq!(to_pascal_case("xs"),            "Xs");
        assert_eq!(to_pascal_case("text-size"),    "TextSize");
        assert_eq!(to_pascal_case("pdfa"),          "PdfA");
        assert_eq!(to_pascal_case("pdfua"),         "PdfUa");
        assert_eq!(to_pascal_case("pdfx"),          "PdfX");
        assert_eq!(to_pascal_case("facturx-strict"), "FacturXStrict");
    }

    // ── PHP tests ─────────────────────────────────────────────────────────────

    #[test]
    fn test_php_minimal_document() {
        let xml = r#"<?xml version="1.0"?>
<lpdf version="1">
  <document size="A4">
    <section>
      <layout margin="48pt">
        <text font-size="12pt">Hello</text>
      </layout>
    </section>
  </document>
</lpdf>"#;
        let opts = CodegenOptions { target: "php".into(), indent: 4 };
        let out  = codegen(xml, &opts).unwrap();
        assert!(out.contains("<?php"));
        assert!(out.contains("use Lpdf\\L;"));
        assert!(out.contains("L::document("));
        assert!(out.contains("L::section("));
        assert!(out.contains("L::text(new TextAttr(fontSize: '12pt'), ['Hello'])"));
        assert!(out.contains("$pdf = $engine->render($doc);"));
    }

    #[test]
    fn test_php_no_attr() {
        let xml = r#"<?xml version="1.0"?>
<lpdf version="1">
  <document>
    <section>
      <layout>
        <column>
          <text>Hi</text>
        </column>
      </layout>
    </section>
  </document>
</lpdf>"#;
        let opts = CodegenOptions { target: "php".into(), indent: 4 };
        let out  = codegen(xml, &opts).unwrap();
        assert!(out.contains("L::column(NoAttr, ["));
    }

    #[test]
    fn test_php_meta_folded() {
        let xml = r#"<?xml version="1.0"?>
<lpdf version="1">
  <document size="A4">
    <meta title="My Doc" author="Alice"/>
    <section><layout><text>x</text></layout></section>
  </document>
</lpdf>"#;
        let opts = CodegenOptions { target: "php".into(), indent: 4 };
        let out  = codegen(xml, &opts).unwrap();
        assert!(out.contains("meta: new DocumentMeta(title: 'My Doc', author: 'Alice')"));
        assert!(!out.contains("L::meta("));
    }

    #[test]
    fn test_php_output_folded_after_meta() {
        let xml = r#"<?xml version="1.0"?>
<lpdf version="1">
  <document size="A4">
    <meta title="My Doc"/>
    <output encrypt="aes-256" allow="print fill-forms"/>
    <section><layout><text>x</text></layout></section>
  </document>
</lpdf>"#;
        let opts = CodegenOptions { target: "php".into(), indent: 4 };
        let out  = codegen(xml, &opts).unwrap();
        assert!(out.contains("output: new DocumentOutput(encrypt: Cipher::Aes256, allow: 'print fill-forms')"), "{out}");
        assert!(out.contains("use Lpdf\\Kit\\DocumentOutput;"), "{out}");
        assert!(!out.contains("L::output("));
    }

    #[test]
    fn test_php_assets_are_attributes_of_the_document() {
        let xml = r#"<?xml version="1.0"?>
<lpdf version="1">
  <assets>
    <font name="heading" core="Times-Bold"/>
    <font name="body" ref="body-font" src="./fonts/Body.ttf"/>
    <image name="logo" src="./assets/logo.png"/>
  </assets>
  <document>
    <section><layout><text>x</text></layout></section>
  </document>
</lpdf>"#;
        let opts = CodegenOptions { target: "php".into(), indent: 4 };
        let out  = codegen(xml, &opts).unwrap();
        assert!(out.contains("assets: new DocumentAssets(fonts: [new FontAttr(name: 'heading', core: BuiltinFont::TimesBold), new FontAttr(name: 'body', ref: 'body-font', src: './fonts/Body.ttf')], images: [new ImageAttr(name: 'logo', src: './assets/logo.png')])"), "{out}");
        assert!(out.contains("use Lpdf\\Kit\\DocumentAssets;") && out.contains("use Lpdf\\Kit\\FontAttr;"), "{out}");
        assert!(!out.contains("loadFont") && !out.contains("loadImage"), "{out}");
    }

    #[test]
    fn test_php_data_binding_comment() {
        let xml = r#"<?xml version="1.0"?>
<lpdf version="1">
  <document>
    <section><layout>
      <text data-value="invoice.number"/>
    </layout></section>
  </document>
</lpdf>"#;
        let opts = CodegenOptions { target: "php".into(), indent: 4 };
        let out  = codegen(xml, &opts).unwrap();
        assert!(out.contains("// TODO (Lpdf) data-value: invoice.number"));
        assert!(out.contains("'{invoice.number}'"));
    }

    #[test]
    fn test_php_tokens_are_an_attribute_of_the_document() {
        let xml = r##"<?xml version="1.0"?>
<lpdf version="1">
  <tokens>
    <text-size xs="7pt" m="11pt"/>
    <colors>
      <color name="primary" value="#1763cf"/>
    </colors>
  </tokens>
  <document>
    <section><layout><text>x</text></layout></section>
  </document>
</lpdf>"##;
        let opts = CodegenOptions { target: "php".into(), indent: 4 };
        let out  = codegen(xml, &opts).unwrap();
        assert!(out.contains("tokens: new DocumentTokens(textSize: ['xs' => '7pt', 'm' => '11pt'], colors: ['primary' => '#1763cf'])"), "{out}");
        assert!(!out.contains("$tokens"), "{out}");
    }

    // ── Python tests ──────────────────────────────────────────────────────────

    #[test]
    fn test_python_minimal_document() {
        let xml = r#"<?xml version="1.0"?>
<lpdf version="1">
  <document size="A4">
    <section>
      <layout margin="48pt">
        <text font-size="12pt">Hello</text>
      </layout>
    </section>
  </document>
</lpdf>"#;
        let opts = CodegenOptions { target: "python".into(), indent: 4 };
        let out  = codegen(xml, &opts).unwrap();
        assert!(out.contains("from lpdf import L, NoAttr"));
        assert!(out.contains("L.document("));
        assert!(out.contains("L.section("));
        assert!(out.contains("L.text(TextAttr(font_size='12pt'), ['Hello'])"));
        assert!(out.contains("pdf = engine.render(doc)"));
    }

    #[test]
    fn test_python_no_attr() {
        let xml = r#"<?xml version="1.0"?>
<lpdf version="1">
  <document>
    <section>
      <layout>
        <column>
          <text>Hi</text>
        </column>
      </layout>
    </section>
  </document>
</lpdf>"#;
        let opts = CodegenOptions { target: "python".into(), indent: 4 };
        let out  = codegen(xml, &opts).unwrap();
        assert!(out.contains("L.column(NoAttr, ["));
    }

    #[test]
    fn test_python_meta_folded() {
        let xml = r#"<?xml version="1.0"?>
<lpdf version="1">
  <document size="A4">
    <meta title="My Doc" author="Alice"/>
    <section><layout><text>x</text></layout></section>
  </document>
</lpdf>"#;
        let opts = CodegenOptions { target: "python".into(), indent: 4 };
        let out  = codegen(xml, &opts).unwrap();
        assert!(out.contains("meta=DocumentMeta(title='My Doc', author='Alice')"));
        assert!(!out.contains("L.meta("));
    }

    #[test]
    fn test_python_output_folded_after_meta() {
        let xml = r#"<?xml version="1.0"?>
<lpdf version="1">
  <document size="A4">
    <meta title="My Doc"/>
    <output encrypt="aes-256" allow="print fill-forms"/>
    <section><layout><text>x</text></layout></section>
  </document>
</lpdf>"#;
        let opts = CodegenOptions { target: "python".into(), indent: 4 };
        let out  = codegen(xml, &opts).unwrap();
        assert!(out.contains("output=DocumentOutput(encrypt=Cipher.AES_256, allow='print fill-forms')"), "{out}");
        assert!(out.contains("from lpdf import L, NoAttr, Cipher, DocumentAttr, DocumentMeta, DocumentOutput, PageSize\n"), "{out}");
        assert!(!out.contains("L.output("));
    }

    #[test]
    fn test_python_assets_are_attributes_of_the_document() {
        let xml = r#"<?xml version="1.0"?>
<lpdf version="1">
  <assets>
    <font name="heading" core="Times-Bold"/>
    <font name="body" ref="body-font" src="./fonts/Body.ttf"/>
    <image name="logo" src="./assets/logo.png"/>
  </assets>
  <document>
    <section><layout><text>x</text></layout></section>
  </document>
</lpdf>"#;
        let opts = CodegenOptions { target: "python".into(), indent: 4 };
        let out  = codegen(xml, &opts).unwrap();
        assert!(out.contains("assets=DocumentAssets(fonts=[FontAttr(name='heading', core=BuiltinFont.TIMES_BOLD), FontAttr(name='body', ref='body-font', src='./fonts/Body.ttf')], images=[ImageAttr(name='logo', src='./assets/logo.png')])"), "{out}");
        assert!(out.contains("from lpdf import L, NoAttr, BuiltinFont, DocumentAssets, DocumentAttr, FontAttr, ImageAttr"), "{out}");
        assert!(!out.contains("load_font") && !out.contains("load_image"), "{out}");
    }

    #[test]
    fn test_python_data_binding_comment() {
        let xml = r#"<?xml version="1.0"?>
<lpdf version="1">
  <document>
    <section><layout>
      <text data-value="invoice.number"/>
    </layout></section>
  </document>
</lpdf>"#;
        let opts = CodegenOptions { target: "python".into(), indent: 4 };
        let out  = codegen(xml, &opts).unwrap();
        assert!(out.contains("# TODO (Lpdf) data-value: invoice.number"));
        assert!(out.contains("'{invoice.number}'"));
    }

    #[test]
    fn test_python_bool_attr_is_a_python_boolean() {
        let xml = r#"<?xml version="1.0"?>
<lpdf version="1">
  <document>
    <section><layout>
      <text bold="true">Hi</text>
    </layout></section>
  </document>
</lpdf>"#;
        let opts = CodegenOptions { target: "python".into(), indent: 4 };
        let out  = codegen(xml, &opts).unwrap();
        assert!(out.contains("bold=True"), "{out}");
    }

    #[test]
    fn test_python_tokens_are_an_attribute_of_the_document() {
        let xml = r##"<?xml version="1.0"?>
<lpdf version="1">
  <tokens>
    <text-size xs="7pt" m="11pt"/>
    <colors>
      <color name="primary" value="#1763cf"/>
    </colors>
  </tokens>
  <document>
    <section><layout><text>x</text></layout></section>
  </document>
</lpdf>"##;
        let opts = CodegenOptions { target: "python".into(), indent: 4 };
        let out  = codegen(xml, &opts).unwrap();
        assert!(out.contains("tokens=DocumentTokens(text_size={'xs': '7pt', 'm': '11pt'}, colors={'primary': '#1763cf'})"), "{out}");
        assert!(!out.contains("tokens = "), "{out}");
    }

    #[test]
    fn test_python_no_trailing_comma() {
        let xml = r#"<?xml version="1.0"?>
<lpdf version="1">
  <document>
    <section>
      <layout>
        <column>
          <text>A</text>
          <text>B</text>
        </column>
      </layout>
    </section>
  </document>
</lpdf>"#;
        let opts = CodegenOptions { target: "python".into(), indent: 4 };
        let out  = codegen(xml, &opts).unwrap();
        // Last child of column must not have trailing comma
        assert!(!out.contains("L.text(NoAttr, ['B']),"));
        assert!(out.contains("L.text(NoAttr, ['B'])"));
    }

    #[test]
    fn test_snake_case() {
        assert_eq!(to_snake_case("font-size"),    "font_size");
        assert_eq!(to_snake_case("stroke-width"), "stroke_width");
        assert_eq!(to_snake_case("hrt"),           "hrt");
        assert_eq!(to_snake_case("data-if-not"),  "data_if_not");
    }

    // ── Java tests ────────────────────────────────────────────────────────────

    fn java(xml: &str) -> String {
        codegen(xml, &CodegenOptions { target: "java".into(), indent: 4 }).unwrap()
    }

    #[test]
    fn test_java_minimal_document_is_a_class_with_a_main_method() {
        let out = java(r#"<lpdf version="1"><document size="A4"><section><layout margin="48pt">
            <text font-size="12pt">Hello</text>
        </layout></section></document></lpdf>"#);
        assert!(out.starts_with("import io.lpdf.*;\nimport java.util.List;\nimport static io.lpdf.L.NoAttr;\n\npublic class Main {\n"), "{out}");
        assert!(out.contains("    public static void main(String[] args) {\n        var engine = L.engine();\n"), "{out}");
        assert!(out.contains("        var doc = L.document(new DocumentAttr().size(PageSize.A4), List.of(\n            L.section(NoAttr, List.of("), "{out}");
        assert!(out.contains("L.layout(new LayoutAttr().margin(\"48pt\"), List.of("), "{out}");
        assert!(out.contains("L.text(new TextAttr().fontSize(\"12pt\"), List.of(\"Hello\"))"), "{out}");
        assert!(out.ends_with("        byte[] pdf = engine.render(doc);\n    }\n}\n"), "{out}");
        assert!(!out.contains("import java.util.Map;") && !out.contains("static SectionNode"), "{out}");
    }

    #[test]
    fn test_java_a_builder_takes_a_list_even_of_no_children_and_none_after_the_last() {
        let out = java(r#"<lpdf version="1"><document><section><layout>
            <column><text>A</text><text>B</text></column><row/><divider/>
        </layout></section></document></lpdf>"#);
        assert!(out.contains("L.column(NoAttr, List.of(\n"), "{out}");
        assert!(out.contains("L.text(NoAttr, List.of(\"A\")),\n") && out.contains("L.text(NoAttr, List.of(\"B\"))\n"), "{out}");
        assert!(out.contains("L.row(NoAttr, List.of()),"), "{out}");
        assert!(out.contains("L.divider(NoAttr)\n"), "{out}");
    }

    #[test]
    fn test_java_meta_and_output_are_setters_of_the_document() {
        let out = java(r#"<lpdf version="1"><document size="A4">
            <meta title="My Doc" author="Alice"/><output encrypt="aes-256" allow="print fill-forms"/>
            <section><layout><text>x</text></layout></section>
        </document></lpdf>"#);
        assert!(out.contains("new DocumentAttr().size(PageSize.A4).meta(new DocumentMeta().title(\"My Doc\").author(\"Alice\")).output(new DocumentOutput().encrypt(Cipher.AES_256).allow(\"print fill-forms\"))"), "{out}");
        assert!(!out.contains("L.meta(") && !out.contains("L.output("), "{out}");
    }

    #[test]
    fn test_java_assets_are_a_setter_of_the_document_and_their_src_is_read_from_a_file() {
        let out = java(r#"<lpdf version="1">
            <assets><font name="heading" core="Times-Bold"/><font name="body" ref="body-font" src="./fonts/Body.ttf"/><image name="logo" src="./assets/logo.png"/></assets>
            <document><section><layout><text>x</text></layout></section></document>
        </lpdf>"#);
        assert!(out.contains(".assets(new DocumentAssets().fonts(List.of(new FontAttr().name(\"heading\").core(BuiltinFont.TIMES_BOLD), new FontAttr().name(\"body\").ref(\"body-font\").src(\"./fonts/Body.ttf\"))).images(List.of(new ImageAttr().name(\"logo\").src(\"./assets/logo.png\"))))"), "{out}");
        assert!(out.contains("import java.nio.file.Files;\nimport java.nio.file.Path;\n"), "{out}");
        assert!(out.contains("var engine = L.engine(new EngineOptions().srcFallback(src -> Files.readAllBytes(Path.of(src))));"), "{out}");
        assert!(!out.contains("loadFont") && !out.contains("loadImage"), "{out}");
    }

    #[test]
    fn test_java_tokens_are_maps_and_more_than_ten_entries_are_map_entries() {
        let out = java(r##"<lpdf version="1">
            <tokens><text-size xs="7pt" m="11pt"/><colors><color name="primary" value="#1763cf"/></colors></tokens>
            <document><section><layout><text>x</text></layout></section></document>
        </lpdf>"##);
        assert!(out.contains(".tokens(new DocumentTokens().textSize(Map.of(\"xs\", \"7pt\", \"m\", \"11pt\")).colors(Map.of(\"primary\", \"#1763cf\")))"), "{out}");
        assert!(out.contains("import java.util.Map;\n"), "{out}");

        // Map.of takes ten entries at most.
        let colors: String = (1..=11).map(|i| format!(r##"<color name="c{i}" value="#00000{}"/>"##, i % 10)).collect();
        let out = java(&format!(r#"<lpdf version="1"><tokens><colors>{colors}</colors></tokens>
            <document><section><layout><text>x</text></layout></section></document></lpdf>"#));
        assert!(out.contains(".colors(Map.ofEntries(Map.entry(\"c1\", \"#000001\"), Map.entry(\"c2\", \"#000002\"), "), "{out}");
        assert!(out.contains("Map.entry(\"c11\", \"#000001\")))"), "{out}");
    }

    #[test]
    fn test_java_data_binding_comment() {
        let out = java(r#"<lpdf version="1"><document><section><layout>
            <text data-value="invoice.number"/>
        </layout></section></document></lpdf>"#);
        assert!(out.contains("// TODO (Lpdf) data-value: invoice.number"), "{out}");
        assert!(out.contains("L.text(NoAttr, List.of(\"{invoice.number}\"))"), "{out}");
    }

    /// A document of `sections` sections, each a layout of `columns` columns of `texts` texts: about 170 bytes of
    /// Java for each text.
    fn large_document(sections: usize, columns: usize, texts: usize) -> String {
        let text: String = (0..texts)
            .map(|i| format!(r#"<text font-size="m">Paragraph {i}, long enough that a hundred of them make a large document to write.</text>"#))
            .collect();
        let section = format!("<section><layout>{}</layout></section>", format!("<column>{text}</column>").repeat(columns));
        format!(r#"<lpdf version="1"><document size="A4">{}</document></lpdf>"#, section.repeat(sections))
    }

    /// The text of each method of a generated program, `main` first.
    fn java_methods(program: &str) -> Vec<&str> {
        let class = &program[program.find("public class Main {\n").unwrap()..];
        class.split("\n    }\n").filter(|method| method.contains("() {") || method.contains("main(")).collect()
    }

    #[test]
    fn test_java_a_document_too_large_for_one_method_has_a_method_for_each_section() {
        let xml = large_document(3, 1, 250);
        let out = java(&xml);
        assert!(out.contains("        var doc = L.document(new DocumentAttr().size(PageSize.A4), List.of(\n            section1(),\n            section2(),\n            section3()\n        ));"), "{out}");
        for n in 1..=3 {
            assert!(out.contains(&format!("\n    static SectionNode section{n}() {{\n        return L.section(NoAttr, List.of(\n            L.layout(NoAttr, List.of(\n")), "section {n}: {out}");
        }
        assert_eq!(java_methods(&out).len(), 4, "main and a method for each section");
        // The same calls as in one expression, which a fragment always is.
        let whole = codegen_fragment(&xml, &CodegenOptions { target: "java".into(), indent: 4 }).unwrap();
        assert_eq!(out.matches("L.text(").count(), 750);
        assert_eq!(whole.matches("L.text(").count(), 750);
        assert!(!whole.contains("section1()"), "a fragment has no class to hold a method");
    }

    #[test]
    fn test_java_a_section_too_large_for_one_method_has_its_largest_parts_moved_out() {
        let out = java(&large_document(1, 4, 250));
        assert!(out.contains("\n    static ContainerNode column1() {\n        return L.column(NoAttr, List.of(\n"), "{out}");
        for method in java_methods(&out) {
            assert!(method.len() <= JAVA_METHOD_SOURCE, "a method of {} bytes", method.len());
        }
        assert_eq!(out.matches("L.text(").count(), 1000);
    }

    #[test]
    fn test_java_a_method_keeps_the_todo_comment_of_its_element_above_its_code() {
        let xml = large_document(1, 4, 250).replacen("<column>", r#"<column data-if="show">"#, 1);
        let out = java(&xml);
        assert!(out.contains("    static ContainerNode column1() {\n        // TODO (Lpdf) data-if: show\n        return L.column(NoAttr, List.of("), "{out}");
    }

    #[test]
    fn test_java_a_document_that_fits_in_one_method_is_one_expression() {
        let out = java(&large_document(3, 1, 150));
        assert!(!out.contains("section1()") && out.matches("static").count() == 2, "{out}");
    }

    /// A document whose layout holds `content`.
    fn document_of(content: &str) -> String {
        format!(r#"<lpdf version="1"><document><section><layout>{content}</layout></section></document></lpdf>"#)
    }

    #[test]
    fn test_java_takes_a_text_as_long_as_a_java_string_holds() {
        let text = "a".repeat(JAVA_STRING_BYTES);
        let out = java(&document_of(&format!("<text>{text}</text>")));
        assert!(out.contains(&format!("List.of(\"{text}\")")));
    }

    #[test]
    fn test_java_refuses_a_text_longer_than_a_java_string_holds() {
        let xml = document_of(&format!("<text>{}</text>", "a".repeat(JAVA_STRING_BYTES + 1)));
        let error = codegen(&xml, &CodegenOptions { target: "java".into(), indent: 4 }).unwrap_err();
        assert_eq!(error, "<text> at line 1, col 46: its text is 65535 bytes, more than the 65534 a string holds in Java code");
        for target in ["js", "dotnet", "php", "python"] {
            assert!(codegen(&xml, &CodegenOptions { target: target.into(), indent: 4 }).is_ok(), "{target}");
        }
    }

    #[test]
    fn test_java_refuses_an_attribute_value_longer_than_a_java_string_holds() {
        let d = format!("M 0 0 {}Z", "L 10 10 ".repeat(9000));
        let xml = format!(r#"<lpdf version="1"><document><section><layer><path d="{d}"/></layer></section></document></lpdf>"#);
        let error = codegen(&xml, &CodegenOptions { target: "java".into(), indent: 4 }).unwrap_err();
        assert_eq!(error, "<path> at line 1, col 45: its d attribute is 72007 bytes, more than the 65534 a string holds in Java code");
    }

    #[test]
    fn test_java_counts_a_string_in_the_bytes_a_class_file_stores() {
        assert_eq!(java_string_bytes("aé中"), 1 + 2 + 3);
        assert_eq!(java_string_bytes("\0"), 2);
        assert_eq!(java_string_bytes("😀"), 6);
        // 21,845 characters of three bytes each are 65,535 bytes.
        let xml = document_of(&format!("<text>{}</text>", "中".repeat(21_845)));
        let error = codegen(&xml, &CodegenOptions { target: "java".into(), indent: 4 }).unwrap_err();
        assert!(error.ends_with("its text is 65535 bytes, more than the 65534 a string holds in Java code"), "{error}");
    }

    #[test]
    fn test_java_fragment_refuses_a_text_longer_than_a_java_string_holds() {
        let xml = format!("<text>{}</text>", "a".repeat(JAVA_STRING_BYTES + 1));
        let error = codegen_fragment(&xml, &CodegenOptions { target: "java".into(), indent: 4 }).unwrap_err();
        assert!(error.ends_with("its text is 65535 bytes, more than the 65534 a string holds in Java code"), "{error}");
    }

    // ── codegen_fragment ─────────────────────────────────────────────────────

    #[test]
    fn test_fragment_js_single_node() {
        let xml = r#"<text font-size="12pt">Hello</text>"#;
        let opts = CodegenOptions { target: "js".into(), indent: 4 };
        let out  = codegen_fragment(xml, &opts).unwrap();
        assert_eq!(out.trim(), "L.text({ fontSize: '12pt' }, ['Hello'])");
        // No boilerplate
        assert!(!out.contains("import"));
        assert!(!out.contains("engine"));
    }

    #[test]
    fn a_no_break_space_stays_in_the_words_it_joins() {
        // The engine keeps it where white space collapses, so the code holds it as the XML does.
        let xml = "<text>  Weight: 10&#160;kg,\n 1&#8239;234 <span bold=\"true\">&#160;net</span></text>";
        let opts = CodegenOptions { target: "js".into(), indent: 4 };
        let out = codegen_fragment(xml, &opts).unwrap();
        assert!(out.contains("'Weight: 10\u{A0}kg, 1\u{202F}234 '") && out.contains("['\u{A0}net']"), "{out}");
    }

    #[test]
    fn test_fragment_js_multiple_nodes() {
        let xml = r#"<text>A</text><text>B</text>"#;
        let opts = CodegenOptions { target: "js".into(), indent: 4 };
        let out  = codegen_fragment(xml, &opts).unwrap();
        assert!(out.contains("L.text(NoAttr, ['A'])"));
        assert!(out.contains("L.text(NoAttr, ['B'])"));
    }

    #[test]
    fn test_fragment_dotnet_single_node() {
        let xml = r#"<text font-size="12pt">Hello</text>"#;
        let opts = CodegenOptions { target: "dotnet".into(), indent: 4 };
        let out  = codegen_fragment(xml, &opts).unwrap();
        assert_eq!(out.trim(), r#"L.Text(new() { FontSize = "12pt" }, ["Hello"])"#);
        assert!(!out.contains("using Lpdf"));
    }

    #[test]
    fn test_fragment_php_single_node() {
        let xml = r#"<text font-size="12pt">Hello</text>"#;
        let opts = CodegenOptions { target: "php".into(), indent: 4 };
        let out  = codegen_fragment(xml, &opts).unwrap();
        assert_eq!(out.trim(), "L::text(new TextAttr(fontSize: '12pt'), ['Hello'])");
        assert!(!out.contains("<?php"));
    }

    #[test]
    fn test_fragment_python_single_node() {
        let xml = r#"<text font-size="12pt">Hello</text>"#;
        let opts = CodegenOptions { target: "python".into(), indent: 4 };
        let out  = codegen_fragment(xml, &opts).unwrap();
        assert_eq!(out.trim(), "L.text(TextAttr(font_size='12pt'), ['Hello'])");
        assert!(!out.contains("import"));
    }

    #[test]
    fn test_fragment_java_single_node() {
        let xml = r#"<text font-size="12pt">Hello</text>"#;
        let opts = CodegenOptions { target: "java".into(), indent: 4 };
        let out  = codegen_fragment(xml, &opts).unwrap();
        assert_eq!(out.trim(), r#"L.text(new TextAttr().fontSize("12pt"), List.of("Hello"))"#);
        assert!(!out.contains("import") && !out.contains("class"), "{out}");
    }

    #[test]
    fn test_fragment_nested() {
        let xml = r#"<column><text>A</text><text>B</text></column>"#;
        let opts = CodegenOptions { target: "js".into(), indent: 4 };
        let out  = codegen_fragment(xml, &opts).unwrap();
        assert!(out.contains("L.column("));
        assert!(out.contains("L.text(NoAttr, ['A'])"));
        assert!(out.contains("L.text(NoAttr, ['B'])"));
    }

    #[test]
    fn test_fragment_empty_errors() {
        let opts = CodegenOptions { target: "js".into(), indent: 4 };
        assert!(codegen_fragment("", &opts).is_err());
        assert!(codegen_fragment("   ", &opts).is_err());
    }

    #[test]
    fn test_fragment_invalid_xml_errors() {
        let opts = CodegenOptions { target: "js".into(), indent: 4 };
        assert!(codegen_fragment("<text>unclosed", &opts).is_err());
    }

    #[test]
    fn test_fragment_unknown_target_errors() {
        let xml = r#"<text>Hello</text>"#;
        let opts = CodegenOptions { target: "ruby".into(), indent: 4 };
        assert!(codegen_fragment(xml, &opts).is_err());
    }

    #[test]
    fn test_bookmark_and_toc_section_in_every_language() {
        let xml = r#"<lpdf version="1"><document>
            <section type="toc"><bookmark label="Contents"/><layout><text>Contents</text></layout></section>
            <section><layout><bookmark label="Methods" level="2"/><text>Methods</text></layout></section>
        </document></lpdf>"#;
        for (target, bookmark, section) in [
            ("js", "L.bookmark({ label: 'Methods', level: 2 })", "L.section({ type: SectionType.Toc }"),
            ("php", "L::bookmark(new BookmarkAttr(label: 'Methods', level: 2))", "L::section(new SectionAttr(type: SectionType::Toc)"),
            ("python", "L.bookmark(BookmarkAttr(label='Methods', level=2))", "L.section(SectionAttr(type=SectionType.TOC)"),
            ("dotnet", "L.Bookmark(new() { Label = \"Methods\", Level = 2 })", "L.Section(new() { Type = SectionType.Toc }"),
            ("java", "L.bookmark(new BookmarkAttr().label(\"Methods\").level(2))", "L.section(new SectionAttr().type(SectionType.TOC)"),
        ] {
            let out = codegen(xml, &CodegenOptions { target: target.into(), indent: 4 }).unwrap();
            assert!(out.contains(bookmark), "{target}: {out}");
            assert!(out.contains(section), "{target}: {out}");
        }
    }
    /// A section whose content is a markdown with a rule that is named like an element of the layout.
    const MARKDOWN: &str = r#"<lpdf version="1"><document><section>
        <markdown margin="54pt">
            <markdown-styles src="styles.xml"><h1 color="muted"/><code font="Courier"/></markdown-styles>
            <markdown-content><![CDATA[
                # Title

                Some `code` and a <b> sign.
            ]]></markdown-content>
        </markdown>
    </section></document></lpdf>"#;

    #[test]
    fn test_a_markdown_is_l_markdown_and_its_parts_are_lmarkdown_in_every_language() {
        let text = r#"'# Title\n\nSome `code` and a <b> sign.'"#;
        let js = codegen(MARKDOWN, &CodegenOptions { target: "js".into(), indent: 4 }).unwrap();
        assert!(js.contains("import { L, LMarkdown, NoAttr } from '@lpdfio/lpdf'"), "{js}");
        assert!(js.contains("L.markdown({ margin: '54pt' }, ["), "{js}");
        assert!(js.contains("LMarkdown.styles({ src: 'styles.xml' }, ["), "{js}");
        assert!(js.contains("LMarkdown.h1({ color: 'muted' }),") && js.contains("LMarkdown.code({ font: 'Courier' }),"), "{js}");
        assert!(js.contains(&format!("LMarkdown.content(NoAttr, [{text}])")), "{js}");

        let python = codegen(MARKDOWN, &CodegenOptions { target: "python".into(), indent: 4 }).unwrap();
        assert!(python.contains("from lpdf import L, LMarkdown, NoAttr, MarkdownAttr, MarkdownCodeAttr, MarkdownH1Attr, MarkdownStylesAttr"), "{python}");
        assert!(python.contains("L.markdown(MarkdownAttr(margin='54pt'), [") && python.contains("LMarkdown.h1(MarkdownH1Attr(color='muted'))"), "{python}");

        let php = codegen(MARKDOWN, &CodegenOptions { target: "php".into(), indent: 4 }).unwrap();
        assert!(php.contains("use Lpdf\\LMarkdown;") && php.contains("use Lpdf\\Markdown\\MarkdownCodeAttr;"), "{php}");
        assert!(php.contains("L::markdown(new MarkdownAttr(margin: '54pt'), [") && php.contains("LMarkdown::code(new MarkdownCodeAttr(font: 'Courier'))"), "{php}");

        let dotnet = codegen(MARKDOWN, &CodegenOptions { target: "dotnet".into(), indent: 4 }).unwrap();
        assert!(dotnet.contains("L.Markdown(new() { Margin = \"54pt\" }, [") && dotnet.contains("LMarkdown.Styles(new() { Src = \"styles.xml\" }, ["), "{dotnet}");
        assert!(dotnet.contains("LMarkdown.H1(new() { Color = \"muted\" })") && dotnet.contains("LMarkdown.Content(NoAttr, ["), "{dotnet}");

        let java = codegen(MARKDOWN, &CodegenOptions { target: "java".into(), indent: 4 }).unwrap();
        assert!(java.contains("L.markdown(new MarkdownAttr().margin(\"54pt\"), List.of(") && java.contains("LMarkdown.styles(new MarkdownStylesAttr().src(\"styles.xml\"), List.of("), "{java}");
        assert!(java.contains("LMarkdown.h1(new MarkdownH1Attr().color(\"muted\"))") && java.contains("LMarkdown.code(new MarkdownCodeAttr().font(\"Courier\"))"), "{java}");
        assert!(java.contains(r##"LMarkdown.content(NoAttr, List.of("# Title\n\nSome `code` and a <b> sign."))"##), "{java}");
    }

    #[test]
    fn test_a_document_without_a_markdown_imports_no_lmarkdown() {
        let xml = r#"<lpdf version="1"><document><section><layout><text>Hi</text></layout></section></document></lpdf>"#;
        for target in ["js", "php", "python"] {
            let out = codegen(xml, &CodegenOptions { target: target.into(), indent: 4 }).unwrap();
            assert!(!out.contains("LMarkdown"), "{target}: {out}");
        }
    }
}
