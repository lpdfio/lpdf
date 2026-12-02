//! Markdown as the content of a section.
//!
//! A `<markdown>` is read into one `NodeKind::Markdown` node that holds a `MarkdownSpec`: the rules that say how
//! each part looks, the text, and what is needed to read it. `expand` turns the node into the nodes of the layout
//! once the text is known: in `parse` for a text written inline, in `data::apply` for one that comes from the data.
//!
//! The expansion writes the Markdown as Lpdf XML, one element per block, with the attributes of the rules, and reads
//! that XML with the parser every document goes through. A rule so takes the attributes of the element it becomes,
//! and tokens, fonts and errors work as they do anywhere else.

use std::collections::{BTreeMap, HashMap};
use std::ops::Range;

use pulldown_cmark::{Event, HeadingLevel, MetadataBlockKind, Options, Parser, Tag, TagEnd};
use serde_json::Value;

use crate::nesting::MAX_DEPTH;
use crate::parse::{
    elems, layout_margin, node_loc, parse_node, resolve_font_alias, resolve_parsed_node, Attrs, JsonAttrs, LayoutChild,
    Node, NodeKind, PendingBookmarks, Section, SectionChild, TextDefaults,
};
use crate::tokens::{collapse_spaces, is_breaking_space, words_of, FontDef, Tokens};

/// The default rules: what a `<markdown>` with no styles looks like.
const DEFAULT_STYLES: &str = include_str!("../assets/markdown-styles.xml");

/// A look a `.md` file can start from: a file of styles with the words that offer it.
#[allow(dead_code)] // the WASI binary does not hand it out
pub struct StylePreset {
    /// What the preset is called in a file name and in a call.
    pub name:        &'static str,
    /// What a menu shows for it.
    pub label:       &'static str,
    pub description: &'static str,
    /// The file of styles: the default rules with the ones the look changes, to copy and edit.
    pub styles:      &'static str,
}

#[allow(dead_code)] // the WASI binary does not hand it out
const STYLE_PRESETS: [StylePreset; 3] = [
    StylePreset {
        name:        "sans",
        label:       "Sans",
        description: "Sans-serif text with black headings: the look a Markdown has with no styles",
        styles:      DEFAULT_STYLES,
    },
    StylePreset {
        name:        "serif",
        label:       "Serif",
        description: "Times for the text and the headings, in black, with a quote in italic",
        styles:      include_str!("../assets/markdown-presets/serif.xml"),
    },
    StylePreset {
        name:        "typewriter",
        label:       "Typewriter",
        description: "Courier for everything, in black, with code on a light background",
        styles:      include_str!("../assets/markdown-presets/typewriter.xml"),
    },
];

/// The default template that wraps a `.md` file for the command line and the extension.
#[allow(dead_code)] // the WASI binary does not hand it out
const DEFAULT_TEMPLATE: &str = include_str!("../assets/markdown-template.xml");

/// The rules a `<markdown-styles>` may hold, each with the attributes it may set.
const RULES: &[(&str, &[&str])] = &[
    ("h1", TEXT_RULE), ("h2", TEXT_RULE), ("h3", TEXT_RULE), ("h4", TEXT_RULE), ("h5", TEXT_RULE), ("h6", TEXT_RULE),
    ("p", TEXT_RULE),
    ("code", &["font", "font-size", "color", "line-height", "padding", "background", "border", "radius", "tab-size"]),
    ("quote", &[
        "font", "font-size", "bold", "color", "align", "line-height", "padding", "background", "border", "radius",
        "bar-color", "bar-width",
    ]),
    ("li", &["font", "font-size", "color", "gap", "padding", "background", "border", "indent", "bullet"]),
    ("hr", &["color", "thickness"]),
    ("a", &["font", "color", "bold", "underline"]),
    ("strong", &["font", "color", "bold"]),
    ("em", &["font", "color"]),
    ("del", &["font", "color", "strike"]),
    ("table", &["border", "stripe", "head-border", "row-border", "gap", "padding", "background"]),
    ("th", CELL_RULE), ("td", CELL_RULE),
];

const TEXT_RULE: &[&str] = &[
    "font", "font-size", "bold", "color", "align", "line-height", "padding", "background", "border", "radius",
];
const CELL_RULE: &[&str] = &["font", "font-size", "bold", "color", "align", "padding", "background", "border"];

/// The attributes of a rule that belong to the text inside a block, not to the box around it.
const TEXT_ATTRS: [&str; 6] = ["font", "font-size", "bold", "color", "align", "line-height"];

/// The attributes of a rule that belong to the box around a block of text.
const BOX_ATTRS: [&str; 4] = ["padding", "background", "border", "radius"];

/// The space between blocks when `gap` says nothing.
const DEFAULT_GAP: &str = "l";

/// How many levels of headings are bookmarks when `bookmarks` says nothing.
const DEFAULT_BOOKMARK_LEVELS: u8 = 6;

// ── Rules ─────────────────────────────────────────────────────────────────────

/// What a rule sets: attribute names and values, in name order.
type Rule = BTreeMap<String, String>;

/// The rules of a `<markdown>`: the default rules, over which a file and the inline rules are laid, attribute by
/// attribute, so that a style that is not set stays what it was.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Rules(BTreeMap<String, Rule>);

impl Rules {
    /// The rules every `<markdown>` starts from.
    fn defaults() -> Result<Rules, String> {
        let doc = roxmltree::Document::parse(DEFAULT_STYLES).map_err(|e| format!("default markdown styles: {e}"))?;
        Rules::from_elem(&doc.root_element())
    }

    /// The rules written in a `<markdown-styles>`.
    fn from_elem(styles: &roxmltree::Node) -> Result<Rules, String> {
        let mut rules = Rules::default();
        for rule in elems(styles) {
            let attrs: Vec<(String, String)> =
                rule.attributes().map(|a| (a.name().to_string(), a.value().to_string())).collect();
            rules.set(rule.tag_name().name(), attrs).map_err(|e| format!("<{}>{}: {e}", rule.tag_name().name(), node_loc(&rule)))?;
        }
        Ok(rules)
    }

    /// The rules written in a `markdown-styles` node of a kit tree.
    fn from_tree(styles: &Value) -> Result<Rules, String> {
        let mut rules = Rules::default();
        for rule in styles.get("nodes").and_then(Value::as_array).into_iter().flatten() {
            let name = rule.get("type").and_then(Value::as_str).unwrap_or("?");
            let attrs: Vec<(String, String)> = rule
                .get("attrs")
                .and_then(Value::as_object)
                .into_iter()
                .flatten()
                .map(|(key, value)| (key.clone(), value.as_str().map(str::to_string).unwrap_or_else(|| value.to_string())))
                .collect();
            rules.set(name, attrs).map_err(|e| format!("markdown-styles: {name}: {e}"))?;
        }
        Ok(rules)
    }

    /// Set the attributes of the rule `name`, which must be one a `<markdown-styles>` may hold.
    fn set(&mut self, name: &str, attrs: Vec<(String, String)>) -> Result<(), String> {
        let allowed = RULES
            .iter()
            .find(|(rule, _)| *rule == name)
            .map(|(_, allowed)| *allowed)
            .ok_or_else(|| {
                let names: Vec<&str> = RULES.iter().map(|(rule, _)| *rule).collect();
                format!("unknown rule — expected {}", names.join(", "))
            })?;
        let rule = self.0.entry(name.to_string()).or_default();
        for (key, value) in attrs {
            if !allowed.contains(&key.as_str()) {
                return Err(format!("unknown attribute '{key}' — expected {}", allowed.join(", ")));
            }
            rule.insert(key, value);
        }
        Ok(())
    }

    /// Lay `over` on these rules: its attributes replace the ones with the same name.
    fn lay(&mut self, over: Rules) {
        for (name, rule) in over.0 {
            self.0.entry(name).or_default().extend(rule);
        }
    }

    fn rule(&self, name: &str) -> Rule {
        self.0.get(name).cloned().unwrap_or_default()
    }

}

// ── The spec a `<markdown>` leaves in the tree ────────────────────────────────

/// What the expansion needs, kept in the node until the text is known.
#[derive(Debug, Clone, PartialEq)]
pub struct MarkdownSpec {
    rules:       Rules,
    /// The Markdown written inline, with its common indent removed. With `data_path`, what a document with no data
    /// shows.
    text:        String,
    /// Where in the data the Markdown is.
    data_path:   Option<String>,
    /// How many levels of headings are bookmarks.
    bookmarks:   u8,
    /// The space between blocks, as written: a token or a length.
    gap:         String,
    tokens:      Tokens,
    fonts:       HashMap<String, FontDef>,
    /// The images the document declares: asset name to registry key.
    images:      HashMap<String, String>,
    /// The `src` of each image the document declares, to its asset name.
    image_srcs:  HashMap<String, String>,
    defaults:    TextDefaults,
}

/// What the reading of a document keeps for its `<markdown>` elements.
#[derive(Debug, Clone, Default)]
pub(crate) struct Assets {
    /// The `src` of each image the document declares, to its asset name.
    pub image_srcs:   HashMap<String, String>,
    /// The text of the files that a `<markdown-styles src>` names, loaded by whoever calls the engine.
    pub styles_files: HashMap<String, String>,
}

/// What a section hands to the reading of its `<markdown>`.
pub(crate) struct SectionContext<'a> {
    pub tokens:      &'a Tokens,
    pub fonts:       &'a HashMap<String, FontDef>,
    pub images:      &'a HashMap<String, String>,
    pub image_srcs:  &'a HashMap<String, String>,
    pub defaults:    &'a TextDefaults,
    /// The text of the files that a `<markdown-styles src>` names, loaded by whoever calls the engine.
    pub styles_files: &'a HashMap<String, String>,
}

/// What a `<markdown>` says, read from XML or from a kit tree.
struct Declaration {
    styles:    Option<(Option<String>, Rules)>,
    data_path: Option<String>,
    text:      String,
}

/// Read a `<markdown>` of an XML document into the child of the section that holds it.
pub(crate) fn parse_elem(elem: &roxmltree::Node, cx: &SectionContext) -> Result<SectionChild, String> {
    let at = |e: String| format!("<markdown>{}: {e}", node_loc(elem));
    let mut declaration = Declaration { styles: None, data_path: None, text: String::new() };
    let mut seen_content = false;
    for child in elems(elem) {
        match child.tag_name().name() {
            "markdown-styles" => {
                if declaration.styles.is_some() {
                    return Err(at("a <markdown> has one <markdown-styles>".into()));
                }
                let rules = Rules::from_elem(&child)?;
                declaration.styles = Some((child.attribute("src").map(str::to_string), rules));
            }
            "markdown-content" => {
                if seen_content {
                    return Err(at("a <markdown> has one <markdown-content>".into()));
                }
                seen_content = true;
                declaration.data_path = child.attribute("data-value").map(str::to_string);
                declaration.text = dedent(&child.children().filter(|n| n.is_text()).filter_map(|n| n.text()).collect::<String>());
            }
            other => return Err(at(format!(
                "unexpected child <{other}> — expected <markdown-styles> or <markdown-content>"
            ))),
        }
    }
    if !seen_content {
        return Err(at("needs a <markdown-content>".into()));
    }
    build(elem, declaration, cx).map_err(|e| if e.starts_with('<') { e } else { at(e) })
}

/// Read a `markdown` node of a kit tree into the child of the section that holds it.
pub(crate) fn parse_tree(json: &Value, cx: &SectionContext) -> Result<SectionChild, String> {
    let mut declaration = Declaration { styles: None, data_path: None, text: String::new() };
    let mut seen_content = false;
    for child in json.get("nodes").and_then(Value::as_array).into_iter().flatten() {
        match child.get("type").and_then(Value::as_str) {
            Some("markdown-styles") => {
                if declaration.styles.is_some() {
                    return Err("markdown: a markdown has one markdown-styles".into());
                }
                declaration.styles = Some((
                    crate::parse::jattr(child, "src").map(str::to_string),
                    Rules::from_tree(child)?,
                ));
            }
            Some("markdown-content") => {
                if seen_content {
                    return Err("markdown: a markdown has one markdown-content".into());
                }
                seen_content = true;
                declaration.data_path = crate::parse::jattr(child, "data-value").map(str::to_string);
                let text: String = child
                    .get("nodes")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .collect();
                declaration.text = dedent(&text);
            }
            other => return Err(format!(
                "markdown: child 'type' must be 'markdown-styles' or 'markdown-content', got {other:?}"
            )),
        }
    }
    if !seen_content {
        return Err("markdown: needs a markdown-content".into());
    }
    build(&JsonAttrs(json), declaration, cx).map_err(|e| format!("markdown: {e}"))
}

/// The child of the section for what a `<markdown>` declared and the attributes it carries.
fn build(a: &impl Attrs, declaration: Declaration, cx: &SectionContext) -> Result<SectionChild, String> {
    let margin = layout_margin(a, cx.tokens)?;
    let gap_text = a.get("gap").unwrap_or(DEFAULT_GAP);
    let gap = cx.tokens.resolve_space(gap_text)?;
    let bookmarks = match a.get("bookmarks") {
        None    => DEFAULT_BOOKMARK_LEVELS,
        Some(v) => v.parse::<u8>().ok().filter(|n| *n <= 6).ok_or_else(|| format!("invalid bookmarks '{v}': expected 0 to 6"))?,
    };
    let defaults = cx.defaults.overridden_by(cx.tokens, a.get("font"), a.get("font-size"), a.get("color"))?;

    let mut rules = Rules::defaults()?;
    let mut written: Vec<String> = Vec::new();
    if let Some((src, inline)) = declaration.styles {
        if let Some(src) = src {
            let file = cx.styles_files.get(&src).ok_or_else(|| format!(
                "<markdown-styles src=\"{src}\"> is read by whoever renders the document, as the src of a font or an image \
                 is, and this one did not load it"
            ))?;
            let doc = roxmltree::Document::parse(file).map_err(|e| format!("markdown-styles file '{src}': {e}"))?;
            if doc.root_element().tag_name().name() != "markdown-styles" {
                return Err(format!("markdown-styles file '{src}': the root element must be <markdown-styles>"));
            }
            crate::attr_types::check_xml(doc.root_element()).map_err(|e| format!("markdown-styles file '{src}': {e}"))?;
            let file_rules = Rules::from_elem(&doc.root_element()).map_err(|e| format!("markdown-styles file '{src}': {e}"))?;
            written.extend(file_rules.0.keys().cloned());
            rules.lay(file_rules);
        }
        written.extend(inline.0.keys().cloned());
        rules.lay(inline);
    }

    let spec = MarkdownSpec {
        rules,
        text: declaration.text,
        data_path: declaration.data_path,
        bookmarks,
        gap: gap_text.to_string(),
        tokens: cx.tokens.clone(),
        fonts: cx.fonts.clone(),
        images: cx.images.clone(),
        image_srcs: cx.image_srcs.clone(),
        defaults,
    };
    // A rule that was written, in the document or in a file, is tried now: a value that does not read is told with
    // the name of its rule, not when the first block that uses it comes up.
    for name in &written {
        let sample = RULE_SAMPLES.iter().find(|(rule, _)| rule == name).map_or("x", |(_, sample)| *sample);
        expand(&spec, sample).map_err(|e| {
            format!("the {name} rule: {}", e.strip_prefix("markdown line 1: ").unwrap_or(&e))
        })?;
    }

    let mut node = Node::layout_default();
    node.kind = NodeKind::Markdown;
    node.debug = a.get("debug") == Some("true");
    node.detail = Some(Box::new(crate::parse::Detail::Markdown(Box::new(spec))));
    Ok(SectionChild::Layout { margin, gap, children: vec![LayoutChild::Content(node)] })
}

/// A Markdown that uses a rule, to try the rule with.
const RULE_SAMPLES: [(&str, &str); 18] = [
    ("h1", "# x"), ("h2", "## x"), ("h3", "### x"), ("h4", "#### x"), ("h5", "##### x"), ("h6", "###### x"),
    ("p", "x"), ("code", "`x`\n\n```\nx\n```"), ("quote", "> x"), ("li", "- x\n\n1. x"), ("hr", "x\n\n---"), ("a", "[x](#x)"),
    ("strong", "**x**"), ("em", "*x*"), ("del", "~~x~~"), ("table", "| x |\n|---|\n| x |"),
    ("th", "| x |\n|---|\n| x |"), ("td", "| x |\n|---|\n| x |"),
];

