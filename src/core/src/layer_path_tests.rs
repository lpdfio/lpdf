//! A layer's path data and transform: what is read, and the errors for what isn't.

use crate::{LpdfEngine, RenderEncryption};

/// A document with one layer, its `transform` attribute (empty for none) and a path with the data `d`.
fn layer_xml(transform: &str, d: &str) -> String {
    let transform = if transform.is_empty() { String::new() } else { format!(r#" transform="{transform}""#) };
    format!(
        r##"<lpdf version="1"><document><section><layer{transform}><path d="{d}" fill="#0a7" stroke="#000000"/></layer></section></document></lpdf>"##
    )
}

/// The same document as a kit tree.
fn layer_tree(transform: &str, d: &str) -> String {
    let transform = if transform.is_empty() { String::new() } else { format!(r#""transform":{}"#, json_string(transform)) };
    format!(
        r##"{{"version":1,"type":"document","attrs":{{}},"nodes":[{{"type":"section","attrs":{{}},"nodes":[
        {{"type":"layer","attrs":{{{transform}}},"nodes":[{{"type":"path","attrs":{{"d":{},"fill":"#0a7"}}}}]}}]}}]}}"##,
        json_string(d)
    )
}

fn json_string(text: &str) -> String {
    serde_json::Value::String(text.to_string()).to_string()
}

fn render_xml(xml: &str) -> Result<Vec<u8>, String> {
    LpdfEngine::render_xml_to_pdf_bytes(xml)
}

fn render_tree(json: &str) -> Result<Vec<u8>, String> {
    LpdfEngine::new("").render_json(json, &RenderEncryption::default())
}

fn path(d: &str) -> Vec<u8> {
    render_xml(&layer_xml("", d)).unwrap_or_else(|e| panic!("{d}: {e}"))
}

/// The error of the path `d`, from XML and from a kit tree.
fn path_errors(d: &str) -> [String; 2] {
    [
        render_xml(&layer_xml("", d)).err().unwrap_or_else(|| panic!("{d} is refused from XML")),
        render_tree(&layer_tree("", d)).err().unwrap_or_else(|| panic!("{d} is refused from a tree")),
    ]
}

/// The error of the transform `t`, from XML and from a kit tree.
fn transform_errors(t: &str) -> [String; 2] {
    [
        render_xml(&layer_xml(t, "M0 0 L10 10")).err().unwrap_or_else(|| panic!("{t} is refused from XML")),
        render_tree(&layer_tree(t, "M0 0 L10 10")).err().unwrap_or_else(|| panic!("{t} is refused from a tree")),
    ]
}

#[test]
fn compact_path_data_from_a_design_tool_draws_as_the_same_path_written_absolute_and_spaced() {
    let compact = path("M10 20L30 40h20v-10c5 0 10 5 10 10z");
    assert_eq!(compact, path("M 10 20 L 30 40 L 50 40 L 50 30 C 55 30 60 35 60 40 Z"));
    assert_ne!(compact, path("M 10 20"), "the path draws");
    assert_eq!(path("M10 20L30 40"), path("M 10 20 L 30 40"));
    assert_eq!(path("M10,20,30,40"), path("M 10 20 L 30 40"), "commas, and the pairs after M are lines");
    assert_eq!(path("M1.5.5l-.5-.5"), path("M 1.5 0.5 L 1 0"), "a number ends where the next sign or dot starts");
}

#[test]
fn each_command_draws_absolute_and_relative() {
    for (d, same) in [
        ("m10 20 l20 20", "M10 20 L30 40"),
        ("M10 20 30 40", "M10 20 L30 40"),
        ("m10 20 20 20", "M10 20 L30 40"),
        ("M10 20 H30", "M10 20 L30 20"),
        ("M10 20 h20", "M10 20 L30 20"),
        ("M10 20 V40", "M10 20 L10 40"),
        ("M10 20 v20", "M10 20 L10 40"),
        ("M10 20 c5 0 10 5 10 10", "M10 20 C15 20 20 25 20 30"),
        // S takes its first control point from the C before it, turned around the point they share.
        ("M10 20 C15 20 20 25 20 30 S30 40 40 40", "M10 20 C15 20 20 25 20 30 C20 35 30 40 40 40"),
        ("M10 20 C15 20 20 25 20 30 s10 10 20 10", "M10 20 C15 20 20 25 20 30 C20 35 30 40 40 40"),
        ("M10 20 S30 40 40 40", "M10 20 C10 20 30 40 40 40"),
        // A quadratic curve is drawn as the cubic one it is.
        ("M0 0 Q30 60 60 0", "M0 0 C20 40 40 40 60 0"),
        ("M0 0 q30 60 60 0", "M0 0 C20 40 40 40 60 0"),
        // T takes its control point from the Q before it, turned around the point they share.
        ("M0 0 Q30 60 60 0 T120 0", "M0 0 Q30 60 60 0 Q90 -60 120 0"),
        ("M0 0 Q30 60 60 0 t60 0", "M0 0 Q30 60 60 0 Q90 -60 120 0"),
        ("M0 0 L10 0 L10 10 z", "M0 0 L10 0 L10 10 Z"),
        // After a close, the pen is back where the subpath began.
        ("M0 0 L10 0 Z l5 5", "M0 0 L10 0 Z M0 0 L5 5"),
        ("M0 0 L10 0 Z m5 5", "M0 0 L10 0 Z M5 5"),
    ] {
        assert_eq!(path(d), path(same), "{d} draws as {same}");
    }
    for (d, without) in [("M0 0 L10 0 L10 10 Z", "M0 0 L10 0 L10 10"), ("M0 0 Q30 60 60 0", "M0 0")] {
        assert_ne!(path(d), path(without), "{d} draws its last command");
    }
}

