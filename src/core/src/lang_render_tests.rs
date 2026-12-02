//! `lang` on `<meta>`: the catalog's `/Lang` in every file that says it, tagged or not, and a value that is not a
//! language tag refused whatever the file.

use lopdf::{Document, Object};

use crate::{LpdfEngine, RenderEncryption};

/// The catalog's `/Lang` of `pdf`, read with lopdf, which decrypts a file that opens without a password.
fn lang(pdf: &[u8]) -> Option<String> {
    let doc = Document::load_mem(pdf).unwrap_or_else(|e| panic!("the PDF doesn't load: {e}"));
    let catalog = doc.catalog().expect("a catalog");
    match catalog.get(b"Lang") {
        Ok(Object::String(bytes, _)) => Some(String::from_utf8(bytes.clone()).expect("an ASCII language tag")),
        Ok(other) => panic!("/Lang is not a string: {other:?}"),
        Err(_) => None,
    }
}

/// A plain document with `meta` as the attributes of its `<meta>`.
fn plain(meta: &str) -> String {
    format!(
        r#"<lpdf version="1"><document><meta {meta}/><section><layout><text>Lpdf</text></layout></section></document></lpdf>"#
    )
}

fn render_plain(xml: &str) -> Result<Vec<u8>, String> {
    LpdfEngine::new("").render_xml(xml, None, &RenderEncryption::default())
}

/// A document of `<meta lang>` in a JSON tree, as an SDK's builders write it.
fn tree(lang: &str) -> String {
    format!(
        r#"{{"version":1,"type":"document","attrs":{{"meta":{{"lang":"{lang}"}}}},"nodes":[{{"type":"section","attrs":{{}},
        "nodes":[{{"type":"layout","attrs":{{}},"nodes":[{{"type":"text","attrs":{{}},"nodes":["Lpdf"]}}]}}]}}]}}"#
    )
}

#[test]
fn a_plain_pdf_a_pdfa_2b_file_and_a_pdfx_file_carry_the_language() {
    let plain = render_plain(&plain(r#"lang="de-CH""#)).expect("a plain PDF renders");
    let pdfa = crate::pdfa_render_tests::render(
        r#"<lpdf version="1"><assets><font name="body" src="body.ttf"/></assets><document font="body"><meta lang="de-CH"/>
        <output pdfa="2b"/><section><layout><text>Lpdf</text></layout></section></document></lpdf>"#,
    )
    .expect("a PDF/A-2b file renders");
    let pdfx = crate::pdfx_render_tests::render(
        &crate::pdfx_render_tests::document("", "", "<text>Lpdf</text>")
            .replace(r#"<meta title="Flyer"/>"#, r#"<meta title="Flyer" lang="de-CH"/>"#),
    )
    .expect("a PDF/X file renders");
    for (file, pdf) in [("plain", plain), ("PDF/A-2b", pdfa), ("PDF/X", pdfx)] {
        assert_eq!(lang(&pdf).as_deref(), Some("de-CH"), "{file}");
    }
}

#[test]
fn a_tree_carries_the_language_as_its_xml_does() {
    let from_tree = LpdfEngine::new("").render_json(&tree("de-CH"), &RenderEncryption::default()).expect("renders");
    assert_eq!(lang(&from_tree).as_deref(), Some("de-CH"));
}

#[test]
fn an_encrypted_file_carries_the_language_once_decrypted() {
    for cipher in ["rc4-128", "aes-256"] {
        let xml = plain(r#"lang="de-CH""#)
            .replace("<section>", &format!(r#"<output encrypt="{cipher}" allow="print"/><section>"#));
        let encryption = RenderEncryption {
            user_password: None,
            owner_password: Some("owner".to_string()),
            skip_encryption: false,
            entropy: vec![7; 64],
        };
        let pdf = LpdfEngine::render_xml_with_encryption(&xml, &encryption).expect("renders");
        // The string is encrypted like any other, so the tag isn't in the file's bytes.
        assert!(!String::from_utf8_lossy(&pdf).contains("(de-CH)"), "{cipher}: /Lang is written in the clear");
        assert_eq!(lang(&pdf).as_deref(), Some("de-CH"), "{cipher}");
    }
}

#[test]
fn a_file_without_lang_has_no_language() {
    for meta in [r#"title="T""#, r#"lang="""#] {
        let pdf = render_plain(&plain(meta)).expect("renders");
        assert_eq!(lang(&pdf), None, "{meta}");
    }
}

#[test]
fn a_lang_that_is_not_a_language_tag_is_an_error_that_names_it_in_a_plain_pdf() {
    let from_xml = render_plain(&plain(r#"lang="en_US""#)).unwrap_err();
    assert!(from_xml.starts_with("<meta> at line 1"), "{from_xml}");
    assert!(from_xml.contains("lang 'en_US' is not a language tag") && from_xml.contains("en-US"), "{from_xml}");
    let from_tree = LpdfEngine::new("").render_json(&tree("en_US"), &RenderEncryption::default()).unwrap_err();
    assert!(from_tree.starts_with("document meta: lang 'en_US' is not a language tag"), "{from_tree}");
}