/// Remove the indent that all the lines of `text` share, so that indenting the XML does not make a code block of it.
/// A line with only white space does not count, and is left empty.
pub(crate) fn dedent(text: &str) -> String {
    let indent = text
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.len() - line.trim_start_matches([' ', '\t']).len())
        .min()
        .unwrap_or(0);
    let mut out = String::with_capacity(text.len());
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 { out.push('\n'); }
        if !line.trim().is_empty() { out.push_str(line.get(indent..).unwrap_or(line)); }
    }
    out
}

// ── When the text is known ────────────────────────────────────────────────────

/// How far `expand_pending` goes.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Pass {
    /// The document has just been read: expand the Markdown written inline, and check the text that stands in for
    /// the data of the rest.
    Read,
    /// The data is in: expand the Markdown that comes from it.
    Data,
    /// Whatever is left, with the text it stands in with.
    Rest,
}

/// Expand the `<markdown>` nodes of `sections` that this pass reaches, and settle the ids of the bookmarks they
/// bring.
pub(crate) fn expand_pending(
    sections: &mut [Section], data: Option<(&Value, &crate::data::Prefixed)>, pass: Pass,
) -> Result<(), String> {
    let mut expanded = false;
    for section in sections.iter_mut() {
        for child in &mut section.children {
            let SectionChild::Layout { children, .. } = child else { continue };
            let mut index = 0;
            while index < children.len() {
                let LayoutChild::Content(node) = &children[index] else { index += 1; continue };
                let Some(spec) = markdown_spec(node) else { index += 1; continue };
                let debug = node.debug;
                let text = match (&spec.data_path, pass) {
                    (None, _) => spec.text.clone(),
                    (Some(_), Pass::Read) => {
                        // Nothing to expand yet, but the text that stands in for the data has to read.
                        expand(spec, &spec.text)?;
                        index += 1;
                        continue;
                    }
                    (Some(path), Pass::Data) => match data {
                        Some((root, prefixed)) => crate::data::text_at(path, root, prefixed)?.unwrap_or_else(|| spec.text.clone()),
                        None       => spec.text.clone(),
                    },
                    (Some(_), Pass::Rest) => spec.text.clone(),
                };
                // The text that stands in was read when the document was; if it fails now, the node is dropped.
                let mut nodes = if pass == Pass::Rest { expand(spec, &text).unwrap_or_default() } else { expand(spec, &text)? };
                if debug { nodes.iter_mut().for_each(outline); }
                let count = nodes.len();
                children.splice(index..=index, nodes.into_iter().map(LayoutChild::Content));
                index += count;
                expanded = true;
            }
        }
    }
    if expanded {
        crate::parse::assign_bookmark_ids(sections)?;
    }
    Ok(())
}

/// Outline `node` and every box in it, as `debug` on the `<markdown>` asks.
fn outline(node: &mut Node) {
    node.debug = true;
    node.children.iter_mut().for_each(outline);
}

fn markdown_spec(node: &Node) -> Option<&MarkdownSpec> {
    match node.detail.as_deref() {
        Some(crate::parse::Detail::Markdown(spec)) if node.kind == NodeKind::Markdown => Some(spec),
        _ => None,
    }
}

/// The path in the data of the Markdown of a `<markdown>` not yet expanded, from its `<markdown-content data-value>`.
pub(crate) fn data_path_of(node: &Node) -> Option<&str> {
    markdown_spec(node).and_then(|spec| spec.data_path.as_deref())
}

/// The template that wraps a `.md` file when no other is given.
#[allow(dead_code)] // the WASI binary does not hand it out
pub fn default_template() -> &'static str {
    DEFAULT_TEMPLATE
}

/// The rules that a `<markdown>` with no styles uses, as the file to start a style of one's own from.
#[allow(dead_code)] // the WASI binary does not hand it out
pub fn default_styles() -> &'static str {
    DEFAULT_STYLES
}

/// The looks a `.md` file can start from, besides the default one.
#[allow(dead_code)] // the WASI binary does not hand it out
pub fn style_presets() -> &'static [StylePreset] {
    &STYLE_PRESETS
}

// ── A `.md` file as a document ────────────────────────────────────────────────
//
// What the command line and the extension do with a `.md` file, which is the same in both, so it is here: its text
// and the fields of its front matter go to the template as data, its relative images are declared as assets of the
// template, and the host loads them.

/// The options the Markdown of a file is read with: those of `expand`, which finds the front matter.
fn file_options() -> Options {
    Options::ENABLE_TABLES
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_YAML_STYLE_METADATA_BLOCKS
}

/// The data a template gets for the `.md` file `markdown`: `{ "markdown": "…", "title": "…" }`, the text and then
/// each field of its front matter as a string. A field is a `key: value` line; one with no value on its line, a list
/// and a nested field are left out.
#[allow(dead_code)] // for the hosts of the engine, not the WASI binary
pub fn file_data(markdown: &str) -> String {
    let mut data = serde_json::Map::new();
    let mut in_front_matter = false;
    for event in Parser::new_ext(markdown, file_options()) {
        match event {
            Event::Start(Tag::MetadataBlock(MetadataBlockKind::YamlStyle)) => in_front_matter = true,
            Event::End(TagEnd::MetadataBlock(_)) => break,
            Event::Text(text) if in_front_matter => {
                for line in text.lines() {
                    if let Some((key, value)) = front_matter_field(line) {
                        data.insert(key.to_string(), Value::String(value));
                    }
                }
            }
            _ if !in_front_matter => break,
            _ => {}
        }
    }
    data.insert("markdown".to_string(), Value::String(markdown.to_string()));
    Value::Object(data).to_string()
}

/// A `key: value` line of front matter, with a value that is quoted or plain. `None` for a line that is not one.
#[allow(dead_code)] // what `file_data` reads
fn front_matter_field(line: &str) -> Option<(&str, String)> {
    if line.starts_with([' ', '\t', '#', '-']) { return None; }
    let (key, value) = line.split_once(':')?;
    let valid = key.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    let value = value.trim();
    if !valid || value.is_empty() { return None; }
    let unquoted = ['"', '\''].iter().find_map(|q| value.strip_prefix(*q).and_then(|v| v.strip_suffix(*q)));
    Some((key, unquoted.unwrap_or(value).to_string()))
}

/// The images of the `.md` file `markdown`, as they are written, in `![]()` or in an `<img>`: relative paths, in
/// order and once each. An image at a URL is left out, as the engine leaves it out.
#[allow(dead_code)] // for the hosts of the engine, not the WASI binary
pub fn file_images(markdown: &str) -> Vec<String> {
    let mut paths: Vec<String> = Vec::new();
    // The lines of an HTML block are read together, since a tag can run over them
    let mut block = String::new();
    for event in Parser::new_ext(markdown, file_options()) {
        let html = match event {
            Event::Start(Tag::Image { dest_url, .. }) => {
                add_file_image(&mut paths, &dest_url);
                continue;
            }
            Event::Html(html) => {
                block.push_str(&html);
                continue;
            }
            Event::End(TagEnd::HtmlBlock) => std::mem::take(&mut block),
            Event::InlineHtml(html) => html.to_string(),
            _ => continue,
        };
        for part in read_html(&html) {
            if let HtmlPart::Image { src, .. } = part { add_file_image(&mut paths, &src); }
        }
    }
    paths
}

fn add_file_image(paths: &mut Vec<String>, src: &str) {
    if !is_url(src) && !src.is_empty() && !paths.iter().any(|path| path == src) {
        paths.push(src.to_string());
    }
}

/// The asset name of the image at `src` of a `.md` file: the host loads the file under it.
#[allow(dead_code)] // for the hosts of the engine, not the WASI binary
pub fn file_image_name(index: usize) -> String {
    format!("markdown-image-{}", index + 1)
}

/// The template `template` with an `<image>` declared for each of `srcs`, named by `file_image_name`, so that an
/// image of the Markdown, which names its file, is an asset. One the template declares itself is not declared
/// twice.
#[allow(dead_code)] // for the hosts of the engine, not the WASI binary
pub fn declare_images(template: &str, srcs: &[String]) -> Result<String, String> {
    let doc = roxmltree::Document::parse(template).map_err(|e| format!("XML parse error: {e}"))?;
    let root = doc.root_element();
    let mut declared: Vec<&str> = Vec::new();
    for assets in root.children().filter(|n| n.has_tag_name("assets")) {
        declared.extend(assets.children().filter(|n| n.has_tag_name("image")).filter_map(|image| image.attribute("src")));
    }
    let mut images = String::new();
    for (index, src) in srcs.iter().enumerate() {
        if !declared.contains(&src.as_str()) {
            images.push_str(&format!("<image name=\"{}\" src=\"{}\"/>", file_image_name(index), escape_attr(src)));
        }
    }
    if images.is_empty() {
        return Ok(template.to_string());
    }
    let assets = root.children().find(|n| n.has_tag_name("assets"));
    let (at, written) = match assets {
        Some(assets) => {
            let range = assets.range();
            let text = &template[range.clone()];
            match text.strip_suffix("/>") {
                // `<assets/>` becomes `<assets>` with the images and its end tag
                Some(_) => {
                    let start_tag = text.trim_end_matches("/>").trim_end();
                    return Ok(format!("{}{start_tag}>{images}</assets>{}", &template[..range.start], &template[range.end..]));
                }
                None => (range.start + text.rfind("</").unwrap_or(text.len()), images),
            }
        }
        None => {
            let first = elems(&root).next().map_or(template.len(), |n| n.range().start);
            (first, format!("<assets>{images}</assets>"))
        }
    };
    Ok(format!("{}{written}{}", &template[..at], &template[at..]))
}

// ── Expansion ─────────────────────────────────────────────────────────────────

/// The level of a `<markdown>` in a document, a child of `<section>` as a `<layout>` is: `<lpdf>`, `<document>`,
/// `<section>`, itself. The elements of its blocks stand in it, one level deeper (`nesting::MAX_DEPTH`).
const MARKDOWN_LEVEL: usize = 4;

/// The levels a quote adds to what stands in it: the table, the row and the cell it is written as (`quote`).
const QUOTE_LEVELS: usize = 3;

/// The levels a list item adds to what stands in it: the list and the item it is written as (`list`).
const ITEM_LEVELS: usize = 2;

/// The most quotes that nest in one another around a text: the levels of a document that the `<markdown>` and the text
/// leave, in quotes.
const NESTED_QUOTES: usize = (MAX_DEPTH - MARKDOWN_LEVEL - 1) / QUOTE_LEVELS;

/// The most list items that nest in one another around a text, counted the same way.
const NESTED_ITEMS: usize = (MAX_DEPTH - MARKDOWN_LEVEL - 1) / ITEM_LEVELS;

/// The most emphasis, strong text, strikethrough and links that nest in one another. They are written as flat spans,
/// so they add no levels to the document, but the reader goes one call deeper for each, and a deep enough nesting runs
/// it out of stack. A text nests a few.
const MAX_NESTED_STYLES: usize = MAX_DEPTH;

/// The error of `what`, a quote, a list item or a block, which the Markdown nests past the limit. It says what a
/// Markdown may hold in the terms of the Markdown, since the elements it is written as are not ones the author sees.
fn too_deep(what: &str) -> String {
    format!(
        "{what} is nested too deep: a Markdown nests {NESTED_QUOTES} quotes or {NESTED_ITEMS} list items in one \
        another at most, and fewer of each in a mix, since a document nests {MAX_DEPTH} levels at most and a quote \
        counts {QUOTE_LEVELS} of them and a list item {ITEM_LEVELS}"
    )
}

/// The error of emphasis, strong text, strikethrough and links that the Markdown nests past the limit.
fn too_deep_styles() -> String {
    format!(
        "emphasis, strong text, strikethrough and links are nested too deep: a Markdown nests {MAX_NESTED_STYLES} of \
        them in one another at most"
    )
}

/// The nodes of the layout for `markdown`, styled by the rules of `spec`.
pub(crate) fn expand(spec: &MarkdownSpec, markdown: &str) -> Result<Vec<Node>, String> {
    let blocks = Writer::new(spec, markdown).blocks()?;
    let mut nodes = Vec::new();
    for block in blocks {
        let xml = format!("<md>{}</md>", block.xml);
        let doc = roxmltree::Document::parse(&xml).map_err(|e| format!("markdown line {}: {e}", block.line))?;
        // The quotes and lists were counted as they were read, which stops a Markdown that nests far too deep before
        // it is written. What stands in the deepest of them, a text with its spans or a table, is counted here. The
        // `<md>` stands for the `<markdown>`.
        if crate::nesting::first_past(&doc, MAX_DEPTH + 1 - MARKDOWN_LEVEL).is_some() {
            return Err(format!("markdown line {}: {}", block.line, too_deep("this block")));
        }
        let mut pending = PendingBookmarks::default();
        for child in elems(&doc.root_element()) {
            if child.tag_name().name() == "bookmark" {
                pending.push(crate::parse::xml_bookmark(&child).map_err(|e| at_line(block.line, &e))?);
                continue;
            }
            let mut parsed = parse_node(&child, &spec.tokens, &spec.images).map_err(|e| at_line(block.line, &e))?;
            pending.attach(&mut parsed);
            let mut node = resolve_parsed_node(parsed, &spec.defaults, &spec.fonts);
            flow_runs(&mut node);
            nodes.push(node);
        }
        pending.finish("markdown").map_err(|e| at_line(block.line, &e))?;
    }
    Ok(nodes)
}

/// The texts of a markdown break a word, or a link, wider than their box: a cell of a table or a paragraph holds
/// names and addresses of any length, and none may run past the margin.
fn flow_runs(node: &mut Node) {
    if node.kind == NodeKind::Text { node.flow_runs = true; }
    for child in &mut node.children { flow_runs(child); }
}

/// An error of the parser, which names a place in the XML written here, said as a place in the Markdown.
fn at_line(line: usize, error: &str) -> String {
    let mut out = String::new();
    let mut rest = error;
    while let Some(start) = rest.find(" at line ") {
        out.push_str(&rest[..start]);
        let after = &rest[start + " at line ".len()..];
        let digits = after.chars().take_while(|c| c.is_ascii_digit() || *c == ',' || *c == ' ' || c.is_ascii_alphabetic()).count();
        rest = after.get(digits..).unwrap_or("");
    }
    out.push_str(rest);
    format!("markdown line {line}: {out}")
}

/// One block of the Markdown written as XML, and the line it starts on.
struct Block {
    xml:  String,
    line: usize,
}

/// What the quotes and the lists around a block say about it: the rules for its words, and how deep it stands.
#[derive(Clone)]
struct Around {
    text: Vec<Rule>,
    /// The level of the element the block stands in: `MARKDOWN_LEVEL` at the top, then `QUOTE_LEVELS` more for each
    /// quote around it and `ITEM_LEVELS` more for each list item.
    level: usize,
}

/// The style of the words being read.
#[derive(Clone, Default)]
struct Style {
    strong: bool,
    em:     bool,
    del:    bool,
    link:   Option<String>,
    /// How many emphasis, strong texts, strikethroughs and links the words are in.
    nesting: usize,
}

impl Style {
    /// The style of the words inside one more emphasis, strong text, strikethrough or link: the same, a level deeper.
    fn within(&self) -> Style {
        Style { nesting: self.nesting + 1, ..self.clone() }
    }
}

/// A piece of the words of a block.
#[derive(Clone)]
enum Piece {
    Text { text: String, style: Style },
    Code { text: String, style: Style },
    Note(String),
    /// An image, with the `width` and `height` of an `<img>`, in points, when it had them, and its alt text: the
    /// words of `![…]`, or the `alt` of an `<img>`, which a tagged PDF carries.
    Image { dest: String, width: Option<String>, height: Option<String>, alt: Option<String>, line: usize },
    /// A `<br>`, or two spaces or a backslash at the end of a line: the words after it begin a new line.
    Break,
}