#[test]
fn an_arc_is_an_error_that_names_it() {
    for (d, command) in [("M10 20 A5 5 0 0 1 20 20", 'A'), ("M10 20 a5 5 0 0 1 10 0", 'a')] {
        for error in path_errors(d) {
            assert!(error.contains(&format!("the path data has an arc ({command}), which a layer doesn't draw")), "{error}");
        }
    }
}

#[test]
fn path_data_that_cant_be_read_is_an_error_that_names_the_path_and_the_character() {
    for (d, at) in [
        ("M10 20 X5", "at character 8, at 'X5'"),
        ("L10 20", "at character 1, at 'L10 20'"),
        ("M10 20 Z 5", "at character 10, at '5'"),
        ("M10 20 Lx", "at character 9, at 'x'"),
    ] {
        let [xml, tree] = path_errors(d);
        assert!(xml.contains("<path> at line 1") && xml.contains(at), "{xml}");
        assert!(xml.contains("from a first M"), "{xml}");
        assert!(tree.starts_with("path: ") && tree.contains(at), "{tree}");
    }
    for d in ["M10", "M10 20 L30", "M10 20 L30 40 L"] {
        for error in path_errors(d) {
            assert!(error.contains("the path data ends in the middle of a command"), "{error}");
        }
    }
}

#[test]
fn a_number_with_a_unit_in_path_data_is_an_error_that_says_numbers_have_none() {
    for error in path_errors("M 200pt 100pt L 350pt 300pt Z") {
        assert!(error.contains("can't be read at character 6, at 'pt 100pt L 3': its numbers are plain, in points, with no unit"), "{error}");
    }
}

#[test]
fn a_point_past_the_largest_number_a_page_holds_is_an_error() {
    for d in ["M 5 5 L 1e39 3", "M 3e38 0 l 3e38 0"] {
        for error in path_errors(d) {
            assert!(error.contains("past the largest number a page holds"), "{error}");
        }
    }
}

#[test]
fn a_quadratic_curve_between_far_points_draws_control_points_a_page_holds() {
    // Each point is a finite f32, and so is each control point of the cubic curve, which lies between them.
    let pdf = path("M -3e38 0 Q 3e38 0 0 0");
    let document = lopdf::Document::load_mem(&pdf).expect("a PDF");
    let page = *document.get_pages().values().next().expect("a page");
    let content = String::from_utf8_lossy(&document.get_page_content(page)).into_owned();
    assert!(content.contains(" c\n"), "the curve is drawn: {content}");
    assert!(!content.contains("inf") && !content.contains("NaN"), "{content}");
}

#[test]
fn a_transform_that_is_not_one_of_the_four_forms_with_plain_numbers_is_an_error_that_names_it() {
    for (t, why) in [
        ("translate(10pt 20pt)", "'10pt' is not a number: a transform's numbers are plain, with no unit"),
        ("translate(10 20) scale(2)", "a layer takes one transform: write two as one matrix"),
        ("skewX(30)", "a layer doesn't read skewX: a transform is translate(x y), scale(x y), rotate(angle cx cy) or matrix(a b c d e f)"),
        ("rotate(45 10)", "rotate takes an angle, or an angle and the point cx cy it turns around"),
        ("matrix(1 0 0 1)", "matrix takes six numbers, a b c d e f"),
        ("translate()", "translate takes x, or x and y"),
        ("scale(1 2 3)", "scale takes one factor, or one across and one down"),
        ("translate 10 20", "a transform is translate(x y)"),
        ("translate(10 20", "a transform is translate(x y)"),
    ] {
        let [xml, tree] = transform_errors(t);
        assert!(xml.contains("<layer> at line 1") && xml.contains(&format!("invalid transform '{t}': {why}")), "{xml}");
        assert!(tree.contains(&format!("layer: invalid transform '{t}': {why}")), "{tree}");
    }
}

#[test]
fn the_four_transforms_read_with_commas_or_spaces() {
    let drawn = |t: &str| render_xml(&layer_xml(t, "M0 0 L10 10")).unwrap_or_else(|e| panic!("{t}: {e}"));
    let untransformed = drawn("");
    for (t, same) in [
        ("translate(10, 20)", "translate(10 20)"),
        ("scale(2)", "scale(2 2)"),
        ("rotate(45, 30, 40)", "rotate(45 30 40)"),
        (" matrix( 1 0 0 1 10 20 ) ", "translate(10 20)"),
        ("translate(10)", "translate(10 0)"),
    ] {
        assert_eq!(drawn(t), drawn(same), "{t} is {same}");
        assert_ne!(drawn(t), untransformed, "{t} moves the layer");
    }
    for nothing in ["translate(0 0)", "scale(1)", "rotate(0)", "matrix(1 0 0 1 0 0)"] {
        assert_eq!(drawn(nothing), untransformed, "{nothing} changes nothing");
    }
}
