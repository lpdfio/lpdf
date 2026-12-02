//! PDF/A renders of whole documents, with fonts and pictures loaded as an SDK loads them: what a PDF/A file gets,
//! what it refuses, and the samples `make check-pdfa` hands to veraPDF and qpdf. The WASI crate has its own
//! `LpdfEngine`, so these run with the core library only.

use std::path::{Path, PathBuf};

use crate::{LpdfEngine, RenderEncryption};

const CREATED_ON: &str = "2026-10-31T09:30:00Z";

fn test_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test")
}

fn read(path: &Path) -> Vec<u8> {
    std::fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The fixture `showcase-pdfa-<level>.xml`: a level, or `form`, the form's.
pub(crate) fn fixture(level: &str) -> String {
    String::from_utf8(read(&test_dir().join(format!("fixtures/showcase-pdfa-{level}.xml")))).expect("UTF-8")
}

/// An unlicensed engine with the fonts and pictures the fixtures declare, loaded under their names, as an SDK
/// loads what a document's `src` attributes name.
fn engine(created_on: Option<&str>) -> LpdfEngine {
    let mut engine = LpdfEngine::new("");
    let fonts = test_dir().join("assets/fonts");
    for (name, file) in [
        ("body", "CrimsonText-Regular.ttf"), ("italic", "CrimsonText-Italic.ttf"),
        ("heading", "CrimsonText-SemiBold.ttf"), ("sans", "Montserrat-Regular.ttf"),
    ] {
        engine.load_font(name, &read(&fonts.join(file)));
    }
    let images = test_dir().join("assets/images");
    for (name, file) in [("photo", "chapter-05-caterpillar.jpg"), ("chart", "image-sample.png"), ("badge", "image-square.png"), ("mark", "svg/structure.svg"),
        ("gray", "jpeg-png/gray.jpg"), ("keyed", "jpeg-png/palette-trns.png"),
        ("rgbkey", "jpeg-png/rgb-key.png"), ("graykey", "jpeg-png/gray16-key.png")] {
        engine.load_image(name, &read(&images.join(file)));
    }
    if let Some(date) = created_on {
        engine.set_created_on(date);
    }
    engine
}

pub(crate) fn render(xml: &str) -> Result<Vec<u8>, String> {
    engine(Some(CREATED_ON)).render_xml(xml, None, &RenderEncryption::default())
}

/// The fixture `showcase-pdfa-<level>.xml` rendered as an SDK renders it, unlicensed: for the snapshot tests.
pub(crate) fn render_fixture(level: &str) -> Vec<u8> {
    render(&fixture(level)).unwrap_or_else(|e| panic!("showcase-pdfa-{level}: {e}"))
}

fn text(pdf: &[u8]) -> String {
    String::from_utf8_lossy(pdf).into_owned()
}

/// A document in the font `body` with `pdfa="2b"`, `assets` beside the font, and `layout` as its one layout.
fn document(assets: &str, layout: &str) -> String {
    format!(
        r##"<lpdf version="1"><assets><font name="body" src="body.ttf"/>{assets}</assets>
        <document font="body"><output pdfa="2b"/><section><layout>{layout}</layout></section></document></lpdf>"##
    )
}

fn refused(xml: &str) -> String {
    render(xml).expect_err("a PDF/A render that is refused")
}

// ── What a PDF/A file gets ────────────────────────────────────────────────────

#[test]
fn a_pdfa_file_carries_its_level_profile_id_and_dates() {
    let pdf = render(&fixture("2b")).expect("renders");
    let pdf = text(&pdf);
    for expected in [
        "<pdfaid:part>2</pdfaid:part>", "<pdfaid:conformance>B</pdfaid:conformance>",
        "/Type /Metadata", "/Subtype /XML", "/OutputIntents [<<", "/S /GTS_PDFA1",
        "/OutputConditionIdentifier (sRGB IEC61966-2.1)", "/DestOutputProfile", "/N 3",
        "/CreationDate (D:20261031093000Z)", "/ModDate (D:20261031093000Z)",
        "<xmp:CreateDate>2026-10-31T09:30:00Z</xmp:CreateDate>", "/CIDToGIDMap /Identity",
    ] {
        assert!(pdf.contains(expected), "{expected}");
    }
    let trailer = &pdf[pdf.rfind("trailer").expect("a trailer")..];
    assert!(trailer.contains("/ID ["), "{trailer}");
}

#[test]
fn a_part_3_level_is_named_in_the_xmp_packet() {
    for (fixture_level, level, conformance) in [("2b", "3b", "B"), ("2u", "3u", "U")] {
        let xml = fixture(fixture_level).replace(&format!(r#"pdfa="{fixture_level}""#), &format!(r#"pdfa="{level}""#));
        let pdf = text(&render(&xml).unwrap_or_else(|e| panic!("{level}: {e}")));
        assert!(pdf.contains("<pdfaid:part>3</pdfaid:part>"), "{level}");
        assert!(pdf.contains(&format!("<pdfaid:conformance>{conformance}</pdfaid:conformance>")), "{level}");
        assert!(!pdf.contains("fx:"), "{level}: no invoice, no Factur-X metadata");
    }
}

#[test]
fn level_2u_is_named_in_the_xmp_packet() {
    let pdf = text(&render(&fixture("2u")).expect("renders"));
    assert!(pdf.contains("<pdfaid:conformance>U</pdfaid:conformance>"));
}

#[test]
fn every_link_of_a_pdfa_file_prints() {
    let pdf = text(&render(&fixture("2b")).expect("renders"));
    let links = pdf.matches("/Subtype /Link").count();
    // Two links of the document and the attribution line's on each of its two pages.
    assert_eq!(links, 4, "links");
    assert_eq!(pdf.matches("/F 4").count(), links, "a print flag on each link");
}

#[test]
fn the_same_document_gives_the_same_file() {
    assert_eq!(render(&fixture("2b")).expect("renders"), render(&fixture("2b")).expect("renders"));
}

#[test]
fn a_document_without_pdfa_gets_none_of_it() {
    let xml = fixture("2b").replace(r#"<output pdfa="2b" />"#, "");
    let pdf = text(&render(&xml).expect("renders"));
    for absent in ["/Metadata", "/OutputIntents", "/ModDate", "/CIDToGIDMap", "/F 4", "/ID ["] {
        assert!(!pdf.contains(absent), "{absent}");
    }
}

#[test]
fn pdfa_is_read_from_the_json_of_an_sdk() {
    let tree = |output: &str| format!(
        r#"{{"version":1,"type":"document","attrs":{{"output":{output}}},"nodes":[{{"type":"section","attrs":{{}},"nodes":[{{"type":"layout","attrs":{{}},"nodes":[]}}]}}]}}"#
    );
    let doc = crate::parse::parse_tree(&tree(r#"{"pdfa":"2u"}"#)).expect("parses");
    assert_eq!(doc.output.pdfa, Some(crate::pdfa::PdfA::Level2u));
    let doc = crate::parse::parse_tree(&tree(r#"{"pdfa":"3b"}"#)).expect("parses");
    assert_eq!(doc.output.pdfa, Some(crate::pdfa::PdfA::Level3b));
    let doc = crate::parse::parse_tree(&tree(r#"{"pdfa":"2a"}"#)).expect("parses");
    assert_eq!(doc.output.pdfa, Some(crate::pdfa::PdfA::Level2a));
    let doc = crate::parse::parse_tree(&tree(r#"{"pdfa":"3a"}"#)).expect("parses");
    assert_eq!(doc.output.pdfa, Some(crate::pdfa::PdfA::Level3a));
    let error = crate::parse::parse_tree(&tree(r#"{"pdfa":"1a"}"#)).unwrap_err();
    assert!(error.contains("'1a'") && error.contains("2a, 2b, 2u, 3a, 3b or 3u"), "{error}");
    assert_eq!(crate::parse::parse_tree(&tree(r#"{"pdfa":null}"#)).expect("parses").output.pdfa, None);
    let error = crate::parse::parse_tree(&tree(r#"{"pdfa":2}"#)).unwrap_err();
    assert!(error.contains("pdfa must be a string"), "{error}");
}

// ── Level a ───────────────────────────────────────────────────────────────────

/// `xml` with its `pdfa="2b"` at `level`.
fn at_level(xml: &str, level: &str) -> String {
    xml.replace(r#"pdfa="2b""#, &format!(r#"pdfa="{level}""#))
}

#[test]
fn level_a_tags_the_file_and_declares_pdfa_level_a_only() {
    for level in ["2a", "3a"] {
        let xml = fixture("2a").replace(r#"pdfa="2a""#, &format!(r#"pdfa="{level}""#));
        let pdf = text(&render(&xml).unwrap_or_else(|e| panic!("{level}: {e}")));
        for expected in [
            "/MarkInfo <<\n    /Marked true\n  >>", "/StructTreeRoot", "/Lang (en)", "/ParentTree", "/StructParents",
            "/S /H1\n", "/S /H2\n", "/S /Table\n", "/S /L\n", "/S /Link\n",
            "/Alt (Alice looks up at the Caterpillar, who sits on a mushroom and smokes a hookah)",
            "<pdfaid:conformance>A</pdfaid:conformance>",
        ] {
            assert!(pdf.contains(expected), "{level}: {expected}");
        }
        assert!(pdf.contains(&format!("<pdfaid:part>{}</pdfaid:part>", &level[..1])), "{level}");
        assert_eq!(pdf.matches("/S /Figure\n").count(), 1, "{level}: the pictures without alt are decoration");
        for absent in ["pdfuaid", "pdfaExtension", "/RoleMap"] {
            assert!(!pdf.contains(absent), "{level}: {absent}");
        }
    }
}

#[test]
fn level_a_does_not_run_the_checks_of_pdfua() {
    // No title, no lang, a picture and a barcode without alt, and a first heading of h3: each an error with pdfua.
    let assets = r#"<image name="chart" src="chart.png"/>"#;
    let layout = r#"<text role="h3">Fees</text><img name="chart" width="40pt"/><barcode type="qr" data="pay" width="40pt"/>"#;
    for level in ["2a", "3a"] {
        let pdf = text(&render(&at_level(&document(assets, layout), level)).unwrap_or_else(|e| panic!("{level}: {e}")));
        assert!(pdf.contains("/StructTreeRoot") && pdf.contains("<pdfaid:conformance>A</pdfaid:conformance>"), "{level}");
        for absent in ["/Lang", "pdfuaid", "/S /Figure"] {
            assert!(!pdf.contains(absent), "{level}: {absent}");
        }
    }
}

#[test]
fn level_a_with_pdfua_runs_the_checks_of_pdfua_and_declares_both() {
    for level in ["2a", "3a"] {
        let output = format!(r#"pdfa="{level}" pdfua="1""#);
        let bare = document("", "<text>A</text>").replace(r#"pdfa="2b""#, &output);
        let error = refused(&bare);
        assert!(error.starts_with(r#"<output pdfua="1">"#) && error.contains("add title to <meta>"), "{level}: {error}");
        let xml = bare.replace("<output ", r#"<meta title="Fees" lang="en"/><output "#);
        let pdf = text(&render(&xml).unwrap_or_else(|e| panic!("{level}: {e}")));
        for expected in [
            "<pdfaid:conformance>A</pdfaid:conformance>", "<pdfuaid:part>1</pdfuaid:part>",
            "<pdfaSchema:prefix>pdfuaid</pdfaSchema:prefix>", "/StructTreeRoot", "/Lang (en)",
        ] {
            assert!(pdf.contains(expected), "{level}: {expected}");
        }
    }
}

/// A text with U+F890, a character of the private use area that Crimson Text, the font `body`, draws.
const PRIVATE_USE: &str = "<text>Call us \u{F890} today</text>";

#[test]
fn a_private_use_character_is_an_error_at_level_a_that_says_what_to_change() {
    for (level, other) in [("2a", "2u"), ("3a", "3u")] {
        let error = refused(&at_level(&document("", PRIVATE_USE), level));
        assert!(error.starts_with(&format!(r#"<output pdfa="{level}">"#)), "{error}");
        assert!(error.contains("\"Call us \u{F890} today\" has U+F890") && error.contains("private use area"), "{error}");
        assert!(error.contains("ActualText") && error.contains(&format!(r#"use pdfa="{other}""#)), "{error}");
    }
}

#[test]
fn a_private_use_character_is_found_in_a_layer_and_a_table_and_in_the_planes_past_the_first() {
    let in_layer = document("", "<text>A</text>").replace(
        "<section>",
        "<section><layer><text-at x=\"40pt\" y=\"40pt\">Mark \u{F891}</text-at></layer>",
    );
    let error = refused(&at_level(&in_layer, "2a"));
    assert!(error.contains("U+F891"), "{error}");
    let in_table = document("", "<table cols=\"1fr\"><tr><td><text>Cell \u{F892}</text></td></tr></table>");
    let error = refused(&at_level(&in_table, "2a"));
    assert!(error.contains("U+F892"), "{error}");
    for (c, code) in [('\u{F0000}', "U+F0000"), ('\u{10FFFD}', "U+10FFFD")] {
        // Crimson Text has no glyph here, so the font's own refusal names the character first, at every level.
        let error = refused(&at_level(&document("", &format!("<text>{c}</text>")), "2a"));
        assert!(error.contains(code) && error.contains("no glyph"), "{error}");
    }
}

#[test]
fn a_private_use_character_renders_at_the_other_levels_and_with_pdfua_alone() {
    for level in ["2b", "2u", "3b", "3u"] {
        render(&at_level(&document("", PRIVATE_USE), level)).unwrap_or_else(|e| panic!("{level}: {e}"));
    }
    let pdfua = document("", PRIVATE_USE).replace(r#"<output pdfa="2b"/>"#, r#"<meta title="T" lang="en"/><output pdfua="1"/>"#);
    render(&pdfua).expect("PDF/UA alone renders it");
}

#[test]
fn a_lang_that_is_not_a_language_tag_is_an_error_at_level_a_only() {
    let xml = document("", "<text>A</text>").replace("<output ", r#"<meta lang="english language"/><output "#);
    for level in ["2a", "3a"] {
        let error = refused(&at_level(&xml, level));
        assert!(error.starts_with(&format!(r#"<output pdfa="{level}">"#)), "{error}");
        assert!(error.contains("lang 'english language' is not a language tag") && error.contains("leave lang out"), "{error}");
    }
    for level in ["2b", "2u", "3b", "3u"] {
        render(&at_level(&xml, level)).unwrap_or_else(|e| panic!("{level}: {e}"));
    }
}

// ── What it refuses ───────────────────────────────────────────────────────────

#[test]
fn a_level_the_engine_does_not_write_is_an_error() {
    let xml = document("", "<text>A</text>").replace(r#"pdfa="2b""#, r#"pdfa="1a""#);
    let error = refused(&xml);
    assert!(error.contains("<output>") && error.contains("'1a'") && error.contains("2a, 2b, 2u, 3a, 3b or 3u"), "{error}");
}

#[test]
fn pdfa_with_encryption_is_an_error_when_the_document_is_read() {
    let xml = document("", "<text>A</text>").replace(r#"pdfa="2b""#, r#"pdfa="2b" encrypt="aes-256""#);
    for error in [refused(&xml), crate::parse::parse(&xml).map(|_| ()).unwrap_err()] {
        assert!(error.contains("encrypt") && error.contains("forbids encryption") && error.contains("remove pdfa"), "{error}");
    }
}

#[test]
fn a_render_without_created_on_is_an_error_before_the_layout() {
    let xml = document("", "<text>A</text>");
    let error = engine(None).render_xml(&xml, None, &RenderEncryption::default()).unwrap_err();
    assert!(error.contains("created_on") && error.contains("no clock"), "{error}");
    let error = engine(Some("31/10/2026")).render_xml(&xml, None, &RenderEncryption::default()).unwrap_err();
    assert!(error.contains("'31/10/2026'"), "{error}");
}

#[test]
fn a_built_in_font_is_an_error_that_names_the_text() {
    let xml = r#"<lpdf version="1"><document><output pdfa="2b"/><section><layout><text>Quarterly figures</text></layout></section></document></lpdf>"#;
    let error = refused(xml);
    assert!(error.contains("\"Quarterly figures\"") && error.contains("Helvetica") && error.contains("<assets>"), "{error}");
}

#[test]
fn a_built_in_font_named_on_a_text_is_an_error_too() {
    let error = refused(&document("", r#"<text font="Times-Roman">Signed</text>"#));
    assert!(error.contains("\"Signed\"") && error.contains("Times-Roman"), "{error}");
}

#[test]
fn a_declared_font_whose_file_was_not_loaded_is_an_error_that_names_it() {
    let error = refused(&document(r#"<font name="brand" src="brand.ttf"/>"#, r#"<text font="brand">Logo</text>"#));
    assert!(error.contains("'brand'") && error.contains("not loaded"), "{error}");
}

#[test]
fn a_character_the_font_has_no_glyph_for_is_an_error_that_names_it() {
    let error = refused(&document("", "<text>Price 日本</text>"));
    assert!(error.contains("'日' (U+65E5)") && error.contains("'body'"), "{error}");
}

#[test]
fn a_font_whose_licence_forbids_embedding_is_an_error() {
    let mut engine = engine(Some(CREATED_ON));
    engine.load_font("body", &restricted(&read(&test_dir().join("assets/fonts/CrimsonText-Regular.ttf"))));
    let error = engine.render_xml(&document("", "<text>A</text>"), None, &RenderEncryption::default()).unwrap_err();
    assert!(error.contains("'body'") && error.contains("does not allow embedding"), "{error}");
}

/// `font` with the embedding permission of its OS/2 table set to restricted (`fsType` 2).
pub(crate) fn restricted(font: &[u8]) -> Vec<u8> {
    let mut font = font.to_vec();
    let tables = u16::from_be_bytes([font[4], font[5]]) as usize;
    let os2 = (0..tables)
        .map(|i| 12 + 16 * i)
        .find(|&record| &font[record..record + 4] == b"OS/2")
        .map(|record| u32::from_be_bytes(font[record + 8..record + 12].try_into().unwrap()) as usize)
        .expect("an OS/2 table");
    font[os2 + 8..os2 + 10].copy_from_slice(&2u16.to_be_bytes());
    font
}

/// One field of each kind a PDF/A file can hold, as a form has them.
const FORM: &str = r#"<column gap="8pt">
    <field type="text" name="email" value="ada@example.com" width="160pt" height="24pt"/>
    <field type="dropdown" name="size" value="M" options="S,M,L" width="80pt" height="24pt"/>
    <field type="checkbox" name="terms" width="16pt" height="16pt"/>
    <field type="radio" name="pay_card" group="pay" value="card" checked="true" width="14pt" height="14pt"/>
</column>"#;

/// A push button, which a PDF/A file refuses.
const BUTTON: &str = r#"<field type="button" name="send" label="Send" width="100pt" height="28pt"/>"#;

/// `FORM` at `level`, with the title and language a level a file says.
fn form_document(level: &str) -> String {
    document("", FORM)
        .replace(r#"pdfa="2b""#, &format!(r#"pdfa="{level}""#))
        .replace("<output ", r#"<meta title="A form" lang="en"/><output "#)
}

#[test]
fn a_form_is_a_pdfa_file_at_every_level() {
    for level in ["2a", "2b", "2u", "3a", "3b", "3u"] {
        let pdf = text(&render(&form_document(level)).unwrap_or_else(|e| panic!("{level}: {e}")));
        assert!(pdf.contains("/AcroForm"), "{level}");
    }
}

#[test]
fn every_widget_of_a_pdfa_form_prints() {
    let pdf = text(&render(&document("", FORM)).expect("renders"));
    let widgets: Vec<&str> = pdf.split("endobj").filter(|object| object.contains("/Subtype /Widget")).collect();
    assert_eq!(widgets.len(), 4);
    assert!(widgets.iter().all(|widget| widget.contains("/F 4")), "each widget has the Print flag, as a link of a PDF/A file has");
    // Without PDF/A nothing changes: a field has no flags.
    let xml = r##"<lpdf version="1"><document><section><layout>
        <field type="text" name="email" width="100pt"/></layout></section></document></lpdf>"##;
    let other = text(&render(xml).expect("renders"));
    let widget = other.split("endobj").find(|object| object.contains("/Subtype /Widget")).expect("a widget");
    assert!(!widget.contains("/F 4"), "{widget}");
}

#[test]
fn a_push_button_is_an_error_that_names_it() {
    let error = refused(&document("", BUTTON));
    assert!(error.contains("the push button 'send'") && error.contains("Remove the button"), "{error}");
}

#[test]
fn a_push_button_caption_is_in_the_font_of_the_document() {
    let xml = document("", BUTTON).replace(r#"<output pdfa="2b"/>"#, "");
    let pdf = text(&render(&xml).expect("a button in an embedded font renders"));
    assert!(!pdf.contains("Helv"), "the caption's font is the document's");
    assert!(pdf.contains("/CIDFontType2"));
}

#[test]
fn a_form_is_set_in_the_font_of_the_document_and_a_pdfa_file_embeds_it() {
    let pdf = text(&render(&document("", FORM)).expect("a form in an embedded font renders as PDF/A"));
    assert!(!pdf.contains("Helv"), "no built-in font is written, in the form's resources or anywhere");
    // F0 is the name face of the attribution, which an unlicensed render adds; the document's font is F1.
    assert!(pdf.contains("/DA (/F1 0 Tf 0 g)"), "the default appearance names the embedded font");
    assert!(pdf.contains("/DR <<"), "the form's resources hold it");
    assert!(pdf.contains("/CIDFontType2"), "and it is embedded");
}

#[test]
fn the_font_of_a_text_field_a_user_can_type_in_is_embedded_whole() {
    // A reader that redraws a field draws what is typed in the field's font, and pdfium draws nothing for a glyph the
    // file's copy lacks: a subset would have the glyphs of "ada@example.com" only.
    let size = |layout: &str| render(&document("", layout)).expect("renders").len();
    let text_only = size(r#"<text>ada@example.com</text>"#);
    let typed = size(r#"<field type="text" name="email" value="ada@example.com" width="160pt"/>"#);
    assert!(typed > text_only + 30_000, "a subset of {text_only} bytes against the whole font's {typed}");
    // What nobody types in shows what it holds, which the subset has.
    for field in [
        r#"<field type="text" name="email" value="ada@example.com" readonly="true" width="160pt"/>"#,
        r#"<field type="checkbox" name="terms" width="16pt"/>"#,
        r#"<field type="radio" name="pay" group="pay" value="card" width="14pt"/>"#,
        r#"<field type="dropdown" name="size" value="M" options="S,M,L" width="80pt"/>"#,
    ] {
        let layout = format!("<text>ada@example.com</text>{field}");
        let kept = size(&layout);
        assert!(kept < text_only + 5_000, "a subset of {text_only} bytes against {kept} with {field}");
    }
    // A push button shows its caption, which the subset has. PDF/A refuses a button, so this is a document without it,
    // with a typed field as the control that the size means something there too.
    let plain = |layout: &str| render(&document("", layout).replace(r#"<output pdfa="2b"/>"#, "")).expect("renders").len();
    let plain_text = plain(r#"<text>ada@example.com</text>"#);
    let plain_typed = plain(r#"<text>ada@example.com</text><field type="text" name="email" width="160pt"/>"#);
    assert!(plain_typed > plain_text + 30_000, "a subset of {plain_text} bytes against the whole font's {plain_typed}");
    let button = plain(r#"<text>ada@example.com</text><field type="button" name="send" label="Send" width="100pt" height="28pt"/>"#);
    assert!(button < plain_text + 5_000, "a subset of {plain_text} bytes against {button} with a push button");
    let face = read(&test_dir().join("assets/fonts/CrimsonText-Regular.ttf"));
    let chars = crate::pdf::chars_of_font(&face);
    assert!(['Z', 'Å', 'ö', '€'].iter().all(|c| chars.contains(c)) && chars.len() > 500, "{} characters", chars.len());
}

/// The value of each entry of each ToUnicode map of `pdf`: the second of the `<glyph> <value>` pair on a `bfchar` line.
fn to_unicode_values(pdf: &[u8]) -> Vec<String> {
    use miniz_oxide::inflate::decompress_to_vec_zlib;
    const START: &[u8] = b"\nstream\n";
    const END: &[u8] = b"\nendstream";
    let find = |from: usize, needle: &[u8]| pdf[from..].windows(needle.len()).position(|w| w == needle).map(|i| from + i);
    let mut values = Vec::new();
    let mut from = 0;
    while let Some(at) = find(from, START) {
        let start = at + START.len();
        let end = find(start, END).expect("a stream end");
        if let Ok(inflated) = decompress_to_vec_zlib(&pdf[start..end]) {
            let map = String::from_utf8_lossy(&inflated).into_owned();
            if map.contains("beginbfchar") {
                for line in map.lines().filter(|line| line.starts_with('<') && line.matches('<').count() == 2) {
                    values.push(line.rsplit('<').next().expect("a value").trim_end_matches('>').to_uppercase());
                }
            }
        }
        from = end;
    }
    values
}

#[test]
fn a_font_embedded_whole_maps_no_glyph_to_a_value_pdfa_forbids() {
    // veraPDF's PDF/A-2u rule 6.2.11.7.2: no ToUnicode value of zero, U+FEFF or U+FFFE. It checks the glyphs a page
    // draws, so a glyph of the whole font that no page draws passes it, and a validator that reads the whole map doesn't.
    for file in ["Montserrat-Regular.ttf", "Radley-Regular.ttf", "SourceSans3-Regular.otf", "SourceSans3VF-Upright.otf",
                 "SourceSans3VF-Upright.ttf"] {
        let chars = crate::pdf::chars_of_font(&read(&test_dir().join("assets/fonts").join(file)));
        assert!(chars.len() > 100, "{file}: {} characters", chars.len());
        assert!(['\u{0}', '\u{FEFF}', '\u{FFFE}'].iter().all(|c| !chars.contains(c)), "{file}");
    }
    let mut engine = engine(Some(CREATED_ON));
    let file = "SourceSans3VF-Upright.ttf";
    engine.load_font("sample", &read(&test_dir().join("assets/fonts").join(file)));
    let xml = format!(
        r#"<lpdf version="1"><assets><font name="sample" src="{file}"/></assets><document font="sample"><output pdfa="2u"/>
        <section><layout><field type="text" name="email" width="160pt"/></layout></section></document></lpdf>"#
    );
    let pdf = engine.render_xml(&xml, None, &RenderEncryption::default()).expect("renders");
    let values = to_unicode_values(&pdf);
    assert!(values.len() > 500, "{} entries in the maps", values.len());
    assert!(values.iter().all(|value| !["0000", "FEFF", "FFFE"].contains(&value.as_str())), "a forbidden value");
    let form = to_unicode_values(&render_fixture("form"));
    assert!(form.len() > 1_000 && form.iter().all(|value| !["0000", "FEFF", "FFFE"].contains(&value.as_str())));
}

#[test]
fn a_font_embedded_whole_renders_the_same_bytes_each_time() {
    // A whole font has glyphs that several characters map to, and which of them the file's map back to Unicode names
    // is the lowest, not whichever a hash map gives first.
    let first = render_fixture("form");
    for run in 1..6 {
        assert!(render_fixture("form") == first, "render {run} differs from the first");
    }
}

#[test]
fn a_form_follows_the_font_around_it_where_a_box_sets_another() {
    let layout = r#"<column><field type="text" name="a" width="80pt"/>
        <column font="italic"><field type="text" name="b" width="80pt"/></column></column>"#;
    let assets = r#"<font name="italic" src="italic.ttf"/>"#;
    let pdf = text(&render(&document(assets, layout)).expect("renders"));
    assert!(pdf.contains("/DA (/F1 0 Tf 0 g)") && pdf.contains("/DA (/F2 0 Tf 0 g)"), "a field each in its own font");
    let resources = &pdf[pdf.find("/AcroForm").expect("a form")..];
    assert!(resources.contains("/F1 ") && resources.contains("/F2 "), "both in the form's resources");
}

#[test]
fn a_form_field_in_a_built_in_font_is_an_error_that_says_to_set_the_font() {
    let error = refused(&document("", r#"<column font="Helvetica"><field type="text" name="email" width="120pt"/></column>"#));
    assert!(error.contains("the form field 'email' is in Helvetica"), "{error}");
    assert!(error.contains("font on the document or on a box around the field"), "{error}");
}

#[test]
fn a_form_field_with_a_character_its_font_lacks_is_an_error() {
    let error = refused(&document("", r#"<field type="text" name="email" value="日本" width="120pt"/>"#));
    assert!(error.contains("the form field 'email' has '日'") && error.contains("no glyph"), "{error}");
}

#[test]
fn a_form_without_a_font_keeps_helvetica() {
    let xml = r##"<lpdf version="1"><document><section><layout>
        <field type="text" name="email" width="120pt"/></layout></section></document></lpdf>"##;
    let pdf = text(&render(xml).expect("renders"));
    assert!(pdf.contains("/DA (/Helv 0 Tf 0 g)") && pdf.contains("/Helv "), "{pdf}");
}

#[test]
fn the_digits_of_a_barcode_are_an_error() {
    let error = refused(&document("", r#"<barcode type="code128" data="ABC" hrt="true"/>"#));
    assert!(error.contains("hrt=\"false\""), "{error}");
    assert!(render(&document("", r#"<barcode type="code128" data="ABC"/>"#)).is_ok(), "without its digits it renders");
}

#[test]
fn a_cmyk_color_is_an_error_that_names_it() {
    for layout in [
        r#"<text color="cmyk(0, 0, 0, 100)">A</text>"#,
        r#"<column background="cmyk(0 100 100 0)"><text>A</text></column>"#,
        r##"<column background="#ffffff" shadow="2pt 2pt cmyk(0 0 0 100)"><text>A</text></column>"##,
        r#"<divider color="cmyk(100, 0, 0, 0)"/>"#,
    ] {
        let error = refused(&document("", layout));
        assert!(error.contains("cmyk(") && error.contains("sRGB output intent"), "{layout}: {error}");
    }
}

#[test]
fn a_cmyk_page_background_or_layer_shape_is_an_error() {
    let section = |inner: &str, background: &str| format!(
        r#"<lpdf version="1"><assets><font name="body" src="body.ttf"/></assets><document font="body"><output pdfa="2b"/>
        <section{background}>{inner}<layout><text>A</text></layout></section></document></lpdf>"#
    );
    let error = refused(&section("", r#" background="cmyk(0, 0, 10, 0)""#));
    assert!(error.contains("cmyk(0, 0, 10, 0)"), "{error}");
    let error = refused(&section(r#"<layer><rect x="0pt" y="0pt" width="10pt" height="10pt" fill="cmyk(0 0 0 50)"/></layer>"#, ""));
    assert!(error.contains("cmyk(0, 0, 0, 50)"), "{error}");
}

#[test]
fn a_gradient_of_cmyk_colors_is_an_error_that_names_it() {
    let tokens = r#"<tokens><gradients><gradient name="ink" type="linear" from="cmyk(0 0 0 100)" to="cmyk(0 0 0 0)"/></gradients></tokens>"#;
    let xml = document("", r#"<column background="gradient:ink" height="20pt"/>"#)
        .replacen("</assets>", &format!("</assets>{tokens}"), 1);
    let error = refused(&xml);
    assert!(error.contains("'ink'") && error.contains("CMYK"), "{error}");
}

// ── The samples of the external check ─────────────────────────────────────────

/// The fonts of `test/assets/fonts` whose font programs the fixtures don't have, each with the name of its sample:
/// CFF outlines, embedded as OpenType, and the CFF2 and TrueType outlines of a variable font, embedded as TrueType.
const FONT_SAMPLES: [(&str, &str); 3] = [
    ("cff", "SourceSans3-Regular.otf"),
    ("cff2", "SourceSans3VF-Upright.otf"),
    ("variable-ttf", "SourceSans3VF-Upright.ttf"),
];

/// A PDF/A-2u page set in `file` of `test/assets/fonts`, rendered unlicensed, so that the attribution line is checked
/// too.
fn font_sample(file: &str) -> Vec<u8> {
    let mut engine = engine(Some(CREATED_ON));
    engine.load_font("sample", &read(&test_dir().join("assets/fonts").join(file)));
    let xml = format!(
        r#"<lpdf version="1"><assets><font name="sample" src="{file}"/></assets><document size="A4" font="sample">
        <meta title="{file}"/><output pdfa="2u"/><section><layout margin="48pt"><column gap="l">
        <text font-size="28pt">Source Sans 3 — {file}</text>
        <text font-size="12pt">Façade, naïve, Ørsted, Łódź, Dvořák — “quoted”, ‘single’, an en dash – and an em dash —,
        €5 and 3 × 4 ≤ 12. Every glyph here comes from the font named above, embedded and cut down to what the page
        uses, with a map back to Unicode.</text>
        <text font-size="9pt">The quick brown fox jumps over the lazy dog. 0123456789 ÀÉÎÕÜ àéîõü ß Œ œ ﬁ</text>
        </column></layout></section></document></lpdf>"#
    );
    engine.render_xml(&xml, None, &RenderEncryption::default()).unwrap_or_else(|e| panic!("{file}: {e}"))
}

/// Writes the files `scripts/check-pdfa.mjs` hands to veraPDF and qpdf, when `LPDF_PDFA_OUT` names a folder: the three
/// fixtures, rendered unlicensed, so that the attribution line is checked too, with their fonts and pictures, each
/// at its level of part 2 and of part 3, the 2b fixture linearized at 2b and at 3b, a page in each font of
/// `FONT_SAMPLES`, the Factur-X invoice of `showcase-facturx.xml`, a PDF/A-3b file that carries files, the PDF/UA
/// fixture at levels 2a and 3a, and stamped PDF/A files (`stamp_tests::write_pdfa_samples`). Without the variable the
/// test does nothing, so a plain `cargo test` needs no other tool.
#[test]
fn writes_pdfa_samples_for_the_external_check() {
    let Some(dir) = std::env::var_os("LPDF_PDFA_OUT") else { return };
    let dir = Path::new(&dir);
    std::fs::create_dir_all(dir).expect("the samples' folder");
    for level in ["2a", "2b", "2u"] {
        std::fs::write(dir.join(format!("pdfa-{level}.pdf")), render_fixture(level)).expect("a sample");
        let part_3 = level.replace('2', "3");
        let xml = fixture(level).replace(&format!(r#"pdfa="{level}""#), &format!(r#"pdfa="{part_3}""#));
        std::fs::write(dir.join(format!("pdfa-{part_3}.pdf")), render(&xml).expect("renders")).expect("a sample");
    }
    // Linearized, at a level of part 2 and of part 3: the linearization pass rewrites the finished file.
    for level in ["2b", "3b"] {
        let xml = fixture("2b").replace(r#"pdfa="2b""#, &format!(r#"pdfa="{level}" linearize="true""#));
        std::fs::write(dir.join(format!("pdfa-{level}-linearized.pdf")), render(&xml).expect("renders")).expect("a sample");
    }
    let (_, invoice) = crate::facturx_render_tests::cases().into_iter().find(|(case, _)| *case == "other-files").expect("a case");
    std::fs::write(dir.join("pdfa-3b-facturx.pdf"), crate::facturx_render_tests::render_case(&invoice)).expect("a sample");
    for (name, file) in FONT_SAMPLES {
        std::fs::write(dir.join(format!("pdfa-2u-{name}.pdf")), font_sample(file)).expect("a sample");
    }
    // A form in the document's embedded font, a field of each kind, at each level.
    for level in ["2a", "2b", "2u", "3a", "3b", "3u"] {
        let xml = form_document(level);
        std::fs::write(dir.join(format!("pdfa-{level}-form.pdf")), render(&xml).unwrap_or_else(|e| panic!("{level}: {e}"))).expect("a sample");
    }
    // The form fixture, which sets its fields in three fonts.
    std::fs::write(dir.join("pdfa-2u-form-showcase.pdf"), render_fixture("form")).expect("a sample");
    // A form nobody types in, whose font is the subset of the characters it shows.
    let checks = r#"<column gap="8pt"><text>Terms</text>
        <field type="text" name="ref" value="REF-1" readonly="true" width="120pt" height="24pt"/>
        <field type="checkbox" name="terms" width="16pt" height="16pt"/>
        <field type="radio" name="pay_card" group="pay" value="card" checked="true" width="14pt" height="14pt"/>
        <field type="dropdown" name="size" value="M" options="S,M,L" width="80pt" height="24pt"/></column>"#;
    let xml = document("", checks).replace(r#"pdfa="2b""#, r#"pdfa="2u""#);
    std::fs::write(dir.join("pdfa-2u-form-checks.pdf"), render(&xml).expect("renders")).expect("a sample");
    // With content in optional content groups, which a PDF/A file leaves out of them.
    let grouped = crate::ocg_render_tests::with_groups(&fixture("2u"));
    std::fs::write(dir.join("pdfa-2u-ocg.pdf"), render(&grouped).expect("renders")).expect("a sample");
    // With graph paper on each section, which the pages draw as one form XObject.
    std::fs::write(dir.join("pdfa-2u-ruling.pdf"), crate::ruling_render_tests::pdfa_sample()).expect("a sample");
    // With spot colors of RGB stand-ins, a tint, a gradient of tints and a die line that overprints.
    std::fs::write(dir.join("pdfa-2u-spot.pdf"), crate::spot_render_tests::pdfa_sample()).expect("a sample");
    // With an SVG picture, which is vector, in transparency groups of its own.
    std::fs::write(dir.join("pdfa-2u-svg.pdf"), crate::svg_render_tests::pdfa_sample()).expect("a sample");
    // With a gray JPEG, written as DeviceGray, a palette PNG whose transparency is a soft mask, and gray and RGB PNGs with a
    // transparent color.
    std::fs::write(dir.join("pdfa-2u-jpeg-png.pdf"), crate::image_render_tests::pdfa_sample()).expect("a sample");
    // Level a with PDF/UA beside it: the PDF/UA fixture, which says what PDF/UA asks.
    for level in ["2a", "3a"] {
        let pdf = crate::pdfua_render_tests::render_fixture_beside_pdfa(level);
        std::fs::write(dir.join(format!("pdfa-{level}-pdfua-1.pdf")), pdf).expect("a sample");
    }
    // Stamped PDF/A files, which must stay PDF/A.
    crate::stamp_tests::write_pdfa_samples(dir);
}

#[test]
fn a_page_in_each_kind_of_font_is_a_pdfa_file() {
    for (_, file) in FONT_SAMPLES {
        let pdf = text(&font_sample(file));
        assert!(pdf.contains("<pdfaid:conformance>U</pdfaid:conformance>"), "{file}");
    }
}