struct Writer<'a> {
    spec:    &'a MarkdownSpec,
    events:  Vec<(Event<'a>, Range<usize>)>,
    at:      usize,
    lines:   Vec<usize>,
    notes:   HashMap<String, String>,
    /// The font the words of the block being written are set in, for the italic of a built-in font.
    font:    String,
    /// The `[ ]` or `[x]` that began the item being read: `true` for a checked one. `list` takes it with the item.
    task:    Option<bool>,
}

impl<'a> Writer<'a> {
    fn new(spec: &'a MarkdownSpec, markdown: &'a str) -> Self {
        let events: Vec<(Event, Range<usize>)> = Parser::new_ext(markdown, file_options()).into_offset_iter().collect();
        let mut lines = vec![0];
        lines.extend(markdown.match_indices('\n').map(|(i, _)| i + 1));
        Writer { spec, events, at: 0, lines, notes: HashMap::new(), font: spec.defaults.font.clone(), task: None }
    }

    /// The line of the Markdown that `offset` is on, counting from 1.
    fn line(&self, offset: usize) -> usize {
        self.lines.partition_point(|start| *start <= offset)
    }

    fn here(&self) -> usize {
        self.events.get(self.at).map_or(1, |(_, range)| self.line(range.start))
    }

    fn fail(&self, line: usize, message: &str) -> String {
        format!("markdown line {line}: {message}")
    }

    /// The words, breaks and images that some raw HTML stands for, after `pieces`: the rest of it is left out. A
    /// picture at a URL is left out too, since an image must be an asset.
    fn push_html(&self, html: &str, style: &Style, pieces: &mut Vec<Piece>, line: usize) {
        for part in read_html(html) {
            match part {
                HtmlPart::Text(text) => pieces.push(Piece::Text { text, style: style.clone() }),
                HtmlPart::Break => pieces.push(Piece::Break),
                HtmlPart::Image { src, width, height, alt } if !is_url(&src) => {
                    pieces.push(Piece::Image { dest: src, width, height, alt, line });
                }
                HtmlPart::Image { .. } => {}
            }
        }
    }

    fn blocks(mut self) -> Result<Vec<Block>, String> {
        self.collect_notes();
        self.read_blocks(None, &Around { text: Vec::new(), level: MARKDOWN_LEVEL })
    }

    /// Read the text of every footnote definition first: a note is written where it is referred to.
    fn collect_notes(&mut self) {
        let mut at = 0;
        while at < self.events.len() {
            if let Event::Start(Tag::FootnoteDefinition(label)) = &self.events[at].0 {
                let label = label.to_string();
                let mut depth = 0;
                let mut words = String::new();
                at += 1;
                while at < self.events.len() {
                    match &self.events[at].0 {
                        Event::Start(Tag::FootnoteDefinition(_)) => depth += 1,
                        Event::End(TagEnd::FootnoteDefinition) if depth == 0 => break,
                        Event::End(TagEnd::FootnoteDefinition) => depth -= 1,
                        Event::Text(text) | Event::Code(text) => {
                            if !words.is_empty() && !words.ends_with(' ') { words.push(' '); }
                            words.push_str(text);
                        }
                        Event::SoftBreak | Event::HardBreak => words.push(' '),
                        _ => {}
                    }
                    at += 1;
                }
                self.notes.insert(label, words.trim().to_string());
            }
            at += 1;
        }
    }

    /// Read blocks until the end of the container `until`, or the end of the text when there is none.
    fn read_blocks(&mut self, until: Option<TagEnd>, around: &Around) -> Result<Vec<Block>, String> {
        let mut blocks = Vec::new();
        while self.at < self.events.len() {
            let line = self.here();
            let (event, _) = self.events[self.at].clone();
            match event {
                Event::End(end) if Some(end) == until => {
                    self.at += 1;
                    return Ok(blocks);
                }
                Event::Start(Tag::Paragraph) => {
                    self.at += 1;
                    let pieces = self.read_pieces(Some(TagEnd::Paragraph))?;
                    self.paragraph(pieces, line, around, &mut blocks)?;
                }
                Event::Start(Tag::Heading { level, .. }) => {
                    self.at += 1;
                    let pieces = self.read_pieces(Some(TagEnd::Heading(level)))?;
                    blocks.push(self.heading(level, pieces, line)?);
                }
                Event::Start(Tag::BlockQuote(_)) => {
                    self.at += 1;
                    let inner_around = self.around_quote(around, line)?;
                    let inner = self.read_blocks(Some(TagEnd::BlockQuote(None)), &inner_around)?;
                    blocks.push(self.quote(inner, line)?);
                }
                Event::Start(Tag::CodeBlock(_)) => {
                    self.at += 1;
                    let mut text = String::new();
                    while let Some((event, _)) = self.events.get(self.at) {
                        self.at += 1;
                        match event {
                            Event::Text(t) => text.push_str(t),
                            Event::End(TagEnd::CodeBlock) => break,
                            _ => {}
                        }
                    }
                    blocks.push(self.code_block(&text, line));
                }
                Event::Start(Tag::List(first)) => {
                    self.at += 1;
                    blocks.push(self.list(first, line, around)?);
                }
                Event::Start(Tag::Table(aligns)) => {
                    self.at += 1;
                    blocks.push(self.table(&aligns, line)?);
                }
                Event::Start(Tag::FootnoteDefinition(_)) => self.skip(TagEnd::FootnoteDefinition),
                Event::Start(Tag::MetadataBlock(MetadataBlockKind::YamlStyle)) => self.skip(TagEnd::MetadataBlock(MetadataBlockKind::YamlStyle)),
                Event::Start(Tag::MetadataBlock(MetadataBlockKind::PlusesStyle)) => self.skip(TagEnd::MetadataBlock(MetadataBlockKind::PlusesStyle)),
                Event::Start(Tag::HtmlBlock) => {
                    self.at += 1;
                    // A tag can run over lines, which the parser gives one at a time.
                    let mut html = String::new();
                    while let Some((event, _)) = self.events.get(self.at) {
                        self.at += 1;
                        match event {
                            Event::Html(text) => html.push_str(text),
                            Event::End(TagEnd::HtmlBlock) => break,
                            _ => {}
                        }
                    }
                    let mut pieces = Vec::new();
                    self.push_html(&html, &Style::default(), &mut pieces, line);
                    self.paragraph(pieces, line, around, &mut blocks)?;
                }
                // A tag in the words of a tight list item.
                Event::Html(_) | Event::InlineHtml(_) => {
                    let pieces = self.read_pieces(None)?;
                    self.paragraph(pieces, line, around, &mut blocks)?;
                }
                Event::Rule => {
                    self.at += 1;
                    blocks.push(Block { xml: format!("<divider{}/>", attrs_xml(&self.spec.rules.rule("hr"))), line });
                }
                Event::Start(Tag::Image { .. } | Tag::Emphasis | Tag::Strong | Tag::Strikethrough | Tag::Link { .. })
                | Event::Text(_) | Event::Code(_) | Event::SoftBreak | Event::HardBreak | Event::FootnoteReference(_)
                | Event::TaskListMarker(_) => {
                    // The words of a tight list item stand without a paragraph around them.
                    let pieces = self.read_pieces(None)?;
                    self.paragraph(pieces, line, around, &mut blocks)?;
                }
                other => return Err(self.fail(line, &format!("{} is not supported", describe(&other)))),
            }
        }
        Ok(blocks)
    }

    /// Step over a block that draws nothing, to the end `end` of it.
    fn skip(&mut self, end: TagEnd) {
        self.at += 1;
        let mut depth = 0;
        while let Some((event, _)) = self.events.get(self.at) {
            self.at += 1;
            match event {
                Event::Start(tag) if tag.to_end() == end => depth += 1,
                Event::End(e) if *e == end => {
                    if depth == 0 { return; }
                    depth -= 1;
                }
                _ => {}
            }
        }
    }

    /// Read the words of a block, up to the end `until` of it or, for a block with no tag of its own, up to the next
    /// block.
    fn read_pieces(&mut self, until: Option<TagEnd>) -> Result<Vec<Piece>, String> {
        let line = self.here();
        let mut read = Vec::new();
        self.read_words(until, &Style::default(), &mut read)?;
        // The parser gives text in pieces, cut where a `[` or a `*` was tried and found to be plain text.
        let mut pieces: Vec<Piece> = Vec::with_capacity(read.len());
        for piece in read {
            match (pieces.last_mut(), piece) {
                (Some(Piece::Text { text: last, style: before }), Piece::Text { text, style }) if style_eq(before, &style) => {
                    last.push_str(&text);
                }
                (_, piece) => pieces.push(piece),
            }
        }
        for piece in &pieces {
            if let Piece::Text { text, .. } = piece
                && let Some(label) = undefined_note(text)
            {
                return Err(self.fail(line, &format!(
                    "the footnote [^{label}] has no definition; define it with [^{label}]: and its words, or write \\[ to show it as text"
                )));
            }
        }
        Ok(pieces)
    }

    fn read_words(&mut self, until: Option<TagEnd>, style: &Style, pieces: &mut Vec<Piece>) -> Result<(), String> {
        if style.nesting > MAX_NESTED_STYLES {
            return Err(self.fail(self.here(), &too_deep_styles()));
        }
        while self.at < self.events.len() {
            let line = self.here();
            let (event, _) = self.events[self.at].clone();
            match event {
                Event::End(end) if Some(end) == until => {
                    self.at += 1;
                    return Ok(());
                }
                // The end of the container the words stand in.
                Event::End(_) => return Ok(()),
                Event::Text(text) => {
                    pieces.push(Piece::Text { text: text.to_string(), style: style.clone() });
                    self.at += 1;
                }
                Event::Code(text) => {
                    pieces.push(Piece::Code { text: text.to_string(), style: style.clone() });
                    self.at += 1;
                }
                Event::SoftBreak => {
                    pieces.push(Piece::Text { text: " ".into(), style: style.clone() });
                    self.at += 1;
                }
                // Two spaces or a backslash at the end of a line: a break, as a `<br>` is.
                Event::HardBreak => {
                    pieces.push(Piece::Break);
                    self.at += 1;
                }
                Event::FootnoteReference(label) => {
                    let note = self.notes.get(label.as_ref()).ok_or_else(|| {
                        self.fail(line, &format!("the footnote [^{label}] has no definition"))
                    })?;
                    pieces.push(Piece::Note(note.clone()));
                    self.at += 1;
                }
                Event::Start(Tag::Emphasis) => {
                    self.at += 1;
                    self.read_words(Some(TagEnd::Emphasis), &Style { em: true, ..style.within() }, pieces)?;
                }
                Event::Start(Tag::Strong) => {
                    self.at += 1;
                    self.read_words(Some(TagEnd::Strong), &Style { strong: true, ..style.within() }, pieces)?;
                }
                Event::Start(Tag::Strikethrough) => {
                    self.at += 1;
                    self.read_words(Some(TagEnd::Strikethrough), &Style { del: true, ..style.within() }, pieces)?;
                }
                Event::Start(Tag::Link { dest_url, .. }) => {
                    self.at += 1;
                    let link = Style { link: Some(dest_url.to_string()), ..style.within() };
                    self.read_words(Some(TagEnd::Link), &link, pieces)?;
                }
                Event::Start(Tag::Image { dest_url, .. }) => {
                    self.at += 1;
                    // The words in the brackets are the alt text, which a tagged PDF carries.
                    let mut alt = String::new();
                    while let Some((event, _)) = self.events.get(self.at) {
                        self.at += 1;
                        match event {
                            Event::End(TagEnd::Image) => break,
                            Event::Text(text) | Event::Code(text) => alt.push_str(text),
                            Event::SoftBreak | Event::HardBreak => alt.push(' '),
                            _ => {}
                        }
                    }
                    // An image at a URL is left out: an image must be an asset, and a README's are mostly badges.
                    if !is_url(&dest_url) {
                        let alt = Some(alt.split_whitespace().collect::<Vec<_>>().join(" "));
                        pieces.push(Piece::Image { dest: dest_url.to_string(), width: None, height: None, alt, line });
                    }
                }
                Event::Html(html) | Event::InlineHtml(html) => {
                    self.push_html(&html, style, pieces, line);
                    self.at += 1;
                }
                // A block that begins ends the words of a block with no tag of its own.
                Event::TaskListMarker(checked) => {
                    self.task = Some(checked);
                    self.at += 1;
                }
                Event::Start(_) | Event::Rule if until.is_none() => return Ok(()),
                other => return Err(self.fail(line, &format!("{} is not supported here", describe(&other)))),
            }
        }
        Ok(())
    }

    // ── Rules at work ─────────────────────────────────────────────────────────

    /// The attributes of the rule `name` for words, over which the quotes and items around it lay theirs.
    fn text_rule(&self, name: &str, around: &Around) -> Rule {
        let mut rule = self.spec.rules.rule(name);
        if name == "p" {
            for over in &around.text {
                for (key, value) in over {
                    if TEXT_ATTRS.contains(&key.as_str()) { rule.insert(key.clone(), value.clone()); }
                }
            }
        }
        rule
    }

    fn around_quote(&self, around: &Around, line: usize) -> Result<Around, String> {
        let mut inner = self.deeper(around, QUOTE_LEVELS, "a quote", line)?;
        inner.text.push(self.spec.rules.rule("quote"));
        Ok(inner)
    }

    /// What stands around the blocks of a quote or a list item `what` that begins on `line`, which go `levels` deeper
    /// than the block it is in. One whose elements pass the limit is refused here, before its blocks are read.
    fn deeper(&self, around: &Around, levels: usize, what: &str, line: usize) -> Result<Around, String> {
        let level = around.level + levels;
        if level > MAX_DEPTH {
            return Err(self.fail(line, &too_deep(what)));
        }
        Ok(Around { text: around.text.clone(), level })
    }

    /// The font a rule sets the words in, or the one they are in without it.
    fn font_of(&self, rule: &Rule) -> String {
        let name = rule.get("font").map(String::as_str).unwrap_or(&self.spec.defaults.font);
        resolve_font_alias(name, &self.spec.fonts)
    }

    /// `<text>` for the words of a block, wrapped in a box when the rule has a box around the words. A block with line
    /// breaks is a text for each line, one under the other, in a column of their own when the rule has no box.
    fn text_block(&mut self, rule: &Rule, pieces: &[Piece], extra: &[(&str, &str)], bookmark: Option<String>) -> String {
        self.font = self.font_of(rule);
        let mut text_attrs = String::new();
        for key in TEXT_ATTRS {
            if let Some(value) = rule.get(key) { push_attr(&mut text_attrs, key, value); }
        }
        let has_box = BOX_ATTRS.iter().any(|key| rule.contains_key(*key));
        let broken = pieces.iter().any(|piece| matches!(piece, Piece::Break));
        let lines = if broken { lines_of(pieces) } else { Vec::new() };
        let texts: Vec<&[Piece]> = if broken { lines.iter().map(Vec::as_slice).collect() } else { vec![pieces] };
        let mut inner = String::new();
        // A role says what the text is, so it stays on the text when a box goes around it.
        let (text_extra, box_extra): (Vec<_>, Vec<_>) = extra.iter().partition(|(key, _)| !has_box || *key == "role");
        for (key, value) in text_extra { push_attr(&mut text_attrs, key, value); }
        for line in &texts {
            inner.push_str(&format!("<text{text_attrs}>"));
            for piece in *line { self.write_piece(&mut inner, piece); }
            inner.push_str("</text>");
        }
        if texts.is_empty() {
            inner.push_str(&format!("<text{text_attrs}></text>"));
        }
        // The lines stand close, whatever the gap of the box around them.
        let stacked = if texts.len() > 1 { " gap=\"0pt\"" } else { "" };
        let mut xml = bookmark.unwrap_or_default();
        if has_box {
            let mut box_attrs = String::new();
            for key in BOX_ATTRS {
                if let Some(value) = rule.get(key) { push_attr(&mut box_attrs, key, value); }
            }
            for (key, value) in box_extra { push_attr(&mut box_attrs, key, value); }
            xml.push_str(&format!("<column{stacked}{box_attrs}>{inner}</column>"));
        } else if texts.len() > 1 {
            xml.push_str(&format!("<column{stacked}>{inner}</column>"));
        } else {
            xml.push_str(&inner);
        }
        xml
    }

