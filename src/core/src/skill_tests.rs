//! The XML of the agent skill, `skills/lpdf/`, rendered with this engine: an example the skill teaches that the engine
//! refuses would teach an agent the wrong thing. Each XML fence of `SKILL.md` and of `references/` is wrapped in a whole
//! document by its first element, as the docs' check wraps theirs (`docs-site/scripts/lib/doc-xml.mjs` in pages), with a
//! leading `<assets>` or `<tokens>` put before the document, and each document of `examples/` is rendered with the
//! JSON of the same name. All render with placeholder files under the names they declare. `skills/lpdf/examples/` holds
//! copies of `examples/`, which `scripts/sync-examples.mjs --check --only skill` keeps the same.

use std::path::{Path, PathBuf};

use crate::{LpdfEngine, RenderEncryption, SourceKind};

const CREATED_ON: &str = "2026-01-01T00:00:00Z";

/// The images a snippet may draw without declaring them, as the docs' examples do.
const PLACEHOLDER_IMAGES: [&str; 4] = ["logo", "photo", "avatar", "watermark"];

/// What a layer holds: a snippet that starts with one is wrapped in a `<layer>`.
const LAYER_CONTENT: [&str; 8] = ["rect", "circle", "ellipse", "line", "path", "text-at", "img-at", "barcode-at"];

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &Path) -> Vec<u8> {
    std::fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The skill's markdown files: `SKILL.md` and each file of `references/`, relative to `skills/lpdf/`.
fn skill_files() -> Vec<String> {
    let mut files = vec!["SKILL.md".to_string()];
    let references = repo().join("skills/lpdf/references");
    let mut names: Vec<String> = std::fs::read_dir(&references)
        .unwrap_or_else(|e| panic!("{}: {e}", references.display()))
        .map(|entry| entry.expect("a file of references/").file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".md"))
        .collect();
    names.sort();
    files.extend(names.into_iter().map(|name| format!("references/{name}")));
    files
}

/// The XML fences of a markdown text, each with the line its first code line is on.
fn xml_fences(text: &str) -> Vec<(usize, String)> {
    let lines: Vec<&str> = text.lines().collect();
    let mut fences = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        if lines[i].trim() == "```xml" {
            let start = i + 2;
            let mut body = Vec::new();
            i += 1;
            while i < lines.len() && lines[i].trim() != "```" {
                body.push(lines[i]);
                i += 1;
            }
            fences.push((start, body.join("\n")));
        }
        i += 1;
    }
    fences
}

/// The name of the first element of `xml`, after comments.
fn first_element(xml: &str) -> Option<String> {
    let mut rest = xml.trim_start();
    while let Some(after) = rest.strip_prefix("<!--") {
        rest = after.split_once("-->")?.1.trim_start();
    }
    let name: String = rest.strip_prefix('<')?.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
    (!name.is_empty()).then_some(name)
}

/// The `<name>` block `xml` starts with, comments before it included, and the text after it.
fn leading_block<'a>(xml: &'a str, name: &str) -> Option<(&'a str, &'a str)> {
    if first_element(xml).as_deref() != Some(name) {
        return None;
    }
    let open = xml.find(&format!("<{name}"))?;
    let open_end = open + xml[open..].find('>')? + 1;
    let end = if xml[..open_end].ends_with("/>") {
        open_end
    } else {
        let close = format!("</{name}>");
        open_end + xml[open_end..].find(&close)? + close.len()
    };
    Some((&xml[..end], &xml[end..]))
}

/// The snippet as a whole document, or the reason it is not one to render. An `<assets>` or `<tokens>` it starts with
/// goes before the document, and the rest is wrapped by its first element; with no rest, the page holds one text.
fn wrap(xml: &str) -> Result<String, &'static str> {
    if xml.contains('…') {
        return Err("has an ellipsis");
    }
    let mut head = String::new();
    let mut rest = xml;
    for name in ["assets", "tokens"] {
        if let Some((block, after)) = leading_block(rest, name) {
            head.push_str(block.trim());
            rest = after;
        }
    }
    let rest = if head.is_empty() || first_element(rest).is_some() { rest.trim() } else { "<text>Example</text>" };
    let first = first_element(rest).ok_or("not XML")?;
    if !head.is_empty() && matches!(first.as_str(), "lpdf" | "document") {
        return Err("has assets or tokens before a document");
    }
    let mut level = first.as_str();
    let mut body = rest.to_string();
    if LAYER_CONTENT.contains(&level) {
        body = format!("<layer>{body}</layer>");
        level = "layer";
    } else if !["lpdf", "document", "section", "layout", "layer", "markdown"].contains(&level) {
        body = format!("<layout margin=\"48pt\">{body}</layout>");
        level = "layout";
    }
    if matches!(level, "layout" | "layer" | "markdown") {
        body = format!("<section>{body}</section>");
        level = "section";
    }
    if level == "section" {
        body = format!("<document size=\"Letter\">{body}</document>");
        level = "document";
    }
    if level == "document" {
        // A snippet's own assets declare what it draws; the placeholder images are loaded either way.
        if !head.starts_with("<assets") && first_element(&head).as_deref() != Some("assets") {
            let images: String = PLACEHOLDER_IMAGES.iter().map(|name| format!("<image name=\"{name}\"/>")).collect();
            head = format!("<assets>{images}</assets>{head}");
        }
        body = format!("<lpdf version=\"1\">{head}{body}</lpdf>");
    }
    Ok(body)
}

