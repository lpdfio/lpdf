//! Splitting an existing PDF, end to end: the pages each piece gets, by scope and by count, at the size they have as
//! shown, what a piece holds of the file (only what its pages draw), the errors that name the file and the piece, the
//! options and the attribution line. The files split are built with the merge tests' `Builder`, a page of a few words
//! each so that a review sees which page is which; the corpus of real files is `test/merge-corpus`.

use lopdf::{dictionary, Document, Object, Stream};
use serde_json::json;

use crate::merge::{parse_pieces, parse_split_options, split, Cut, Options, Source, MAX_PIECES};
use crate::merge_tests::{
    content, corpus, count_of, file, form, locked, reopen, rect, signature_file, size, synthetic, text, Builder, A4,
    LETTER, SMALL,
};
use crate::LpdfEngine;

// ── Splitting and reading back ────────────────────────────────────────────────

fn source(name: &str, pdf: &[u8]) -> Source {
    Source { name: name.to_string(), pdf: pdf.to_vec() }
}

fn scopes(pieces: &[&str]) -> Cut {
    Cut::Scopes(pieces.iter().map(|p| p.to_string()).collect())
}

/// Split as a licensed engine does, with no attribution line, which must succeed.
fn pieces(name: &str, pdf: &[u8], cut: &Cut, options: Options) -> Vec<Vec<u8>> {
    split(&source(name, pdf), cut, &options, true).unwrap_or_else(|e| panic!("split failed: {e}"))
}

fn error(name: &str, pdf: &[u8], cut: &Cut, options: Options) -> String {
    split(&source(name, pdf), cut, &options, true).err().expect("an error")
}

/// The label each page of a piece draws, `<file> page <n>`, read from the page's form.
fn labels(piece: &[u8]) -> Vec<String> {
    let doc = reopen(piece);
    (1..=doc.get_pages().len() as u32)
        .map(|number| {
            let drawn = text(form(&doc, number));
            let at = drawn.find('(').expect("a label") + 1;
            drawn[at..at + drawn[at..].find(')').expect("its end")].to_string()
        })
        .collect()
}

/// The labels of `numbers`, the pages of the five-page file `c`.
fn of_c(numbers: &[u32]) -> Vec<String> {
    numbers.iter().map(|n| format!("c page {n}")).collect()
}

fn five() -> Vec<u8> {
    file("c", &[LETTER; 5])
}

// ── The pages of a piece ──────────────────────────────────────────────────────

#[test]
fn each_scope_gives_its_piece_the_pages_it_names() {
    let cases: [(&str, &[u32]); 10] = [
        ("3", &[3]),
        ("2-4", &[2, 3, 4]),
        ("first", &[1]),
        ("last", &[5]),
        ("odd", &[1, 3, 5]),
        ("even", &[2, 4]),
        ("each", &[1, 2, 3, 4, 5]),
        ("2-last", &[2, 3, 4, 5]),
        ("1,4-5", &[1, 4, 5]),
        ("4, 1", &[1, 4]),
    ];
    let written: Vec<&str> = cases.iter().map(|(scope, _)| *scope).collect();
    let made = pieces("c.pdf", &five(), &scopes(&written), Options::default());
    assert_eq!(made.len(), cases.len(), "a piece for each scope, in their order");
    for ((scope, pages), piece) in cases.iter().zip(&made) {
        assert_eq!(labels(piece), of_c(pages), "{scope}");
    }
}

#[test]
fn a_piece_holds_its_pages_in_the_files_order_each_once() {
    let made = pieces("c.pdf", &five(), &scopes(&["5,1,3", "2-4,3", "1,1"]), Options::default());
    assert_eq!(labels(&made[0]), of_c(&[1, 3, 5]));
    assert_eq!(labels(&made[1]), of_c(&[2, 3, 4]));
    assert_eq!(labels(&made[2]), of_c(&[1]));
}