    /// The attributes a run of words gets from the styles it is in.
    fn style_attrs(&self, style: &Style) -> Rule {
        let mut attrs = Rule::new();
        let lay = |attrs: &mut Rule, rule: Rule| attrs.extend(rule);
        if style.strong { lay(&mut attrs, self.spec.rules.rule("strong")); }
        if style.em {
            let rule = self.spec.rules.rule("em");
            if !rule.contains_key("font")
                && let Some(face) = italic_face(&self.font)
            {
                attrs.insert("font".into(), face.into());
            }
            lay(&mut attrs, rule);
        }
        if style.del { lay(&mut attrs, self.spec.rules.rule("del")); }
        if let Some(link) = &style.link {
            lay(&mut attrs, self.spec.rules.rule("a"));
            attrs.insert("href".into(), link.clone());
        }
        attrs
    }

    fn write_piece(&self, out: &mut String, piece: &Piece) {
        match piece {
            Piece::Text { text, style } => {
                let attrs = self.style_attrs(style);
                if attrs.is_empty() {
                    out.push_str(&escape_text(text));
                } else {
                    out.push_str(&format!("<span{}>{}</span>", attrs_xml(&attrs), escape_text(text)));
                }
            }
            Piece::Code { text, style } => {
                let code = self.spec.rules.rule("code");
                if let Some(link) = &style.link {
                    // A code-span has no link, so a linked run of code is a span in the code font.
                    let mut attrs = self.style_attrs(style);
                    attrs.insert("font".into(), code.get("font").cloned().unwrap_or_else(|| "Courier".into()));
                    attrs.insert("href".into(), link.clone());
                    out.push_str(&format!("<span{}>{}</span>", attrs_xml(&attrs), escape_text(text)));
                } else {
                    let mut attrs = Rule::new();
                    for key in ["font", "color", "background"] {
                        if let Some(value) = code.get(key) { attrs.insert(key.into(), value.clone()); }
                    }
                    out.push_str(&format!("<code-span{}>{}</code-span>", attrs_xml(&attrs), escape_text(text)));
                }
            }
            Piece::Note(words) => out.push_str(&format!("<fn>{}</fn>", escape_text(words))),
            Piece::Image { .. } | Piece::Break => {}
        }
    }

    // ── Blocks ────────────────────────────────────────────────────────────────

    fn paragraph(&mut self, pieces: Vec<Piece>, line: usize, around: &Around, blocks: &mut Vec<Block>) -> Result<(), String> {
        // An image is a block of its own, so the words around it are blocks too.
        let mut words: Vec<Piece> = Vec::new();
        let flush = |this: &mut Self, words: &mut Vec<Piece>, blocks: &mut Vec<Block>| -> Result<(), String> {
            let blank = |piece: &Piece| match piece {
                Piece::Break => true,
                Piece::Text { text, .. } => words_of(text).next().is_none(),
                _ => false,
            };
            if words.iter().all(blank) {
                words.clear();
                return Ok(());
            }
            let rule = this.text_rule("p", around);
            let xml = this.text_block(&rule, words, &[], None);
            words.clear();
            blocks.push(Block { xml, line });
            Ok(())
        };
        for piece in pieces {
            match piece {
                Piece::Image { dest, width, height, alt, line: image_line } => {
                    flush(self, &mut words, blocks)?;
                    let name = self.image_name(&dest, image_line)?;
                    // With only one of them the other follows the picture's proportions, and with neither the picture
                    // fills the width.
                    let size = match (width, height) {
                        (None, None) => " width=\"fill\"".to_string(),
                        (width, height) => {
                            let mut size = String::new();
                            if let Some(width) = width { push_attr(&mut size, "width", &width); }
                            if let Some(height) = height { push_attr(&mut size, "height", &height); }
                            size
                        }
                    };
                    let alt = alt.map(|alt| format!(" alt=\"{}\"", escape_attr(&alt))).unwrap_or_default();
                    blocks.push(Block { xml: format!("<img name=\"{}\"{size}{alt}/>", escape_attr(&name)), line: image_line });
                }
                other => words.push(other),
            }
        }
        flush(self, &mut words, blocks)
    }

    /// The asset an image of the Markdown is: the one named `dest`, or the one whose `src` is.
    fn image_name(&self, dest: &str, line: usize) -> Result<String, String> {
        if self.spec.images.contains_key(dest) {
            return Ok(dest.to_string());
        }
        let bare = dest.strip_prefix("./").unwrap_or(dest);
        self.spec.image_srcs.get(dest).or_else(|| self.spec.image_srcs.get(bare)).cloned().ok_or_else(|| {
            self.fail(line, &format!("an image's source must be the name or the src of an asset: '{dest}' is neither"))
        })
    }

