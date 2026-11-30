//! A row with `align="stretch"`: each child of a line laid out again at the height of the tallest child of the line
//! (`stretched`), in both ways a line is laid out (`layout_row_line`, `layout_row_line_spread`). A child of a set
//! height and a picture keep their own, and a row splits across pages where it splits without `stretch`, each part
//! stretched on its own page.

use super::*;
use crate::parse::parse;
use serde_json::Value;

/// Where the body of an A4 page with a 28pt margin starts, how wide it is, and where it ends.
const BODY_TOP: f64 = 28.0;
const BODY_W: f64 = 539.28;
const BODY_BOTTOM: f64 = 813.89;
/// The height of a line of 11pt text.
const LINE: f64 = 13.2;

/// The pages the layout makes of `body`, on A4 with a 28pt margin, with an image named `logo`.
fn pages_of(body: &str) -> Vec<RenderPage> {
    pages_in(body, false)
}

/// `pages_of`, in a tagged section when `tagged`, where each node says what it is.
fn pages_in(body: &str, tagged: bool) -> Vec<RenderPage> {
    let xml = format!(
        r#"<lpdf version="1"><assets><image name="logo"/></assets><document size="A4"><section><layout margin="28pt">{body}</layout></section></document></lpdf>"#
    );
    let mut sections = parse(&xml).unwrap().section_layouts();
    for section in &mut sections {
        section.tagged = tagged;
    }
    sections.iter().flat_map(layout_page).collect()
}

fn render(body: &str) -> Value {
    serde_json::from_str(&crate::render::pages_to_json(&pages_of(body), Value::Null, Value::Null)).unwrap()
}

/// The layout of `body` as the engine hands it out, with every child of a stretched line laid out again when
/// `stretch_every_cell`, none keeping its first tree.
fn tree_of(body: &str, stretch_every_cell: bool) -> String {
    tree_in(body, false, stretch_every_cell)
}

/// `tree_of`, in a tagged section when `tagged`.
fn tree_in(body: &str, tagged: bool, stretch_every_cell: bool) -> String {
    STRETCH_EVERY_CELL.with(|stretch| stretch.set(stretch_every_cell));
    let pages = pages_in(body, tagged);
    STRETCH_EVERY_CELL.with(|stretch| stretch.set(false));
    crate::render::pages_to_json(&pages, Value::Null, Value::Null)
}

/// The work of laying out `body` (`LAYOUT_WORK`).
fn work_of(body: &str) -> usize {
    LAYOUT_WORK.with(|work| work.set(0));
    pages_of(body);
    LAYOUT_WORK.with(Cell::get)
}

/// What holds the next row in a chain of stretched rows (`row_chain`): a box of each kind that keeps its first tree
/// when it is stretched, moving its content as its `justify` says, and boxes laid out again because something inside
/// them takes a share of the height, which take the rows inside them as they were first laid out.
const HOLDERS: [&str; 13] = [
    "column", "center", "end", "between", "frame", "link", "link-in-group", "full-center", "fill-end", "full-frame",
    "full-child", "fill-child", "row-with-divider",
];