#[test]
fn pieces_may_share_pages_and_leave_pages_out() {
    let made = pieces("c.pdf", &five(), &scopes(&["1-3", "3", "3-4"]), Options::default());
    assert_eq!(made.iter().map(|p| labels(p)).collect::<Vec<_>>(), [of_c(&[1, 2, 3]), of_c(&[3]), of_c(&[3, 4])]);
}

#[test]
fn a_page_number_is_a_scope_too() {
    let made = pieces("c.pdf", &five(), &parse_pieces(&json!([2, "4"])).expect("pieces"), Options::default());
    assert_eq!(made.iter().map(|p| labels(p)).collect::<Vec<_>>(), [of_c(&[2]), of_c(&[4])]);
}

#[test]
fn every_n_pages_cuts_runs_of_n_and_the_last_piece_is_shorter() {
    let seven = file("c", &[LETTER; 7]);
    let runs = |each: u32| pieces("c.pdf", &seven, &Cut::Every(f64::from(each)), Options::default()).iter().map(|p| labels(p)).collect::<Vec<_>>();
    assert_eq!(runs(3), [of_c(&[1, 2, 3]), of_c(&[4, 5, 6]), of_c(&[7])]);
    assert_eq!(runs(7), [of_c(&[1, 2, 3, 4, 5, 6, 7])]);
    assert_eq!(runs(100), [of_c(&[1, 2, 3, 4, 5, 6, 7])], "more pages a piece than the file has is one piece");
    assert_eq!(runs(1), (1..=7).map(|n| of_c(&[n])).collect::<Vec<_>>(), "a file for each page");
    assert_eq!(runs(2).last().unwrap(), &of_c(&[7]));
}

#[test]
fn each_page_of_a_piece_keeps_its_size() {
    let mixed = file("m", &[LETTER, A4, SMALL]);
    let made = pieces("m.pdf", &mixed, &scopes(&["2-3", "1"]), Options::default());
    let (first, second) = (reopen(&made[0]), reopen(&made[1]));
    assert_eq!((size(&first, 1), size(&first, 2)), ((595.0, 842.0), (300.0, 200.0)));
    assert_eq!(size(&second, 1), (612.0, 792.0));
}

#[test]
fn a_piece_takes_the_files_version() {
    let mut builder = Builder::new("1.3");
    builder.page(LETTER, "old");
    builder.page(LETTER, "older");
    for piece in pieces("old.pdf", &builder.save(), &Cut::Every(1.0), Options::default()) {
        assert!(piece.starts_with(b"%PDF-1.3"));
    }
}

// ── What a piece holds ────────────────────────────────────────────────────────

/// A file of `count` pages, each drawing an image of its own of 16 KB, so what a piece holds shows in its size.
fn heavy(count: usize) -> Vec<u8> {
    let mut builder = Builder::new("1.7");
    for n in 0..count {
        let id = builder.page(LETTER, &format!("heavy page {}", n + 1));
        // Bytes that differ from page to page and don't compress much, so no two images are alike.
        let pixels: Vec<u8> = (0..16 * 1024u32).map(|i| (i.wrapping_mul(2_654_435_761).wrapping_add(n as u32 * 7919) >> 13) as u8).collect();
        let image = builder.doc.add_object(Stream::new(
            dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => 128, "Height" => 128, "ColorSpace" => "DeviceGray", "BitsPerComponent" => 8 },
            pixels,
        ));
        let font = builder.font;
        builder.page_dict(id).set("Resources", dictionary! {
            "Font" => dictionary! { "F1" => font }, "XObject" => dictionary! { "Im0" => image },
        });
    }
    builder.save()
}