    fn heading(&mut self, level: HeadingLevel, pieces: Vec<Piece>, line: usize) -> Result<Block, String> {
        let number = level as usize;
        let name = format!("h{number}");
        let rule = self.spec.rules.rule(&name);
        // A heading is one line, so a break in it is a space.
        let pieces: Vec<Piece> = pieces
            .into_iter()
            .map(|piece| match piece {
                Piece::Break => Piece::Text { text: " ".into(), style: Style::default() },
                other => other,
            })
            .collect();
        let label: String = pieces
            .iter()
            .filter_map(|piece| match piece {
                Piece::Text { text, .. } | Piece::Code { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        let label = collapse_spaces(&label);
        let bookmark = (number as u8 <= self.spec.bookmarks && !label.is_empty())
            .then(|| format!("<bookmark label=\"{}\" level=\"{number}\"/>", escape_attr(&label)));
        // Its level is its role, which a tagged PDF writes as its heading tag.
        let role = format!("h{number}");
        let xml = self.text_block(&rule, &pieces, &[("paginate", "keep-next"), ("role", &role)], bookmark);
        Ok(Block { xml, line })
    }

    /// A quote is a table with a row for each of its blocks: a narrow cell filled with the color of the bar, and the
    /// cell that holds the block. The bar is cell backgrounds that touch, the space between two blocks being in the
    /// padding of both cells, and the quote splits across pages between its blocks.
    fn quote(&self, inner: Vec<Block>, line: usize) -> Result<Block, String> {
        let rule = self.spec.rules.rule("quote");
        let tokens = &self.spec.tokens;
        // The document read names the rule in front of the error (`expand` of each written rule), so it is not named here.
        let invalid = |what: &str, e: String| self.fail(line, &format!("{what}: {e}"));
        // The bar is the first column of the table, which reads a length and not a slot: a slot or an alias is turned
        // into its pt value from the tokens' space row here, as the gap and the padding are.
        let width = match rule.get("bar-width") {
            Some(value) => tokens.resolve_space(value).map_err(|e| invalid("bar-width", e))?,
            None        => 3.0,
        };
        let padding = match rule.get("padding") {
            Some(value) => tokens.resolve_spacing(value).map_err(|e| invalid("padding", e))?,
            None        => [0.0; 4],
        };
        let gap = tokens.resolve_space(&self.spec.gap).map_err(|e| invalid("gap", e))?;
        let mut bar = String::new();
        if let Some(color) = rule.get("bar-color") { push_attr(&mut bar, "background", color); }
        let mut rows = String::new();
        for (i, block) in inner.iter().enumerate() {
            let bottom = padding[2] + if i + 1 < inner.len() { gap } else { 0.0 };
            let mut cell = format!(" padding=\"{}pt {}pt {}pt {}pt\"", padding[0], padding[1], bottom, padding[3]);
            for key in ["background", "border", "radius"] {
                if let Some(value) = rule.get(key) { push_attr(&mut cell, key, value); }
            }
            rows.push_str(&format!("<tr><td{bar}></td><td{cell}>{}</td></tr>", block.xml));
        }
        let xml = if rows.is_empty() { String::new() } else {
            format!("<table cols=\"{width}pt 1fr\">{rows}</table>")
        };
        Ok(Block { xml, line })
    }

    fn code_block(&self, text: &str, line: usize) -> Block {
        let rule = self.spec.rules.rule("code");
        let text = text.strip_suffix('\n').unwrap_or(text);
        // The line break after the start tag is not part of the code, so one is written to keep a first empty line.
        Block { xml: format!("<code{}>\n{}</code>", attrs_xml(&rule), escape_text(text)), line }
    }

    fn list(&mut self, first: Option<u64>, line: usize, around: &Around) -> Result<Block, String> {
        let rule = self.spec.rules.rule("li");
        let mut attrs = String::new();
        match first {
            Some(start) => {
                push_attr(&mut attrs, "type", "number");
                if start != 1 { push_attr(&mut attrs, "start", &start.to_string()); }
            }
            None => push_attr(&mut attrs, "type", "bullet"),
        }
        // The shape of a bullet is the bullet list's alone: a number list writes numbers.
        for key in ["indent", "bullet", "gap"] {
            if key == "bullet" && first.is_some() { continue; }
            if let Some(value) = rule.get(key) { push_attr(&mut attrs, key, value); }
        }
        let mut item_attrs = String::new();
        for key in ["padding", "background", "border"] {
            if let Some(value) = rule.get(key) { push_attr(&mut item_attrs, key, value); }
        }
        let mut inner_around = self.deeper(around, ITEM_LEVELS, "a list item", line)?;
        let mut words = Rule::new();
        for key in ["font", "font-size", "color"] {
            if let Some(value) = rule.get(key) { words.insert(key.into(), value.clone()); }
        }
        inner_around.text.push(words);

        let mut items = String::new();
        while self.at < self.events.len() {
            let (event, _) = self.events[self.at].clone();
            match event {
                Event::Start(Tag::Item) => {
                    self.at += 1;
                    // An item of a list inside this one reads its own marker, and this item's stays for it.
                    let outer = self.task.take();
                    let blocks = self.read_blocks(Some(TagEnd::Item), &inner_around)?;
                    let task = std::mem::replace(&mut self.task, outer);
                    let body: String = blocks.iter().map(|block| block.xml.as_str()).collect();
                    let mut attrs = item_attrs.clone();
                    if let Some(checked) = task { push_attr(&mut attrs, "checked", &checked.to_string()); }
                    items.push_str(&format!("<li{attrs}>{body}</li>"));
                }
                Event::End(TagEnd::List(_)) => {
                    self.at += 1;
                    break;
                }
                _ => {
                    return Err(self.fail(self.here(), "a list holds items only"));
                }
            }
        }
        Ok(Block { xml: format!("<list{attrs}>{items}</list>"), line })
    }

    fn table(&mut self, aligns: &[pulldown_cmark::Alignment], line: usize) -> Result<Block, String> {
        let columns = aligns.len().max(1);
        let rule = self.spec.rules.rule("table");
        let mut attrs = format!(" cols=\"{}\"", vec!["auto"; columns].join(" "));
        for (key, value) in &rule { push_attr(&mut attrs, key, value); }

        let mut head = String::new();
        let mut rows = String::new();
        while self.at < self.events.len() {
            let (event, _) = self.events[self.at].clone();
            self.at += 1;
            match event {
                Event::Start(Tag::TableHead) => {
                    let cells = self.table_cells(aligns, "th", TagEnd::TableHead)?;
                    head = format!("<thead>{cells}</thead>");
                }
                Event::Start(Tag::TableRow) => {
                    let cells = self.table_cells(aligns, "td", TagEnd::TableRow)?;
                    rows.push_str(&format!("<tr>{cells}</tr>"));
                }
                Event::End(TagEnd::Table) => break,
                _ => {}
            }
        }
        Ok(Block { xml: format!("<table{attrs}>{head}{rows}</table>"), line })
    }

    fn table_cells(&mut self, aligns: &[pulldown_cmark::Alignment], rule_name: &str, until: TagEnd) -> Result<String, String> {
        let rule = self.spec.rules.rule(rule_name);
        let mut cells = String::new();
        let mut column = 0;
        while self.at < self.events.len() {
            let line = self.here();
            let (event, _) = self.events[self.at].clone();
            self.at += 1;
            match event {
                Event::Start(Tag::TableCell) => {
                    let pieces = self.read_pieces(Some(TagEnd::TableCell))?;
                    if pieces.iter().any(|piece| matches!(piece, Piece::Note(_))) {
                        return Err(self.fail(line, "a footnote can't be in a table"));
                    }
                    if pieces.iter().any(|piece| matches!(piece, Piece::Image { .. })) {
                        return Err(self.fail(line, "an image can't be in a table cell"));
                    }
                    let mut cell = rule.clone();
                    let align = match aligns.get(column) {
                        Some(pulldown_cmark::Alignment::Center) => Some("center"),
                        Some(pulldown_cmark::Alignment::Right)  => Some("right"),
                        Some(pulldown_cmark::Alignment::Left)   => Some("left"),
                        _ => None,
                    };
                    if let Some(align) = align { cell.insert("align".into(), align.into()); }
                    let mut box_attrs = String::new();
                    for key in ["padding", "background", "border"] {
                        if let Some(value) = cell.remove(key) { push_attr(&mut box_attrs, key, &value); }
                    }
                    let text = self.text_block(&cell, &pieces, &[], None);
                    cells.push_str(&format!("<td{box_attrs}>{text}</td>"));
                    column += 1;
                }
                Event::End(end) if end == until => break,
                _ => {}
            }
        }
        while column < aligns.len() {
            cells.push_str("<td><text></text></td>");
            column += 1;
        }
        Ok(cells)
    }
}

/// The italic face of a built-in font, or none for a font that has to be named.
fn italic_face(font: &str) -> Option<&'static str> {
    Some(match font {
        "Helvetica" | "Helvetica-Oblique"             => "Helvetica-Oblique",
        "Helvetica-Bold" | "Helvetica-BoldOblique"    => "Helvetica-Oblique",
        "Times-Roman" | "Times-Italic"                => "Times-Italic",
        "Times-Bold" | "Times-BoldItalic"             => "Times-Italic",
        "Courier" | "Courier-Oblique"                 => "Courier-Oblique",
        "Courier-Bold" | "Courier-BoldOblique"        => "Courier-Oblique",
        _ => return None,
    })
}

fn style_eq(a: &Style, b: &Style) -> bool {
    a.strong == b.strong && a.em == b.em && a.del == b.del && a.link == b.link
}

/// The label of a footnote reference that the parser left in `text` because nothing defines it.
fn undefined_note(text: &str) -> Option<&str> {
    let start = text.find("[^")?;
    let rest = &text[start + 2..];
    let end = rest.find(']')?;
    let label = &rest[..end];
    (!label.is_empty() && !label.contains(char::is_whitespace)).then_some(label)
}

fn describe(event: &Event) -> String {
    match event {
        Event::Start(tag) => format!("{tag:?}").split(['(', ' ', '{']).next().unwrap_or("this").to_string(),
        Event::TaskListMarker(_) => "a task list".into(),
        _ => "this".into(),
    }
}

/// What some raw HTML stands for. Raw HTML is a way to write what Markdown can't for an HTML output, and a PDF has none,
/// so a tag is left out and the words in it are kept, except for these.
enum HtmlPart {
    Text(String),
    /// A `<br>`, or the start or the end of a block such as a `<p>`: the words after it begin a new line.
    Break,
    /// An `<img>` with a `src`, and its `width` and `height` in points when it had them in pixels. Markdown's own image
    /// has no size, which is the reason to write the tag. `alt` is its alt text, when it has one.
    Image { src: String, width: Option<String>, height: Option<String>, alt: Option<String> },
}

/// The tags that put the words around them on lines of their own.
const LINE_TAGS: [&str; 26] = [
    "br", "hr", "p", "div", "h1", "h2", "h3", "h4", "h5", "h6", "ul", "ol", "li", "table", "tr", "td", "th",
    "blockquote", "pre", "details", "summary", "section", "article", "header", "footer", "figcaption",
];

/// The words, breaks and images in some raw HTML. A comment, a script and a style are left out, and so is a tag that is
/// not one of these, with the words in it kept.
fn read_html(html: &str) -> Vec<HtmlPart> {
    let mut parts: Vec<HtmlPart> = Vec::new();
    let mut text = String::new();
    let mut at = 0;
    while let Some(open) = html[at..].find('<') {
        let open = at + open;
        text.push_str(&html[at..open]);
        let Some(len) = html_tag_len(&html[open..]) else {
            // A `<` that opens no tag is a character
            text.push('<');
            at = open + 1;
            continue;
        };
        let tag = &html[open..open + len];
        at = open + len;
        let Some((closing, name, attrs)) = html_tag(tag) else { continue };
        if !closing && (name == "script" || name == "style") {
            let lower = html[at..].to_ascii_lowercase();
            at = match lower.find(&format!("</{name}")) {
                Some(end) => at + end + html_tag_len(&html[at + end..]).unwrap_or(lower.len() - end),
                None => html.len(),
            };
        } else if name == "img" && !closing {
            if let Some(src) = html_attr(attrs, "src").filter(|src| !src.trim().is_empty()) {
                push_html_text(&mut parts, &mut text);
                parts.push(HtmlPart::Image {
                    src: src.trim().to_string(),
                    width: html_attr(attrs, "width").and_then(|width| html_length(&width)),
                    height: html_attr(attrs, "height").and_then(|height| html_length(&height)),
                    alt: html_attr(attrs, "alt").map(|alt| alt.trim().to_string()),
                });
            }
        } else if LINE_TAGS.contains(&name.as_str()) {
            push_html_text(&mut parts, &mut text);
            parts.push(HtmlPart::Break);
        }
    }
    text.push_str(&html[at..]);
    push_html_text(&mut parts, &mut text);
    parts
}

/// The words gathered so far, with the runs of white space in them as one space, as HTML sets them. A no-break space is
/// a character of its word, as it is in HTML.
fn push_html_text(parts: &mut Vec<HtmlPart>, text: &mut String) {
    let words = collapse_spaces(text);
    text.clear();
    if !words.is_empty() {
        parts.push(HtmlPart::Text(decode_entities(&words)));
    }
}

/// How many bytes of `s`, which begins with a `<`, are a tag, a comment or a declaration, or `None` when it is not one
/// and the `<` is a character. A `>` inside the quotes of an attribute's value does not end the tag.
fn html_tag_len(s: &str) -> Option<usize> {
    if s.starts_with("<!--") {
        // An unterminated comment runs to the end
        return Some(s.find("-->").map_or(s.len(), |end| end + 3));
    }
    let next = s[1..].chars().next()?;
    let opens = match next {
        '/' => s[2..].starts_with(|c: char| c.is_ascii_alphabetic()),
        '!' | '?' => true,
        _ => next.is_ascii_alphabetic(),
    };
    if !opens {
        return None;
    }
    let mut quote: Option<char> = None;
    let mut last = ' ';
    for (at, c) in s.char_indices().skip(1) {
        match quote {
            Some(open) if c == open => quote = None,
            Some(_) => {}
            None if c == '>' => return Some(at + 1),
            // A quote opens a value only after an `=`
            None if (c == '"' || c == '\'') && last == '=' => quote = Some(c),
            None => {}
        }
        if quote.is_none() && !c.is_whitespace() { last = c; }
    }
    None
}

/// Whether the tag is a closing one, its name in lower case, and its attributes as written. `None` for a comment or a
/// declaration.
fn html_tag(tag: &str) -> Option<(bool, String, &str)> {
    let inner = tag.strip_prefix('<')?.strip_suffix('>')?;
    let (closing, inner) = match inner.strip_prefix('/') {
        Some(rest) => (true, rest),
        None => (false, inner),
    };
    let end = inner.find(|c: char| !c.is_ascii_alphanumeric()).unwrap_or(inner.len());
    (end > 0).then(|| (closing, inner[..end].to_ascii_lowercase(), &inner[end..]))
}

/// The value of the attribute `name` among the `attrs` of a tag, quoted or not.
fn html_attr(attrs: &str, name: &str) -> Option<String> {
    let mut rest = attrs.trim_start();
    while !rest.is_empty() {
        let key_end = rest.find(|c: char| c.is_whitespace() || c == '=').unwrap_or(rest.len());
        let key = &rest[..key_end];
        rest = rest[key_end..].trim_start();
        let mut value = "";
        if let Some(after) = rest.strip_prefix('=') {
            let after = after.trim_start();
            let (found, remaining) = match after.chars().next() {
                Some(quote @ ('"' | '\'')) => match after[1..].find(quote) {
                    Some(end) => (&after[1..1 + end], &after[end + 2..]),
                    None => (&after[1..], ""),
                },
                _ => after.split_at(after.find(char::is_whitespace).unwrap_or(after.len())),
            };
            value = found;
            rest = remaining.trim_start();
        }
        if key.eq_ignore_ascii_case(name) {
            return Some(decode_entities(value));
        }
    }
    None
}

/// An HTML `width` or `height`, which is in pixels with or without `px`, as the points of the schema: a pixel is
/// 0.75pt. A percentage, or a length in another unit, is `None`.
fn html_length(value: &str) -> Option<String> {
    let value = value.trim();
    let pixels: f32 = value.strip_suffix("px").unwrap_or(value).trim().parse().ok()?;
    (pixels.is_finite() && pixels > 0.0).then(|| format!("{}pt", pixels * 0.75))
}

/// The text with the character references of HTML turned into their characters: the five named ones, `&nbsp;` and
/// those in numbers. What is not one is left as it is.
fn decode_entities(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let decoded = rest.find(';').filter(|end| *end <= 10).and_then(|end| {
            let name = &rest[1..end];
            let c = match name {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" => '\'',
                "nbsp" => '\u{A0}',
                _ => {
                    let digits = name.strip_prefix('#')?;
                    let code = match digits.strip_prefix(['x', 'X']) {
                        Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                        None => digits.parse().ok()?,
                    };
                    char::from_u32(code)?
                }
            };
            Some((c, end + 1))
        });
        match decoded {
            Some((c, len)) => {
                out.push(c);
                rest = &rest[len..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Whether the source of an image is a URL. An image must be an asset, so one at a URL is left out.
fn is_url(src: &str) -> bool {
    let lower = src.to_ascii_lowercase();
    ["http://", "https://", "ftp://", "file://", "data:"].iter().any(|scheme| lower.starts_with(scheme))
}

/// The words of a block cut at its breaks, each line without the spaces at its ends. A line with no words is left out,
/// so breaks in a row, or at the start or the end of the block, are one break or none: a gap is a paragraph's to make.
fn lines_of(pieces: &[Piece]) -> Vec<Vec<Piece>> {
    let mut lines: Vec<Vec<Piece>> = pieces.split(|piece| matches!(piece, Piece::Break)).map(<[Piece]>::to_vec).collect();
    for line in &mut lines {
        if let Some(Piece::Text { text, .. }) = line.first_mut() {
            *text = text.trim_start_matches(is_breaking_space).to_string();
        }
        if let Some(Piece::Text { text, .. }) = line.last_mut() {
            *text = text.trim_end_matches(is_breaking_space).to_string();
        }
        line.retain(|piece| !matches!(piece, Piece::Text { text, .. } if text.is_empty()));
    }
    lines.retain(|line| !line.is_empty());
    lines
}

fn push_attr(out: &mut String, key: &str, value: &str) {
    out.push_str(&format!(" {key}=\"{}\"", escape_attr(value)));
}

fn attrs_xml(rule: &Rule) -> String {
    let mut out = String::new();
    for (key, value) in rule { push_attr(&mut out, key, value); }
    out
}

/// Text for XML. A control character the format can't hold is dropped.
fn escape_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            c if (c as u32) < 0x20 && !matches!(c, '\n' | '\t' | '\r') => {}
            c => out.push(c),
        }
    }
    out
}

fn escape_attr(text: &str) -> String {
    escape_text(text).replace('"', "&quot;").replace(['\n', '\t', '\r'], " ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::{parse, parse_with, Resources};

    /// A document whose one section is a `<markdown>` with `attrs`, `styles` and the Markdown inline.
    fn document(attrs: &str, styles: &str, markdown: &str) -> String {
        format!(
            r#"<lpdf version="1"><assets><image name="chart" src="img/chart.png"/></assets><document><section>
            <markdown {attrs}>{styles}<markdown-content><![CDATA[{markdown}]]></markdown-content></markdown>
            </section></document></lpdf>"#
        )
    }

    fn nodes(markdown: &str) -> Vec<Node> {
        nodes_in(&document("", "", markdown))
    }

    fn nodes_in(xml: &str) -> Vec<Node> {
        parse(xml).unwrap().section_layouts().remove(0).children
    }

    fn error(markdown: &str) -> String {
        parse(&document("", "", markdown)).unwrap_err()
    }

    /// The words of a text, with a space where the source has one.
    fn words(node: &Node) -> String {
        let mut out = String::new();
        for run in &node.text_runs {
            if run.leading_space && !out.is_empty() { out.push(' '); }
            out.push_str(&run.text);
        }
        out
    }

    /// Every text under `node`, in order.
    fn texts(node: &Node) -> Vec<&Node> {
        let mut found = Vec::new();
        if node.kind == NodeKind::Text { found.push(node); }
        for child in &node.children { found.extend(texts(child)); }
        found
    }

    #[test]
    fn a_heading_is_a_bold_text_that_stays_with_what_follows_and_a_bookmark() {
        let nodes = nodes("# Release notes\n\n## Fixes\n");
        assert_eq!(nodes.len(), 2);
        assert_eq!(nodes[0].kind, NodeKind::Text);
        assert_eq!(words(&nodes[0]), "Release notes");
        assert_eq!(nodes[0].font, "Helvetica-Bold");
        assert_eq!(nodes[0].font_size, 20.0);
        assert_eq!(nodes[0].paginate, crate::parse::Paginate::KeepNext);
        assert_eq!((nodes[0].bookmarks[0].label.as_str(), nodes[0].bookmarks[0].level, nodes[0].bookmarks[0].id.as_str()), ("Release notes", 1, "release-notes"));
        assert_eq!((nodes[1].font_size, nodes[1].bookmarks[0].level), (15.5, 2));
    }

    #[test]
    fn bookmarks_keeps_the_levels_up_to_n_and_zero_keeps_none() {
        let two = nodes_in(&document(r#"bookmarks="2""#, "", "# A\n\n## B\n\n### C\n"));
        assert_eq!(two.iter().map(|n| n.bookmarks.len()).collect::<Vec<_>>(), [1, 1, 0]);
        let none = nodes_in(&document(r#"bookmarks="0""#, "", "# A\n"));
        assert!(none[0].bookmarks.is_empty());
    }

    #[test]
    fn a_heading_id_is_the_slug_of_its_text_and_repeats_take_a_suffix() {
        let nodes = nodes("# 3.1 Methods\n\n# 3.1 Methods\n");
        assert_eq!(nodes[0].bookmarks[0].id, "3-1-methods");
        assert_eq!(nodes[1].bookmarks[0].id, "3-1-methods-2");
    }

    #[test]
    fn a_paragraph_is_a_text_and_a_soft_break_is_a_space() {
        let nodes = nodes("one\ntwo\n\nthree\n");
        assert_eq!(nodes.len(), 2);
        assert_eq!(words(&nodes[0]), "one two");
        assert_eq!(words(&nodes[1]), "three");
    }

    #[test]
    fn emphasis_strong_and_strikethrough_are_spans_and_a_built_in_font_gets_its_italic_face() {
        let nodes = nodes("a *b* **c** ~~d~~ ***e***\n");
        let runs = &nodes[0].text_runs;
        assert_eq!(runs.iter().map(|r| r.text.as_str()).collect::<Vec<_>>(), ["a", "b", "c", "d", "e"]);
        assert_eq!(runs[1].font.as_deref(), Some("Helvetica-Oblique"));
        assert_eq!(runs[2].font.as_deref(), Some("Helvetica-Bold"));
        assert!(runs[3].strike);
        assert_eq!(runs[4].font.as_deref(), Some("Helvetica-BoldOblique"));
    }

    #[test]
    fn an_embedded_font_names_its_faces_in_the_rules_of_em_and_strong() {
        let xml = format!(
            r#"<lpdf version="1"><assets><font name="body" core="Times-Roman"/><font name="body-italic" core="Times-Italic"/></assets>
            <document font="body"><section><markdown>
            <markdown-styles><em font="body-italic"/></markdown-styles>
            <markdown-content><![CDATA[a *b*]]></markdown-content></markdown></section></document></lpdf>"#
        );
        let nodes = nodes_in(&xml);
        assert_eq!(nodes[0].text_runs[1].font.as_deref(), Some("Times-Italic"));
    }

    #[test]
    fn inline_code_is_a_code_span_and_a_link_is_a_span_with_its_target() {
        let nodes = nodes("see `x` and [the docs](https://lpdf.io) or [up](#intro)\n");
        let runs = &nodes[0].text_runs;
        assert_eq!((runs[1].text.as_str(), runs[1].font.as_deref(), runs[1].background.as_deref()), ("x", Some("Courier"), Some("#ffffff")));
        assert_eq!((runs[3].text.as_str(), runs[3].href.as_deref(), runs[3].underline), ("the docs", Some("https://lpdf.io"), true));
        assert_eq!(runs[5].href.as_deref(), Some("#intro"));
    }

    #[test]
    fn inline_code_in_bold_or_italic_keeps_the_spaces_around_it() {
        for markdown in ["**per `text_width` call.**\n", "*per `text_width` call.*\n"] {
            assert_eq!(words(&nodes(markdown)[0]), "per text_width call.", "{markdown}");
        }
    }

    #[test]
    fn a_thematic_break_is_a_divider() {
        let nodes = nodes("above\n\n---\n\nbelow\n");
        assert_eq!(nodes.iter().map(|n| n.kind.clone()).collect::<Vec<_>>(), [NodeKind::Text, NodeKind::Divider, NodeKind::Text]);
    }

    #[test]
    fn a_thematic_break_is_a_thin_grey_line_unless_the_hr_rule_says_otherwise() {
        let line = |nodes: &[Node]| (nodes[1].color.clone(), nodes[1].thickness);
        assert_eq!(line(&nodes("above\n\n---\n\nbelow\n")), (Some("#737373".into()), 0.5));

        let styles = r##"<markdown-styles><hr color="#ff0000" thickness="2pt"/></markdown-styles>"##;
        let nodes = nodes_in(&document("", styles, "above\n\n---\n\nbelow\n"));
        assert_eq!(line(&nodes), (Some("#ff0000".into()), 2.0));
    }

    #[test]
    fn a_table_has_a_faint_line_under_the_header_and_each_row_and_no_stripe_unless_the_rules_say_otherwise() {
        let table = "| A | B |\n|---|---|\n| 1 | 2 |\n";
        let style = |styles: &str| nodes_in(&document("", styles, table))[0].table_style.clone();

        let default = style("").unwrap();
        assert_eq!(default.stripe, None);
        assert_eq!(default.head_border, Some((0.5, "#d4d4d4".to_string())));
        assert_eq!(default.row_border, Some((0.5, "#d4d4d4".to_string())));

        let striped = style(r#"<markdown-styles><table stripe="surface-alt" head-border="none" row-border="none"/></markdown-styles>"#).unwrap();
        assert_eq!(striped.stripe.as_deref(), Some("#f5f5f5"));
        assert_eq!((striped.head_border, striped.row_border), (None, None));

        assert_eq!(style(r#"<markdown-styles><table head-border="none" row-border="none"/></markdown-styles>"#), None);
    }

    #[test]
    fn an_image_is_found_by_the_name_of_its_asset_or_by_its_src() {
        for destination in ["chart", "img/chart.png", "./img/chart.png"] {
            let nodes = nodes(&format!("![a chart]({destination})\n"));
            assert_eq!(nodes[0].kind, NodeKind::Img, "{destination}");
            assert_eq!(nodes[0].image_name.as_deref(), Some("chart"), "{destination}");
        }
    }

    #[test]
    fn words_around_an_image_are_blocks_of_their_own() {
        let nodes = nodes("before ![x](chart) after\n");
        assert_eq!(nodes.iter().map(|n| n.kind.clone()).collect::<Vec<_>>(), [NodeKind::Text, NodeKind::Img, NodeKind::Text]);
    }

    #[test]
    fn an_image_that_is_not_an_asset_is_an_error_that_names_the_line() {
        let err = error("one\n\n![x](missing.png)\n");
        assert!(err.contains("markdown line 3") && err.contains("neither"), "{err}");
        let err = error("<img src=\"missing.png\">\n");
        assert!(err.contains("markdown line 1") && err.contains("neither"), "{err}");
    }

    #[test]
    fn an_image_at_a_url_is_left_out_with_the_words_around_it_kept() {
        for markdown in [
            "before ![x](https://example.com/a.png) after\n",
            "before <img src=\"https://example.com/a.png\" width=\"10\"> after\n",
            "before <a href=\"https://lpdf.io\"><img src=\"HTTPS://example.com/a.png\"></a> after\n",
        ] {
            let nodes = nodes(markdown);
            assert_eq!(nodes.len(), 1, "{markdown}");
            assert_eq!(words(&nodes[0]), "before after", "{markdown}");
        }
        assert!(nodes("![badge](https://img.shields.io/x.svg)\n").is_empty());
        let cell = nodes("| Build |\n|---|\n| ![ok](https://img.shields.io/x.svg) passing |\n");
        assert_eq!(cell.len(), 1);
    }

    #[test]
    fn raw_html_is_left_out_and_the_words_in_it_are_kept() {
        let nodes = nodes("The user can add the sender to <Biller> here, in <b>bold</b> and <span class=\"a\">a span</span>.\n");
        assert_eq!(nodes.len(), 1);
        assert_eq!(words(&nodes[0]), "The user can add the sender to here, in bold and a span.");
    }

    #[test]
    fn an_html_block_is_a_paragraph_of_its_words_with_its_blocks_on_lines_of_their_own() {
        let readme = "<p align=\"center\">\n  <a href=\"https://lpdf.io\">\n    <b>Lpdf</b> &amp; friends\n  </a>\n</p>\n\n<h2 align=\"center\">Second</h2><p>and third</p>\n\nafter\n";
        let nodes = nodes(readme);
        assert_eq!(nodes.len(), 3);
        assert_eq!(words(&nodes[0]), "Lpdf & friends");
        let lines: Vec<String> = texts(&nodes[1]).into_iter().map(words).collect();
        assert_eq!(lines, ["Second", "and third"]);
        assert_eq!(words(&nodes[2]), "after");
    }

    #[test]
    fn a_comment_a_script_and_a_style_leave_nothing() {
        let html = "<!-- a note -->\n\n<script>alert(\"<b>\")</script>\n\n<style>p { color: red }</style>\n\none <!-- inside --> two\n";
        let nodes = nodes(html);
        assert_eq!(nodes.len(), 1);
        assert_eq!(words(&nodes[0]), "one two");
    }

    #[test]
    fn a_tag_can_run_over_lines_and_hold_a_greater_than_in_its_quotes() {
        let nodes = nodes("<div\n  title=\"a > b\"\n  align=\"center\">words</div>\n");
        assert_eq!(nodes.len(), 1);
        assert_eq!(words(&nodes[0]), "words");
    }

    #[test]
    fn an_img_is_an_image_at_the_size_of_its_width_and_height_in_pixels() {
        let size = |html: &str| {
            let nodes = nodes(html);
            assert_eq!(nodes.len(), 1, "{html}");
            assert_eq!(nodes[0].kind, NodeKind::Img, "{html}");
            assert_eq!(nodes[0].image_name.as_deref(), Some("chart"), "{html}");
            (nodes[0].width_fill, nodes[0].width_constraint, nodes[0].img_height_constraint)
        };
        assert_eq!(size("<img src=\"chart\">\n"), (true, None, None));
        assert_eq!(size("<img src=\"img/chart.png\" alt=\"a chart\" width=\"200\">\n"), (false, Some(150.0), None));
        assert_eq!(size("<IMG SRC='./img/chart.png' Height='100px' />\n"), (false, None, Some(75.0)));
        assert_eq!(size("<img src=img/chart.png width=40 height=20>\n"), (false, Some(30.0), Some(15.0)));
        // a percentage is not a length of ours, and the image fills the width as one of Markdown does
        assert_eq!(size("<img src=\"chart\" width=\"50%\">\n"), (true, None, None));
    }

    #[test]
    fn an_img_among_other_tags_stands_between_the_words_around_it() {
        let nodes = nodes("<p align=\"center\"><img src=\"chart\" width=\"80\"></p>\n\nbefore <img src=\"chart\"> after\n");
        assert_eq!(nodes.iter().map(|n| n.kind.clone()).collect::<Vec<_>>(), [NodeKind::Img, NodeKind::Text, NodeKind::Img, NodeKind::Text]);
    }

    #[test]
    fn character_references_in_raw_html_are_the_characters() {
        let nodes = nodes("<p>1 &lt; 2 &amp;&amp; 3&nbsp;&gt; 2, &#65;&#x42; &quot;q&quot; &apos;s&apos; &unknown; &amp</p>\n");
        assert_eq!(words(&nodes[0]), "1 < 2 && 3\u{A0}> 2, AB \"q\" 's' &unknown; &amp");
    }

    #[test]
    fn a_br_is_a_line_break_in_any_form() {
        for html in ["<br>", "<br/>", "<br />", "<BR>", "<Br/>", "<br class=\"x\">", "</br>"] {
            let nodes = nodes(&format!("a{html}b\n"));
            let lines: Vec<String> = texts(&nodes[0]).into_iter().map(words).collect();
            assert_eq!(lines, ["a", "b"], "{html}");
        }
    }

    #[test]
    fn a_br_ends_the_line_of_a_paragraph_whose_lines_are_texts_that_stand_close() {
        let nodes = nodes("one<br>two<BR/>three <br /> four\n\nnext\n");
        assert_eq!(nodes.len(), 2);
        assert_eq!(nodes[0].kind, NodeKind::Column);
        assert_eq!(nodes[0].gap, 0.0);
        let lines: Vec<String> = texts(&nodes[0]).into_iter().map(words).collect();
        assert_eq!(lines, ["one", "two", "three", "four"]);
        assert_eq!(nodes[1].kind, NodeKind::Text);
    }

    #[test]
    fn two_spaces_or_a_backslash_at_the_end_of_a_line_break_it_as_a_br_does() {
        for markdown in ["one  \ntwo\n", "one\\\ntwo\n", "one<br>two\n", "one   \n  two\n"] {
            let nodes = nodes(markdown);
            assert_eq!(nodes.len(), 1, "{markdown:?}");
            assert_eq!((nodes[0].kind.clone(), nodes[0].gap), (NodeKind::Column, 0.0), "{markdown:?}");
            let lines: Vec<String> = texts(&nodes[0]).into_iter().map(words).collect();
            assert_eq!(lines, ["one", "two"], "{markdown:?}");
        }
    }

    #[test]
    fn a_newline_alone_is_a_space_and_one_space_before_it_is_too() {
        for markdown in ["one\ntwo\n", "one \ntwo\n"] {
            let nodes = nodes(markdown);
            assert_eq!((nodes[0].kind.clone(), words(&nodes[0])), (NodeKind::Text, "one two".to_string()), "{markdown:?}");
        }
    }

    #[test]
    fn a_hard_break_at_the_end_of_a_block_breaks_nothing_and_the_next_block_is_apart() {
        let nodes = nodes("one  \n\ntwo\\\n");
        assert_eq!(nodes.iter().map(|n| (n.kind.clone(), words(n))).collect::<Vec<_>>(),
            [(NodeKind::Text, "one".to_string()), (NodeKind::Text, "two\\".to_string())]);
    }

    #[test]
    fn a_hard_break_in_a_heading_is_a_space() {
        let nodes = nodes("one  \ntwo\n===\n");
        assert_eq!(words(&nodes[0]), "one two");
        assert_eq!(nodes[0].bookmarks[0].label, "one two");
    }

    #[test]
    fn a_hard_break_in_a_list_item_a_quote_and_a_run_of_strong_text_breaks_the_line_there() {
        let nodes = nodes("- an item  \n  with a break\n\n> a quote\\\n> with a break\n\n**strong  \nacross**\n");
        let item: Vec<String> = texts(&nodes[0].children[0]).into_iter().map(words).collect();
        assert_eq!(item, ["an item", "with a break"]);
        let quote: Vec<String> = texts(&nodes[1]).into_iter().map(words).collect();
        assert_eq!(quote, ["a quote", "with a break"]);
        let strong = texts(&nodes[2]);
        assert_eq!(strong.iter().map(|line| words(line)).collect::<Vec<_>>(), ["strong", "across"]);
        assert!(strong.iter().all(|line| line.text_runs[0].font.as_deref() == Some("Helvetica-Bold")));
    }

    #[test]
    fn two_spaces_in_the_cell_of_a_table_or_in_a_code_span_are_not_a_break() {
        let nodes = nodes("| a |\n|---|\n| one  two |\n\n`one  \ntwo`\n");
        let cell = texts(&nodes[0].children[1].children[0].children[0]);
        assert_eq!(cell.iter().map(|text| words(text)).collect::<Vec<_>>(), ["one two"]);
        assert_eq!(nodes[1].kind, NodeKind::Text);
    }

    #[test]
    fn a_br_keeps_the_styles_of_the_words_around_it_and_the_rules_of_a_paragraph() {
        let nodes = nodes_in(&document("", r#"<markdown-styles><p font-size="14pt" padding="s"/></markdown-styles>"#, "**one**<br>*two*\n"));
        assert_eq!(nodes[0].kind, NodeKind::Column);
        assert_eq!(nodes[0].gap, 0.0);
        assert_eq!(nodes[0].padding, [4.0; 4]);
        let lines = texts(&nodes[0]);
        assert_eq!(lines.len(), 2);
        assert!(lines.iter().all(|line| line.font_size == 14.0));
        assert_eq!(lines[0].text_runs[0].font.as_deref(), Some("Helvetica-Bold"));
        assert_eq!(lines[1].text_runs[0].font.as_deref(), Some("Helvetica-Oblique"));
    }

    #[test]
    fn breaks_in_a_row_or_at_the_ends_of_a_block_make_no_empty_line() {
        let nodes = nodes("<br>one<br><br>two<br>\n");
        let lines: Vec<String> = texts(&nodes[0]).into_iter().map(words).collect();
        assert_eq!(lines, ["one", "two"]);
    }

    #[test]
    fn a_br_in_a_table_cell_puts_the_words_after_it_on_a_line_of_their_own() {
        let nodes = nodes("| Name | Note |\n|---|---|\n| **Engine**<br>`sync` | first<br/>second<br />third |\n");
        let row = &nodes[0].children[1];
        let cells: Vec<Vec<String>> = row.children.iter().map(|cell| texts(cell).into_iter().map(words).collect()).collect();
        assert_eq!(cells, [vec!["Engine", "sync"], vec!["first", "second", "third"]]);
    }

    #[test]
    fn a_br_in_a_list_item_or_a_quote_breaks_the_line_there() {
        let nodes = nodes("- an item<br>with a break\n- <br>starts\n\n> a quote<br>with a break\n");
        let item: Vec<String> = texts(&nodes[0].children[0]).into_iter().map(words).collect();
        assert_eq!(item, ["an item", "with a break"]);
        let starts: Vec<String> = texts(&nodes[0].children[1]).into_iter().map(words).collect();
        assert_eq!(starts, ["starts"]);
        let quote: Vec<String> = texts(&nodes[1]).into_iter().map(words).collect();
        assert_eq!(quote, ["a quote", "with a break"]);
    }

    #[test]
    fn a_br_in_a_heading_is_a_space_and_one_on_a_line_of_its_own_breaks_nothing() {
        let heading = nodes("# one<br>two\n");
        assert_eq!(words(&heading[0]), "one two");
        assert_eq!(heading[0].bookmarks[0].label, "one two");
        let apart = nodes("fine\n\n<br>\n\ntext\n");
        assert_eq!(apart.iter().map(words).collect::<Vec<_>>(), ["fine", "text"]);
    }

    #[test]
    fn what_is_not_a_tag_is_not_raw_html() {
        for markdown in ["`<Biller>` here\n", "\\<Biller> here\n", "&lt;Biller&gt; here\n", "<https://lpdf.io> here\n", "1 < 2 and 3 > 2\n"] {
            assert!(parse(&document("", "", markdown)).is_ok(), "{markdown}");
        }
    }

    #[test]
    fn raw_html_in_a_list_a_quote_and_a_table_keeps_its_words() {
        let nodes = nodes("- <b>item</b><br>two\n\n> <i>quoted</i>\n\n| A |\n|---|\n| <u>cell</u> |\n");
        let item: Vec<String> = texts(&nodes[0].children[0]).into_iter().map(words).collect();
        assert_eq!(item, ["item", "two"]);
        assert_eq!(words(texts(&nodes[1])[0]), "quoted");
        assert_eq!(words(texts(&nodes[2].children[1].children[0])[0]), "cell");
    }

    #[test]
    fn a_dollar_sign_is_text_whatever_stands_between_two_of_them() {
        let nodes = nodes("It costs $5 or $6 in all, from $1M—$10M, or $x^2$.\n");
        assert_eq!(words(&nodes[0]), "It costs $5 or $6 in all, from $1M—$10M, or $x^2$.");
    }

    #[test]
    fn dollar_signs_in_the_cells_of_a_table_are_text() {
        let nodes = nodes("| Tier | Price | Band |\n|---|---|---|\n| Business | $299/yr | $1M—$10M |\n| Scale | $999/yr | Over $10M |\n");
        assert_eq!(nodes.len(), 1, "a table is one block");
    }

    #[test]
    fn front_matter_is_not_drawn() {
        let nodes = nodes("---\ntitle: Notes\nauthor: Me\n---\n\nBody\n");
        assert_eq!(nodes.len(), 1);
        assert_eq!(words(&nodes[0]), "Body");
    }

    #[test]
    fn a_code_block_keeps_its_spaces_and_lines_and_ignores_the_language() {
        let nodes = nodes("```rust\nfn main() {\n    run();\n}\n```\n");
        assert_eq!(nodes[0].kind, NodeKind::Column);
        let text = &nodes[0].children[0];
        assert_eq!(text.text_runs[0].text, "fn main() {\n    run();\n}");
        assert_eq!(nodes[0].font, "Courier");
    }

    #[test]
    fn an_indented_block_is_code_too_and_a_first_empty_line_is_kept() {
        let nodes = nodes("text\n\n    a\n\n    b\n");
        assert_eq!(nodes[1].children[0].text_runs[0].text, "a\n\nb");
    }

    #[test]
    fn a_bullet_list_and_a_number_list_are_lists_that_nest() {
        let nodes = nodes("- one\n- two\n  - nested\n\n3. three\n4. four\n");
        let all: Vec<String> = nodes.iter().flat_map(|n| texts(n)).map(words).collect();
        // a number list writes its numbers, a bullet list draws shapes
        assert_eq!(all, ["one", "two", "nested", "3.", "three", "4.", "four"]);
        // `lists::lower` made columns and rows of them, a marker beside each item
        assert!(nodes[0].children.iter().all(|item| item.kind == NodeKind::Row));
        let numbers: Vec<String> = nodes[1].children.iter().map(|item| words(texts(item)[0])).collect();
        assert_eq!(numbers, ["3.", "4."]);
    }

    #[test]
    fn a_quote_has_a_bar_beside_each_of_its_blocks() {
        let nodes = nodes("> one\n>\n> two\n");
        assert_eq!(nodes[0].kind, NodeKind::Table);
        assert_eq!(nodes[0].table_cols, "3pt 1fr");
        let rows = &nodes[0].children;
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].children[0].background.as_deref(), Some("#737373"));
        assert_eq!(words(texts(&rows[1])[0]), "two");
        assert_eq!(texts(&rows[0])[0].text_color.as_deref(), Some("#737373"));
    }

    /// A document with `tokens` before its assets, a `<markdown-styles>` of `styles` and a one-line quote.
    fn quote_in(tokens: &str, styles: &str) -> String {
        document("", styles, "> one\n").replacen(r#"<lpdf version="1">"#, &format!(r#"<lpdf version="1">{tokens}"#), 1)
    }

    /// The columns of the table a one-line quote is written as: the bar, then the block.
    fn quote_cols(tokens: &str, bar_width: &str) -> String {
        let styles = format!(r#"<markdown-styles><quote bar-width="{bar_width}"/></markdown-styles>"#);
        nodes_in(&quote_in(tokens, &styles))[0].table_cols.clone()
    }

    #[test]
    fn a_quote_bar_takes_each_slot_of_the_space_row() {
        for (slot, width) in [("xs", 2), ("s", 4), ("m", 8), ("l", 14), ("xl", 20), ("xxl", 32)] {
            assert_eq!(quote_cols("", slot), format!("{width}pt 1fr"), "bar-width=\"{slot}\"");
        }
    }

    #[test]
    fn a_quote_bar_takes_an_alias_of_a_slot_and_follows_a_redefined_space_row() {
        let alias = r#"<tokens><aliases><alias name="wide" value="xl"/></aliases></tokens>"#;
        assert_eq!(quote_cols(alias, "wide"), "20pt 1fr");
        let redefined = r#"<tokens><space xs="1pt" s="2pt" m="50pt" l="100pt" xl="200pt" xxl="400pt"/></tokens>"#;
        assert_eq!(quote_cols(redefined, "m"), "50pt 1fr");
        assert_eq!(quote_cols(redefined, "xxl"), "400pt 1fr");
    }

    #[test]
    fn a_quote_bar_still_takes_a_length() {
        assert_eq!(quote_cols("", "37pt"), "37pt 1fr");
        assert_eq!(quote_cols("", "4.5pt"), "4.5pt 1fr");
        assert_eq!(quote_cols("", "0"), "0pt 1fr");
    }

    #[test]
    fn a_quote_bar_that_is_neither_a_slot_nor_a_length_is_an_error_that_names_it() {
        let styles = r#"<markdown-styles><quote bar-width="wide"/></markdown-styles>"#;
        let err = parse(&quote_in("", styles)).unwrap_err();
        assert!(err.contains("the quote rule: bar-width: invalid space value: 'wide'"), "{err}");
    }

    #[test]
    fn a_rule_value_that_does_not_read_names_its_rule_once() {
        for (rule, attribute, value) in [("quote", "padding", "2cm"), ("quote", "bar-width", "wide"), ("h1", "font-size", "huge")] {
            let styles = format!(r#"<markdown-styles><{rule} {attribute}="{value}"/></markdown-styles>"#);
            let err = parse(&quote_in("", &styles)).unwrap_err();
            assert_eq!(err.matches(&format!("the {rule} rule")).count(), 1, "{err}");
            assert!(err.contains(&format!("the {rule} rule: ")) && err.contains(&format!("'{value}'")), "{err}");
        }
        let err = parse(&quote_in("", r#"<markdown-styles><quote padding="2cm"/></markdown-styles>"#)).unwrap_err();
        assert!(err.contains("the quote rule: padding: invalid space value: '2cm'"), "{err}");
        assert!(err.contains("or a length in pt, mm or in"), "{err}");
    }

    #[test]
    fn a_quote_bar_takes_a_length_in_mm_and_in() {
        assert_eq!(quote_cols("", "1in"), "72pt 1fr");
        assert_eq!(quote_cols("", "0.5in"), "36pt 1fr");
        let bar = quote_cols("", "2mm");
        assert!(bar.starts_with("5.66") && bar.ends_with("pt 1fr"), "{bar}");
    }

    #[test]
    fn the_rules_of_a_markdown_take_lengths_in_mm_and_in() {
        for (rule, attribute) in [
            ("h1", "padding"), ("h1", "font-size"), ("quote", "padding"), ("quote", "radius"), ("li", "gap"), ("li", "indent"),
            ("code", "padding"), ("code", "radius"), ("hr", "thickness"), ("th", "padding"), ("td", "padding"),
        ] {
            for value in ["2mm", "0.1in"] {
                let styles = format!(r#"<markdown-styles><{rule} {attribute}="{value}"/></markdown-styles>"#);
                let read = parse(&quote_in("", &styles));
                assert!(read.is_ok(), "{rule} {attribute}=\"{value}\": {:?}", read.err());
            }
        }
    }

    #[test]
    fn a_table_has_a_header_row_and_takes_the_alignment_of_each_column() {
        let nodes = nodes("| Name | Qty | Mid |\n|:-----|----:|:---:|\n| Pen | 2 | x |\n");
        assert_eq!(nodes[0].kind, NodeKind::Table);
        assert_eq!(nodes[0].table_cols, "auto auto auto");
        let head = &nodes[0].children[0];
        assert_eq!(head.kind, NodeKind::TableHead);
        assert_eq!(head.children.iter().map(|c| words(texts(c)[0])).collect::<Vec<_>>(), ["Name", "Qty", "Mid"]);
        assert_eq!(head.children.iter().map(|c| texts(c)[0].text_align.clone()).collect::<Vec<_>>(),
            [crate::parse::TextAlign::Left, crate::parse::TextAlign::Right, crate::parse::TextAlign::Center]);
        assert_eq!(texts(&head.children[0])[0].font, "Helvetica-Bold");
        assert_eq!(nodes[0].children[1].kind, NodeKind::TableRow);
    }

    #[test]
    fn a_footnote_is_a_note_at_its_reference_and_a_missing_definition_is_an_error() {
        let nodes = nodes("Claim.[^1]\n\n[^1]: The note.\n");
        assert_eq!(nodes.len(), 1);
        let note = nodes[0].text_runs.iter().find_map(|r| r.footnote.as_ref()).expect("a footnote run");
        assert_eq!(note.runs[0].text, "The note.");
        let err = error("one\n\nClaim.[^2]\n");
        assert!(err.contains("markdown line 3") && err.contains("[^2]") && err.contains("no definition"), "{err}");
    }

    #[test]
    fn a_footnote_in_a_table_cell_is_an_error() {
        let err = error("| a |\n|---|\n| b[^1] |\n\n[^1]: n\n");
        assert!(err.contains("markdown line 3") && err.contains("table"), "{err}");
    }

    /// The checkbox of each item of a list: `Some(true)` for a tick, `Some(false)` for an open box, and none for the
    /// bullet or the number of the other items.
    fn boxes(list: &Node) -> Vec<Option<bool>> {
        list.children
            .iter()
            .map(|item| {
                let marker = &item.children[0];
                marker.children.first().and_then(|shape| shape.shape()).filter(|shape| shape.kind == crate::parse::ShapeKind::Checkbox)
                    .map(|shape| shape.tick.is_some())
            })
            .collect()
    }

    #[test]
    fn a_task_item_is_an_item_whose_marker_is_a_checkbox_that_is_ticked_when_it_is_checked() {
        let nodes = nodes("- [ ] open\n- [x] done\n- [X] done too\n- plain\n");
        assert_eq!(boxes(&nodes[0]), [Some(false), Some(true), Some(true), None]);
        let words: Vec<String> = nodes[0].children.iter().map(|item| self::words(texts(&item.children[1])[0])).collect();
        assert_eq!(words, ["open", "done", "done too", "plain"]);
    }

    #[test]
    fn a_loose_task_item_and_a_nested_one_are_checkboxes_too() {
        let nodes = nodes("- [ ] one\n\n- [x] two\n");
        assert_eq!(boxes(&nodes[0]), [Some(false), Some(true)]);
        let nested = nodes_in(&document("", "", "- [x] outer\n  - [ ] inner\n  - plain\n"));
        assert_eq!(boxes(&nested[0]), [Some(true)]);
        let inner = &nested[0].children[0].children[1].children[1];
        assert_eq!(boxes(inner), [Some(false), None]);
    }

    #[test]
    fn a_task_marker_that_is_not_at_the_start_of_an_item_is_text() {
        let nodes = nodes("- todo [ ] here\n\nplain [x] text\n");
        assert_eq!(boxes(&nodes[0]), [None]);
        assert_eq!(words(&nodes[1]), "plain [x] text");
    }

    #[test]
    fn the_tick_of_a_checkbox_takes_the_color_of_the_words_and_the_outline_the_line_color() {
        let nodes = nodes_in(&document("", r##"<markdown-styles><p color="#cc0000"/></markdown-styles>"##, "- [x] done\n"));
        let shape = nodes[0].children[0].children[0].children[0].shape().expect("a shape").clone();
        assert_eq!(shape.stroke.as_deref(), Some("#737373"));
        assert_eq!(shape.tick.as_deref(), Some("#cc0000"));
        assert_eq!(shape.fill, None);
    }

    #[test]
    fn the_indent_of_the_xml_does_not_make_a_code_block() {
        let xml = document("", "", "\n        # Title\n\n        text\n");
        let nodes = nodes_in(&xml);
        assert_eq!(nodes.iter().map(|n| words(n)).collect::<Vec<_>>(), ["Title", "text"]);
    }

    #[test]
    fn dedent_leaves_blank_lines_empty_and_keeps_the_indent_beyond_the_common_one() {
        assert_eq!(dedent("  a\n\n    b\n  "), "a\n\n  b\n");
    }

    #[test]
    fn the_gap_is_the_space_between_the_blocks_of_the_section() {
        let mut doc = parse(&document(r#"gap="10pt""#, "", "a\n\nb\n")).unwrap();
        assert_eq!(doc.section_layouts()[0].gap, 10.0);
        let mut doc = parse(&document("", "", "a\n")).unwrap();
        assert_eq!(doc.section_layouts()[0].gap, 14.0);
    }

    #[test]
    fn the_margin_and_the_font_of_the_markdown_are_its_own() {
        let mut doc = parse(&document(r##"margin="20pt 30pt" font="Times-Roman" font-size="12pt" color="#ff0000""##, "", "a\n")).unwrap();
        let layout = doc.section_layouts().remove(0);
        assert_eq!(layout.margin, [20.0, 30.0, 20.0, 30.0]);
        assert_eq!((layout.children[0].font.as_str(), layout.children[0].font_size), ("Times-Roman", 12.0));
        assert_eq!(layout.children[0].text_color.as_deref(), Some("#ff0000"));
    }

    #[test]
    fn inline_rules_override_the_defaults_one_attribute_at_a_time() {
        let styles = r##"<markdown-styles><h1 color="#ff0000"/><p font-size="l"/></markdown-styles>"##;
        let nodes = nodes_in(&document("", styles, "# T\n\np\n"));
        // the color is new; the size and bold of the default h1 stay
        assert_eq!((nodes[0].text_color.as_deref(), nodes[0].font_size, nodes[0].font.as_str()), (Some("#ff0000"), 20.0, "Helvetica-Bold"));
        assert_eq!(nodes[1].font_size, 14.0);
    }

    #[test]
    fn a_rule_has_the_box_of_its_element_around_the_words() {
        let styles = r##"<markdown-styles><p background="#eeeeee" padding="s"/></markdown-styles>"##;
        let nodes = nodes_in(&document("", styles, "p\n"));
        assert_eq!((nodes[0].kind.clone(), nodes[0].background.as_deref(), nodes[0].padding), (NodeKind::Column, Some("#eeeeee"), [4.0; 4]));
        assert_eq!(words(&nodes[0].children[0]), "p");
    }

    #[test]
    fn a_rule_that_is_not_one_or_an_attribute_it_does_not_take_is_an_error() {
        let err = parse(&document("", "<markdown-styles><h7/></markdown-styles>", "a")).unwrap_err();
        assert!(err.contains("<h7>") && err.contains("unknown rule"), "{err}");
        let err = parse(&document("", r#"<markdown-styles><em href="x"/></markdown-styles>"#, "a")).unwrap_err();
        assert!(err.contains("<em>") && err.contains("unknown attribute 'href'"), "{err}");
    }

    #[test]
    fn a_rule_value_that_does_not_read_is_an_error_when_the_document_is() {
        let err = parse(&document("", r#"<markdown-styles><h1 font-size="huge"/></markdown-styles>"#, "a")).unwrap_err();
        assert!(err.contains("the h1 rule") && err.contains("huge"), "{err}");
    }

    #[test]
    fn a_styles_file_is_laid_under_the_inline_rules_and_over_the_defaults() {
        let xml = document("", r##"<markdown-styles src="styles.xml"><h2 color="#00ff00"/></markdown-styles>"##, "# a\n\n## b\n");
        let file = r##"<markdown-styles><h1 color="#ff0000"/><h2 color="#0000ff" font-size="l"/></markdown-styles>"##;
        let mut resources = Resources::default();
        resources.markdown_styles.insert("styles.xml".into(), file.into());
        let nodes = parse_with(&xml, &resources).unwrap().section_layouts().remove(0).children;
        assert_eq!(nodes[0].text_color.as_deref(), Some("#ff0000"));
        assert_eq!((nodes[1].text_color.as_deref(), nodes[1].font_size), (Some("#00ff00"), 14.0));
    }

    #[test]
    fn a_value_of_the_wrong_type_in_a_styles_file_is_an_error_that_names_the_file() {
        let xml = document("", r#"<markdown-styles src="styles.xml"/>"#, "# a\n");
        let mut resources = Resources::default();
        resources.markdown_styles.insert("styles.xml".into(), r#"<markdown-styles><h1 bold="1"/></markdown-styles>"#.into());
        let err = parse_with(&xml, &resources).unwrap_err();
        assert!(err.contains("markdown-styles file 'styles.xml': <h1> at line 1, col "), "{err}");
        assert!(err.ends_with(r#": bold must be true or false, not "1""#), "{err}");
    }

    #[test]
    fn a_styles_file_that_was_not_loaded_is_an_error_that_says_so() {
        let err = parse(&document("", r#"<markdown-styles src="styles.xml"/>"#, "a")).unwrap_err();
        assert!(err.contains("src=\"styles.xml\"") && err.contains("did not load"), "{err}");
    }

    #[test]
    fn the_markdown_comes_from_the_data_and_a_document_with_no_data_shows_its_inline_text() {
        let xml = r#"<lpdf version="1"><document><section><markdown>
            <markdown-content data-value="body"><![CDATA[# Fallback]]></markdown-content></markdown></section></document></lpdf>"#;
        let mut doc = parse(xml).unwrap();
        crate::data::apply(&mut doc, crate::data::parse(r##"{"body": "# From data\n\ntext"}"##).unwrap()).unwrap();
        let nodes = doc.section_layouts().remove(0).children;
        assert_eq!(nodes.iter().map(words).collect::<Vec<_>>(), ["From data", "text"]);
        assert_eq!(nodes[0].bookmarks[0].id, "from-data");

        assert_eq!(parse(xml).unwrap().section_layouts()[0].children.iter().map(words).collect::<Vec<_>>(), ["Fallback"]);

        let mut doc = parse(xml).unwrap();
        crate::data::apply(&mut doc, crate::data::parse(r#"{"other": 1}"#).unwrap()).unwrap();
        assert!(doc.section_layouts()[0].children.is_empty());
    }

    #[test]
    fn data_that_is_not_a_string_is_an_error_that_names_the_path() {
        let xml = r#"<lpdf version="1"><document><section><markdown>
            <markdown-content data-value="body"/></markdown></section></document></lpdf>"#;
        let mut doc = parse(xml).unwrap();
        let err = crate::data::apply(&mut doc, crate::data::parse(r#"{"body": 3}"#).unwrap()).unwrap_err();
        assert!(err.contains("data-value=\"body\"") && err.contains("a number"), "{err}");
    }

    #[test]
    fn markdown_from_the_data_is_read_for_its_errors_like_markdown_written_inline() {
        let xml = r#"<lpdf version="1"><document><section><markdown>
            <markdown-content data-value="body"/></markdown></section></document></lpdf>"#;
        let mut doc = parse(xml).unwrap();
        let err = crate::data::apply(&mut doc, crate::data::parse(r#"{"body": "ok\n\n![x](missing.png)"}"#).unwrap()).unwrap_err();
        assert!(err.contains("markdown line 3") && err.contains("neither"), "{err}");
    }

    #[test]
    fn a_section_has_a_layout_or_a_markdown_and_not_both_and_a_markdown_needs_its_content() {
        let both = r#"<lpdf version="1"><document><section><layout/><markdown><markdown-content/></markdown></section></document></lpdf>"#;
        assert!(parse(both).unwrap_err().contains("not both"));
        let both = r#"<lpdf version="1"><document><section><markdown><markdown-content/></markdown><layout/></section></document></lpdf>"#;
        assert!(parse(both).unwrap_err().contains("not both"));
        let bare = r#"<lpdf version="1"><document><section><markdown/></section></document></lpdf>"#;
        assert!(parse(bare).unwrap_err().contains("needs a <markdown-content>"));
        let odd = r#"<lpdf version="1"><document><section><markdown><text/></markdown></section></document></lpdf>"#;
        assert!(parse(odd).unwrap_err().contains("unexpected child <text>"));
    }

    #[test]
    fn layers_paint_over_and_under_the_markdown_where_they_are_written() {
        let xml = r##"<lpdf version="1"><document><section>
            <layer><rect x="0pt" y="0pt" width="10pt" height="10pt" fill="#000000"/></layer>
            <markdown><markdown-content>hi</markdown-content></markdown>
            <layer><rect x="0pt" y="0pt" width="10pt" height="10pt" fill="#000000"/></layer>
            </section></document></lpdf>"##;
        let layout = parse(xml).unwrap().section_layouts().remove(0);
        assert_eq!((layout.underlays.len(), layout.overlays.len()), (1, 1));
    }

    #[test]
    fn a_tree_reads_a_markdown_as_xml_does() {
        let tree = r##"{"version":1,"type":"document","nodes":[{"type":"section","nodes":[{"type":"markdown","attrs":{"gap":"8pt"},"nodes":[
            {"type":"markdown-styles","attrs":{},"nodes":[{"type":"h1","attrs":{"color":"#ff0000"}}]},
            {"type":"markdown-content","attrs":{},"nodes":["    # Title\n\n    text"]}]}]}]}"##;
        let mut doc = crate::parse::parse_tree(tree).unwrap();
        let layout = doc.section_layouts().remove(0);
        assert_eq!(layout.gap, 8.0);
        assert_eq!(layout.children.iter().map(words).collect::<Vec<_>>(), ["Title", "text"]);
        assert_eq!(layout.children[0].text_color.as_deref(), Some("#ff0000"));
    }

    #[test]
    fn the_default_template_and_styles_are_documents_the_engine_reads() {
        let mut doc = parse(default_template()).unwrap();
        assert_eq!(doc.section_layouts().len(), 1);
        let styles = roxmltree::Document::parse(default_styles()).unwrap();
        assert_eq!(styles.root_element().tag_name().name(), "markdown-styles");
    }

    /// The rules a file of styles writes, by name.
    fn rule_names(styles: &str) -> Vec<String> {
        let doc = roxmltree::Document::parse(styles).unwrap();
        doc.root_element().children().filter(|n| n.is_element()).map(|n| n.tag_name().name().to_string()).collect()
    }

    /// The font size of each of the headings a file of styles writes, h1 to h6.
    fn heading_sizes(styles: &str) -> Vec<String> {
        let doc = roxmltree::Document::parse(styles).unwrap();
        (1..=6)
            .map(|level| {
                let rule = doc.root_element().children().find(|n| n.tag_name().name() == format!("h{level}")).unwrap();
                rule.attribute("font-size").unwrap().to_string()
            })
            .collect()
    }

    #[test]
    fn every_look_has_the_headings_on_the_one_scale_and_sans_is_the_default() {
        let scale = ["20pt", "15.5pt", "13pt", "12pt", "11pt", "10pt"];
        assert_eq!(heading_sizes(default_styles()), scale);
        for preset in style_presets() {
            assert_eq!(heading_sizes(preset.styles), scale, "the headings of {}", preset.name);
        }
        assert_eq!(style_presets()[0].name, "sans");
        assert_eq!(style_presets()[0].styles, default_styles(), "the sans look is the default one, to copy");
    }

    #[test]
    fn a_preset_is_a_file_of_styles_the_engine_reads_with_a_rule_for_each_rule_of_the_default() {
        let default = rule_names(default_styles());
        let mut names = Vec::new();
        for preset in style_presets() {
            assert!(!preset.label.is_empty() && !preset.description.is_empty(), "{} has words to offer it", preset.name);
            assert_eq!(rule_names(preset.styles), default, "{} writes the rules the default does, in its order", preset.name);
            let inline = &preset.styles[preset.styles.find("<markdown-styles>").unwrap()..];
            let mut doc = parse(&document("", inline, "# a\n\n`b`\n\n> c\n\n---\n\n| d |\n|---|\n| e |\n")).unwrap();
            assert!(!doc.section_layouts()[0].children.is_empty(), "{}", preset.name);
            names.push(preset.name);
        }
        names.sort();
        names.dedup();
        assert_eq!(names.len(), style_presets().len(), "the names of the presets differ");
    }

    #[test]
    fn the_default_template_renders_a_file_from_the_data_it_is_given() {
        let mut doc = parse(default_template()).unwrap();
        crate::data::apply(&mut doc, crate::data::parse(r##"{"markdown": "# Hello\n\nworld"}"##).unwrap()).unwrap();
        let layout = doc.section_layouts().remove(0);
        assert_eq!(layout.children.iter().map(words).collect::<Vec<_>>(), ["Hello", "world"]);
        assert_eq!(layout.margin, [54.0; 4]);
    }

    #[test]
    fn a_long_markdown_renders_to_a_pdf_on_several_pages_with_the_gap_between_blocks() {
        let body: String = (1..=120).map(|n| format!("Paragraph number {n} of the long text.\n\n")).collect();
        let xml = document("", "", &body);
        let pdf = crate::LpdfEngine::render_xml_to_pdf_bytes(&xml).unwrap();
        assert!(pdf.starts_with(b"%PDF"));
        let pages = crate::layout::layout_document(&parse(&xml).unwrap().section_layouts()).unwrap();
        assert!(pages.len() > 2, "{} pages", pages.len());
    }

    #[test]
    fn markdown_does_not_change_a_document_without_it() {
        // the gap of a layout is none, as before
        let xml = r#"<lpdf version="1"><document><section><layout><text>a</text></layout></section></document></lpdf>"#;
        assert_eq!(parse(xml).unwrap().section_layouts()[0].gap, 0.0);
    }
    #[test]
    fn a_file_gives_its_text_and_the_fields_of_its_front_matter_as_data() {
        let file = "---\ntitle: \"Release notes\"\nauthor: Me\ntags:\n  - a\n  - b\n# a comment\nmarkdown: ignored\n---\n\n# Body\n";
        let data: Value = serde_json::from_str(&file_data(file)).unwrap();
        assert_eq!(data["title"], "Release notes");
        assert_eq!(data["author"], "Me");
        assert_eq!(data["markdown"], file);
        assert!(data.get("tags").is_none());
        let plain: Value = serde_json::from_str(&file_data("# Body")).unwrap();
        assert_eq!(plain, serde_json::json!({ "markdown": "# Body" }));
    }

    #[test]
    fn a_file_lists_its_relative_images_once_each_and_not_the_urls() {
        let file = "![a](img/a.png) and ![b](./b.jpg) and ![a again](img/a.png) and ![u](https://x.org/u.png)\n";
        assert_eq!(file_images(file), ["img/a.png", "./b.jpg"]);
    }

    #[test]
    fn a_file_lists_the_images_of_its_img_tags_too() {
        let file = "<p align=\"center\">\n  <img\n    src=\"logo.svg\" width=\"80\">\n</p>\n\nand <img src='img/a.png'> or ![a](img/a.png) or <img src=\"https://x.org/u.png\"> or <img alt=\"none\">\n";
        assert_eq!(file_images(file), ["logo.svg", "img/a.png"]);
    }

    #[test]
    fn the_images_of_a_file_are_declared_in_the_assets_of_the_template() {
        let srcs = vec!["img/a.png".to_string(), "b.jpg".to_string()];
        let declared = declare_images(default_template(), &srcs).unwrap();
        assert!(declared.contains(r#"<assets><image name="markdown-image-1" src="img/a.png"/><image name="markdown-image-2" src="b.jpg"/></assets>"#), "{declared}");
        // an assets element of its own gets them too, empty or not
        let own = r#"<lpdf version="1"><assets><image name="logo" src="logo.png"/></assets><document/></lpdf>"#;
        let declared = declare_images(own, &srcs).unwrap();
        assert!(declared.contains(r#"src="logo.png"/><image name="markdown-image-1" src="img/a.png"/><image name="markdown-image-2" src="b.jpg"/></assets>"#), "{declared}");
        let empty = r#"<lpdf version="1"><assets/><document/></lpdf>"#;
        assert!(declare_images(empty, &srcs).unwrap().contains(r#"<assets><image name="markdown-image-1""#));
        // one the template declares is not declared twice
        let again = r#"<lpdf version="1"><assets><image name="a" src="img/a.png"/></assets><document/></lpdf>"#;
        let declared = declare_images(again, &srcs).unwrap();
        assert!(declared.contains(r#"name="markdown-image-2""#) && !declared.contains(r#"src="img/a.png"/><image name="markdown-image-1""#), "{declared}");
        assert_eq!(declare_images(again, &[]).unwrap(), again);
    }

    #[test]
    fn a_file_with_its_images_declared_is_a_document_that_renders_them() {
        let file = "# T\n\n![a chart](img/chart.png)\n";
        let template = declare_images(default_template(), &file_images(file)).unwrap();
        let mut doc = parse(&template).unwrap();
        crate::data::apply(&mut doc, crate::data::parse(&file_data(file)).unwrap()).unwrap();
        let kinds: Vec<NodeKind> = doc.section_layouts().remove(0).children.iter().map(|n| n.kind.clone()).collect();
        assert_eq!(kinds, [NodeKind::Text, NodeKind::Img]);
    }

    // ── Depth ─────────────────────────────────────────────────────────────────

    /// `n` quotes around `inner`, on one line.
    fn quotes_around(n: usize, inner: &str) -> String {
        format!("{}{inner}", "> ".repeat(n))
    }

    /// `n` bullet lists, each in the item of the one before, a line each, with `inner` as the words of the last item.
    fn lists_around(n: usize, inner: &str) -> String {
        (0..n)
            .map(|i| format!("{}- {}", "  ".repeat(i), if i + 1 == n { inner } else { "item" }))
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// `markdown` behind a paragraph, so that it begins on line 3.
    fn behind_a_paragraph(markdown: &str) -> String {
        format!("first\n\n{markdown}")
    }

    /// The depth error of a quote, a list item or a block of the Markdown, which names the Markdown's line and what a
    /// Markdown may hold.
    fn assert_too_deep(error: &str, line: usize, what: &str) {
        let start = format!(
            "markdown line {line}: {what} is nested too deep: a Markdown nests 31 quotes or 47 list items in one another \
            at most, and fewer of each in a mix, since a document nests 100 levels at most and a quote counts 3 of them \
            and a list item 2"
        );
        assert!(error.contains(&start), "{error}");
    }

    #[test]
    fn a_markdown_whose_deepest_element_is_at_level_100_renders() {
        // The <markdown> is level 4. A quote adds 3 levels, a table, a row and a cell, and a list item adds 2.
        for (markdown, deepest) in [
            // the cell of the 31st quote is level 97, then the list, its item, and the text
            (quotes_around(31, "- deep"), "a text"),
            // the item of the 47th list is level 98, then the text and its bold span
            (lists_around(47, "**deep**"), "a span"),
            // a quote and a list item, 19 times: level 99, then the text
            ("> - ".repeat(19) + "deep", "a text"),
        ] {
            let found = nodes(&behind_a_paragraph(&markdown));
            assert_eq!(found.len(), 2, "{deepest}: {markdown}");
        }
    }

    #[test]
    fn a_block_with_an_element_past_level_100_is_refused_with_the_line_it_begins_on() {
        for markdown in [
            quotes_around(31, "- **deep**"),
            quotes_around(32, "deep"),
            lists_around(48, "deep"),
            "> - ".repeat(19) + "**deep**",
        ] {
            assert_too_deep(&error(&behind_a_paragraph(&markdown)), 3, "this block");
        }
    }

    #[test]
    fn a_quote_or_a_list_item_past_level_100_is_refused_on_the_line_it_begins_on() {
        assert_too_deep(&error(&behind_a_paragraph(&quotes_around(33, "deep"))), 3, "a quote");
        // each list begins a line, and the 49th is the 49th line after the paragraph's two
        assert_too_deep(&error(&behind_a_paragraph(&lists_around(49, "deep"))), 51, "a list item");
        assert_too_deep(&error(&behind_a_paragraph(&"> - ".repeat(20))), 3, "a quote");
    }

    #[test]
    fn markdown_nested_thousands_deep_is_refused_before_it_is_written() {
        assert_too_deep(&error(&quotes_around(2000, "deep")), 1, "a quote");
        assert_too_deep(&error(&lists_around(500, "deep")), 49, "a list item");
        assert_too_deep(&error(&"> - ".repeat(500)), 1, "a quote");
    }

    #[test]
    fn markdown_from_the_data_is_refused_when_the_data_is_bound() {
        let xml = r#"<lpdf version="1"><document><section><markdown>
            <markdown-content data-value="body"/></markdown></section></document></lpdf>"#;
        let bind = |body: &str| {
            let mut doc = parse(xml).unwrap();
            let data = serde_json::json!({ "body": body }).to_string();
            crate::data::apply(&mut doc, crate::data::parse(&data).unwrap())
        };
        bind(&behind_a_paragraph(&quotes_around(31, "- deep"))).unwrap();
        assert_too_deep(&bind(&behind_a_paragraph(&quotes_around(31, "- **deep**"))).unwrap_err(), 3, "this block");
        assert_too_deep(&bind(&behind_a_paragraph(&lists_around(500, "deep"))).unwrap_err(), 51, "a list item");
    }

    #[test]
    fn the_text_that_stands_in_for_the_data_is_read_with_the_document() {
        let xml = |text: &str| {
            format!(
                r#"<lpdf version="1"><document><section><markdown>
                <markdown-content data-value="body"><![CDATA[{text}]]></markdown-content></markdown></section></document></lpdf>"#
            )
        };
        parse(&xml(&quotes_around(31, "- deep"))).unwrap();
        assert_too_deep(&parse(&xml(&quotes_around(2000, "deep"))).unwrap_err(), 1, "a quote");
    }

    #[test]
    fn a_tree_refuses_a_markdown_that_nests_too_deep_as_xml_does() {
        let tree = |text: &str| {
            let content = serde_json::json!({ "type": "markdown-content", "attrs": {}, "nodes": [text] });
            let markdown = serde_json::json!({ "type": "markdown", "attrs": {}, "nodes": [content] });
            serde_json::json!({
                "version": 1, "type": "document", "attrs": {},
                "nodes": [{ "type": "section", "attrs": {}, "nodes": [markdown] }]
            })
            .to_string()
        };
        crate::parse::parse_tree(&tree(&quotes_around(31, "- deep"))).unwrap();
        assert_too_deep(&crate::parse::parse_tree(&tree(&quotes_around(2000, "deep"))).unwrap_err(), 1, "a quote");
    }

    /// `n` emphasis and strong texts in one another, around `deep`.
    fn emphasis_around(n: usize) -> String {
        format!("{}deep{}", "*a **a ".repeat(n / 2), " a** a*".repeat(n / 2))
    }

    /// `n` strikethroughs in one another, around `deep`.
    fn strikethrough_around(n: usize) -> String {
        format!("{}deep{}", "~~a ".repeat(n), " a~~".repeat(n))
    }

    #[test]
    fn emphasis_and_strikethrough_nest_100_deep_and_no_more() {
        assert_eq!(nodes(&emphasis_around(100)).len(), 1);
        assert_eq!(nodes(&strikethrough_around(100)).len(), 1);
        let start = "markdown line 3: emphasis, strong text, strikethrough and links are nested too deep: a Markdown nests \
            100 of them in one another at most";
        for markdown in [emphasis_around(102), strikethrough_around(101), emphasis_around(20_000), strikethrough_around(20_000)] {
            assert!(error(&behind_a_paragraph(&markdown)).contains(start), "{markdown:.40}");
        }
    }

    #[test]
    fn links_in_links_are_text_and_render_however_deep() {
        let markdown = format!("{}deep{}", "[a ".repeat(2000), "](u)".repeat(2000));
        assert_eq!(nodes(&markdown).len(), 1);
    }

    #[test]
    fn a_table_in_a_quote_in_a_list_renders() {
        let nodes = nodes("- > | a | b |\n  > |---|---|\n  > | 1 | 2 |\n");
        assert_eq!(nodes.len(), 1);
        assert_eq!(texts(&nodes[0]).into_iter().map(words).collect::<Vec<_>>(), ["a", "b", "1", "2"]);
    }
}
