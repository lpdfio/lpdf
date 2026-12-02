//! A no-break space, U+00A0 or the narrow U+202F: no line breaks at one, whether the text comes from the XML, a tree,
//! the data or Markdown, and an embedded font with no glyph for one draws its space, in a PDF/A file too. The WASI
//! crate has its own `LpdfEngine`, so these run with the core library only.

use serde_json::Value;
use ttf_parser::Face;

use crate::{LpdfEngine, RenderEncryption};

/// The two no-break spaces, each with the character reference the XML writes it with.
const NO_BREAK_SPACES: [(char, &str); 2] = [('\u{A0}', "&#160;"), ('\u{202F}', "&#8239;")];

const SIZE: f32 = 12.0;

/// The width of `text` in Helvetica at `SIZE`, as the layout measures it.
fn width(text: &str) -> f32 {
    crate::layout::text_width("Helvetica", text, SIZE)
}

/// A document whose layout holds `body`.
fn document(body: &str) -> String {
    format!(r#"<lpdf version="1"><document size="A4" font="Helvetica"><section><layout>{body}</layout></section></document></lpdf>"#)
}

/// `text`'s content in Helvetica at `SIZE`, in a column `wide` points wide.
fn column(wide: f32, text: &str) -> String {
    format!(r#"<column width="{wide:.2}pt"><text font-size="{SIZE}pt">{text}</text></column>"#)
}

/// The words of each line `doc` draws, in order: the content of the text nodes at one height, joined by `|` where a
/// span starts a node of its own.
fn lines_of(mut doc: crate::parse::Document, data: Option<&str>) -> Vec<String> {
    if let Some(data) = data {
        crate::data::apply(&mut doc, serde_json::from_str(data).expect("JSON data")).expect("binds");
    }
    let pages = crate::layout::layout_document(&doc.section_layouts()).expect("lays out");
    let json: Value = serde_json::from_str(&crate::render::pages_to_json(&pages, Value::Null, Value::Null)).expect("JSON");
    let mut nodes: Vec<(f64, String)> = Vec::new();
    fn walk(node: &Value, out: &mut Vec<(f64, String)>) {
        if node["type"] == "text" {
            out.push((node["y"].as_f64().expect("y"), node["content"].as_str().expect("content").to_string()));
        }
        for child in node["nodes"].as_array().into_iter().flatten() {
            walk(child, out);
        }
    }
    for page in json["pages"].as_array().expect("pages") {
        walk(page, &mut nodes);
    }
    let mut lines: Vec<(f64, String)> = Vec::new();
    for (y, content) in nodes {
        match lines.last_mut() {
            Some((at, line)) if (*at - y).abs() < 0.01 => {
                line.push('|');
                line.push_str(&content);
            }
            _ => lines.push((y, content)),
        }
    }
    lines.into_iter().map(|(_, line)| line).collect()
}

fn xml_lines(xml: &str, data: Option<&str>) -> Vec<String> {
    lines_of(crate::parse::parse(xml).unwrap_or_else(|e| panic!("{e}: {xml}")), data)
}

// ── Line breaks ───────────────────────────────────────────────────────────────

#[test]
fn a_no_break_space_at_the_end_of_a_line_takes_the_words_around_it_to_the_next_line() {
    // Room for "Weight: 10" and not for the unit after it.
    let wide = width("Weight: 10") + 1.0;
    assert_eq!(xml_lines(&document(&column(wide, "Weight: 10 kg")), None), ["Weight: 10", "kg"], "a space breaks");
    for (space, reference) in NO_BREAK_SPACES {
        let lines = xml_lines(&document(&column(wide, &format!("Weight: 10{reference}kg"))), None);
        assert_eq!(lines, ["Weight:".to_string(), format!("10{space}kg")], "U+{:04X}", space as u32);
    }
}

#[test]
fn a_no_break_space_written_as_itself_keeps_its_words_together_too() {
    let wide = width("Weight: 10") + 1.0;
    for (space, _) in NO_BREAK_SPACES {
        let lines = xml_lines(&document(&column(wide, &format!("Weight: 10{space}kg"))), None);
        assert_eq!(lines, ["Weight:".to_string(), format!("10{space}kg")], "U+{:04X}", space as u32);
    }
}

#[test]
fn a_no_break_space_at_the_edge_of_a_span_keeps_the_span_with_the_word_before_it() {
    // "10" ends the first line by width, but the no-break space glues the span to it, so both go down.
    let wide = width("Weight: 10") + 1.0;
    let text = r##"Weight: 10&#160;<span color="#ff0000">kg</span>"##;
    assert_eq!(xml_lines(&document(&column(wide, text)), None), ["Weight:", "10\u{A0}|kg"]);
    let text = r##"Weight: <span color="#ff0000">10</span>&#160;kg"##;
    assert_eq!(xml_lines(&document(&column(wide, text)), None), ["Weight:", "10|\u{A0}kg"]);
}

#[test]
fn a_no_break_space_keeps_its_words_together_in_a_text_of_a_tree() {
    let wide = width("Weight: 10") + 1.0;
    for (space, _) in NO_BREAK_SPACES {
        let tree = serde_json::json!({
            "version": 1, "type": "document", "attrs": {"font": "Helvetica"},
            "nodes": [{"type": "section", "attrs": {}, "nodes": [{"type": "layout", "nodes": [
                {"type": "column", "attrs": {"width": format!("{wide:.2}pt")}, "nodes": [
                    {"type": "text", "attrs": {"font-size": format!("{SIZE}pt")}, "nodes": [format!("Weight: 10{space}kg")]},
                ]},
            ]}]}],
        });
        let doc = crate::parse::parse_tree(&tree.to_string()).expect("parses");
        assert_eq!(lines_of(doc, None), ["Weight:".to_string(), format!("10{space}kg")], "U+{:04X}", space as u32);
    }
}

#[test]
fn an_amount_from_the_data_written_for_french_stays_on_one_line() {
    // `Intl.NumberFormat('fr-FR', { style: 'currency', currency: 'EUR' })` writes a narrow no-break space between the
    // thousands and a no-break space before the currency.
    let amount = "1\u{202F}234,50\u{A0}€";
    let data = serde_json::json!({ "total": format!("Total {amount}") }).to_string();
    // Room for the amount and not for the word before it too.
    let wide = width("1 234,50 €") + 1.0;
    assert!(width("Total 1 234,50 €") > wide && width("Total 1") < wide);
    let xml = document(&format!(
        r#"<column width="{wide:.2}pt"><text font-size="{SIZE}pt" data-value="total">x</text></column>"#
    ));
    assert_eq!(xml_lines(&xml, Some(&data)), ["Total".to_string(), amount.to_string()]);
    // With plain spaces, the amount breaks where the width says.
    let data = serde_json::json!({ "total": "Total 1 234,50 €" }).to_string();
    assert_eq!(xml_lines(&xml, Some(&data)), ["Total 1", "234,50 €"]);
}

#[test]
fn a_table_column_sized_to_its_words_is_as_wide_as_an_amount_with_no_break_spaces() {
    // An auto column is as wide as its widest word, so an amount that is one word gets a line of its own width.
    let amount = "1\u{202F}234,50\u{A0}€";
    let data = serde_json::json!({ "total": amount }).to_string();
    let xml = document(&format!(
        r#"<table cols="auto auto"><tr><td><text font-size="{SIZE}pt" data-value="total">x</text></td><td><text font-size="{SIZE}pt">{}</text></td></tr></table>"#,
        "Words that fill the rest of the row. ".repeat(12)
    ));
    let lines = xml_lines(&xml, Some(&data));
    assert_eq!(lines.first().map(|line| line.split('|').next().unwrap_or_default()), Some(amount), "{lines:?}");
}

#[test]
fn a_no_break_space_in_markdown_keeps_its_words_together() {
    // A margin on the right that leaves room for "Weight: 10" and not for the unit after it.
    let wide = width("Weight: 10") + 1.0;
    let right = 595.28 - 36.0 - wide;
    for markdown in ["Weight: 10&nbsp;kg", "Weight: 10\u{A0}kg", "<p>Weight: 10&nbsp;kg</p>"] {
        let xml = format!(
            r#"<lpdf version="1"><document size="A4" font="Helvetica"><section><markdown margin="36pt {right:.2}pt 36pt 36pt"><markdown-styles><p font-size="{SIZE}pt"/></markdown-styles><markdown-content><![CDATA[{markdown}]]></markdown-content></markdown></section></document></lpdf>"#
        );
        assert_eq!(xml_lines(&xml, None), ["Weight:", "10\u{A0}kg"], "{markdown}");
    }
}

// ── An embedded font without a glyph for them ─────────────────────────────────

const MONTSERRAT: &[u8] = include_bytes!("../../../test/assets/fonts/Montserrat-Regular.ttf");

/// `font` with a character map of its own that maps what `font` maps but `left_out`: one format 12 subtable of
/// Windows Unicode (3, 10), which every reader of the font reads as it reads the font's own.
fn without(font: &[u8], left_out: &[char]) -> Vec<u8> {
    let face = Face::parse(font, 0).expect("the face parses");
    let mut mapped: Vec<(u32, u32)> = Vec::new();
    for subtable in face.tables().cmap.expect("a cmap").subtables.into_iter().filter(|s| s.is_unicode()) {
        subtable.codepoints(|code| {
            let glyph = char::from_u32(code).filter(|c| !left_out.contains(c)).and_then(|c| face.glyph_index(c));
            if let Some(glyph) = glyph {
                mapped.push((code, u32::from(glyph.0)));
            }
        });
    }
    mapped.sort_unstable();
    mapped.dedup_by_key(|(code, _)| *code);
    let mut cmap = Vec::new();
    for value in [0u16, 1, 3, 10] {
        cmap.extend(value.to_be_bytes());
    }
    cmap.extend(12u32.to_be_bytes());
    cmap.extend(12u16.to_be_bytes());
    cmap.extend(0u16.to_be_bytes());
    for value in [16 + 12 * mapped.len() as u32, 0, mapped.len() as u32] {
        cmap.extend(value.to_be_bytes());
    }
    for (code, glyph) in mapped {
        for value in [code, code, glyph] {
            cmap.extend(value.to_be_bytes());
        }
    }
    with_table(font, *b"cmap", &cmap)
}

/// `font` with its table `tag` replaced by `data`: each table after the directory, in the directory's order.
fn with_table(font: &[u8], tag: [u8; 4], data: &[u8]) -> Vec<u8> {
    let count = usize::from(u16::from_be_bytes([font[4], font[5]]));
    let word = |at: usize| u32::from_be_bytes(font[at..at + 4].try_into().expect("four bytes")) as usize;
    let mut out = font[..12].to_vec();
    let mut tables = Vec::new();
    for i in 0..count {
        let record = 12 + 16 * i;
        let own = &font[word(record + 8)..word(record + 8) + word(record + 12)];
        let table = if font[record..record + 4] == tag { data } else { own };
        out.extend(&font[record..record + 8]);
        out.extend(((12 + 16 * count + tables.len()) as u32).to_be_bytes());
        out.extend((table.len() as u32).to_be_bytes());
        tables.extend(table);
        tables.resize(tables.len().next_multiple_of(4), 0);
    }
    out.extend(tables);
    out
}

/// `text` in the font `brand`, loaded from `font`, aligned right in a column, so that how wide the layout and the
/// writer measure it moves where it is drawn; at PDF/A-2u when `pdfa` is set.
fn render_in(font: &[u8], text: &str, pdfa: bool) -> Result<Vec<u8>, String> {
    let mut engine = LpdfEngine::new("");
    engine.load_font("brand", font);
    engine.set_created_on("2026-12-01T09:30:00Z");
    let output = if pdfa { r#"<output pdfa="2u"/>"# } else { "" };
    let xml = format!(
        r#"<lpdf version="1"><assets><font name="brand" src="brand.ttf"/></assets><document font="brand"><meta title="No-break spaces"/>{output}<section><layout><column width="300pt"><text align="right">{text}</text></column></layout></section></document></lpdf>"#
    );
    engine.render_xml(&xml, None, &RenderEncryption::default())
}

#[test]
fn an_embedded_font_without_a_glyph_for_a_no_break_space_draws_its_space() {
    let font = without(MONTSERRAT, &['\u{A0}', '\u{202F}']);
    let face = Face::parse(&font, 0).expect("the font without them parses");
    assert!(face.glyph_index('\u{A0}').is_none() && face.glyph_index('\u{202F}').is_none(), "the font has neither");
    assert!(face.glyph_index('k').is_some(), "the font keeps the rest");
    // Drawn as the space and measured as it, the words come out as they do with plain spaces.
    let spaced = render_in(&font, "Weight 10 kg, total 1 234", false).expect("renders");
    let kept = render_in(&font, "Weight 10&#160;kg, total 1&#8239;234", false).expect("renders");
    assert!(kept == spaced, "a no-break space is drawn and measured as the font's space");
}

#[test]
fn a_pdfa_file_in_an_embedded_font_without_a_glyph_for_a_no_break_space_renders() {
    let font = without(MONTSERRAT, &['\u{A0}', '\u{202F}']);
    let spaced = render_in(&font, "Weight 10 kg, total 1 234", true).expect("renders");
    let kept = render_in(&font, "Weight 10&#160;kg, total 1&#8239;234", true)
        .unwrap_or_else(|e| panic!("a PDF/A file draws the space for a no-break space the font lacks: {e}"));
    assert!(kept == spaced, "a no-break space is drawn and measured as the font's space");
}

#[test]
fn an_embedded_font_with_a_glyph_for_a_no_break_space_draws_its_own() {
    // Montserrat has U+00A0 and not U+202F: the one it has is not swapped for the space.
    let face = Face::parse(MONTSERRAT, 0).expect("the face parses");
    assert!(face.glyph_index('\u{A0}').is_some_and(|glyph| Some(glyph) != face.glyph_index(' ')), "its own glyph");
    let own = render_in(MONTSERRAT, "Weight 10&#160;kg", false).expect("renders");
    let spaced = render_in(MONTSERRAT, "Weight 10 kg", false).expect("renders");
    assert!(own != spaced, "the font's own no-break space is drawn");
}
