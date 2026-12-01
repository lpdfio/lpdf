//! What `data-value` draws: each element that takes it shows the value from the data where it would show the value
//! written in the document.

use crate::{LpdfEngine, RenderEncryption};

const DATA: &str = r#"{"words":"Bound words","total":42,"code":"5012345678900"}"#;

fn render(body: &str, data: Option<&str>) -> Vec<u8> {
    let xml = format!(r#"<lpdf version="1"><document><section>{body}</section></document></lpdf>"#);
    LpdfEngine::new("").render_xml(&xml, data, &RenderEncryption::default()).unwrap_or_else(|e| panic!("{body}: {e}"))
}

#[test]
fn each_element_that_takes_data_value_draws_the_value_from_the_data_as_if_it_were_written() {
    // The element bound to the data, the same element with the data's value written in, and with the value it falls
    // back to written in.
    for (bound, written, fallback) in [
        (
            r#"<layout><text data-value="words">Written</text></layout>"#,
            r#"<layout><text>Bound words</text></layout>"#,
            r#"<layout><text>Written</text></layout>"#,
        ),
        (
            r#"<layout><code data-value="words">Written</code></layout>"#,
            r#"<layout><code>Bound words</code></layout>"#,
            r#"<layout><code>Written</code></layout>"#,
        ),
        (
            r#"<layout><barcode type="code128" data="Written" height="40pt" data-value="code"/></layout>"#,
            r#"<layout><barcode type="code128" data="5012345678900" height="40pt"/></layout>"#,
            r#"<layout><barcode type="code128" data="Written" height="40pt"/></layout>"#,
        ),
        (
            r#"<layout><chart type="bar" height="100pt"><category label="a"><value data-value="total">1</value></category></chart></layout>"#,
            r#"<layout><chart type="bar" height="100pt"><category label="a"><value>42</value></category></chart></layout>"#,
            r#"<layout><chart type="bar" height="100pt"><category label="a"><value>1</value></category></chart></layout>"#,
        ),
        (
            r#"<layer><text-at x="10pt" y="10pt" data-value="words">Written</text-at></layer><layout/>"#,
            r#"<layer><text-at x="10pt" y="10pt">Bound words</text-at></layer><layout/>"#,
            r#"<layer><text-at x="10pt" y="10pt">Written</text-at></layer><layout/>"#,
        ),
        (
            r#"<layer><barcode-at type="code128" data="Written" x="10pt" y="10pt" height="40pt" data-value="code"/></layer><layout/>"#,
            r#"<layer><barcode-at type="code128" data="5012345678900" x="10pt" y="10pt" height="40pt"/></layer><layout/>"#,
            r#"<layer><barcode-at type="code128" data="Written" x="10pt" y="10pt" height="40pt"/></layer><layout/>"#,
        ),
        (
            r#"<markdown><markdown-content data-value="words">Written</markdown-content></markdown>"#,
            r#"<markdown><markdown-content>Bound words</markdown-content></markdown>"#,
            r#"<markdown><markdown-content>Written</markdown-content></markdown>"#,
        ),
    ] {
        let drawn = render(bound, Some(DATA));
        assert_eq!(drawn, render(written, None), "{bound} draws the data's value");
        assert_ne!(drawn, render(fallback, None), "{bound} doesn't draw what is written");
    }
}
