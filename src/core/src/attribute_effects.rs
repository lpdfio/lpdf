// Does every attribute in the schema do something?
//
// The schema is what the SDKs and the docs promise. For each attribute of each element this renders a small
// document twice, without the attribute and with it, and requires the two PDFs to differ. An attribute that
// changes nothing is accepted by the parser and then ignored, which no other test notices: the snapshots
// only fail when output changes, and an ignored attribute never changes it.
//
// Three more checks keep the test honest:
// - For an enumeration or a boolean, every value but the default has to change the PDF too, so a value the
//   engine does not implement is found as well as a whole attribute.
// - What the engine does not use yet is listed in IGNORED and IGNORED_VALUES with the reason, and the test
//   requires it to stay unused: the day it is implemented the test fails, and the entry goes.
// - Every attribute of the schema has to be tested, listed in UNTESTED or be a data-binding attribute, and every
//   entry here has to name something that is in the schema, so a new attribute cannot slip through.
//
// The values to try come from the schema's own types; free text (xs:string) gets its samples from `strings`.
// How an element is exercised is in `subjects`: the document around it and what it needs to show an effect.
// `tweaks` adjusts that for single attributes, such as a radius that only shows on a background.
//
// What it does not cover: it reads XML, and the engine's JSON path shares the parser's attribute code but not
// all of it; a value that is accepted and changes the PDF only for some content (a justify that needs a fixed
// height) is found only if the document here has that content; and a PDF that differs shows that the attribute
// is used, not that it does the right thing. Data-binding attributes (data-*) are tested in data.rs.
//
// Run it with output to see every verdict:
//   cargo test --manifest-path src/core/Cargo.toml attribute_effects -- --nocapture

use std::collections::{BTreeSet, HashMap};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;

use roxmltree::{Document, Node};

// ── Verdicts the engine is known to give ──────────────────────────────────────

/// Attributes the schema declares and the engine does not use yet: `element@attribute`, and why. The test
/// requires them to have no effect; when one is implemented, the test fails and the entry is removed.
const IGNORED: &[(&str, &str)] = &[
    ("region@w", "read and not used: it is for the left and right pins, which are not implemented"),
    ("section@title", "read and not used: the outline takes its entries from bookmarks"),
    ("divider@debug", "the debug outline is drawn for boxes, and a divider is not one"),
    ("field@debug", "the debug outline is drawn for boxes, and a field is not one"),
    ("img@font", "an image is laid out as the picture alone: the attribute is read and not used"),
    ("img@font-size", "an image is laid out as the picture alone: the attribute is read and not used"),
    ("img@gap", "an image is laid out as the picture alone: the attribute is read and not used"),
    ("img@debug", "an image is laid out as the picture alone: the attribute is read and not used"),
];

/// Values of an enumeration the engine does not use yet: `element@attribute=value`, and why. Each has to stay
/// without effect, like the entries of IGNORED.
const IGNORED_VALUES: &[(&str, &str)] = &[
    (
        "region@pin=left",
        "the left and right pins are not implemented: the region stays where it is written, as a top one does when it comes first",
    ),
    (
        "region@pin=right",
        "the left and right pins are not implemented: the region stays where it is written, as a top one does when it comes first",
    ),
];

/// Attributes that change the PDF file and not what a page shows: `element@attribute`, and why. The test cannot
/// tell the two apart; these were found by reading the engine. Each has to keep changing the PDF.
const INVISIBLE: &[(&str, &str)] = &[];

/// Attributes this test cannot exercise: `element@attribute`, and why.
const UNTESTED: &[(&str, &str)] = &[
    ("lpdf@version", "selects the format; the parser accepts only 1, so there is no second value to render"),
    (
        "font@src",
        "read by the SDKs, which load the file and hand it to the engine under the font's name or ref; the engine never sees it",
    ),
    (
        "image@src",
        "read by the SDKs, which load the file and hand it to the engine under the image's name or ref; the engine never sees it",
    ),
    (
        "file@src",
        "read by the SDKs, which load the file and hand it to the engine under the file's name or ref; the engine never sees it",
    ),
    (
        "profile@src",
        "read by the SDKs, which load the ICC file and hand it to the engine under the profile's name or ref; the engine \
         never sees it",
    ),
    (
        "markdown:markdown-styles@src",
        "read by whoever renders the document, who loads the file and hands its text to the engine under the src; \
         markdown::tests::a_styles_file_is_laid_under_the_inline_rules_and_over_the_defaults covers it",
    ),
    ("column@paginate", PAGINATE),
    ("row@paginate", PAGINATE),
    ("grid@paginate", PAGINATE),
    ("frame@paginate", PAGINATE),
    ("code@paginate", PAGINATE),
    ("td@paginate", PAGINATE),
    ("list@paginate", PAGINATE),
    ("li@paginate", PAGINATE),
    ("text@paginate", PAGINATE),
    ("img@paginate", PAGINATE),
    ("barcode@paginate", PAGINATE),
    ("table@paginate", PAGINATE),
    ("text@widows", WIDOWS_AND_ORPHANS),
    ("text@orphans", WIDOWS_AND_ORPHANS),
    ("code@widows", WIDOWS_AND_ORPHANS),
    ("code@orphans", WIDOWS_AND_ORPHANS),
];

/// Why `paginate` is untested here, which is the same for every element that has it.
const PAGINATE: &str = "it moves content between pages and shows only where a page boundary falls at the box, which \
    the document here has none of; layout::tests::paginate_* cover each value";

/// Why `widows` and `orphans` are untested here.
const WIDOWS_AND_ORPHANS: &str = "they decide where a text splits between pages and show only where a page boundary falls \
    inside the text, which the document here has none of; layout::tests::widows_and_orphans_* cover them";

// ── What to try for free text ─────────────────────────────────────────────────

/// Sample values for attributes that are free text, by `element@attribute` and then by attribute name.
fn strings(id: &str, name: &str) -> Option<&'static [&'static str]> {
    let by_id: &[(&str, &[&str])] = &[
        ("table@cols", &["2fr 1fr", "100pt 1fr"]),
        ("img@name", &["other"]),
        ("img-at@name", &["other"]),
        ("font@name", &["renamed"]),
        ("image@name", &["renamed"]),
        ("color@name", &["renamed"]),
        ("spot@name", &["renamed"]),
        ("spot@ink", &["Other ink"]),
        ("gradient@name", &["renamed"]),
        ("ruling@name", &["renamed"]),
        ("section@ruling", &["paper"]),
        ("alias@name", &["renamed"]),
        ("font@ref", &["custom"]),
        ("image@ref", &["other"]),
        // The files `render` loads: `terms.txt`, `renamed.txt` and `other`, each with bytes of its own.
        ("file@name", &["renamed.txt"]),
        ("file@ref", &["other"]),
        ("file@description", &["The terms of the sale"]),
        // The press profiles `render` loads: `press` and `other`, each with bytes of its own.
        ("output@profile", &["other"]),
        ("profile@name", &["renamed"]),
        ("profile@ref", &["other"]),
        ("barcode@data", &["Another payload"]),
        // What PDF/UA reads: the subjects of a PDF/UA document set a first value, which these change.
        ("meta@lang", &["de-CH"]),
        ("img@alt", &["The company's logo", ""]),
        ("barcode@alt", &["QR code to pay this invoice", ""]),
        ("layer@alt", &["A map of the cities"]),
        ("barcode-at@data", &["Another payload"]),
        ("layer@clip", &["20pt 20pt 80pt 80pt"]),
        ("bookmark@id", &["chosen"]),
        ("span@bookmark-ref", &["target"]),
        ("text@capture", &["k"]),
        ("text@capture-ref", &["k"]),
        ("text@capture-fallback", &["Soon"]),
        // Courier is what a code and a code-span are set in unless they say otherwise.
        ("code@font", &["Times-Roman"]),
        ("markdown:code@font", &["Times-Roman"]),
        ("code-span@font", &["Times-Roman"]),
        // The default suffix is a full stop and there is no prefix.
        ("list@prefix", &["("]),
        ("list@suffix", &[")"]),
        ("section@page-prefix", &["A-"]),
        ("chart@prefix", &["$"]),
        ("chart@suffix", &["%"]),
        // The default is a comma; a dot is the default decimal mark, which the engine refuses beside it.
        ("chart@thousands-mark", &[" ", ""]),
        // The default is a dot; a comma is the default thousands mark, which the tweak changes.
        ("chart@decimal-mark", &[","]),
        ("chart@alt", &["Revenue per month", ""]),
        ("chart@hole-text", &["Total"]),
    ];
    if let Some((_, values)) = by_id.iter().find(|(key, _)| *key == id) {
        return Some(values);
    }
    Some(match name {
        "font" => &["Courier"],
        "stroke-dash" => &["6 3"],
        "transform" => &["matrix(1,0,0,1,40,40)"],
        "clip" => &["rect(10 10 80 80)"],
        "d" => &["M 20 20 L 180 20 L 100 160 Z"],
        "name" => &["n2"],
        "value" => &["v2"],
        "label" => &["Label"],
        "options" => &["red, green, blue"],
        "group" => &["g1"],
        "href" => &["https://b.example"],
        "action-url" => &["https://c.example/submit"],
        "title" => &["Title"],
        "author" => &["Author"],
        "subject" => &["Subject"],
        "keywords" => &["key words"],
        "creator" => &["Creator"],
        "bleed" => &["3mm"],
        _ => return None,
    })
}

/// Sample values for the schema's pattern types.
fn pattern_samples(type_name: &str) -> Vec<String> {
    let sample: &[&str] = match type_name {
        "PtValue" | "SignedPtValue" => &["37pt", "143pt"],
        "SpacingValue" => &["17pt", "61pt"],
        "SpacingMixed" => &["17pt s", "3pt 61pt m"],
        "PageSizeCustom" => &["300pt 400pt"],
        "ColorHex" | "Color" | "Fill" => &["#ff0000"],
        "GradientOffset" => &["50%"],
        // A name the document defines in its aliases: any sample would be one nothing defines. The `alias` subject
        // tries a renamed alias, and a slot takes the place of the name in every attribute that accepts either.
        "TokenName" => &[],
        "BorderValue" | "LineValue" => &["2pt #ff0000"],
        "ShadowValue" => &["4pt 5pt #333333", "4pt 5pt #333333 0.5"],
        "PageScopeRange" => &["2"],
        "MimeType" => &["text/plain"],
        other => panic!("no sample value for the pattern type {other}: add one to pattern_samples"),
    };
    strs(sample)
}

// ── The schema ────────────────────────────────────────────────────────────────

/// Elements the schema declares once and the engine reads in more than one place: the name to try the second
/// place under, and the element it is.
const CONTEXTS: &[(&str, &str)] = &[];

/// One attribute of one element, with the values to try for it.
struct Attribute {
    /// The element: its name, `tokens:` in front of a token row.
    element: String,
    name: String,
    required: bool,
    /// Empty for free text, which `strings` gives samples for.
    values: Vec<String>,
    /// True for an enumeration or a boolean: every value but the default has to change the PDF.
    one_of: bool,
}

impl Attribute {
    fn id(&self) -> String {
        format!("{}@{}", self.element, self.name)
    }
}

fn is(node: Node, tag: &str) -> bool {
    node.is_element() && node.tag_name().name() == tag
}

/// A top-level declaration of the schema, such as a simple type or an attribute group.
fn top<'a, 'i>(doc: &'a Document<'i>, tag: &str, name: &str) -> Option<Node<'a, 'i>> {
    doc.root_element().children().find(|n| is(*n, tag) && n.attribute("name") == Some(name))
}

fn attribute_nodes<'a, 'i>(doc: &'a Document<'i>, owner: Node<'a, 'i>, found: &mut Vec<Node<'a, 'i>>) {
    for child in owner.children().filter(|n| n.is_element()) {
        match child.tag_name().name() {
            "attribute" if child.attribute("name").is_some() => found.push(child),
            "attributeGroup" => {
                if let Some(group) = child.attribute("ref").and_then(|r| top(doc, "attributeGroup", r)) {
                    attribute_nodes(doc, group, found);
                }
            }
            _ => {}
        }
    }
}