#[test]
fn one_page_of_a_long_file_comes_out_small_beside_the_whole_file() {
    let whole = heavy(50);
    let made = pieces("long.pdf", &whole, &scopes(&["37"]), Options::default());
    let piece = &made[0];
    assert_eq!(labels(piece), ["heavy page 37"]);
    let images = reopen(piece).objects.values().filter(|o| o.as_stream().is_ok_and(|s| s.dict.get(b"Subtype").and_then(Object::as_name).is_ok_and(|t| t == b"Image"))).count();
    assert_eq!(images, 1, "the piece holds its page's image and no other page's");
    assert!(piece.len() * 20 < whole.len(), "the piece is {} bytes, the file {}", piece.len(), whole.len());
}

#[test]
fn a_piece_holds_only_the_layers_its_pages_draw() {
    let mut builder = Builder::new("1.7");
    let group = builder.doc.add_object(dictionary! { "Type" => "OCG", "Name" => Object::string_literal("notes") });
    let layered = builder.page(LETTER, "layered");
    builder.page(LETTER, "plain");
    let font = builder.font;
    builder.page_dict(layered).set("Resources", dictionary! { "Font" => dictionary! { "F1" => font }, "Properties" => dictionary! { "MC0" => group } });
    builder.catalog.set("OCProperties", dictionary! { "OCGs" => vec![Object::from(group)], "D" => dictionary! { "ON" => vec![Object::from(group)] } });
    let made = pieces("layers.pdf", &builder.save(), &Cut::Every(1.0), Options::default());
    let has_layers = |piece: &[u8]| reopen(piece).catalog().unwrap().has(b"OCProperties");
    assert!(has_layers(&made[0]), "the layered page's piece carries its layer");
    assert!(!has_layers(&made[1]), "the plain page's piece has none");
    assert_eq!(count_of(&reopen(&made[1]), b"OCG"), 0);
}

#[test]
fn a_piece_holds_no_annotation_and_prints_what_its_page_printed() {
    let mut builder = Builder::new("1.7");
    builder.page(LETTER, "before");
    let id = builder.page(LETTER, "stamped");
    let appearance = builder.doc.add_object(Stream::new(
        dictionary! { "Type" => "XObject", "Subtype" => "Form", "BBox" => rect([0.0, 0.0, 20.0, 20.0]) },
        b"1 0 0 rg 0 0 20 20 re f".to_vec(),
    ));
    builder.annotate(id, dictionary! {
        "Type" => "Annot", "Subtype" => "Square", "F" => 4, "Rect" => rect([72.0, 600.0, 112.0, 640.0]), "AP" => dictionary! { "N" => appearance },
    });
    let made = pieces("notes.pdf", &builder.save(), &scopes(&["2"]), Options::default());
    let doc = reopen(&made[0]);
    assert_eq!(count_of(&doc, b"Annot"), 0);
    assert!(content(&doc, 1).contains("/LpdfAnnot0 Do"), "the square is drawn from its appearance");
}

// ── Errors ────────────────────────────────────────────────────────────────────

#[test]
fn a_page_the_pdf_does_not_have_names_the_file_and_the_piece() {
    assert_eq!(
        error("contract.pdf", &five(), &scopes(&["1", "4-9"]), Options::default()),
        "contract.pdf: piece 2 (4-9): the PDF has no page 9: it has 5 pages",
    );
    assert_eq!(error("contract.pdf", &five(), &scopes(&["6"]), Options::default()), "contract.pdf: piece 1 (6): the PDF has no page 6: it has 5 pages");
    assert_eq!(error("contract.pdf", &five(), &scopes(&["0"]), Options::default()), "contract.pdf: piece 1 (0): pages count from 1, and the page is 0");
    assert_eq!(error("contract.pdf", &five(), &scopes(&["3-2"]), Options::default()), "contract.pdf: piece 1 (3-2): the range 3-2 runs backwards");
}

#[test]
fn a_scope_that_names_no_page_is_refused_and_names_the_piece() {
    let one = file("one", &[LETTER]);
    assert_eq!(
        error("one.pdf", &one, &scopes(&["first", "even"]), Options::default()),
        "one.pdf: piece 2 (even): the scope names no page of the PDF, which has 1 page",
    );
}

