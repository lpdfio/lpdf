//! The limit on a layer's numbers: each number past 1,000,000 either side of zero, as it is written, is refused from
//! XML and from a kit tree, and numbers at the limit draw with finite numbers in the PDF.

use crate::{LpdfEngine, RenderEncryption};

/// What the error of a number past the limit says, after what it names.
const PAST_THE_LIMIT: &str = "is past the limit of 1,000,000";

/// A document whose one layer has the attributes `layer` and holds the element `element` with `attrs`, with a
/// linear gradient `g` to fill with, and for an `img-at` the image `logo`, declared and not loaded: it is read, not
/// rendered.
fn layer_xml(layer: &[(&str, &str)], element: &str, attrs: &[(&str, &str)]) -> String {
    let attributes = |pairs: &[(&str, &str)]| pairs.iter().map(|(name, value)| format!(r#" {name}="{value}""#)).collect::<String>();
    let content = if element == "text-at" { "Placed" } else { "" };
    let assets = if element == "img-at" { r#"<assets><image name="logo"/></assets>"# } else { "" };
    format!(
        r##"<lpdf version="1"><tokens><gradients><gradient name="g" type="linear" from="#ff0000" to="#0000ff" angle="45"/></gradients></tokens>
        {assets}<document><section><layer{}><{element}{}>{content}</{element}></layer></section></document></lpdf>"##,
        attributes(layer),
        attributes(attrs),
    )
}

/// The same document as a kit tree.
fn layer_tree(layer: &[(&str, &str)], element: &str, attrs: &[(&str, &str)]) -> String {
    let attributes = |pairs: &[(&str, &str)]| {
        pairs.iter().map(|(name, value)| format!(r#""{name}":{}"#, json_string(value))).collect::<Vec<_>>().join(",")
    };
    let content = if element == "text-at" { r#""Placed""# } else { "" };
    let assets = if element == "img-at" { r#","assets":{"images":[{"name":"logo"}]}"# } else { "" };
    format!(
        r##"{{"version":1,"type":"document","attrs":{{
            "tokens":{{"gradients":{{"g":{{"type":"linear","from":"#ff0000","to":"#0000ff","angle":45}}}}}}{assets}}},
        "nodes":[{{"type":"section","attrs":{{}},"nodes":[{{"type":"layer","attrs":{{{}}},"nodes":[
            {{"type":"{element}","attrs":{{{}}},"nodes":[{content}]}}]}}]}}]}}"##,
        attributes(layer),
        attributes(attrs),
    )
}

fn json_string(text: &str) -> String {
    serde_json::Value::String(text.to_string()).to_string()
}

/// The error of the document from XML and from a kit tree, read but not rendered: each is refused when it is read.
fn errors(layer: &[(&str, &str)], element: &str, attrs: &[(&str, &str)]) -> [String; 2] {
    let what = format!("<{element}> {attrs:?} in a layer {layer:?}");
    [
        crate::parse::parse(&layer_xml(layer, element, attrs)).err().unwrap_or_else(|| panic!("{what} is refused from XML")),
        crate::parse::parse_tree(&layer_tree(layer, element, attrs)).err().unwrap_or_else(|| panic!("{what} is refused from a tree")),
    ]
}

/// The PDF of the document from XML and from a kit tree, which must be the same.
fn rendered(layer: &[(&str, &str)], element: &str, attrs: &[(&str, &str)]) -> Vec<u8> {
    let what = format!("<{element}> {attrs:?} in a layer {layer:?}");
    let from_xml = LpdfEngine::render_xml_to_pdf_bytes(&layer_xml(layer, element, attrs))
        .unwrap_or_else(|e| panic!("{what} draws from XML: {e}"));
    let from_tree = LpdfEngine::new("").render_json(&layer_tree(layer, element, attrs), &RenderEncryption::default())
        .unwrap_or_else(|e| panic!("{what} draws from a tree: {e}"));
    assert_eq!(page_content(&from_xml), page_content(&from_tree), "{what} draws the same from XML and from a tree");
    from_xml
}

fn page_content(pdf: &[u8]) -> String {
    let document = lopdf::Document::load_mem(pdf).expect("a PDF");
    let page = *document.get_pages().values().next().expect("a page");
    String::from_utf8_lossy(&document.get_page_content(page)).into_owned()
}

/// Each element of a layer with the attributes that draw it, each number of it, and a number past the limit for it.
fn elements() -> Vec<(&'static str, Vec<(&'static str, &'static str)>, Vec<(&'static str, &'static str)>)> {
    vec![
        ("rect", vec![("x", "0"), ("y", "0"), ("width", "10"), ("height", "10")], vec![
            ("x", "1000001"), ("y", "-1000001"), ("width", "1000001pt"), ("height", "1000001"),
            ("radius", "1000001"), ("stroke-width", "1000001"), ("stroke-dash", "4 1000001"),
            ("shadow", "1000001pt 0 #000000"), ("shadow", "0 -1000001pt #000000"),
        ]),
        ("circle", vec![("x", "0"), ("y", "0"), ("r", "5")], vec![("r", "1000001"), ("x", "1000001"), ("stroke-width", "1000001")]),
        ("ellipse", vec![("x", "0"), ("y", "0"), ("rx", "5"), ("ry", "3")], vec![("rx", "1000001"), ("ry", "1000001"), ("y", "1000001")]),
        ("line", vec![("x1", "0"), ("y1", "0"), ("x2", "10"), ("y2", "10")], vec![
            ("x1", "-1000001"), ("y1", "1000001"), ("x2", "1000001"), ("y2", "1000001"), ("stroke-dash", "1000001"),
        ]),
        ("path", vec![("d", "M0 0 L10 10")], vec![("d", "M0 0 L1000001 10"), ("d", "m0 0 c0 0 0 0 -1000001 0"), ("stroke-width", "1000001")]),
        ("text-at", vec![("x", "0"), ("y", "0")], vec![("x", "1000001"), ("y", "-1000001"), ("width", "1000001pt")]),
        ("img-at", vec![("name", "logo"), ("x", "0"), ("y", "0"), ("width", "10pt")], vec![("width", "1000001pt"), ("height", "1000001pt"), ("x", "1000001")]),
        ("barcode-at", vec![("type", "code128"), ("data", "1"), ("x", "0"), ("y", "0"), ("height", "20pt")], vec![
            ("height", "1000001pt"), ("width", "1000001pt"), ("y", "1000001"),
        ]),
        // A QR code is drawn at the smaller of its width and height: each is held to the limit as it is written.
        ("barcode-at", vec![("type", "qr"), ("data", "1"), ("x", "0"), ("y", "0"), ("height", "20pt")], vec![
            ("height", "1000001pt"), ("width", "1000001pt"), ("width", "1000001mm"),
        ]),
    ]
}

/// `attrs` with `name` set to `value`.
fn with<'a>(attrs: &[(&'a str, &'a str)], name: &'a str, value: &'a str) -> Vec<(&'a str, &'a str)> {
    let mut attrs: Vec<_> = attrs.iter().copied().filter(|(other, _)| *other != name).collect();
    attrs.push((name, value));
    attrs
}

#[test]
fn each_number_of_an_element_past_the_limit_is_an_error_that_names_the_element_and_the_limit() {
    for (element, attrs, past) in elements() {
        for (name, value) in past {
            let [xml, tree] = errors(&[], element, &with(&attrs, name, value));
            let subject = if name == "d" { "the path data's number".to_string() } else { format!("{name} '{value}'") };
            assert!(xml.contains(&format!("<{element}> at line")) && xml.contains(&subject) && xml.contains(PAST_THE_LIMIT), "{xml}");
            assert!(tree.starts_with(&format!("{element}: ")) && tree.contains(&subject) && tree.contains(PAST_THE_LIMIT), "{tree}");
        }
    }
}

#[test]
fn each_number_of_a_layer_past_the_limit_is_an_error_that_names_the_layer_and_the_limit() {
    for (name, value, subject) in [
        ("clip", "0 0 1000001pt 10pt", "clip '0 0 1000001pt 10pt'".to_string()),
        ("clip", "-1000001 0 10 10", "clip '-1000001 0 10 10'".to_string()),
        ("transform", "translate(0 1000001)", "'1000001'".to_string()),
        ("transform", "scale(1000001)", "'1000001'".to_string()),
        ("transform", "matrix(1 0 -1000001 1 0 0)", "'-1000001'".to_string()),
        ("transform", "matrix(1 0 0 1 1000001 0)", "'1000001'".to_string()),
        ("transform", "rotate(30 0 1000001)", "'1000001'".to_string()),
    ] {
        let [xml, tree] = errors(&[(name, value)], "rect", &[("x", "0"), ("y", "0"), ("width", "10"), ("height", "10")]);
        assert!(xml.contains("<layer> at line") && xml.contains(&subject) && xml.contains(PAST_THE_LIMIT), "{xml}");
        assert!(tree.starts_with("layer: ") && tree.contains(&subject) && tree.contains(PAST_THE_LIMIT), "{tree}");
    }
}

#[test]
fn the_overflows_the_limit_was_made_for_are_refused() {
    let rect = [("x", "0"), ("y", "0"), ("width", "10"), ("height", "10")];
    for (layer, element, attrs, subject) in [
        // A gradient-filled path this wide had a box whose width overflowed, and wrote `inf -inf inf inf NaN inf cm`.
        (vec![], "path", vec![("d", "M -3e38 0 L 3e38 0 L 0 10 Z"), ("fill", "gradient:g")], "the path data's number -3e38"),
        // A linear gradient's length, |w sin| + |h cos|, overflowed on a rect near this size.
        (vec![], "rect", vec![("x", "0"), ("y", "0"), ("width", "3e38"), ("height", "3e38"), ("fill", "gradient:g")], "width '3e38'"),
        // The matrix of a rotation around this point moved it by cx − cx·cos, 6e38.
        (vec![("transform", "rotate(180 3e38 0)")], "rect", rect.to_vec(), "'3e38'"),
        // The factor is multiplied by the page's height when the matrix is turned the PDF's way up.
        (vec![("transform", "scale(1e36)")], "rect", rect.to_vec(), "'1e36'"),
    ] {
        for error in errors(&layer, element, &attrs) {
            assert!(error.contains(subject) && error.contains(PAST_THE_LIMIT), "{error}");
        }
    }
}

#[test]
fn numbers_at_the_limit_draw_with_finite_numbers() {
    for (layer, element, attrs) in [
        (vec![], "path", vec![("d", "M -1000000 0 L 1000000 0 L 0 10 Z"), ("fill", "gradient:g")]),
        (vec![], "rect", vec![("x", "-1000000"), ("y", "1000000"), ("width", "1000000"), ("height", "1000000"), ("fill", "gradient:g"),
            ("radius", "1000000"), ("stroke", "#000000"), ("stroke-width", "1000000"), ("stroke-dash", "1000000 1000000"),
            ("shadow", "1000000pt -1000000pt #000000")]),
        (vec![("transform", "rotate(180 1000000 -1000000)")], "ellipse", vec![("x", "1000000"), ("y", "0"), ("rx", "1000000"), ("ry", "1000000"), ("fill", "gradient:g")]),
        (vec![("transform", "scale(1000000 -1000000)"), ("clip", "-1000000 -1000000 1000000 1000000")], "circle", vec![("x", "0"), ("y", "0"), ("r", "1000000"), ("fill", "#00aa77")]),
        (vec![("transform", "matrix(1000000 -1000000 1000000 1000000 -1000000 1000000)")], "line", vec![("x1", "-1000000"), ("y1", "1000000"), ("x2", "1000000"), ("y2", "-1000000"), ("stroke", "#000000")]),
        (vec![], "text-at", vec![("x", "1000000"), ("y", "-1000000"), ("width", "1000000pt")]),
        (vec![], "barcode-at", vec![("type", "code128"), ("data", "1"), ("x", "-1000000"), ("y", "1000000"), ("width", "1000000pt"), ("height", "1000000pt")]),
    ] {
        let content = page_content(&rendered(&layer, element, &attrs));
        assert!(!content.contains("inf") && !content.contains("NaN"), "<{element}> {attrs:?} in a layer {layer:?}: {content}");
    }
}

#[test]
fn a_relative_number_of_path_data_is_held_to_the_limit_as_it_is_written() {
    // Each number is within the limit, though the second point is past it once they are added up: it draws.
    let content = page_content(&rendered(&[], "path", &[("d", "M 999000 0 l 2000 0 l 0 10 z"), ("fill", "gradient:g")]));
    assert!(content.contains(" l\n") && !content.contains("inf") && !content.contains("NaN"), "{content}");
    // A relative number past the limit is an error, whatever point it reaches.
    for error in errors(&[], "path", &[("d", "M 0 0 l 3e38 0")]) {
        assert!(error.contains("the path data's number 3e38") && error.contains(PAST_THE_LIMIT), "{error}");
    }
}