fn declared_attributes<'a, 'i>(doc: &'a Document<'i>, declaration: Node<'a, 'i>) -> Vec<Node<'a, 'i>> {
    let complex = declaration
        .children()
        .find(|n| is(*n, "complexType"))
        .or_else(|| declaration.attribute("type").and_then(|t| top(doc, "complexType", t)));
    let mut found = Vec::new();
    if let Some(complex) = complex {
        attribute_nodes(doc, complex, &mut found);
    }
    found
}

fn strs(values: &[&str]) -> Vec<String> {
    values.iter().map(|v| v.to_string()).collect()
}

/// The values to try for a named type, and whether the type is a plain enumeration.
fn values_of_type(doc: &Document, type_name: &str) -> (Vec<String>, bool) {
    match type_name {
        "xs:string" | "xs:anyURI" => (Vec::new(), false),
        "xs:positiveInteger" => (strs(&["2", "7"]), false),
        "xs:nonNegativeInteger" => (strs(&["2", "0"]), false),
        "xs:integer" => (strs(&["4", "0"]), false),
        "xs:decimal" => (strs(&["0.5"]), false),
        other => {
            let simple = top(doc, "simpleType", other).unwrap_or_else(|| panic!("the schema has no type {other}"));
            values_of_simple(doc, simple, other)
        }
    }
}

fn values_of_simple(doc: &Document, simple: Node, name: &str) -> (Vec<String>, bool) {
    let inner = simple
        .children()
        .find(|n| is(*n, "restriction") || is(*n, "union") || is(*n, "list"))
        .unwrap_or_else(|| panic!("the type {name} is neither a restriction, a union nor a list"));

    // A list of one item is a value of the list, and the empty list another; none of them is the default.
    if is(inner, "list") {
        let item = inner.attribute("itemType").unwrap_or_else(|| panic!("the list {name} has no itemType"));
        let mut values = values_of_type(doc, item).0;
        values.push(String::new());
        return (values, false);
    }

    if is(inner, "union") {
        let mut values = Vec::new();
        let mut one_of = true;
        for member in inner.attribute("memberTypes").unwrap_or("").split_whitespace() {
            let (v, o) = values_of_type(doc, member);
            values.extend(v);
            one_of &= o;
        }
        for member in inner.children().filter(|n| is(*n, "simpleType")) {
            let (v, o) = values_of_simple(doc, member, name);
            values.extend(v);
            one_of &= o;
        }
        return (values, one_of);
    }

    let enumeration: Vec<String> =
        inner.children().filter(|n| is(*n, "enumeration")).filter_map(|n| n.attribute("value")).map(str::to_string).collect();
    if !enumeration.is_empty() {
        return (enumeration, true);
    }
    if inner.children().any(|n| is(n, "pattern")) {
        return (pattern_samples(name), false);
    }
    (values_of_type(doc, inner.attribute("base").unwrap_or("xs:string")).0, false)
}

/// The attributes of the elements in CONTEXTS, once more under their other name.
fn with_contexts(mut attributes: Vec<Attribute>) -> Vec<Attribute> {
    for (alias, source) in CONTEXTS {
        let copies: Vec<Attribute> = attributes
            .iter()
            .filter(|a| a.element == *source)
            .map(|a| Attribute {
                element: alias.to_string(),
                name: a.name.clone(),
                required: a.required,
                values: a.values.clone(),
                one_of: a.one_of,
            })
            .collect();
        assert!(!copies.is_empty(), "CONTEXTS names {source}, which is not in the schema");
        attributes.extend(copies);
    }
    attributes
}

fn schema_attributes(doc: &Document) -> Vec<Attribute> {
    let mut found = Vec::new();
    for outer in doc.root_element().children().filter(|n| n.is_element()) {
        let (own, nested) = match (outer.tag_name().name(), outer.attribute("name")) {
            ("element", Some("tokens")) => ("", "tokens:"),
            // The rules of a markdown are named after Markdown and share names with elements of the layout.
            ("element", Some("markdown")) => ("", "markdown:"),
            ("element", Some(_)) => ("", ""),
            _ => continue,
        };
        for declaration in outer.descendants().filter(|n| is(*n, "element") && n.attribute("name").is_some()) {
            let name = declaration.attribute("name").unwrap();
            let element = if declaration == outer { format!("{own}{name}") } else { format!("{nested}{name}") };
            let mut seen = BTreeSet::new();
            for attribute in declared_attributes(doc, declaration) {
                let attribute_name = attribute.attribute("name").unwrap().to_string();
                if !seen.insert(attribute_name.clone()) {
                    continue;
                }
                let (values, one_of) = match attribute.attribute("type") {
                    Some(t) => values_of_type(doc, t),
                    None => match attribute.children().find(|n| is(*n, "simpleType")) {
                        Some(simple) => values_of_simple(doc, simple, &attribute_name),
                        None => (Vec::new(), false),
                    },
                };
                found.push(Attribute {
                    element: element.clone(),
                    name: attribute_name,
                    required: attribute.attribute("use") == Some("required"),
                    values,
                    one_of,
                });
            }
        }
    }
    found
}

// ── Rendering ─────────────────────────────────────────────────────────────────

const RED_PIXEL: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00,
    0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1f, 0x15, 0xc4, 0x89, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x44, 0x41, 0x54, 0x78,
    0x9c, 0x63, 0xf8, 0xcf, 0xc0, 0xf0, 0x1f, 0x00, 0x05, 0x00, 0x01, 0xff, 0x89, 0x99, 0x3d, 0x1d, 0x00, 0x00, 0x00, 0x00, 0x49,
    0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];
const BLUE_PIXEL: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00,
    0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1f, 0x15, 0xc4, 0x89, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x44, 0x41, 0x54, 0x78,
    0x9c, 0x63, 0x60, 0x60, 0xf8, 0xff, 0x1f, 0x00, 0x03, 0x02, 0x01, 0xff, 0xe6, 0x77, 0x0b, 0xae, 0x00, 0x00, 0x00, 0x00, 0x49,
    0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];

/// The XML of a Factur-X invoice of the EN 16931 profile, as little of it as the engine reads: its BT-24.
const FACTUR_X_INVOICE: &[u8] = br#"<rsm:CrossIndustryInvoice xmlns:rsm="urn:un:unece:uncefact:data:standard:CrossIndustryInvoice:100"
    xmlns:ram="urn:un:unece:uncefact:data:standard:ReusableAggregateBusinessInformationEntity:100"><rsm:ExchangedDocumentContext>
    <ram:GuidelineSpecifiedDocumentContextParameter><ram:ID>urn:cen.eu:en16931:2017</ram:ID>
    </ram:GuidelineSpecifiedDocumentContextParameter></rsm:ExchangedDocumentContext></rsm:CrossIndustryInvoice>"#;

/// A font with digits, for what a tagged document draws numbers with: a chart's steps.
const MONTSERRAT: &[u8] = include_bytes!("../../../test/assets/fonts/Montserrat-Regular.ttf");

/// The press profile a PDF/X document renders with: the FOGRA39 printer profile of the test assets.
const PRESS_PROFILE: &[u8] = include_bytes!("../../../test/assets/profiles/FOGRA39L_coated.icc");

/// Renders, as `LpdfEngine::render_xml` does, with the images `logo` (red), `other` (blue) and `renamed`, the fonts
/// `custom` and `montserrat`, the files `terms.txt`, `renamed.txt` and `other` and the press profiles `press`, `other`
/// and `renamed` loaded on the engine, a date for a document that asks for a standard, and an owner password and fixed
/// entropy for a document that asks for encryption, then encrypted and linearized as the engine finishes a file.
/// A panic in the engine is an error like any other, so one bad value cannot hide the rest.
fn render(xml: &str) -> Result<Vec<u8>, String> {
    catch_unwind(AssertUnwindSafe(|| {
        let mut doc = crate::parse::parse(xml)?;
        // Passwords only for a document that asks for encryption: one that doesn't refuses them.
        let encryption = match doc.output.encryption {
            Some(_) => crate::RenderEncryption {
                owner_password: Some("owner".to_string()),
                entropy: (0u8..48).collect(),
                ..Default::default()
            },
            None => crate::RenderEncryption::default(),
        };
        let config = encryption.resolve(doc.output.encryption.as_ref())?;
        let mut registry = crate::attachments::FileRegistry::new();
        registry.load("terms.txt", b"Terms".to_vec());
        registry.load("renamed.txt", b"Terms".to_vec());
        registry.load("other", b"Other terms".to_vec());
        registry.load("factur-x.xml", FACTUR_X_INVOICE.to_vec());
        let attached = std::mem::take(&mut doc.attachments);
        let files = crate::attachments::resolve(&attached, &registry, &doc.output)?;
        let mut images = crate::pdf::ImageRegistry::new();
        images.load("logo", RED_PIXEL.to_vec());
        images.load("other", BLUE_PIXEL.to_vec());
        images.load("renamed", RED_PIXEL.to_vec());
        // As the engine does before it lays out: the sizes of the images, and what is drawn around one.
        let meta = crate::pdf::build_image_meta(&images);
        let mut layouts = doc.section_layouts();
        // As the engine does before it lays out: what PDF/UA asks of the document, and the references that name no bookmark.
        crate::pdfua::check(doc.output.pdfua, &doc.meta, &layouts)?;
        crate::references::check(&layouts)?;
        for section in &mut layouts {
            crate::layout::prefill_section_image_sizes(section, &meta);
        }
        let pages: Vec<crate::render::RenderPage> = crate::layout::layout_document(&layouts)?;
        let mut fonts = crate::pdf::FontRegistry::new();
        fonts.register("custom", crate::pdf::ATTRIBUTION_FONT.to_vec());
        fonts.register("montserrat", MONTSERRAT.to_vec());
        let mut profiles = crate::pdfx::ProfileRegistry::new();
        profiles.load("press", PRESS_PROFILE.to_vec());
        profiles.load("other", crate::pdfx::test_profile(b"prtr", b"CMYK", "Another press"));
        profiles.load("renamed", PRESS_PROFILE.to_vec());
        let press = crate::pdfx::resolve(doc.output.pdfx.as_ref(), &doc.profiles, &profiles, &doc.meta)?;
        let created_on = crate::pdfa::Standards::of(&doc.output).any().then_some("2026-10-31T09:30:00Z");
        let bytes = crate::pdf::render_pdf(
            &pages, &doc.fonts, &fonts, &images, &doc.meta, doc.paints(), created_on, false, &doc.output, &files,
            press.as_ref(),
        )?;
        crate::shared::finish_file(bytes, config.as_ref(), doc.output.linearize)
    }))
    .unwrap_or_else(|_| Err("the engine panicked".to_string()))
}

// ── The documents ─────────────────────────────────────────────────────────────

/// How to exercise one element: the attributes every document of it has, the content it holds, and the
/// document around it, given the element's attributes and its content.
struct Subject {
    element: &'static str,
    /// Set in every document of this element: the required attributes, and what the others need.
    base: &'static [(&'static str, &'static str)],
    content: &'static str,
    build: fn(&str, &str) -> String,
    /// The attributes this subject is for, when the element has another subject for the rest. Empty: all of them.
    only: &'static [&'static str],
}

impl Subject {
    fn new(element: &'static str, build: fn(&str, &str) -> String) -> Subject {
        Subject { element, base: &[], content: "", build, only: &[] }
    }
    fn only(mut self, only: &'static [&'static str]) -> Subject {
        self.only = only;
        self
    }
    fn base(mut self, base: &'static [(&'static str, &'static str)]) -> Subject {
        self.base = base;
        self
    }
    fn content(mut self, content: &'static str) -> Subject {
        self.content = content;
        self
    }
}

const IMAGES: &str = r#"<assets><image name="logo"/><image name="other"/></assets>"#;