#[test]
fn a_scope_that_is_not_one_is_an_error_that_names_the_piece_before_the_file_is_read() {
    // The file is not a PDF, so an error about it would show that it was read.
    assert_eq!(
        error("c.pdf", b"not a pdf", &scopes(&["1", "two"]), Options::default()),
        "c.pdf: piece 2 (two): invalid page scope 'two': 'two' is not a number",
    );
}

#[test]
fn a_call_with_no_pieces_or_with_no_page_a_piece_is_an_error() {
    assert_eq!(error("c.pdf", &five(), &scopes(&[]), Options::default()), "c.pdf: no pieces were given: give split at least one page scope");
    for (each, written) in [(0.0, "0"), (-1.0, "-1"), (1.5, "1.5"), (f64::NAN, "NaN"), (f64::INFINITY, "inf")] {
        assert_eq!(
            error("c.pdf", &five(), &Cut::Every(each), Options::default()),
            format!("c.pdf: a piece holds a whole number of pages, 1 or more, not {written}"),
        );
    }
    // A count past the file's pages, as large as a number gets, is one piece of all of it.
    assert_eq!(pieces("c.pdf", &five(), &Cut::Every(f64::MAX), Options::default()).len(), 1);
}

#[test]
fn a_split_makes_at_most_a_fixed_number_of_pieces_and_the_error_names_it() {
    let many = vec!["1"; MAX_PIECES + 1];
    assert_eq!(
        error("c.pdf", &five(), &scopes(&many), Options::default()),
        format!("c.pdf: split makes {MAX_PIECES} pieces at most, and {} were given", MAX_PIECES + 1),
    );
    // As many as the limit is no error.
    let at_limit = vec!["1"; MAX_PIECES];
    assert_eq!(pieces("c.pdf", &file("c", &[SMALL]), &scopes(&at_limit), Options::default()).len(), MAX_PIECES);
}

#[test]
fn a_split_every_n_pages_past_the_limit_is_an_error_that_names_it() {
    // One more page than the limit allows a piece each: built with one content stream and one page dictionary shape,
    // so the file stays small.
    let mut builder = Builder::new("1.7");
    for n in 0..=MAX_PIECES {
        builder.page(SMALL, &format!("{n}"));
    }
    let pdf = builder.save();
    let pages = MAX_PIECES + 1;
    assert_eq!(
        error("run.pdf", &pdf, &Cut::Every(1.0), Options::default()),
        format!("run.pdf: split makes {MAX_PIECES} pieces at most, and 1 page a piece makes {pages} of the PDF's {pages} pages"),
    );
    assert_eq!(
        error("run.pdf", &pdf, &Cut::Every(0.0), Options::default()),
        "run.pdf: a piece holds a whole number of pages, 1 or more, not 0",
    );
}

#[test]
fn a_file_that_is_not_a_pdf_has_no_pages_or_cannot_be_read_is_an_error_that_names_it() {
    assert_eq!(error("notes.txt", b"hello", &Cut::Every(1.0), Options::default()), "notes.txt: the file is not a PDF: it doesn't start with %PDF-");
    let good = five();
    assert!(error("cut.pdf", &good[..good.len() / 2], &Cut::Every(1.0), Options::default()).starts_with("cut.pdf: the PDF could not be read"));
    assert_eq!(error("none.pdf", &Builder::new("1.7").save(), &Cut::Every(1.0), Options::default()), "none.pdf: the PDF has no pages");
}

#[test]
fn a_file_that_needs_a_password_to_open_is_refused() {
    assert_eq!(
        error("contract.pdf", &locked("all", Some("open")), &Cut::Every(1.0), Options::default()),
        "contract.pdf: the PDF needs a password to open, and a split can't open it: remove the password first",
    );
}