/// The opening and the closing tag of the `holder` of a chain's next row, `width` wide, and what comes before that row
/// in it.
fn holder(holder: &str, width: &str) -> (String, &'static str, &'static str) {
    let column = |justify: &str| format!(r##"<column width="{width}" justify="{justify}" background="#cccccc">"##);
    match holder {
        "column" => (column("start"), "", "</column>"),
        "center" => (column("center"), "", "</column>"),
        "end" => (column("end"), "", "</column>"),
        "between" => (column("between"), "<text>top</text>", "</column>"),
        "frame" => (format!(r##"<frame width="{width}" background="#cccccc">"##), "", "</frame>"),
        "link" => (format!(r#"<link href="https://example.com" width="{width}">"#), "", "</link>"),
        "link-in-group" => (format!(r#"<link href="https://example.com" width="{width}" ocg="print">"#), "", "</link>"),
        "full-center" => (
            format!(r##"<column width="{width}" height="full" justify="center" background="#cccccc">"##),
            "",
            "</column>",
        ),
        "fill-end" => (
            format!(r##"<column width="{width}" height="fill" justify="end" background="#cccccc">"##),
            "",
            "</column>",
        ),
        "full-frame" => (format!(r##"<frame width="{width}" height="full" background="#cccccc">"##), "", "</frame>"),
        "full-child" => (
            format!(r##"<column width="{width}" background="#cccccc"><column height="full">"##),
            "",
            "</column></column>",
        ),
        "fill-child" => (
            format!(r##"<column width="{width}" background="#cccccc"><column height="fill">"##),
            "",
            "</column></column>",
        ),
        "row-with-divider" => (
            format!(r##"<row width="{width}" background="#cccccc"><divider direction="vertical" /><column width="fill">"##),
            "",
            "</column></row>",
        ),
        other => panic!("no holder {other}"),
    }
}

/// `depth` stretched rows inside each other, each a `holder` of the next row beside a frame taller than it, so that
/// every holder is stretched. The holders fill their line, or have fixed widths.
fn row_chain(depth: usize, fill: bool, kind: &str) -> String {
    let mut chain = "<text>deep</text>".to_string();
    for level in (0..depth).rev() {
        let width = if fill { "fill".to_string() } else { format!("{}pt", 500 - 4 * level) };
        let (open, before, close) = holder(kind, &width);
        let frame = 20 + 30 * (depth - level);
        chain = format!(r#"<row align="stretch">{open}{before}{chain}{close}<frame width="2pt" height="{frame}pt" /></row>"#);
    }
    chain
}

/// The nodes of page `page` whose type is `kind`, in the order they are drawn.
fn nodes_of<'a>(tree: &'a Value, page: usize, kind: &str) -> Vec<&'a Value> {
    fn walk<'a>(v: &'a Value, kind: &str, out: &mut Vec<&'a Value>) {
        if v["type"] == kind {
            out.push(v);
        }
        if let Some(nodes) = v["nodes"].as_array() {
            for node in nodes {
                walk(node, kind, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(&tree["pages"][page], kind, &mut out);
    out
}

/// Where a box or an image is: x, y, width and height.
#[derive(Debug, Clone, Copy)]
struct Place {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

fn place(node: &Value) -> Place {
    let n = |key: &str| node[key].as_f64().unwrap();
    Place { x: n("x"), y: n("y"), w: n("width"), h: n("height") }
}

/// The boxes of page `page` filled with `fill`, in the order they are drawn.
fn boxes(tree: &Value, page: usize, fill: &str) -> Vec<Place> {
    nodes_of(tree, page, "box").into_iter().filter(|b| b["fill"] == fill).map(place).collect()
}

/// The one box of page `page` filled with `fill`.
fn the_box(tree: &Value, page: usize, fill: &str) -> Place {
    let found = boxes(tree, page, fill);
    assert_eq!(found.len(), 1, "page {page} has one box filled {fill}");
    found[0]
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.01
}

/// `n` texts, each a line.
fn texts(n: usize) -> String {
    (1..=n).map(|i| format!("<text>Line {i}</text>")).collect()
}

/// A column `width` wide, filled with `fill`, holding `n` lines.
fn column(width: &str, fill: &str, n: usize) -> String {
    format!(r#"<column width="{width}" background="{fill}">{}</column>"#, texts(n))
}

/// `n` words, numbered after `prefix`: `a0001 a0002 …`.
fn words(prefix: &str, n: usize) -> String {
    (1..=n).map(|i| format!("{prefix}{i:04}")).collect::<Vec<_>>().join(" ")
}

/// The texts drawn on every page, with where each is: what stretching a box must not move.
fn text_places(tree: &Value) -> Vec<(usize, String, f64, f64)> {
    let pages = tree["pages"].as_array().map_or(0, Vec::len);
    (0..pages)
        .flat_map(|page| {
            nodes_of(tree, page, "text").into_iter().map(move |t| {
                let content = t["content"].as_str().unwrap_or("").to_string();
                (page, content, t["x"].as_f64().unwrap(), t["y"].as_f64().unwrap())
            })
        })
        .collect()
}

// ── A line of children of fixed widths ────────────────────────────────────────

#[test]
fn children_of_fixed_widths_are_as_tall_as_the_tallest() {
    let body = format!(
        r#"<row align="stretch" gap="10pt">{}{}{}</row>"#,
        column("100pt", "#aa0000", 1),
        column("100pt", "#00aa00", 3),
        column("100pt", "#0000aa", 2),
    );
    let tree = render(&body);
    for (fill, x) in [("#aa0000", BODY_TOP), ("#00aa00", BODY_TOP + 110.0), ("#0000aa", BODY_TOP + 220.0)] {
        let b = the_box(&tree, 0, fill);
        assert!(close(b.h, 3.0 * LINE), "{fill} is {} high, not the line's {}", b.h, 3.0 * LINE);
        assert!(close(b.y, BODY_TOP) && close(b.x, x), "{fill} stays at its place: {b:?}");
    }
}

#[test]
fn a_row_aligned_to_the_start_leaves_each_child_its_own_height() {
    let body = format!(
        r#"<row align="start" gap="10pt">{}{}</row>"#,
        column("100pt", "#aa0000", 1),
        column("100pt", "#00aa00", 3),
    );
    let tree = render(&body);
    assert!(close(the_box(&tree, 0, "#aa0000").h, LINE));
    assert!(close(the_box(&tree, 0, "#00aa00").h, 3.0 * LINE));
}

#[test]
fn a_centered_line_is_stretched_where_it_is_centered() {
    let body = format!(
        r#"<row align="stretch" justify="center" gap="10pt">{}{}</row>"#,
        column("100pt", "#aa0000", 1),
        column("100pt", "#00aa00", 3),
    );
    let tree = render(&body);
    let left = BODY_TOP + (BODY_W - 210.0) / 2.0;
    let (a, b) = (the_box(&tree, 0, "#aa0000"), the_box(&tree, 0, "#00aa00"));
    assert!(close(a.x, left) && close(b.x, left + 110.0), "the line is centered: {a:?} {b:?}");
    assert!(close(a.h, 3.0 * LINE) && close(b.h, 3.0 * LINE));
}

// ── A line with a fill child, or justified between ────────────────────────────

#[test]
fn a_fill_child_and_the_others_are_as_tall_as_the_tallest() {
    let body = format!(
        r#"<row align="stretch" gap="10pt">{}{}{}</row>"#,
        column("100pt", "#aa0000", 1),
        column("fill", "#00aa00", 2),
        column("100pt", "#0000aa", 4),
    );
    let tree = render(&body);
    let fill = the_box(&tree, 0, "#00aa00");
    assert!(close(fill.w, BODY_W - 220.0), "the fill child takes what the others leave: {fill:?}");
    for color in ["#aa0000", "#00aa00", "#0000aa"] {
        let b = the_box(&tree, 0, color);
        assert!(close(b.h, 4.0 * LINE) && close(b.y, BODY_TOP), "{color}: {b:?}");
    }
}

#[test]
fn children_justified_between_are_as_tall_as_the_tallest() {
    let body = format!(
        r#"<row align="stretch" justify="between">{}{}{}</row>"#,
        column("100pt", "#aa0000", 2),
        column("100pt", "#00aa00", 1),
        column("100pt", "#0000aa", 1),
    );
    let tree = render(&body);
    let last = the_box(&tree, 0, "#0000aa");
    assert!(close(last.x, BODY_TOP + BODY_W - 100.0), "the last child is at the right edge: {last:?}");
    for color in ["#aa0000", "#00aa00", "#0000aa"] {
        assert!(close(the_box(&tree, 0, color).h, 2.0 * LINE), "{color}");
    }
}

// ── A row that wraps ──────────────────────────────────────────────────────────

#[test]
fn each_line_of_a_wrapped_row_is_stretched_to_its_own_tallest_child() {
    // Two 200pt children fit a line of 539pt, so the four make two lines.
    let body = format!(
        r#"<row align="stretch" gap="10pt">{}{}{}{}</row>"#,
        column("200pt", "#aa0000", 1),
        column("200pt", "#00aa00", 3),
        column("200pt", "#0000aa", 2),
        column("200pt", "#aaaa00", 1),
    );
    let tree = render(&body);
    let second_line = BODY_TOP + 3.0 * LINE + 10.0;
    for (color, y, h) in [
        ("#aa0000", BODY_TOP, 3.0 * LINE),
        ("#00aa00", BODY_TOP, 3.0 * LINE),
        ("#0000aa", second_line, 2.0 * LINE),
        ("#aaaa00", second_line, 2.0 * LINE),
    ] {
        let b = the_box(&tree, 0, color);
        assert!(close(b.y, y) && close(b.h, h), "{color} should be at {y}, {h} high: {b:?}");
    }
}

// ── What keeps its own height ─────────────────────────────────────────────────

#[test]
fn a_child_with_a_height_of_its_own_keeps_it_at_the_top_of_the_line() {
    let body = format!(
        r##"<row align="stretch" gap="10pt"><column width="100pt" height="20pt" background="#aa0000" />{}</row>"##,
        column("100pt", "#00aa00", 4),
    );
    let tree = render(&body);
    let own = the_box(&tree, 0, "#aa0000");
    assert!(close(own.h, 20.0) && close(own.y, BODY_TOP), "{own:?}");
    assert!(close(the_box(&tree, 0, "#00aa00").h, 4.0 * LINE));
}

#[test]
fn an_image_keeps_its_size_at_the_top_of_the_line() {
    for fill in ["", r#"<column width="fill" />"#] {
        let body = format!(
            r#"<row align="stretch" gap="10pt"><img name="logo" width="50pt" height="20pt" />{}{fill}</row>"#,
            column("100pt", "#00aa00", 4),
        );
        let tree = render(&body);
        let images = nodes_of(&tree, 0, "image");
        assert_eq!(images.len(), 1);
        let image = place(images[0]);
        assert!(close(image.w, 50.0) && close(image.h, 20.0) && close(image.y, BODY_TOP), "{image:?}");
    }
}

#[test]
fn a_stretched_column_places_its_content_with_its_own_justify() {
    let body = format!(
        r##"<row align="stretch" gap="10pt"><column width="100pt" justify="end" background="#aa0000"><text>Foot</text></column>{}</row>"##,
        column("100pt", "#00aa00", 4),
    );
    let tree = render(&body);
    let foot = nodes_of(&tree, 0, "text").into_iter().find(|t| t["content"] == "Foot").map(|t| t["y"].as_f64().unwrap());
    let bottom = BODY_TOP + 3.0 * LINE;
    assert_eq!(foot.map(|y| close(y, bottom)), Some(true), "the text sits at the foot of the line: {foot:?}");
}

// ── A stretched row laid out once where it can be ─────────────────────────────

#[test]
fn a_child_keeps_its_first_tree_only_where_laying_it_out_again_changes_nothing() {
    // Children of each kind: one as tall as the line, one of a set height, one of full height, one with a child of
    // full height inside, a vertical divider, a picture, a text, a column that centers its content, a frame, a link,
    // a stretched row inside, a grid and a table with backgrounds.
    let body = format!(
        r##"<row align="stretch" gap="4pt">
            {tall}
            <column width="40pt" height="20pt" background="#cccccc"><text>Set</text></column>
            <column width="40pt" height="full" background="#cccccc"><text>Full</text></column>
            <column width="40pt" background="#cccccc"><column height="full" background="#999999" /></column>
            <divider direction="vertical" />
            <img name="logo" width="20pt" height="20pt" />
            <text width="30pt">Text</text>
            <column width="40pt" justify="center" background="#cccccc"><text>Mid</text></column>
            <frame width="40pt" background="#cccccc"><text>F</text></frame>
            <link href="https://example.com" width="40pt"><text>L</text></link>
            <row width="80pt" align="stretch" background="#cccccc">{a}{b}</row>
            <grid width="60pt" cols="2" background="#cccccc"><text>A</text><text>B</text></grid>
            <table width="60pt" cols="auto auto" background="#cccccc"><tr><td><text>A</text></td><td><text>B</text></td></tr></table>
        </row>
        <row align="stretch" gap="4pt">{tall}<column width="fill" background="#cccccc"><text>Fill</text></column></row>
        {fill_chain}{fixed_chain}"##,
        tall = column("60pt", "#aa0000", 5),
        a = column("40pt", "#00aa00", 1),
        b = column("40pt", "#0000aa", 2),
        fill_chain = row_chain(4, true, "column"),
        fixed_chain = row_chain(4, false, "column"),
    );
    assert_eq!(tree_of(&body, false), tree_of(&body, true));
}

#[test]
fn a_holder_of_each_kind_keeps_its_first_tree_as_it_would_be_laid_out_again() {
    for kind in HOLDERS {
        for fill in [true, false] {
            let body = row_chain(4, fill, kind);
            for tagged in [false, true] {
                assert_eq!(tree_in(&body, tagged, false), tree_in(&body, tagged, true), "{kind}, fill {fill}, tagged {tagged}");
            }
        }
    }
}

#[test]
fn nested_stretched_rows_take_work_that_grows_with_their_depth() {
    // Laid out again at each level, the work would double a level or more.
    for kind in HOLDERS {
        for fill in [true, false] {
            let (shallow, deep) = (work_of(&row_chain(12, fill, kind)), work_of(&row_chain(16, fill, kind)));
            assert!((deep as f64) < 1.5 * shallow as f64, "{kind}, fill {fill}: {deep} steps at 16 levels, {shallow} at 12");
        }
    }
}

#[test]
fn every_holder_of_nested_stretched_rows_is_as_tall_as_its_line() {
    for kind in HOLDERS {
        let tree = render(&row_chain(4, true, kind));
        let holders = if kind.starts_with("link") { nodes_of(&tree, 0, "link") } else { nodes_of(&tree, 0, "box") };
        let heights: Vec<f64> = holders
            .into_iter()
            .filter(|node| kind.starts_with("link") || node["fill"] == "#cccccc")
            .map(|node| place(node).h)
            .collect();
        assert_eq!(heights.len(), 4, "{kind}");
        for (level, h) in heights.iter().enumerate() {
            let frame = 20.0 + 30.0 * (4 - level) as f64;
            assert!(close(*h, frame), "{kind}: the holder of level {level} is {h} high, not its frame's {frame}");
        }
    }
}

// ── A row split across pages ──────────────────────────────────────────────────

/// A row of a narrow column and a wide one, both filled and both long enough to go on to the next page, the wide
/// one further, after a frame that leaves `left` of the first page.
fn split_body(align: &str, left: f64) -> String {
    format!(
        r##"<frame height="{:.2}pt" /><row align="{align}" gap="10pt"><column width="150pt" background="#aa0000"><text>{}</text></column><column width="fill" background="#00aa00"><text>{}</text></column></row>"##,
        BODY_BOTTOM - BODY_TOP - left,
        words("a", 60),
        words("w", 400),
    )
}

#[test]
fn a_row_splits_where_it_splits_without_stretch() {
    let stretched = render(&split_body("stretch", 120.0));
    let started = render(&split_body("start", 120.0));
    assert_eq!(stretched["pages"].as_array().map(Vec::len), Some(2));
    assert_eq!(text_places(&stretched), text_places(&started), "every word is where it is without stretch");
}

#[test]
fn each_part_of_a_split_row_is_stretched_on_its_own_page() {
    let tree = render(&split_body("stretch", 120.0));
    let started = render(&split_body("start", 120.0));
    for page in 0..2 {
        let (narrow, wide) = (the_box(&tree, page, "#aa0000"), the_box(&tree, page, "#00aa00"));
        assert!(close(narrow.y, wide.y) && close(narrow.h, wide.h), "page {page}: {narrow:?} {wide:?}");
        // The line is as tall as its taller part, as it is without stretch.
        let parts = [boxes(&started, page, "#aa0000"), boxes(&started, page, "#00aa00")];
        let tallest = parts.iter().flatten().map(|b| b.h).fold(0.0, f64::max);
        assert!(close(wide.h, tallest), "page {page}: the line is {} high, not {tallest}", wide.h);
    }
    // On the next page the narrow column ends first, and still reaches down as far as the wide one.
    let narrow_started = the_box(&started, 1, "#aa0000");
    assert!(narrow_started.h + 1.0 < the_box(&tree, 1, "#aa0000").h, "the narrow part is stretched on page 1");
}