/// The `<output>` and the `<meta>` of a PDF/UA document.
const PDFUA: &str = r#"<output pdfua="1"/>"#;
const PDFUA_META: &str = r#"title="T" lang="en""#;

/// A PDF/UA document: its `assets`, `meta` attributes, `output`, the content of its layout and the `layers` after it,
/// set in the font `custom`, which is embedded, as PDF/UA embeds every font. Its text has only the letters the font
/// has: Lpdf.
fn pdfua(assets: &str, meta: &str, output: &str, layout: &str, layers: &str) -> String {
    lpdf(
        &format!(r#"<assets><font name="custom" src="custom.ttf"/>{assets}</assets>"#),
        &format!(r#"<document font="custom"><meta {meta}/>{output}<section><layout>{layout}</layout>{layers}</section></document>"#),
    )
}
/// A PDF/X document with the `output` attributes given: the press profiles `press` and `other` in its assets, a title,
/// and the text set in the font `custom`, which is embedded, as PDF/X embeds every font. A document that asks for
/// pdfx and names no profile gets `press`, as pdfx needs one.
fn pdfx(assets: &str, output: &str) -> String {
    let profile = if output.contains("pdfx=") && !output.contains("profile=") { r#" profile="press""# } else { "" };
    lpdf(
        &format!(r#"<assets><font name="custom" src="custom.ttf"/>{assets}<profile name="other"/></assets>"#),
        &format!(r#"<document font="custom"><meta title="T"/><output {output}{profile}/><section><layout><text>Lpdf</text></layout></section></document>"#),
    )
}
const BOOKMARKED: &str =
    r#"<bookmark label="Methods"/><text>Methods</text><bookmark label="Data" level="2"/><text>Data</text>"#;
/// The content of a table of contents: one text per entry.
const TOC: &str = r#"<column data-source="$toc"><text data-value="label">Entry</text></column>"#;
const TWO: &str = "<text>Alpha</text><text>Beta</text>";
const FOUR: &str = "<text>A</text><text>B</text><text>C</text><text>D</text>";
const ONE: &str = "<text>Alpha</text>";
const ITEMS: &str = "<li><text>Alpha</text></li><li><text>Beta</text></li>";
const LONG: &str = "The quick brown fox jumps over the lazy dog, and then it jumps back again, because a line of text \
    has to be long enough to wrap before alignment, width and justification can show: more words, and then even more words.";
const SLOTS: [&str; 6] = ["xs", "s", "m", "l", "xl", "xxl"];
/// The categories of a chart of two series: values with and without decimals, and a negative one.
const CHART_CATEGORIES: &str = r#"<category label="North"><value>41200</value><value>38900.5</value></category><category label="South"><value>12000</value><value>-3500</value></category>"#;
/// A chart of two series and its categories.
const CHART: &str = r#"<series label="Plan"/><series label="Actual"/><category label="North"><value>41200</value><value>38900.5</value></category><category label="South"><value>12000</value><value>-3500</value></category>"#;
/// A chart of one series with no negative value, which every kind takes: a sparkline, a pie and a donut take no series
/// and refuse a negative value.
const CHART_ONE_SERIES: &str = r#"<category label="North"><value>41200</value></category><category label="South"><value>3500</value></category><category label="East"><value>12000</value></category>"#;
/// A chart of two series with no negative value, which a stacked chart refuses.
const CHART_STACKABLE: &str = r#"<series label="Plan"/><series label="Actual"/><category label="North"><value>41200</value><value>38900.5</value></category><category label="South"><value>12000</value><value>3500</value></category>"#;

fn lpdf(head: &str, body: &str) -> String {
    format!(r#"<lpdf version="1">{head}{body}</lpdf>"#)
}

fn flow(inner: &str) -> String {
    lpdf("", &format!("<document><section><layout>{inner}</layout></section></document>"))
}

/// A document whose tokens hold `gradients`, and whose column fills with the one named `fade`.
fn gradient_document(gradients: &str) -> String {
    lpdf(
        &format!("<tokens><gradients>{gradients}</gradients></tokens>"),
        r#"<document><section><layout><column background="gradient:fade" height="100pt"><text>Alpha</text></column></layout></section></document>"#,
    )
}

/// A document whose tokens hold `rulings`, and whose section, inside a margin, names the one called `paper`.
fn ruling_document(rulings: &str) -> String {
    lpdf(
        &format!("<tokens><rulings>{rulings}</rulings></tokens>"),
        &format!(r#"<document><section ruling="paper"><layout margin="40pt">{ONE}</layout></section></document>"#),
    )
}

fn flow_with_images(inner: &str) -> String {
    lpdf(IMAGES, &format!("<document><section><layout>{inner}</layout></section></document>"))
}

/// One layer, on a page of its own.
fn draw(layer: &str, shapes: &str) -> String {
    lpdf(IMAGES, &format!("<document><section><layer {layer}>{shapes}</layer></section></document>"))
}

/// Enough text for three pages, for what depends on the page.
fn pages() -> String {
    (1..=200).map(|n| format!("<text>Line {n}</text>")).collect()
}

const NOTE: &str = "<text>Last<fn>The last note.</fn></text>";

/// A table whose two columns of long cells, each on one line, are wider than an A4 page.
const WIDE_TABLE: &str = "<table cols=\"auto auto\"><tr><td><text>The quick brown fox jumps over the lazy dog, and then it \
    jumps back again.</text></td><td><text>A second cell as long as the first, so that the two together pass the page.</text></td></tr></table>";

/// Code with a tab, an indent and a line that wraps in a narrow box.
const CODE: &str = "if ready {\n\treturn compute(first_argument, second_argument, third_argument, fourth_argument);\n}";

/// Enough text for four pages, with a footnote on the first line of three of them, for the numbers of the notes.
fn noted_pages() -> String {
    (1..=200)
        .map(|n| if n % 60 == 0 { format!("<text>Line {n}<fn>Note {n}.</fn></text>") } else { format!("<text>Line {n}</text>") })
        .collect()
}

fn each_slot(one: impl Fn(&str) -> String) -> String {
    SLOTS.iter().map(|slot| one(slot)).collect()
}

/// The document around one of the six rows of the token scale, with every slot of the row used once.
fn token_row(row: &str, attrs: &str, used: impl Fn(&str) -> String) -> String {
    lpdf(
        &format!("<tokens><{row} {attrs}/></tokens>"),
        &format!("<document><section><layout>{}</layout></section></document>", each_slot(used)),
    )
}

/// A layout container with its content, and a text after it, so a height or a gap moves something.
fn boxed(tag: &str, attrs: &str, content: &str) -> String {
    flow(&format!("<{tag} {attrs}>{content}</{tag}><text>After</text>"))
}

/// The subject of a rule of a markdown: the rule element with the attribute tried, in a markdown that uses it.
macro_rules! rule {
    ($name:literal, $sample:literal) => {
        Subject::new(concat!("markdown:", $name), |a, c| {
            markdown_document(&format!(concat!("<", $name, " {}/>"), a), &markdown_sample(c))
        })
        .content($sample)
    };
}

fn subjects() -> Vec<Subject> {
    vec![
        // The document and its parts.
        Subject::new("document", |a, _| lpdf("", &format!("<document {a}><section><layout>{ONE}</layout></section></document>"))),
        // A second section has bookmarks, for a table of contents to list.
        Subject::new("section", |a, c| {
            lpdf("", &format!("<document><section {a}><layout>{c}</layout></section><section><layout>{BOOKMARKED}</layout></section></document>"))
        })
        .content(ONE),
        // The numbers of the footnotes: notes on three pages, then a section with a note.
        Subject::new("document", |a, _| {
            lpdf("", &format!("<document {a}><section><layout>{}</layout></section><section><layout>{NOTE}</layout></section></document>", noted_pages()))
        })
        .only(&["footnote-counter"]),
        // The section before it counts across the document, for a section that does to go on from it.
        Subject::new("section", |a, _| {
            lpdf("", &format!("<document><section footnote-counter=\"document\"><layout>{NOTE}</layout></section><section {a}><layout>{}</layout></section></document>", noted_pages()))
        })
        .only(&["footnote-counter"]),
        // The numbers of the pages, in a footer that prints them.
        Subject::new("section", |a, _| {
            lpdf("", &format!("<document><section {a}><layout><text>One</text><region pin=\"bottom\"><text>Page {{page}} of {{pages}}</text></region></layout></section></document>"))
        })
        .only(&["page-start", "page-format", "page-prefix"]),
        // A flow of several pages, for the columns it is set in.
        Subject::new("section", |a, _| lpdf("", &format!("<document><section {a}><layout>{}</layout></section></document>", pages())))
            .only(&["columns"]),
        // The same flow in three columns: a first page of three full ones, which the rule goes between, and a last page
        // that holds a part of one, which balance levels.
        Subject::new("section", |a, _| lpdf("", &format!("<document><section {a}><layout>{}</layout></section></document>", pages())))
            .only(&["column-gap", "column-rule", "column-fill"])
            .base(&[("columns", "3")]),
        // A flow of several pages and a table wider than the page, which a page that grows holds on one page and
        // without squeezing.
        Subject::new("section", |a, _| {
            lpdf("", &format!("<document><section {a}><layout>{}{WIDE_TABLE}</layout></section></document>", pages()))
        })
        .only(&["grow"]),
        Subject::new("layout", |a, c| lpdf("", &format!("<document><section><layout {a}>{c}</layout></section></document>"))).content(ONE),
        // A markdown: its own attributes, over headings and paragraphs of several lines.
        Subject::new("markdown", |a, c| {
            lpdf("", &format!("<document><section><markdown {a}><markdown-content><![CDATA[{c}]]></markdown-content></markdown></section></document>"))
        })
        .content(MARKDOWN),
        rule!("h1", "# {LONG}\n\nAfter"),
        rule!("h2", "## {LONG}\n\nAfter"),
        rule!("h3", "### {LONG}\n\nAfter"),
        rule!("h4", "#### {LONG}\n\nAfter"),
        rule!("h5", "##### {LONG}\n\nAfter"),
        rule!("h6", "###### {LONG}\n\nAfter"),
        rule!("p", "{LONG}\n\nAfter"),
        rule!("code", "Text with `inline code` in it.\n\n```\n{CODE}\n```\n\nAfter"),
        rule!("quote", "> {LONG}\n\nAfter"),
        rule!("li", "- {LONG}\n- Two\n\n1. Three\n\nAfter"),
        rule!("hr", "Above\n\n---\n\nBelow"),
        rule!("a", "See [the docs](https://a.example) for more."),
        rule!("strong", "A **strong** word."),
        rule!("em", "An *emphasized* word."),
        rule!("del", "A ~~deleted~~ word."),
        rule!("table", "| A | B |\n|---|---|\n| 1 | 2 |\n| 3 | 4 |\n\nAfter"),
        rule!("th", "| {LONG} | B |\n|---|---|\n| 1 | 2 |\n\nAfter"),
        rule!("td", "| A | B |\n|---|---|\n| {LONG} | 2 |\n\nAfter"),
        Subject::new("meta", |a, _| lpdf("", &format!("<document><meta {a}/><section><layout>{ONE}</layout></section></document>"))),
        // In the font `custom`, which is embedded, and in the letters it has, as PDF/A refuses the rest.
        Subject::new("output", |a, _| {
            lpdf(
                r#"<assets><font name="custom" src="custom.ttf"/></assets>"#,
                &format!(r#"<document font="custom"><output {a}/><section><layout><text>Lpdf</text></layout></section></document>"#),
            )
        }),
        // PDF/X: the version, which needs a profile, and the profile, which needs the version.
        Subject::new("output", |a, _| pdfx(r#"<profile name="press"/>"#, a)).only(&["pdfx"]),
        Subject::new("output", |a, _| pdfx(r#"<profile name="press"/>"#, a))
            .only(&["profile"])
            .base(&[("pdfx", "4"), ("profile", "press")]),
        Subject::new("profile", |a, _| pdfx(&format!("<profile {a}/>"), r#"pdfx="4" profile="press""#)).base(&[("name", "press")]),
        // Factur-X: a PDF/A-3 invoice whose XML is typed application/xml, which renders, and which the flag refuses.
        Subject::new("output", |a, _| {
            lpdf(
                r#"<assets><font name="custom" src="custom.ttf"/></assets>"#,
                &format!(
                    r#"<document font="custom"><output {a}/><attachments><file name="factur-x.xml" mime="application/xml"/>
                    </attachments><section><layout><text>Lpdf</text></layout></section></document>"#
                ),
            )
        })
        .only(&["facturx-strict"])
        .base(&[("pdfa", "3b")]),
        // PDF/UA: the attributes a tagged PDF reads, which a document without pdfua ignores.
        Subject::new("output", |a, _| pdfua("", r#"title="T" lang="en""#, &format!("<output {a}/>"), "<text>Lpdf</text>", ""))
            .only(&["pdfua"]),
        Subject::new("meta", |a, _| pdfua("", &format!(r#"title="T" {a}"#), PDFUA, "<text>Lpdf</text>", ""))
            .only(&["lang"])
            .base(&[("lang", "en")]),
        // After an h1, as the headings of a PDF/UA document start at it: only h1 and h2 render.
        Subject::new("text", |a, _| pdfua("", PDFUA_META, PDFUA, &format!(r#"<text role="h1">Lpdf</text><text {a}>Lpdf</text>"#), ""))
            .only(&["role"]),
        Subject::new("img", |a, _| pdfua(r#"<image name="logo"/>"#, PDFUA_META, PDFUA, &format!("<img {a}/>"), ""))
            .only(&["alt"])
            .base(&[("name", "logo"), ("width", "80pt"), ("alt", "A logo")]),
        Subject::new("barcode", |a, _| pdfua("", PDFUA_META, PDFUA, &format!("<barcode {a}/>"), ""))
            .only(&["alt"])
            .base(&[("type", "qr"), ("data", "Lpdf"), ("height", "40pt"), ("alt", "Pay")]),
        // A chart writes digits, which the font `custom` lacks: it is set in Montserrat, embedded as `montserrat`.
        Subject::new("chart", |a, c| {
            pdfua(r#"<font name="montserrat" src="montserrat.ttf"/>"#, PDFUA_META, PDFUA, &format!(r#"<chart font="montserrat" {a}>{c}</chart>"#), "")
        })
        .only(&["alt"])
        .base(&[("type", "bar"), ("height", "150pt"), ("alt", "Sales")])
        .content(CHART),
        Subject::new("layer", |a, _| {
            pdfua("", PDFUA_META, PDFUA, "<text>Lpdf</text>", &format!(r#"<layer {a}><text-at x="40" y="40">Lpdf</text-at></layer>"#))
        })
        .only(&["alt"]),
        Subject::new("file", |a, _| {
            lpdf("", &format!("<document><attachments><file {a}/></attachments><section><layout>{ONE}</layout></section></document>"))
        })
        .base(&[("name", "terms.txt")]),
        Subject::new("font", |a, _| {
            lpdf(&format!("<assets><font {a}/></assets>"), r#"<document><section><layout><text font="body">Alpha</text></layout></section></document>"#)
        })
        .base(&[("name", "body"), ("core", "Times-Roman")]),
        Subject::new("image", |a, _| {
            lpdf(
                &format!(r#"<assets><image {a}/><image name="other"/></assets>"#),
                r#"<document><section><layout><img name="logo" width="80pt"/></layout></section></document>"#,
            )
        })
        .base(&[("name", "logo")]),
        Subject::new("color", |a, _| {
            lpdf(
                &format!("<tokens><colors><color {a}/></colors></tokens>"),
                r#"<document><section><layout><text color="brand">Alpha</text></layout></section></document>"#,
            )
        })
        .base(&[("name", "brand"), ("value", "#336699")]),
        // A spot color shows on the column it fills as a tint and on the text in it, solid: its ink names the plate,
        // its value is the stand-in, and an ink that overprints sets the state that does.
        Subject::new("spot", |a, _| {
            lpdf(
                &format!("<tokens><spots><spot {a}/></spots></tokens>"),
                r#"<document><section><layout><column background="brand 40%"><text color="brand">Alpha</text></column></layout></section></document>"#,
            )
        })
        .base(&[("name", "brand"), ("ink", "Brand"), ("value", "#336699")]),
        // An alias shows on the text size that uses it, and the slot it names decides which size.
        Subject::new("alias", |a, _| {
            lpdf(
                &format!("<tokens><aliases><alias {a}/></aliases></tokens>"),
                r#"<document><section><layout><text font-size="caption">Alpha</text></layout></section></document>"#,
            )
        })
        .base(&[("name", "caption"), ("value", "xs")]),
        // A gradient shows on the box that fills with it, and a stop on the gradient it is in.
        Subject::new("gradient", |a, _| gradient_document(&format!("<gradient {a}/>")))
            .base(&[("name", "fade"), ("type", "linear"), ("from", "#336699"), ("to", "#cc3300")]),
        Subject::new("stop", |a, _| {
            gradient_document(&format!(
                r##"<gradient name="fade" type="linear"><stop offset="0%" color="#ff0000"/><stop {a}/></gradient>"##
            ))
        })
        .base(&[("offset", "100%"), ("color", "#0000ff")]),
        // A ruling shows on the section that names it, and a set of lines in the ruling it is in: ruled paper, to which
        // a step or a count adds lines down the page.
        Subject::new("ruling", |a, _| ruling_document(&format!(r#"<ruling {a}><lines step="20pt"/></ruling>"#))).base(&[("name", "paper")]),
        Subject::new("lines", |a, _| ruling_document(&format!(r#"<ruling name="paper"><lines {a}/></ruling>"#))).base(&[("step-y", "20pt")]),
        Subject::new("section", |a, _| {
            lpdf(
                r#"<tokens><rulings><ruling name="paper"><lines step="20pt"/></ruling></rulings></tokens>"#,
                &format!("<document><section {a}><layout>{ONE}</layout></section></document>"),
            )
        })
        .only(&["ruling"]),
        // The token scale: each row is used by the attribute it scales.
        Subject::new("tokens:space", |a, _| token_row("space", a, |s| format!(r#"<column gap="{s}">{TWO}</column>"#)))
            .base(&[("xs", "2pt"), ("s", "4pt"), ("m", "8pt"), ("l", "16pt"), ("xl", "24pt"), ("xxl", "32pt")]),
        Subject::new("tokens:border", |a, _| token_row("border", a, |s| format!(r##"<column border="{s} #000000">{TWO}</column>"##)))
            .base(&[("xs", "1pt"), ("s", "2pt"), ("m", "3pt"), ("l", "4pt"), ("xl", "5pt"), ("xxl", "6pt")]),
        Subject::new("tokens:radius", |a, _| {
            token_row("radius", a, |s| format!(r##"<column background="#cccccc" radius="{s}" height="100pt">{TWO}</column>"##))
        })
        .base(&[("xs", "1pt"), ("s", "2pt"), ("m", "4pt"), ("l", "8pt"), ("xl", "12pt"), ("xxl", "16pt")]),
        Subject::new("tokens:width", |a, _| {
            token_row("width", a, |s| format!(r##"<column background="#cccccc" width="{s}">{TWO}</column>"##))
        })
        .base(&[("xs", "40pt"), ("s", "80pt"), ("m", "120pt"), ("l", "160pt"), ("xl", "200pt"), ("xxl", "240pt")]),
        Subject::new("tokens:height", |a, _| {
            token_row("height", a, |s| format!(r##"<column background="#cccccc" height="{s}">{TWO}</column>"##))
        })
        .base(&[("xs", "20pt"), ("s", "40pt"), ("m", "60pt"), ("l", "80pt"), ("xl", "100pt"), ("xxl", "120pt")]),
        Subject::new("tokens:text-size", |a, _| token_row("text-size", a, |s| format!(r#"<text font-size="{s}">Alpha</text>"#)))
            .base(&[("xs", "8pt"), ("s", "10pt"), ("m", "12pt"), ("l", "16pt"), ("xl", "20pt"), ("xxl", "28pt")]),
        // A line height shows in what comes after the line, so each text has another after it.
        Subject::new("tokens:line-height", |a, _| {
            token_row("line-height", a, |s| format!(r#"<text line-height="{s}">Alpha</text><text>After</text>"#))
        })
            .base(&[("xs", "1.0"), ("s", "1.1"), ("m", "1.2"), ("l", "1.4"), ("xl", "1.6"), ("xxl", "2.0")]),
        Subject::new("tokens:grid", |a, _| token_row("grid", a, |s| format!(r#"<grid col-width="{s}">{FOUR}</grid>"#)))
            .base(&[("xs", "40pt"), ("s", "80pt"), ("m", "120pt"), ("l", "160pt"), ("xl", "200pt"), ("xxl", "240pt")]),
        // Layout containers.
        Subject::new("column", |a, c| boxed("column", a, c)).content(TWO),
        Subject::new("row", |a, c| boxed("row", a, c)).content(TWO),
        Subject::new("grid", |a, c| boxed("grid", a, c)).base(&[("cols", "2")]).content(FOUR),
        Subject::new("frame", |a, c| boxed("frame", a, c)).content(ONE),
        Subject::new("code", |a, c| boxed("code", a, c)).content(CODE),
        Subject::new("list", |a, c| boxed("list", a, c)).content(ITEMS),
        // The numbers of a number list are written by format, start, prefix and suffix, which only that list has.
        Subject::new("list", |a, c| boxed("list", a, c))
            .base(&[("type", "number")])
            .only(&["format", "start", "prefix", "suffix"])
            .content(ITEMS),
        // A text that sets no max-lines holds one line in a bulk container, which a long one shows. Without data, the
        // child the container repeats is laid out once, as it is written.
        Subject::new("column", |a, c| boxed("column", a, c)).only(&["bulk"]).content(REPEATED_TEXT),
        Subject::new("list", |a, c| boxed("list", a, c)).only(&["bulk"]).content(REPEATED_ITEM),
        Subject::new("grid", |a, c| boxed("grid", a, c)).base(&[("cols", "2")]).only(&["bulk"]).content(REPEATED_TEXT),
        Subject::new("table", |a, c| flow(&format!("<table {a}>{c}</table><text>After</text>")))
            .base(&[("cols", "1fr 1fr")])
            .only(&["bulk"])
            .content(REPEATED_ROW),
        Subject::new("li", |a, c| {
            flow(&format!("<list><li {a}>{c}</li><li><text>Beta</text></li></list><text>After</text>"))
        })
        .content(TWO),
        Subject::new("link", |a, c| boxed("link", a, c)).base(&[("href", "https://a.example")]).content(TWO),
        // A bookmark shows in the outline. One before it gives a level something to nest under.
        Subject::new("bookmark", |a, c| flow(&format!(r#"<bookmark label="First"/><text>Zero</text><bookmark {a}/>{c}"#)))
            .base(&[("label", "Alpha")])
            .content(ONE),
        // Layout leaves.
        Subject::new("divider", |a, _| flow(&format!("<text>Before</text><divider {a}/><text>After</text>"))),
        Subject::new("span", |a, _| flow(&format!("<text>Before <span {a}>middle</span> after</text>"))),
        // A reference shows the page of the bookmark it names, and links to it.
        Subject::new("span", |a, _| {
            flow(&format!(r#"<text>Before <span {a}>page {{bookmark-page}}</span> after</text><bookmark id="target" label="Target"/><text>After</text>"#))
        })
        .only(&["bookmark-ref"]),
        Subject::new("code-span", |a, _| flow(&format!("<text>Before <code-span {a}>middle</code-span> after</text>"))),
        Subject::new("img", |a, _| flow_with_images(&format!("<img {a}/><text>After</text>"))).base(&[("name", "logo")]),
        Subject::new("shape", |a, _| flow(&format!("<shape {a}/><text>After</text>")))
            .base(&[("type", "rect"), ("width", "100pt"), ("height", "40pt"), ("fill", "#00aa00")]),
        // A circle needs r, so r is tried on a circle that has one.
        Subject::new("shape", |a, _| flow(&format!("<shape {a}/><text>After</text>")))
            .base(&[("type", "circle"), ("r", "40pt"), ("fill", "#00aa00")])
            .only(&["r"]),
        Subject::new("barcode", |a, _| flow(&format!("<barcode {a}/><text>After</text>")))
            .base(&[("type", "qr"), ("data", "1234567890128"), ("width", "100pt")]),
        // A chart of two series, a value of which is negative, and a text after it, so its height moves something.
        Subject::new("chart", |a, c| flow(&format!("<chart {a}>{c}</chart><text>After</text>")))
            .base(&[("type", "bar"), ("height", "150pt")])
            .content(CHART),
        Subject::new("series", |a, _| {
            flow(&format!(r#"<chart type="bar" height="150pt"><series {a}/><series label="Actual"/>{CHART_CATEGORIES}</chart>"#))
        }),
        // A chart of one series, where a category's color is its bar's.
        Subject::new("category", |a, _| {
            flow(&format!(r#"<chart type="bar" height="150pt"><category {a}><value>41200</value></category><category label="South"><value>12000</value></category></chart>"#))
        }),
        Subject::new("text", |a, c| flow(&format!("<text {a}>{c}</text><text>After</text>")))
            .content(LONG),
        // What a text records shows in a header that shows it, and a text with capture-ref is that header. Two texts
        // capture under k, so the first and the last of them differ.
        Subject::new("text", |a, c| {
            const SOURCES: &str = r#"<text capture="k">One</text><text capture="k">Two</text>"#;
            if a.contains("capture-ref=") {
                flow(&format!("<region pin=\"top\"><text {a}>{c}</text></region>{SOURCES}<text>After</text>"))
            } else {
                flow(&format!(
                    "<region pin=\"top\"><text capture-ref=\"k\" capture-fallback=\"none\"/></region>{SOURCES}<text {a}>{c}</text>"
                ))
            }
        })
        .only(&["capture", "capture-ref", "capture-mode", "capture-fallback"])
        .content("Heading"),
        Subject::new("field", |a, _| flow(&format!("<field {a}/><text>After</text>"))).base(&[("type", "text"), ("name", "f1")]),
        // Tables.
        Subject::new("table", |a, _| flow(&format!("<table {a}>{TABLE_ROWS}</table><text>After</text>"))).base(&[("cols", "1fr 1fr")]),
        Subject::new("thead", |a, _| {
            flow(&format!(r#"<table cols="1fr 1fr"><thead {a}><td>{ONE}</td><td>{ONE}</td></thead><tr><td>{ONE}</td><td>{ONE}</td></tr></table>"#))
        }),
        // The table starts 30pt above the foot of the page, so rows A and B fit and C does not. A `keep` on B shows
        // as B moving on to the next page, with C.
        Subject::new("tr", |a, _| {
            flow(&format!(
                r#"<frame height="739pt"/><table cols="1fr 1fr"><tr><td>{ONE}</td><td>{ONE}</td></tr><tr {a}><td>{ONE}</td><td>{ONE}</td></tr><tr><td>{ONE}</td><td>{ONE}</td></tr></table>"#
            ))
        }),
        Subject::new("td", |a, c| {
            flow(&format!(
                r#"<table cols="1fr 1fr"><tr><td {a}>{c}</td><td><text>one</text><text>two</text><text>three</text></td></tr></table><text>After</text>"#
            ))
        })
        .content(TWO),
        // The table has eight columns, so any span tried fits. A wider first cell pushes the second one on.
        Subject::new("td", |a, _| {
            flow(&format!(
                r#"<table cols="1fr 1fr 1fr 1fr 1fr 1fr 1fr 1fr"><tr><td {a}><text>one</text></td><td><text>two</text></td></tr></table>"#
            ))
        })
        .only(&["colspan"]),
        // Eight rows follow the first, so any span tried fits. The first cell reaching into the next row sends that
        // row's only cell to the second column.
        Subject::new("td", |a, _| {
            let rows: String = (2..=8).map(|n| format!("<tr><td><text>row {n}</text></td></tr>")).collect();
            flow(&format!(
                r#"<table cols="1fr 1fr"><tr><td {a}><text>one</text></td><td><text>two</text></td></tr>{rows}</table>"#
            ))
        })
        .only(&["rowspan"]),
        // Regions and layers.
        Subject::new("region", |a, _| {
            lpdf("", &format!("<document><section><layout><region {a}><text>Header</text></region>{}</layout></section></document>", pages()))
        })
        .base(&[("pin", "top")]),
        // An inset in a section of eight columns, so that any column and span tried fit, which the flow goes around.
        Subject::new("region", |a, _| {
            lpdf("", &format!("<document><section columns=\"8\"><layout><region {a}><text>Inset</text></region>{}</layout></section></document>", pages()))
        })
        .only(&["col", "colspan", "top", "height"])
        .base(&[("pin", "inset"), ("top", "20pt"), ("height", "60pt")]),
        Subject::new("layer", |a, _| {
            lpdf(
                "",
                &format!(
                    r##"<document><section><layer {a}><rect x="50pt" y="50pt" width="100pt" height="60pt" fill="#ff0000"/><text-at x="50pt" y="130pt">Text in a layer</text-at></layer><layout>{}</layout></section></document>"##,
                    pages()
                ),
            )
        }),
        Subject::new("rect", |a, _| draw("", &format!("<rect {a}/>")))
            .base(&[("x", "50pt"), ("y", "50pt"), ("width", "100pt"), ("height", "60pt"), ("fill", "#00aa00")]),
        Subject::new("circle", |a, _| draw("", &format!("<circle {a}/>")))
            .base(&[("x", "110pt"), ("y", "110pt"), ("r", "40pt"), ("fill", "#00aa00")]),
        Subject::new("ellipse", |a, _| draw("", &format!("<ellipse {a}/>")))
            .base(&[("x", "90pt"), ("y", "120pt"), ("rx", "60pt"), ("ry", "30pt"), ("fill", "#00aa00")]),
        Subject::new("line", |a, _| draw("", &format!("<line {a}/>")))
            .base(&[("x1", "50pt"), ("y1", "50pt"), ("x2", "200pt"), ("y2", "120pt"), ("stroke", "#000000")]),
        Subject::new("path", |a, _| draw("", &format!("<path {a}/>")))
            .base(&[("d", "M 50 50 L 200 50 L 125 150 Z"), ("fill", "#00aa00")]),
        Subject::new("text-at", |a, c| draw("", &format!("<text-at {a}>{c}</text-at>")))
            .base(&[("x", "50pt"), ("y", "100pt")])
            .content("Text in a layer"),
        Subject::new("img-at", |a, _| draw("", &format!("<img-at {a}/>")))
            .base(&[("name", "logo"), ("x", "50pt"), ("y", "50pt"), ("width", "80pt"), ("height", "80pt")]),
        Subject::new("barcode-at", |a, _| draw("", &format!("<barcode-at {a}/>")))
            .base(&[("type", "qr"), ("data", "1234567890128"), ("x", "50pt"), ("y", "50pt"), ("width", "100pt")]),
    ]
}

/// Headings of three levels and a paragraph that wraps, for the attributes of a markdown.
const MARKDOWN: &str = "# Methods\n\nThe quick brown fox jumps over the lazy dog, and then it jumps back again, because a line of \
    text has to be long enough to wrap before a margin or a font can show.\n\n## Data\n\n### Sources\n\nAfter";

/// A document with a markdown whose styles are `styles`, and the Markdown `markdown`.
fn markdown_document(styles: &str, markdown: &str) -> String {
    lpdf(
        "",
        &format!(
            "<document><section><markdown><markdown-styles>{styles}</markdown-styles>\
             <markdown-content><![CDATA[{markdown}]]></markdown-content></markdown></section></document>"
        ),
    )
}

/// The Markdown for a rule, with `{LONG}` and `{CODE}` filled in.
fn markdown_sample(sample: &str) -> String {
    sample.replace("{LONG}", LONG).replace("{CODE}", CODE)
}

/// What a bulk container repeats, written with a text long enough for a second line.
const REPEATED_TEXT: &str = r#"<text data-source="items">The quick brown fox jumps over the lazy dog, and then it jumps back again, because a text this long runs onto a second line.</text>"#;
const REPEATED_ITEM: &str = r#"<li data-source="items"><text>The quick brown fox jumps over the lazy dog, and then it jumps back again, because a text this long runs onto a second line.</text></li>"#;
const REPEATED_ROW: &str = r#"<tr data-source="items"><td><text>The quick brown fox jumps over the lazy dog, and then it jumps back again.</text></td><td><text>B</text></td></tr>"#;

const TABLE_ROWS: &str = "<thead><td><text>H1</text></td><td><text>H2</text></td></thead>\
    <tr><td><text>A1</text></td><td><text>A2</text></td></tr>\
    <tr><td><text>B1</text></td><td><text>B2</text></td></tr>\
    <tr><td><text>C1</text></td><td><text>C2</text></td></tr>";

// ── What an attribute needs to show ───────────────────────────────────────────

/// Adjustments for one attribute: what it needs around it to show, and what to try.
#[derive(Default)]
struct Tweak {
    /// Attributes set in every document of this attribute, besides the subject's own.
    set: Vec<(&'static str, &'static str)>,
    /// Attributes of the subject left out.
    remove: Vec<&'static str>,
    /// Attributes left out of the documents with the attribute, because they exclude it.
    without: Vec<&'static str>,
    /// Another content than the subject's.
    content: Option<&'static str>,
    /// An error from the engine is the attribute being read: a name that looks something up.
    error_counts: bool,
    /// For these values of the attribute, this attribute set in its document and in the one it is compared with: a
    /// value that shows on another kind of the element, such as a PDF417's level of `ec` on a barcode that is a QR code.
    for_values: Vec<(&'static [&'static str], &'static str, &'static str)>,
}

impl Tweak {
    fn set(mut self, name: &'static str, value: &'static str) -> Tweak {
        self.set.push((name, value));
        self
    }
    fn remove(mut self, name: &'static str) -> Tweak {
        self.remove.push(name);
        self
    }
    fn without(mut self, name: &'static str) -> Tweak {
        self.without.push(name);
        self
    }
    fn content(mut self, content: &'static str) -> Tweak {
        self.content = Some(content);
        self
    }
    fn for_values(mut self, values: &'static [&'static str], name: &'static str, value: &'static str) -> Tweak {
        self.for_values.push((values, name, value));
        self
    }
    fn error_counts(mut self) -> Tweak {
        self.error_counts = true;
        self
    }
}

const BOXES: [&str; 7] = ["column", "row", "grid", "frame", "td", "list", "li"];

fn tweaks() -> HashMap<String, Tweak> {
    let mut t: HashMap<String, Tweak> = HashMap::new();
    let mut add = |id: &str, tweak: Tweak| {
        t.insert(id.to_string(), tweak);
    };

    // A radius or a width shows on a box that is drawn.
    for element in BOXES.iter().chain(["img"].iter()) {
        add(&format!("{element}@radius"), Tweak::default().set("background", "#cccccc"));
    }
    for element in ["column", "row", "grid", "frame", "list", "table"] {
        add(&format!("{element}@width"), Tweak::default().set("background", "#cccccc"));
    }

    // Alignment across the row or column needs children that differ in size.
    const NARROW: &str = "<text width=\"90pt\">Alpha</text><text width=\"90pt\">Beta</text>";
    const UNEVEN: &str = "<column background=\"#cccccc\"><text font-size=\"24pt\">Alpha</text></column>\
        <column background=\"#cccccc\"><text font-size=\"8pt\">Beta, a little longer</text></column>";
    // A column's children shrink to their text and sit at the start, the middle or the end of it; the
    // texts here are aligned differently inside, so no two ways of placing them look alike.
    add(
        "column@align",
        Tweak::default()
            .content("<text align=\"left\">Alpha</text><text align=\"center\">Beta</text><text align=\"right\">Gamma</text>"),
    );
    add("row@align", Tweak::default().content(UNEVEN));
    add("td@align", Tweak::default().content("<text width=\"40pt\">Alpha</text>"));
    add("column@justify", Tweak::default().set("height", "300pt"));
    add("row@justify", Tweak::default().content(NARROW));

    // The box around a rule's words shows a radius where it has a background.
    for rule in ["h1", "h2", "h3", "h4", "h5", "h6", "p", "code", "quote"] {
        add(&format!("markdown:{rule}@radius"), Tweak::default().set("background", "#cccccc"));
    }

    // The permissions are those of an encrypted file.
    add("output@allow", Tweak::default().set("encrypt", "aes-256"));
    // The flag refuses what the spec doesn't allow, and writes what it allows as it is written without it.
    add("output@facturx-strict", Tweak::default().error_counts());

    // A grid has either cols or col-width.
    add("grid@col-width", Tweak::default().remove("cols"));

    // A table of contents shows in what it binds to $toc, and its indent on an entry below the first level.
    add("section@type", Tweak::default().content(TOC));
    add("section@toc-indent-step", Tweak::default().set("type", "toc").content(TOC));

    // Names that something is looked up by: a name nothing matches is an error, and the attribute was read.
    add("font@name", Tweak::default().error_counts());
    add("image@name", Tweak::default().error_counts());
    add("color@name", Tweak::default().error_counts());
    add("spot@name", Tweak::default().error_counts());
    add("gradient@name", Tweak::default().error_counts());
    add("ruling@name", Tweak::default().error_counts());
    add("alias@name", Tweak::default().error_counts());
    add("profile@name", Tweak::default().error_counts());
    // A font is a core font or a registry key, not both.
    add("font@ref", Tweak::default().without("core"));

    // Charts: a stack holds no negative value; the decimals and the decimal mark show on the values written by the
    // bars, and the decimal mark beside a thousands mark that isn't the comma it would be.
    add("chart@stacked", Tweak::default().content(CHART_STACKABLE));
    // Every kind on a chart of one series, which a sparkline is; the width of the lines on a line.
    add("chart@type", Tweak::default().content(CHART_ONE_SERIES));
    add("chart@stroke-width", Tweak::default().set("type", "line"));
    // The hole and its text are a donut's.
    add("chart@hole", Tweak::default().set("type", "donut").content(CHART_ONE_SERIES));
    add("chart@hole-text", Tweak::default().set("type", "donut").content(CHART_ONE_SERIES));
    add("chart@decimals", Tweak::default().set("value-labels", "true"));
    add("chart@decimal-mark", Tweak::default().set("value-labels", "true").set("thousands-mark", " "));

    // Barcodes: the options of one type show on that type. A width and a height are a maximum together, so a
    // height shows on a barcode that has no width to fit inside.
    add("barcode@hrt", Tweak::default().set("type", "code128"));
    add("barcode@width", Tweak::default().set("type", "code128"));
    add("barcode@height", Tweak::default().set("type", "code128").remove("width"));
    add("barcode@rows", Tweak::default().set("type", "pdf417"));
    add("barcode@columns", Tweak::default().set("type", "pdf417"));
    add("barcode@check", Tweak::default().set("type", "code39"));
    add("barcode@ec", barcode_ec());
    add("barcode@type", barcode_types());

    // Form fields: an option of one type shows on that type.
    add("field@options", Tweak::default().set("type", "dropdown"));
    // A radio button has a group and a value, so each group is compared with another one, and the radio type is
    // tried with both.
    add("field@group", Tweak::default().set("type", "radio").set("value", "a").set("group", "g"));
    add("field@type", Tweak::default().for_values(&["radio"], "group", "g").for_values(&["radio"], "value", "a"));
    add("field@checked", Tweak::default().set("type", "checkbox"));
    add("field@action-url", Tweak::default().set("type", "button"));
    add("field@label", Tweak::default().set("type", "button"));

    // A set of lines: a count across the page takes the place of the step the subject has, as the two can't both
    // cut one direction.
    add("lines@count", Tweak::default().without("step-y"));
    add("lines@count-y", Tweak::default().without("step-y"));

    // Layer shapes: what is drawn only with a fill or a stroke.
    for element in ["rect", "circle", "ellipse"] {
        add(&format!("{element}@stroke-width"), Tweak::default().set("stroke", "#000000"));
        add(&format!("{element}@stroke-dash"), Tweak::default().set("stroke", "#000000"));
    }
    add("path@stroke-width", Tweak::default().set("stroke", "#000000"));
    add("path@stroke-dash", Tweak::default().set("stroke", "#000000"));
    add("path@line-cap", Tweak::default().set("stroke", "#000000"));
    add(
        "path@fill-rule",
        Tweak::default().set("d", "M 50 50 L 250 50 L 250 250 L 50 250 Z M 100 100 L 200 100 L 200 200 L 100 200 Z"),
    );

    // Shapes of the flow: a stroke shows with a stroke color.
    add("shape@stroke-width", Tweak::default().set("stroke", "#000000"));
    add("shape@stroke-dash", Tweak::default().set("stroke", "#000000"));

    // A text of the flow is cut only by max-lines, so its ellipsis shows on a text that max-lines cuts. A narrow
    // width gives the text more lines than either value of max-lines tried.
    add("text@max-lines", Tweak::default().set("width", "60pt"));
    add("text@ellipsis", Tweak::default().set("width", "60pt").set("max-lines", "2"));

    // A text shows a capture only with capture-ref, and its fallback only where nothing was captured under the name.
    add("text@capture-mode", Tweak::default().set("capture-ref", "k"));
    add("text@capture-fallback", Tweak::default().set("capture-ref", "nothing-captured-under-this-name"));

    // A text-at is one line at its natural width until it is given a width. The width is what align works in,
    // and what a long line is cut off at; max-lines wraps within it, and ellipsis and line-height show on the
    // lines that wrapping makes or cuts.
    const WRAPS: &str = "Text that needs more than one line to say what it says";
    add("text-at@width", Tweak::default().set("align", "center").content("A short text"));
    add("text-at@align", Tweak::default().set("width", "150pt").set("max-lines", "2").content(WRAPS));
    add("text-at@max-lines", Tweak::default().set("width", "60pt").content(WRAPS));
    add("text-at@ellipsis", Tweak::default().set("width", "40pt").content(WRAPS));
    add("text-at@line-height", Tweak::default().set("width", "60pt").set("max-lines", "3").content(WRAPS));

    // A barcode in a layer: the options of one type show on that type, and a QR code takes the smaller of its
    // width and height, so the other is left large for the one tried to show.
    add("barcode-at@hrt", Tweak::default().set("type", "code128"));
    add("barcode-at@rows", Tweak::default().set("type", "pdf417"));
    add("barcode-at@columns", Tweak::default().set("type", "pdf417"));
    add("barcode-at@check", Tweak::default().set("type", "code39"));
    add("barcode-at@ec", barcode_ec());
    add("barcode-at@type", barcode_types());
    add("barcode-at@width", Tweak::default().set("height", "300pt"));
    add("barcode-at@height", Tweak::default().set("width", "300pt"));
    t
}

/// A number for `ec` is a PDF417's level, and a letter a QR code's: each is tried on its own type.
fn barcode_ec() -> Tweak {
    Tweak::default().for_values(&["0", "1", "2", "3", "4", "5", "6", "7", "8"], "type", "pdf417")
}

/// Each type with data it can hold: digits for an EAN-8 and a UPC-A, GS1 fields for the GS1 types.
fn barcode_types() -> Tweak {
    Tweak::default()
        .for_values(&["ean8"], "data", "9638507")
        .for_values(&["upca"], "data", "03600029145")
        .for_values(&["gs1-128", "gs1-datamatrix"], "data", "(01)09501101530003(17)261231(10)AB12")
}

// ── Running it ────────────────────────────────────────────────────────────────

fn attribute_string(pairs: &[(String, String)]) -> String {
    pairs.iter().map(|(n, v)| format!("{n}=\"{v}\"")).collect::<Vec<_>>().join(" ")
}

enum Verdict {
    /// Some value changed the PDF. `same` are the values that did not: one may be the default, which
    /// `allowed` counts. Empty unless the type is an enumeration.
    Effect { same: Vec<String>, allowed: usize },
    /// No value changed the PDF; these are the values that rendered the same.
    NoEffect { tried: Vec<String> },
    /// Every value that did not change the PDF failed to render, so nothing is known.
    Inconclusive(String),
    /// The document without the attribute does not render, or there is nothing to try: the test needs fixing.
    Broken(String),
}

/// The attributes every document of an attribute sets on the subject's element: the subject's own, less what the
/// tweak removes, and what the tweak sets.
fn base_pairs(subject: &Subject, tweak: &Tweak) -> Vec<(String, String)> {
    let mut base: Vec<(String, String)> = subject
        .base
        .iter()
        .filter(|pair| !tweak.remove.contains(&pair.0))
        .map(|pair| (pair.0.to_string(), pair.1.to_string()))
        .collect();
    for &(n, v) in &tweak.set {
        match base.iter_mut().find(|pair| pair.0 == n) {
            Some(existing) => existing.1 = v.to_string(),
            None => base.push((n.to_string(), v.to_string())),
        }
    }
    base
}

/// The base of the documents that show `value`, and of the one each is compared with: the base, with what the tweak sets
/// for that value.
fn base_for_value(base: &[(String, String)], tweak: &Tweak, value: &str) -> Vec<(String, String)> {
    let mut pairs = base.to_vec();
    for &(_, n, v) in tweak.for_values.iter().filter(|(values, _, _)| values.contains(&value)) {
        match pairs.iter_mut().find(|pair| pair.0 == n) {
            Some(existing) => existing.1 = v.to_string(),
            None => pairs.push((n.to_string(), v.to_string())),
        }
    }
    pairs
}

/// The attributes of the document that shows `attribute` with `value`: the base, less what the attribute excludes.
fn pairs_with_value(base: &[(String, String)], tweak: &Tweak, attribute: &Attribute, value: &str) -> Vec<(String, String)> {
    let mut pairs: Vec<(String, String)> =
        base.iter().filter(|pair| !tweak.without.iter().any(|w| *w == pair.0)).cloned().collect();
    match pairs.iter_mut().find(|pair| pair.0 == attribute.name) {
        Some(existing) => existing.1 = value.to_string(),
        None => pairs.push((attribute.name.clone(), value.to_string())),
    }
    pairs
}

/// Values to try in place of the schema's, by `element@attribute`, for a number whose effect shows only past a point
/// the schema's samples don't reach: a chart's axis already runs from zero to its data, so `min` shows below zero and
/// `max` above the data.
const TYPED_SAMPLES: &[(&str, &[&str])] = &[("chart@min", &["-50000"]), ("chart@max", &["100000"])];

/// The values to try for an attribute: the schema's, else the samples for free text. `None` when there are none.
fn values_to_try(attribute: &Attribute) -> Option<Vec<String>> {
    if let Some((_, values)) = TYPED_SAMPLES.iter().find(|(id, _)| *id == attribute.id()) {
        return Some(strs(values));
    }
    if !attribute.values.is_empty() {
        Some(attribute.values.clone())
    } else {
        strings(&attribute.id(), &attribute.name).map(strs)
    }
}

fn judge(attribute: &Attribute, subject: &Subject, tweak: &Tweak) -> Verdict {
    let base = base_pairs(subject, tweak);
    let content = tweak.content.unwrap_or(subject.content);
    let base_value = base.iter().find(|pair| pair.0 == attribute.name).map(|pair| pair.1.clone());
    if attribute.required && base_value.is_none() {
        return Verdict::Broken(format!("it is required: give the subject {} a value for it", subject.element));
    }

    let baseline_xml = (subject.build)(&attribute_string(&base), content);
    let baseline = match render(&baseline_xml) {
        Ok(bytes) => bytes,
        Err(e) => return Verdict::Broken(format!("the document without it does not render: {e}\n    {baseline_xml}")),
    };

    let Some(values) = values_to_try(attribute) else {
        return Verdict::Broken("no sample values: add them to `strings`".to_string());
    };

    let mut changed = false;
    let mut same = Vec::new();
    let mut errors = Vec::new();
    // The document each value is compared with: the one without the attribute, or for a value the tweak sets more
    // for, the one with that set.
    let mut baselines: Vec<(Vec<(String, String)>, Vec<u8>)> = vec![(base.clone(), baseline)];
    for value in values.iter().filter(|v| Some(*v) != base_value.as_ref()) {
        let value_base = base_for_value(&base, tweak, value);
        let index = match baselines.iter().position(|(b, _)| *b == value_base) {
            Some(index) => index,
            None => {
                let xml = (subject.build)(&attribute_string(&value_base), content);
                match render(&xml) {
                    Ok(bytes) => baselines.push((value_base.clone(), bytes)),
                    Err(e) => return Verdict::Broken(format!("the document without it for {value} does not render: {e}\n    {xml}")),
                }
                baselines.len() - 1
            }
        };
        let pairs = pairs_with_value(&value_base, tweak, attribute, value);
        match render(&(subject.build)(&attribute_string(&pairs), content)) {
            Ok(bytes) if bytes != baselines[index].1 => changed = true,
            Ok(_) => same.push(value.clone()),
            Err(_) if tweak.error_counts => changed = true,
            Err(e) => errors.push(format!("{value}: {e}")),
        }
    }

    if !changed {
        return if same.is_empty() && !errors.is_empty() {
            Verdict::Inconclusive(errors.join("; "))
        } else {
            Verdict::NoEffect { tried: same }
        };
    }
    // Without the attribute the default applies, and one value may be the same as it, in each document compared with.
    // A value of a required attribute is compared with the one the document has, so none may be the same.
    let allowed = if base_value.is_some() { 0 } else { baselines.len() };
    Verdict::Effect { same: if attribute.one_of { same } else { Vec::new() }, allowed }
}

/// The subject that exercises an attribute: one made for it, else the one of its element.
fn subject_for<'a>(subjects: &'a [Subject], attribute: &Attribute) -> Option<&'a Subject> {
    let of_element = || subjects.iter().filter(|s| s.element == attribute.element);
    of_element().find(|s| s.only.contains(&attribute.name.as_str())).or_else(|| of_element().find(|s| s.only.is_empty()))
}

fn reason<'a>(list: &'a [(&'a str, &'a str)], id: &str) -> Option<&'a str> {
    list.iter().find(|(key, _)| *key == id).map(|(_, why)| *why)
}

// ── The corpus of the SDKs' codegen check ─────────────────────────────────────

/// Where the corpus is written, from the root of the repository.
const CORPUS_FILE: &str = "test/codegen-corpus.json";

/// What the corpus file says about itself, for whoever finds it in the checkout of an SDK's CI.
const CORPUS_ABOUT: &str = "The documents attribute_effects renders, one for each attribute of the schema and, for an \
    enumeration or a boolean, one for each value, for scripts/check-codegen-sdk.mjs: each SDK's CI writes the code that \
    the code generator gives for a document, renders it and the XML, and requires the same PDF. Generated by `make \
    gen-codegen-corpus` from src/core/src/attribute_effects.rs; cargo test fails when it differs. Left out are the \
    data-binding attributes, which the code generator cannot write and data.rs tests; what attribute_effects excuses \
    and a value the engine refuses in any document, listed under excused with the reason.";

/// A document of the corpus: what it shows, as `element@attribute=value`, and its XML.
struct CorpusDocument {
    id: String,
    xml: String,
}

/// An attribute or a value left out of the corpus, as `element@attribute` or with `=value`, and why.
struct Excused {
    id: String,
    why: String,
}

/// The document for a value that the document of the test cannot show, because the engine refuses it there, or `None`
/// when no document can. A name that something looks up (a color, a profile, an image) is renamed alone by the test,
/// which leaves what uses it dangling, and the error is the effect it counts; the corpus renames the use as well.
/// A few values need more than the subject gives: a heading below h2 needs the levels above it, a circle takes a radius, an
/// inset a top and a height, and the strict Factur-X flag an invoice of the type the spec asks for.
fn corrected(id: &str, xml: &str, lookup_of: Option<&str>, value: &str) -> Option<String> {
    if let Some(level) = id.strip_prefix("text@role=h").and_then(|level| level.parse::<usize>().ok()) {
        let levels: String = (1..level).map(|l| format!(r#"<text role="h{l}">Lpdf</text>"#)).collect();
        return Some(xml.replace(r#"<text role="h1">Lpdf</text>"#, &levels));
    }
    let fixed = match id {
        "output@facturx-strict=true" => xml.replace(r#"mime="application/xml""#, r#"mime="text/xml""#),
        "region@pin=inset" => xml.replace(r#"pin="inset""#, r#"pin="inset" top="20pt" height="60pt""#),
        "shape@type=circle" => xml.replace(r#" width="100pt" height="40pt""#, r#" r="30pt""#),
        _ => {
            // As an attribute's whole value (`color="brand"`), after a prefix (`background="gradient:fade"`), or before
            // a tint (`background="brand 40%"`).
            let old = lookup_of?;
            xml.replace(&format!("\"{old}\""), &format!("\"{value}\""))
                .replace(&format!(":{old}\""), &format!(":{value}\""))
                .replace(&format!("\"{old} "), &format!("\"{value} "))
        }
    };
    (fixed != xml).then_some(fixed)
}

/// The documents that show each value of each attribute attribute_effects tries, and what it leaves out: the
/// attributes it cannot exercise or finds ignored, the values it finds ignored, and a document the engine refuses.
/// An attribute that the engine ignores changes no PDF, so a codegen check cannot see it.
fn corpus(
    attributes: &[Attribute],
    subjects: &[Subject],
    tweaks: &HashMap<String, Tweak>,
) -> (Vec<CorpusDocument>, Vec<Excused>) {
    let mut documents = Vec::new();
    let mut excused = Vec::new();
    for attribute in attributes {
        let id = attribute.id();
        if attribute.name.starts_with("data-") {
            continue;
        }
        if let Some(why) = reason(UNTESTED, &id).or_else(|| reason(IGNORED, &id)) {
            excused.push(Excused { id, why: why.to_string() });
            continue;
        }
        // The test above reports an attribute with no subject or no values.
        let (Some(subject), Some(values)) = (subject_for(subjects, attribute), values_to_try(attribute)) else { continue };
        let default = Tweak::default();
        let tweak = tweaks.get(&id).unwrap_or(&default);
        let base = base_pairs(subject, tweak);
        let content = tweak.content.unwrap_or(subject.content);
        for value in values {
            let value_id = format!("{id}={value}");
            if let Some(why) = reason(IGNORED_VALUES, &value_id) {
                excused.push(Excused { id: value_id, why: why.to_string() });
                continue;
            }
            let value_base = base_for_value(&base, tweak, &value);
            let mut xml = (subject.build)(&attribute_string(&pairs_with_value(&value_base, tweak, attribute, &value)), content);
            if render(&xml).is_err() {
                let base_value = base.iter().find(|pair| pair.0 == attribute.name).map(|pair| pair.1.as_str());
                let lookup_of = base_value.filter(|_| tweak.error_counts);
                if let Some(fixed) = corrected(&value_id, &xml, lookup_of, &value) {
                    xml = fixed;
                }
            }
            let rendered = match render(&xml) {
                Ok(_) => {
                    documents.push(CorpusDocument { id: value_id, xml });
                    true
                }
                Err(e) => {
                    excused.push(Excused { id: value_id, why: format!("the engine refuses the document: {e}") });
                    false
                }
            };
            // Every value of an enumeration or a boolean is another word in the code; the samples of a measure, a
            // number or a text are the same kind of literal, so the first the engine takes stands for them all.
            if rendered && !attribute.one_of {
                break;
            }
        }
    }
    (documents, excused)
}

/// The corpus file: one document or excuse to a line, so a change shows in a diff as the lines it touches.
fn corpus_json(documents: &[CorpusDocument], excused: &[Excused]) -> String {
    let documents: Vec<String> = documents
        .iter()
        .map(|d| format!("    {}", serde_json::json!({ "id": d.id, "xml": d.xml })))
        .collect();
    let excused: Vec<String> =
        excused.iter().map(|e| format!("    {}", serde_json::json!({ "id": e.id, "why": e.why }))).collect();
    format!(
        "{{\n  \"about\": {},\n  \"documents\": [\n{}\n  ],\n  \"excused\": [\n{}\n  ]\n}}\n",
        serde_json::Value::from(CORPUS_ABOUT),
        documents.join(",\n"),
        excused.join(",\n")
    )
}

/// `UPDATE_CODEGEN_CORPUS=1 cargo test --manifest-path src/core/Cargo.toml codegen_corpus` writes the file.
#[test]
fn the_codegen_corpus_is_current() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let text = std::fs::read_to_string(root.join("schema/lpdf.xsd")).expect("schema/lpdf.xsd");
    let doc = Document::parse(&text).expect("the schema is XML");
    let (documents, excused) = corpus(&with_contexts(schema_attributes(&doc)), &subjects(), &tweaks());
    let built = corpus_json(&documents, &excused);

    let path = root.join(CORPUS_FILE);
    if std::env::var("UPDATE_CODEGEN_CORPUS").is_ok() {
        std::fs::write(&path, &built).expect("write the corpus");
        println!("updated {CORPUS_FILE}: {} documents, {} left out", documents.len(), excused.len());
        return;
    }
    let current = std::fs::read_to_string(&path)
        .unwrap_or_else(|_| panic!("{CORPUS_FILE} is missing: run `make gen-codegen-corpus` to generate it"));
    assert!(
        current.replace("\r\n", "\n") == built,
        "{CORPUS_FILE} differs from the documents attribute_effects builds: run `make gen-codegen-corpus` and commit it"
    );
}

#[test]
fn every_attribute_of_the_schema_does_something() {
    let text = std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../schema/lpdf.xsd"))
        .expect("schema/lpdf.xsd");
    let doc = Document::parse(&text).expect("the schema is XML");
    let attributes = with_contexts(schema_attributes(&doc));
    let subjects = subjects();
    let tweaks = tweaks();

    let ids: BTreeSet<String> = attributes.iter().map(Attribute::id).collect();
    let elements: BTreeSet<&str> = attributes.iter().map(|a| a.element.as_str()).collect();
    let mut problems: Vec<String> = Vec::new();

    // Everything named here has to be in the schema.
    for (id, _) in IGNORED.iter().chain(INVISIBLE.iter()).chain(UNTESTED.iter()) {
        if !ids.contains(*id) {
            problems.push(format!("{id} is listed here and is not in the schema"));
        }
    }
    for (id, _) in IGNORED_VALUES {
        let attribute = id.split('=').next().unwrap();
        if !ids.contains(attribute) {
            problems.push(format!("{id} is listed here and is not in the schema"));
        }
    }
    for id in tweaks.keys() {
        if !ids.contains(id) {
            problems.push(format!("a tweak for {id}, which is not in the schema"));
        }
    }
    for subject in &subjects {
        if !elements.contains(subject.element) {
            problems.push(format!("a subject for {}, which is not in the schema", subject.element));
        }
    }

    let (mut tested, mut ignored, mut invisible, mut skipped) = (0, 0, 0, 0);
    for attribute in &attributes {
        let id = attribute.id();
        if attribute.name.starts_with("data-") || reason(UNTESTED, &id).is_some() {
            skipped += 1;
            continue;
        }
        let Some(subject) = subject_for(&subjects, attribute) else {
            problems.push(format!("{id}: no subject for the element {}: add one to `subjects`", attribute.element));
            continue;
        };
        let default = Tweak::default();
        let tweak = tweaks.get(&id).unwrap_or(&default);
        let verdict = judge(attribute, subject, tweak);
        tested += 1;

        match (&verdict, reason(IGNORED, &id), reason(INVISIBLE, &id)) {
            (Verdict::Effect { .. }, Some(why), _) => {
                problems.push(format!("{id} has an effect now; it is listed as ignored ({why}). Remove it from IGNORED"));
            }
            (Verdict::Effect { .. }, None, Some(_)) => invisible += 1,
            (Verdict::NoEffect { .. }, Some(_), _) => ignored += 1,
            (Verdict::NoEffect { .. }, None, Some(why)) => {
                problems.push(format!("{id} changes nothing now; it is listed as invisible ({why}). Move it to IGNORED"));
            }
            (Verdict::NoEffect { tried }, None, None) => {
                problems.push(format!("{id}: no value changes the PDF (tried {})", tried.join(", ")));
            }
            (Verdict::Inconclusive(why), ..) => problems.push(format!("{id}: inconclusive, every value failed to render: {why}")),
            (Verdict::Broken(why), ..) => problems.push(format!("{id}: {why}")),
            (Verdict::Effect { same, allowed }, None, None) => {
                let unexplained: Vec<String> =
                    same.iter().filter(|v| reason(IGNORED_VALUES, &format!("{id}={v}")).is_none()).cloned().collect();
                if unexplained.len() > *allowed {
                    for value in unexplained {
                        problems.push(format!("{id}={value}: this value changes nothing"));
                    }
                }
            }
        }
    }

    // A value listed as ignored has to be one that still changes nothing.
    for (value_id, why) in IGNORED_VALUES {
        let Some((id, value)) = value_id.split_once('=') else {
            problems.push(format!("{value_id} should read element@attribute=value"));
            continue;
        };
        // An attribute or an element that is not there has been reported above.
        let Some(attribute) = attributes.iter().find(|a| a.id() == id) else { continue };
        let Some(subject) = subject_for(&subjects, attribute) else { continue };
        let default = Tweak::default();
        let tweak = tweaks.get(id).unwrap_or(&default);
        if let Verdict::Effect { same, .. } = judge(attribute, subject, tweak)
            && !same.iter().any(|v| v == value)
        {
            problems
                .push(format!("{value_id} has an effect now; it is listed as ignored ({why}). Remove it from IGNORED_VALUES"));
        }
    }

    println!(
        "{tested} attributes tried: {ignored} known to be ignored, {invisible} change the file and not the page; {skipped} not tried"
    );
    assert!(problems.is_empty(), "\n{}\n", problems.join("\n"));
}

// ── A wrong value ─────────────────────────────────────────────────────────────

/// A value that is none of an enumeration's, and no boolean either.
const WRONG_VALUE: &str = "zzz";

/// An error without the place the parser found it at (`<td> at line 1, col 72: `), which has numbers of its own.
fn without_location(error: &str) -> &str {
    match error.find(" at line ") {
        Some(at) => error[at..].split_once(": ").map_or(error, |(_, rest)| rest),
        None => error,
    }
}

/// The values an error names, as words (`top-left` is a word, `top, left` is two) or, for a value of two words, as
/// they stand. `h1 to h6` names every value from `h1` to `h6` in the schema's order, so a range can say what a list of
/// six would.
fn values_named<'a>(message: &str, values: &'a [String]) -> Vec<&'a str> {
    let words: Vec<&str> =
        message.split(|c: char| !(c.is_alphanumeric() || c == '-' || c == '_')).filter(|word| !word.is_empty()).collect();
    let position = |word: &str| values.iter().position(|v| v == word);
    let mut named: Vec<&str> = values
        .iter()
        .filter(|v| if v.contains(' ') { message.contains(v.as_str()) } else { words.contains(&v.as_str()) })
        .map(String::as_str)
        .collect();
    for window in words.windows(3) {
        if window[1] == "to"
            && let (Some(from), Some(to)) = (position(window[0]), position(window[2]))
            && from <= to
        {
            named.extend(values[from..=to].iter().map(String::as_str));
        }
    }
    named
}

/// What an error lists after `expected` or `use`, as in `expected start, center, or end` or `use top, bottom or inset`,
/// one item for each name. Nothing for an error that says neither followed by a plain list, such as one that describes
/// a range.
fn listed_in_error(message: &str) -> Vec<String> {
    let after = |marker: &str| message.rfind(marker).map(|at| (at, &message[at + marker.len()..]));
    let (_, after) = [after("expected "), after(" use ")].into_iter().flatten().max_by_key(|(at, _)| *at).unzip();
    let Some(after) = after else { return Vec::new() };
    let list = after.split([')', ';']).next().unwrap_or("");
    if [" to ", " from ", " for "].iter().any(|word| list.contains(word)) {
        return Vec::new();
    }
    list.replace(" or ", ",")
        .split(',')
        .map(|item| item.trim().trim_matches('\'').trim_matches('"').to_string())
        .filter(|item| !item.is_empty())
        .collect()
}

/// Every attribute whose type is a closed enumeration or a boolean refuses a value that isn't one of its own, with an
/// error that names the value and every value it takes. An attribute that falls back to a default for a typo, as
/// `orientation="landscpe"` did for a portrait page, changes the PDF and says nothing, which no test of the valid
/// values notices. An error that names values the attribute doesn't take, as `td` `valign` did, sends the author to
/// a value that is refused. The document of each is the one `every_attribute_of_the_schema_does_something` renders,
/// with a value of the enumeration that renders, and then with the wrong one.
#[test]
fn every_closed_enumeration_refuses_a_wrong_value() {
    let text = std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../schema/lpdf.xsd"))
        .expect("schema/lpdf.xsd");
    let doc = Document::parse(&text).expect("the schema is XML");
    let attributes = with_contexts(schema_attributes(&doc));
    let subjects = subjects();
    let tweaks = tweaks();

    let mut problems: Vec<String> = Vec::new();
    let mut tried = 0;
    for attribute in attributes.iter().filter(|a| a.one_of && !a.name.starts_with("data-")) {
        let id = attribute.id();
        let Some(subject) = subject_for(&subjects, attribute) else {
            problems.push(format!("{id}: no subject for the element {}: add one to `subjects`", attribute.element));
            continue;
        };
        let default = Tweak::default();
        let tweak = tweaks.get(&id).unwrap_or(&default);
        let base = base_pairs(subject, tweak);
        let content = tweak.content.unwrap_or(subject.content);
        let document = |value_base: &[(String, String)], value: &str| {
            (subject.build)(&attribute_string(&pairs_with_value(value_base, tweak, attribute, value)), content)
        };

        // The first value of the enumeration that renders in the subject's document: a few need more than it gives.
        let Some(value_base) = attribute.values.iter().find_map(|value| {
            let value_base = base_for_value(&base, tweak, value);
            render(&document(&value_base, value)).is_ok().then_some(value_base)
        }) else {
            problems.push(format!("{id}: no value of it renders in the subject's document: fix the subject or the tweak"));
            continue;
        };

        match render(&document(&value_base, WRONG_VALUE)) {
            Ok(_) => problems.push(format!("{id}: the value {WRONG_VALUE} renders, with no error")),
            Err(e) if !e.contains(WRONG_VALUE) => {
                problems.push(format!("{id}: the value {WRONG_VALUE} is refused, and the error doesn't name it: {e}"));
            }
            Err(e) => {
                tried += 1;
                let message = without_location(&e);
                let named = values_named(message, &attribute.values);
                let left_out: Vec<&str> =
                    attribute.values.iter().map(String::as_str).filter(|v| !named.contains(v)).collect();
                if !left_out.is_empty() {
                    problems.push(format!("{id}: the error doesn't name {}: {e}", left_out.join(", ")));
                }
                let added: Vec<String> = listed_in_error(message)
                    .into_iter()
                    .filter(|item| !attribute.values.contains(item))
                    .collect();
                if !added.is_empty() {
                    problems.push(format!("{id}: the error names {}, which the schema doesn't list: {e}", added.join(", ")));
                }
            }
        }
    }

    println!("{tried} attributes refuse a wrong value");
    assert!(problems.is_empty(), "\n{}\n", problems.join("\n"));
}

/// The fonts `core` takes are the schema's `BuiltinFont`, since the parser checks the name against its own list.
#[test]
fn the_built_in_fonts_are_the_schemas() {
    let text = std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../schema/lpdf.xsd"))
        .expect("schema/lpdf.xsd");
    let doc = Document::parse(&text).expect("the schema is XML");
    let core = schema_attributes(&doc).into_iter().find(|a| a.id() == "font@core").expect("font@core is in the schema");
    assert_eq!(core.values, crate::pdf::BUILTIN_FONTS);
}

/// Every closed enumeration of the schema has a constant of the SDKs, with its values in the schema's order and each
/// member a name that all five languages accept. `CONSTANTS`, the table `lpdf codegen` writes constants from, is
/// generated from the schema (`scripts/gen-sdk-api.mjs`), and this holds the generator to it from the engine's side. The
/// slots of the tokens and the two keywords of a width or a height are the ones it leaves out.
#[test]
fn every_closed_enumeration_has_a_constant() {
    let text = std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../schema/lpdf.xsd"))
        .expect("schema/lpdf.xsd");
    let doc = Document::parse(&text).expect("the schema is XML");

    let mut problems: Vec<String> = Vec::new();
    // An enumeration written inline on an attribute has no type to make a constant of: it is a named type, or an error.
    for attribute in doc.descendants().filter(|n| is(*n, "attribute")) {
        let inline = attribute.children().find(|n| is(*n, "simpleType"));
        if inline.is_some_and(|simple| simple.descendants().any(|n| is(n, "enumeration"))) {
            let name = attribute.attribute("name").unwrap_or("?");
            problems.push(format!("the attribute {name} (line {}) declares its enumeration inline: give it a named type", doc.text_pos_at(attribute.range().start).row));
        }
    }
    let mut enumerations = 0;
    for simple in doc.root_element().children().filter(|n| is(*n, "simpleType")) {
        let name = simple.attribute("name").expect("a top-level type has a name");
        let Some(restriction) = simple.children().find(|n| is(*n, "restriction")) else { continue };
        let values: Vec<&str> = restriction.children().filter(|n| is(*n, "enumeration")).filter_map(|n| n.attribute("value")).collect();
        if values.is_empty() || name == "Boolean" || ["TokenScale", "HeightMode", "WidthMode"].contains(&name) {
            continue;
        }
        enumerations += 1;
        // The named part of a union is the constant of the union's name: `PageSizeNamed` is `PageSize`.
        let constant_name = name.strip_suffix("Named").unwrap_or(name);
        let Some(constant) = crate::schema_attrs::CONSTANTS.iter().find(|c| c.name == constant_name) else {
            problems.push(format!("{name} has no constant {constant_name}"));
            continue;
        };
        let members: Vec<&str> = constant.members.iter().map(|m| m.value).collect();
        if members != values {
            problems.push(format!("{constant_name} has the values {members:?}, the schema's {name} {values:?}"));
        }
        for crate::attr_types::Member { value, pascal, snake } in constant.members {
            let identifier = |name: &str, case: fn(char) -> bool| {
                name.starts_with(|c: char| c.is_ascii_uppercase()) && name.chars().all(|c| c.is_ascii_alphanumeric() || case(c))
            };
            if !identifier(pascal, |_| false) || !identifier(snake, |c| c == '_' || c.is_ascii_uppercase()) || snake.chars().any(|c| c.is_ascii_lowercase()) {
                problems.push(format!("{constant_name}'s member for '{value}' is {pascal} and {snake}, not names every language accepts"));
            }
        }
    }
    assert!(enumerations >= 30, "only {enumerations} closed enumerations were found: the test reads the schema wrongly");
    assert_eq!(crate::schema_attrs::CONSTANTS.len(), enumerations, "a constant that is none of the schema's enumerations");
    assert!(problems.is_empty(), "the constants are not the schema's closed enumerations:\n{}", problems.join("\n"));
}
