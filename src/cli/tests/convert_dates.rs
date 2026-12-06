// The date a file that meets a standard carries, through the binary: `convert` dates a document whose `<output>` asks
// for PDF/A, PDF/UA or PDF/X with the time it renders, a `.md` file in such a template too, and leaves any other
// undated, so it gives the same bytes.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// A folder of this test's own, in the system's temporary folder, with a font at `fonts/body.ttf`.
fn workspace() -> PathBuf {
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    let folder = std::env::temp_dir().join(format!("lpdf-cli-dates-{}-{}", std::process::id(), COUNT.fetch_add(1, Ordering::SeqCst)));
    std::fs::create_dir_all(folder.join("fonts")).expect("a folder for the test");
    let font = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test/assets/fonts/Montserrat-Regular.ttf");
    std::fs::copy(font, folder.join("fonts/body.ttf")).expect("the test font");
    folder
}

/// A document in the font of `workspace`, with `output` as its `<output>`, written to `name` in `folder`.
fn document(folder: &Path, name: &str, output: &str) -> PathBuf {
    let path = folder.join(name);
    let xml = format!(
        r#"<lpdf version="1"><assets><font name="body" src="fonts/body.ttf"/></assets><document font="body">{output}<section><layout><text>Hello</text></layout></section></document></lpdf>"#
    );
    std::fs::write(&path, xml).expect("a file for the test");
    path
}

fn lpdf(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_lpdf")).args(args).output().expect("the lpdf binary runs")
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// This machine's time as the PDF writes a date, `YYYYMMDDHHmmSS`.
fn now() -> String {
    let unix = SystemTime::now().duration_since(UNIX_EPOCH).expect("a clock after 1970").as_secs() as i64;
    lpdf::license::iso8601_utc(unix).chars().filter(char::is_ascii_digit).collect()
}

/// The `YYYYMMDDHHmmSS` of the PDF's `/CreationDate`, if it has one.
fn creation_date(pdf: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(pdf);
    let start = text.find("/CreationDate (D:")? + "/CreationDate (D:".len();
    Some(text[start..].chars().take(14).collect())
}

fn convert(input: &Path, output: &Path) -> Output {
    lpdf(&["convert", "--input", input.to_str().unwrap(), "--output", output.to_str().unwrap()])
}

#[test]
fn a_document_that_asks_for_pdfa_is_dated_the_time_it_renders() {
    let folder = workspace();
    let input = document(&folder, "archive.xml", r#"<output pdfa="2b"/>"#);
    let output_path = folder.join("archive.pdf");

    let before = now();
    let output = convert(&input, &output_path);
    let after = now();
    assert!(output.status.success(), "{}", stderr(&output));
    let date = creation_date(&std::fs::read(&output_path).expect("the PDF was written")).expect("a /CreationDate");
    assert!(before <= date && date <= after, "{before} <= {date} <= {after}");
}

#[test]
fn a_document_that_asks_for_no_standard_is_left_undated_and_gives_the_same_bytes() {
    let folder = workspace();
    let input = document(&folder, "plain.xml", "");
    let (first, second) = (folder.join("first.pdf"), folder.join("second.pdf"));

    for path in [&first, &second] {
        let output = convert(&input, path);
        assert!(output.status.success(), "{}", stderr(&output));
    }
    let pdf = std::fs::read(&first).expect("the PDF was written");
    assert_eq!(creation_date(&pdf), None);
    assert_eq!(pdf, std::fs::read(&second).expect("the PDF was written"));
}

#[test]
fn a_folder_dates_its_pdfa_document_and_not_the_others() {
    let folder = workspace();
    document(&folder, "archive.xml", r#"<output pdfa="2b"/>"#);
    document(&folder, "plain.xml", "");
    let out = folder.join("out");

    let output = convert(&folder, &out);
    assert!(output.status.success() && !stderr(&output).contains("Skipping"), "{}", stderr(&output));
    assert!(creation_date(&std::fs::read(out.join("archive.pdf")).expect("the PDF/A file was written")).is_some());
    assert_eq!(creation_date(&std::fs::read(out.join("plain.pdf")).expect("the plain file was written")), None);
}

#[test]
fn a_markdown_file_in_a_template_that_asks_for_pdfa_is_dated_the_time_it_renders() {
    let folder = workspace();
    let template = folder.join("archive.xml");
    std::fs::write(
        &template,
        r#"<lpdf version="1"><assets><font name="body" src="fonts/body.ttf"/></assets><document font="body"><output pdfa="2b"/><section><markdown><markdown-content data-value="markdown"/></markdown></section></document></lpdf>"#,
    )
    .expect("a file for the test");
    let input = folder.join("notes.md");
    std::fs::write(&input, "Notes to keep\n").expect("a file for the test");
    let output_path = folder.join("notes.pdf");

    let before = now();
    let output = lpdf(&[
        "convert", "--input", input.to_str().unwrap(), "--template", template.to_str().unwrap(), "--output", output_path.to_str().unwrap(),
    ]);
    let after = now();
    assert!(output.status.success(), "{}", stderr(&output));
    let date = creation_date(&std::fs::read(&output_path).expect("the PDF was written")).expect("a /CreationDate");
    assert!(before <= date && date <= after, "{before} <= {date} <= {after}");
}