#[test]
fn an_owner_restriction_is_refused_unless_allowed() {
    let restricted = locked("print", None);
    assert_eq!(
        error("limited.pdf", &restricted, &Cut::Every(1.0), Options::default()),
        "limited.pdf: the owner restricts printing or copying: set the allow-restricted option to split it anyway",
    );
    let made = pieces("limited.pdf", &restricted, &Cut::Every(1.0), Options { allow_restricted: true, ..Options::default() });
    let doc = reopen(&made[0]);
    assert!(!doc.is_encrypted() && !String::from_utf8_lossy(&made[0]).contains("/Encrypt"), "the piece is open");
    assert!(text(form(&doc, 1)).contains("BT"), "and draws the page's text");
}

#[test]
fn a_signature_is_refused_unless_allowed() {
    assert_eq!(
        error("signed.pdf", &signature_file(true, false), &Cut::Every(1.0), Options::default()),
        "signed.pdf: the file is signed, and a split can't keep a signature, which covers the bytes of its own file: \
         set the allow-signed option to split it without the signature",
    );
    assert!(error("certified.pdf", &signature_file(false, true), &Cut::Every(1.0), Options::default()).starts_with("certified.pdf: the file is signed"));
    let made = pieces("signed.pdf", &signature_file(true, false), &Cut::Every(1.0), Options { allow_signed: true, ..Options::default() });
    let text = String::from_utf8_lossy(&made[0]);
    assert!(!text.contains("ByteRange") && !text.contains("AcroForm"), "the signature and the form are gone");
}

#[test]
fn an_error_in_a_page_names_the_file_the_piece_and_the_page() {
    let mut builder = Builder::new("1.7");
    builder.page(LETTER, "fine");
    let id = builder.page(LETTER, "form");
    builder.annotate(id, dictionary! {
        "Type" => "Annot", "Subtype" => "Widget", "FT" => "Tx", "F" => 4, "Rect" => rect([0.0, 0.0, 10.0, 10.0]), "V" => Object::string_literal("x"),
    });
    let e = error("book.pdf", &builder.save(), &scopes(&["1", "1-2"]), Options::default());
    assert!(e.starts_with("book.pdf: piece 2 (1-2): page 2: a form field has a value but no stored appearance"), "{e}");
    let e = error("book.pdf", &{
        let mut b = Builder::new("1.7");
        b.page(LETTER, "a");
        b.page(LETTER, "b");
        let id = b.page(LETTER, "c");
        b.annotate(id, dictionary! { "Type" => "Annot", "Subtype" => "Widget", "FT" => "Tx", "F" => 4, "Rect" => rect([0.0, 0.0, 10.0, 10.0]), "V" => Object::string_literal("x") });
        b.save()
    }, &Cut::Every(2.0), Options::default());
    assert!(e.starts_with("book.pdf: piece 2 (3): page 3: "), "a piece of one page by its number: {e}");
}

// ── Options ───────────────────────────────────────────────────────────────────

#[test]
fn the_options_are_allow_signed_and_allow_restricted_and_double_sided_is_none() {
    assert_eq!(parse_split_options(&serde_json::Value::Null).unwrap(), Options::default());
    assert_eq!(
        parse_split_options(&json!({ "allow-signed": true, "allow-restricted": true })).unwrap(),
        Options { allow_signed: true, allow_restricted: true, double_sided: false },
    );
    assert_eq!(parse_split_options(&json!({ "double-sided": true })).err().unwrap(), "the split has no option 'double-sided'");
    assert_eq!(parse_split_options(&json!({ "allowSigned": true })).err().unwrap(), "the split has no option 'allowSigned'");
}

#[test]
fn the_pieces_are_a_list_of_scopes() {
    assert_eq!(parse_pieces(&json!(["1", 2, "last"])).unwrap(), Cut::Scopes(vec!["1".into(), "2".into(), "last".into()]));
    assert_eq!(parse_pieces(&json!("1-3")).err().unwrap(), "the pieces must be a list of page scopes, such as \"1\", \"2-4\" or \"last\"");
    assert_eq!(parse_pieces(&json!(["1", { "page": 2 }])).err().unwrap(), "piece 2 must be a page scope, such as \"2-4\", not {\"page\":2}");
}

