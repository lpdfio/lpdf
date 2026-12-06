// The fonts a document names, through the binary: `convert` reads each `<font src>` relative to the document, as it
// reads an image's, and embeds the font. A folder's documents have their files read the same way, each relative to
// the folder.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn font() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test/assets/fonts/Montserrat-Regular.ttf")
}

/// A new folder for one test, holding `files`, each a path under it and its bytes.
fn folder(test: &str, files: &[(&str, &[u8])]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("lpdf-cli-fonts-{test}-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    for (name, bytes) in files {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).expect("a folder for the test");
        std::fs::write(&path, bytes).expect("a file for the test");
    }
    dir
}

fn lpdf(args: &[&str], cwd: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_lpdf")).args(args).current_dir(cwd).output().expect("the lpdf binary runs")
}

const DOC: &str = r#"<lpdf version="1"><assets><font name="brand" src="fonts/brand.ttf"/></assets>
    <document font="brand"><section><layout><text>Brand</text></layout></section></document></lpdf>"#;

fn embeds_a_font(pdf: &Path) -> bool {
    String::from_utf8_lossy(&std::fs::read(pdf).expect("the PDF was written")).contains("/FontFile2")
}

#[test]
fn convert_reads_a_font_relative_to_the_document_and_embeds_it() {
    let font = std::fs::read(font()).expect("the test font");
    let dir = folder("one", &[("invoices/doc.xml", DOC.as_bytes()), ("invoices/fonts/brand.ttf", &font)]);
    let output = lpdf(&["convert", "--input", "invoices/doc.xml", "--output", "doc.pdf"], &dir);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    assert!(embeds_a_font(&dir.join("doc.pdf")), "the font is embedded");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn convert_says_which_font_it_could_not_read() {
    let dir = folder("missing", &[("invoices/doc.xml", DOC.as_bytes())]);
    let output = lpdf(&["convert", "--input", "invoices/doc.xml", "--output", "doc.pdf"], &dir);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    let path = Path::new("invoices").join("fonts").join("brand.ttf");
    assert!(stderr.contains(&format!("Failed to read the font '{}'", path.display())), "{stderr}");
    assert!(!dir.join("doc.pdf").exists());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn convert_reads_the_files_of_each_document_of_a_folder() {
    let font = std::fs::read(font()).expect("the test font");
    let missing_image = r#"<lpdf version="1"><assets><image name="logo" src="logo.png"/></assets>
        <document><section><layout><img name="logo" width="40pt"/></layout></section></document></lpdf>"#;
    let dir = folder(
        "folder",
        &[("in/a.xml", DOC.as_bytes()), ("in/fonts/brand.ttf", &font), ("in/b.xml", missing_image.as_bytes())],
    );
    let output = lpdf(&["convert", "--input", "in", "--output", "out"], &dir);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    assert!(embeds_a_font(&dir.join("out").join("a.pdf")), "the font of a.xml is embedded");
    let stderr = String::from_utf8_lossy(&output.stderr);
    let path = Path::new("in").join("logo.png");
    assert!(
        stderr.contains(&format!("Skipping '{}'", Path::new("in").join("b.xml").display()))
            && stderr.contains(&format!("Failed to read the image '{}'", path.display())),
        "{stderr}",
    );
    assert!(!dir.join("out").join("b.pdf").exists());
    std::fs::remove_dir_all(&dir).ok();
}