/// The documents of `skills/lpdf/examples/`, each with its path and the JSON of the same name, if there is one.
fn example_documents() -> Vec<(PathBuf, Option<String>)> {
    let examples = repo().join("skills/lpdf/examples");
    let mut paths: Vec<PathBuf> = std::fs::read_dir(&examples)
        .unwrap_or_else(|e| panic!("{}: {e}", examples.display()))
        .map(|entry| entry.expect("a file of examples/").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "xml"))
        .collect();
    paths.sort();
    paths
        .into_iter()
        .map(|path| {
            let data = path.with_extension("json");
            let data = data.exists().then(|| String::from_utf8(read(&data)).expect("UTF-8"));
            (path, data)
        })
        .collect()
}

/// An unlicensed engine with a placeholder under each name `xml` declares with a `src`, as an SDK loads the files: a
/// font of the test assets, a picture, a printer profile, and for a file the invoice XML its name calls for.
fn engine(xml: &str) -> Result<LpdfEngine, String> {
    let assets = repo().join("test/assets");
    let mut engine = LpdfEngine::new("");
    engine.set_created_on(CREATED_ON);
    let image = read(&assets.join("images/image-square.png"));
    for name in PLACEHOLDER_IMAGES {
        engine.load_image(name, &image);
    }
    for source in crate::source_files(xml)? {
        match source.kind {
            SourceKind::Font => engine.load_font(&source.key, &read(&assets.join("fonts/Montserrat-Regular.ttf"))),
            SourceKind::Image => engine.load_image(&source.key, &image),
            SourceKind::File => {
                let file = match source.key.as_str() {
                    "factur-x.xml" => "files/facturx/en16931.xml",
                    "xrechnung.xml" => "files/facturx/xrechnung-3.0.xml",
                    _ => "files/terms.txt",
                };
                engine.load_file(&source.key, &read(&assets.join(file)));
            }
            SourceKind::Profile => engine.load_profile(&source.key, &read(&assets.join("profiles/FOGRA39L_coated.icc"))),
            SourceKind::MarkdownStyles => return Err("names a file of Markdown rules, which the test does not load".into()),
        }
    }
    Ok(engine)
}

#[test]
fn every_xml_example_of_the_skill_renders() {
    let mut failures = Vec::new();
    let mut rendered = 0;
    for file in skill_files() {
        let text = String::from_utf8(read(&repo().join("skills/lpdf").join(&file))).expect("UTF-8");
        for (line, xml) in xml_fences(&text) {
            let Ok(document) = wrap(&xml) else { continue };
            // No passwords: an example that asks for encryption renders unencrypted, as a preview does.
            let encryption = RenderEncryption { skip_encryption: true, ..Default::default() };
            match engine(&document).and_then(|engine| engine.render_xml(&document, None, &encryption)) {
                Ok(_) => rendered += 1,
                Err(e) => failures.push(format!("skills/lpdf/{file}:{line}: {e}")),
            }
        }
    }
    assert!(failures.is_empty(), "{} of the skill's examples don't render:\n{}", failures.len(), failures.join("\n"));
    assert!(rendered >= 45, "only {rendered} of the skill's examples rendered: are the fences still ```xml?");
}

#[test]
fn every_example_document_of_the_skill_renders() {
    let documents = example_documents();
    assert!(documents.len() >= 8, "only {} documents in skills/lpdf/examples/", documents.len());
    let mut failures = Vec::new();
    for (path, data) in documents {
        let xml = String::from_utf8(read(&path)).expect("UTF-8");
        let encryption = RenderEncryption { skip_encryption: true, ..Default::default() };
        if let Err(e) = engine(&xml).and_then(|engine| engine.render_xml(&xml, data.as_deref(), &encryption)) {
            failures.push(format!("{}: {e}", path.strip_prefix(repo()).unwrap_or(&path).display()));
        }
    }
    assert!(failures.is_empty(), "{} of the skill's example documents don't render:\n{}", failures.len(), failures.join("\n"));
}

#[test]
fn a_snippet_is_wrapped_by_its_first_element() {
    assert_eq!(first_element("<!-- a note -->\n<row gap=\"m\"/>").as_deref(), Some("row"));
    assert!(wrap("<rect x=\"0\" y=\"0\" width=\"10pt\" height=\"10pt\"/>").unwrap().contains("<section><layer><rect"));
    assert!(wrap("<text>A</text>").unwrap().contains("<layout margin=\"48pt\"><text>A</text></layout>"));
    assert!(wrap("<lpdf version=\"1\"></lpdf>").unwrap().starts_with("<lpdf version=\"1\"></lpdf>"));
    assert_eq!(wrap("<layout>…</layout>"), Err("has an ellipsis"));
    let tokens = wrap("<tokens><colors/></tokens>\n<text>A</text>").unwrap();
    assert!(tokens.starts_with("<lpdf version=\"1\"><assets><image name=\"logo\"/>"), "{tokens}");
    assert!(tokens.contains("</assets><tokens><colors/></tokens><document"), "{tokens}");
    assert!(tokens.contains("<layout margin=\"48pt\"><text>A</text></layout>"), "{tokens}");
    let assets = wrap("<assets><font name=\"body\" core=\"Helvetica\"/></assets>").unwrap();
    assert!(assets.starts_with("<lpdf version=\"1\"><assets><font name=\"body\""), "{assets}");
    assert!(assets.contains("<text>Example</text>"), "{assets}");
    assert!(wrap("<tokens/>").unwrap().contains("<tokens/><document"));
}