// ── The attribution line ──────────────────────────────────────────────────────

#[test]
fn without_a_key_each_page_of_each_piece_gets_the_line_and_with_one_none_does() {
    let pdf = five();
    let cut = scopes(&["1-2", "odd"]);
    let licensed = pieces("c.pdf", &pdf, &cut, Options::default());
    let unlicensed = split(&source("c.pdf", &pdf), &cut, &Options::default(), false).expect("splits");
    for (with, without) in licensed.iter().zip(&unlicensed) {
        let (with, without) = (reopen(with), reopen(without));
        assert_eq!(with.get_pages().len(), without.get_pages().len());
        for number in 1..=with.get_pages().len() as u32 {
            let (plain, line) = (content(&with, number), content(&without, number));
            assert!(!plain.contains(" rg"), "page {number}: the licensed page draws only the page: {plain}");
            assert!(line.starts_with(&plain) && line.len() > plain.len() && line[plain.len()..].contains("rg"), "page {number}: the line follows");
        }
        assert_eq!(count_of(&without, b"Annot"), 0, "and has no link");
    }
}

// ── Through the engine ────────────────────────────────────────────────────────

#[test]
fn the_engine_takes_the_file_by_its_name_and_reads_its_options() {
    let pdf = five();
    let engine = LpdfEngine::new("");
    let made = engine.split_pdf(&pdf, "c.pdf", &scopes(&["2", "4-5"]), r#"{"allow-signed":true}"#).expect("splits");
    assert_eq!(made.iter().map(|p| labels(p)).collect::<Vec<_>>(), [of_c(&[2]), of_c(&[4, 5])]);
    assert_eq!(engine.split_pdf(&pdf, "c.pdf", &Cut::Every(2.0), "").map(|p| p.len()), Ok(3));
    assert_eq!(engine.split_pdf(&pdf, "c.pdf", &Cut::Every(2.0), r#"{"double-sided":true}"#).err().unwrap(), "the split has no option 'double-sided'");
    assert!(engine.split_pdf(&pdf, "c.pdf", &Cut::Every(2.0), "{").err().unwrap().starts_with("the split options could not be read"));
    assert_eq!(
        engine.split_pdf(&pdf, "", &Cut::Every(2.0), "").err().unwrap(),
        "the file has no name: give it the file's name, which every error about it names",
    );
}

#[test]
fn a_split_a_merge_and_a_stamp_past_the_engines_cap_name_themselves_in_its_error() {
    // 128 pages of 16 KB each: 2 MB, which each call holds a copy of before it is done.
    let pdf = heavy(128);
    let mut engine = LpdfEngine::new("");
    engine.set_max_memory_mb(1).unwrap();
    engine.load_image("dot", &crate::png::tests::png(1, 1, 8, 0, &[vec![0]], &[]));
    let index = json!([{ "name": "big.pdf", "length": pdf.len() }]).to_string();
    let stamps = json!([{ "image": "dot", "page": "1", "x": 0, "y": 0, "width": 10, "height": 10 }]).to_string();
    let cap = |work: &str, parts: &str| {
        format!("the {work} needs more memory than its cap of 1 MB: raise the cap in the engine's options, or {parts}")
    };

    // A split's and a merge's errors name the file first, as all their errors do.
    assert_eq!(engine.split_pdf(&pdf, "big.pdf", &scopes(&["1-last"]), "").err().unwrap(), format!("big.pdf: {}", cap("split", "split fewer pages at a time")));
    assert_eq!(engine.merge_pdf(&pdf, &index, "").err().unwrap(), format!("big.pdf: {}", cap("merge", "merge the files in smaller groups")));
    assert_eq!(engine.stamp_pdf(&pdf, &stamps, "").err().unwrap(), cap("stamp", "stamp the pages in smaller groups"));
}

#[test]
fn the_same_file_splits_to_the_same_bytes() {
    let pdf = five();
    assert_eq!(pieces("c.pdf", &pdf, &Cut::Every(2.0), Options::default()), pieces("c.pdf", &pdf, &Cut::Every(2.0), Options::default()));
}

// ── The corpus, and the samples the external check reads ──────────────────────

#[test]
fn each_file_of_the_corpus_and_each_synthetic_one_splits_into_a_piece_for_each_page() {
    let options = Options { allow_signed: true, allow_restricted: true, double_sided: false };
    let mut files = corpus();
    files.extend(synthetic());
    for (name, bytes) in &files {
        let count = Document::load_mem(bytes).expect("a PDF").get_pages().len();
        let made = pieces(name, bytes, &Cut::Every(1.0), options);
        assert_eq!(made.len(), count, "{name}: a piece for each page");
        for piece in &made {
            assert_eq!(reopen(piece).get_pages().len(), 1, "{name}");
        }
    }
}

/// Writes what `scripts/check-merge.mjs` reads of a split, beside the merge's samples: each file of the corpus and each
/// synthetic one cut into a piece for each page, `split/<name>/<page>.pdf`, the synthetic file of turned and cropped
/// pages cut every 5 pages and by scopes, and the same with no key, and `split.json`, which names the source pages of
/// each piece. Without `LPDF_MERGE_OUT` it writes nothing.
#[test]
fn writes_split_samples_for_the_external_check() {
    let Some(dir) = std::env::var_os("LPDF_MERGE_OUT") else { return };
    let dir = std::path::Path::new(&dir).join("split");
    let options = Options { allow_signed: true, allow_restricted: true, double_sided: false };
    let mut files = corpus();
    files.extend(synthetic());
    let mut index = Vec::new();
    let mut write = |name: &str, bytes: &[u8], cut: &Cut, licensed: bool, tag: &str| {
        let folder = dir.join(name);
        std::fs::create_dir_all(&folder).expect("the samples' folder");
        let made = split(&source(name, bytes), cut, &options, licensed).unwrap_or_else(|e| panic!("{e}"));
        let count = Document::load_mem(bytes).expect("a PDF").get_pages().len() as u32;
        let pages: Vec<Vec<u32>> = match cut {
            Cut::Every(each) => (1..=count).collect::<Vec<_>>().chunks(*each as usize).map(<[u32]>::to_vec).collect(),
            Cut::Scopes(written) => written.iter()
                .map(|scope| {
                    let scope = crate::parse::parse_page_scope(scope).expect("a scope");
                    let mut picked = crate::stamp::pages_of(&scope, count as usize).expect("pages");
                    picked.sort_unstable();
                    picked.dedup();
                    picked.into_iter().map(|p| p as u32 + 1).collect()
                })
                .collect(),
        };
        for (i, (piece, pages)) in made.iter().zip(&pages).enumerate() {
            let file = format!("{tag}{}.pdf", i + 1);
            std::fs::write(folder.join(&file), piece).expect("a piece");
            index.push(json!({ "source": name, "piece": format!("{name}/{file}"), "pages": pages, "licensed": licensed }));
        }
    };
    for (name, bytes) in &files {
        write(name, bytes, &Cut::Every(1.0), true, "page-");
    }
    let (name, turned) = files.iter().find(|(name, _)| name == "synthetic-turned-cropped-and-mixed.pdf").expect("the turned file");
    write(name, turned, &Cut::Every(5.0), true, "every-5-");
    write(name, turned, &scopes(&["odd", "2-4,9", "last"]), true, "scope-");
    write(name, turned, &Cut::Every(5.0), false, "unlicensed-every-5-");
    std::fs::write(dir.join("split.json"), json!({ "pieces": index }).to_string()).expect("the index");
}
