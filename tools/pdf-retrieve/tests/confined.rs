//! Every question `quorra-retrieve` answers is answered in its confined worker, and the answer is
//! the one `--in-process` writes, byte for byte (ADRs 7597, 7629).
//!
//! The binary is started as a caller starts it, once each way, and the two standard outputs are
//! compared whole: the routes share the function that writes the answer, so any difference is a
//! difference in what crossed the pipe. A refusal is compared too, on standard error, where the
//! in-process route says one sentence more — that it parsed unconfined.
//!
//! `archive-check`'s own answer, and the worker's greeting, are `tests/archive_check.rs`'s.

#![expect(
    clippy::expect_used,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly"
)]

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Output;

/// A two-page document with an outline, page labels, a structure tree marking page one's text,
/// and an annotation on each page, so that every question has something of its own to answer:
/// `outline` and `sections` the two items, `structure` the one paragraph, `page` and `section`
/// the annotations, and `document` the first label, `i`.
fn every_question_has_an_answer() -> Vec<u8> {
    let first = "/P << /MCID 0 >> BDC BT /F1 12 Tf 20 260 Td (1 Alpha) Tj 0 -20 Td \
                 (alpha body one) Tj ET EMC";
    let second = "BT /F1 12 Tf 20 260 Td (alpha body two) Tj 0 -20 Td (2 Beta) Tj \
                  0 -20 Td (beta body) Tj ET";
    let widths = format!("[{}]", "500 ".repeat(91));
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /Outlines 10 0 R \
         /PageLabels << /Nums [0 << /S /r >>] >> /MarkInfo << /Marked true >> \
         /StructTreeRoot 14 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /StructParents 0 \
         /Resources << /Font << /F1 6 0 R >> >> /Contents 5 0 R /Annots [7 0 R] >>\nendobj\n\
         4 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Resources << /Font << /F1 6 0 R >> >> /Contents 8 0 R /Annots [9 0 R] >>\nendobj\n\
         5 0 obj\n<< /Length {} >>\nstream\n{first}\nendstream\nendobj\n\
         6 0 obj\n<< /Type /Font /Subtype /TrueType /BaseFont /Helvetica /FirstChar 32 \
         /LastChar 122 /Widths {widths} /FontDescriptor 13 0 R >>\nendobj\n\
         7 0 obj\n<< /Type /Annot /Subtype /Highlight /Rect [18 236 52 252] \
         /QuadPoints [18 252 52 252 52 236 18 236] /T (a reader) /Subj (over alpha) \
         /Contents (the first word of the body) >>\nendobj\n\
         8 0 obj\n<< /Length {} >>\nstream\n{second}\nendstream\nendobj\n\
         9 0 obj\n<< /Type /Annot /Subtype /Text /Rect [200 200 220 220] \
         /Contents (a note stuck to a point) >>\nendobj\n\
         10 0 obj\n<< /Type /Outlines /First 11 0 R /Last 12 0 R /Count 2 >>\nendobj\n\
         11 0 obj\n<< /Title (1 Alpha) /Parent 10 0 R /Next 12 0 R /Dest [3 0 R /Fit] >>\nendobj\n\
         12 0 obj\n<< /Title (2 Beta) /Parent 10 0 R /Prev 11 0 R /Dest [4 0 R /Fit] >>\nendobj\n\
         13 0 obj\n<< /Type /FontDescriptor /FontName /Helvetica /Flags 32 \
         /FontBBox [0 -200 1000 900] /ItalicAngle 0 /StemV 80 /Ascent 718 /Descent -207 \
         >>\nendobj\n\
         14 0 obj\n<< /Type /StructTreeRoot /K [15 0 R] >>\nendobj\n\
         15 0 obj\n<< /Type /StructElem /S /P /P 14 0 R /Pg 3 0 R /K 0 >>\nendobj\n",
        first.len().saturating_add(1),
        second.len().saturating_add(1),
    );
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
        offsets.push(out.len());
        out.push_str(object);
    }
    let xref_at = out.len();
    let size = offsets.len().saturating_add(1);
    let _ = writeln!(out, "xref\n0 {size}");
    out.push_str("0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// [`every_question_has_an_answer`] written to a temporary file of its own, because the program
/// takes a path and one test binary's tests share a process.
fn fixture(label: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "pdf-retrieve-confined-{}-{label}.pdf",
        std::process::id()
    ));
    std::fs::write(&path, every_question_has_an_answer())
        .expect("the temporary directory is writable");
    path
}

/// The program, asked `command` of `path` with `rest` after it, and with the worker named by
/// `worker` where one is.
fn asked(command: &str, path: &Path, rest: &[&str], worker: Option<&Path>) -> Output {
    let mut program = std::process::Command::new(env!("CARGO_BIN_EXE_quorra-retrieve"));
    program.arg(command).arg(path).args(rest);
    if let Some(worker) = worker {
        program.env(pdf_retrieve::confined::WORKER_PATH_VARIABLE, worker);
    }
    program.output().expect("the program the build made starts")
}

/// Standard error as text.
fn said(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// Asks `command` both ways and holds the two answers to each other: the same status, the same
/// standard output, and on standard error the confined route's words at the end of the in-process
/// route's, which says first that it parsed unconfined. Returns the confined route's output.
fn both_routes(command: &str, rest: &[&str]) -> Output {
    let path = fixture(&format!("{command}-{}", rest.join("-")));
    let confined = asked(command, &path, rest, None);
    let here = asked(command, &path, &[rest, &["--in-process"]].concat(), None);
    let _ = std::fs::remove_file(&path);
    assert_eq!(
        confined.status.success(),
        here.status.success(),
        "{command}: confined {}, in process {}",
        said(&confined),
        said(&here)
    );
    assert_eq!(
        String::from_utf8_lossy(&confined.stdout),
        String::from_utf8_lossy(&here.stdout),
        "{command}: the two routes answer alike"
    );
    assert!(said(&here).contains("unconfined"), "{}", said(&here));
    assert!(
        said(&here).ends_with(&said(&confined)),
        "{command}: confined {:?}, in process {:?}",
        said(&confined),
        said(&here)
    );
    if cfg!(any(target_os = "linux", target_os = "macos")) && confined.status.success() {
        assert_eq!(
            said(&confined),
            "",
            "{command}: a confined run says nothing beside its answer"
        );
    }
    confined
}

/// Asks `command` both ways and expects an answer, which contains `holding`.
fn answered(command: &str, rest: &[&str], holding: &str) {
    let confined = both_routes(command, rest);
    assert!(confined.status.success(), "{command}: {}", said(&confined));
    let answer = String::from_utf8_lossy(&confined.stdout);
    assert!(
        answer.contains(holding),
        "{command}: the fixture exercises it, so {holding:?} is in {answer}"
    );
}

#[test]
fn document_is_answered_confined() {
    answered("document", &[], "\"first_page_label\": \"i\"");
}

#[test]
fn outline_is_answered_confined() {
    answered("outline", &[], "2 Beta");
}

#[test]
fn sections_is_answered_confined() {
    answered("sections", &[], "\"last_page\"");
}

#[test]
fn structure_is_answered_confined() {
    answered("structure", &[], "alpha body one");
}

#[test]
fn page_is_answered_confined() {
    answered(
        "page",
        &["0", "--annotations"],
        "the first word of the body",
    );
}

#[test]
fn text_is_answered_confined() {
    answered("text", &["--logical"], "beta body");
}

#[test]
fn section_is_answered_confined() {
    answered("section", &["1", "--annotations"], "alpha body two");
}

#[test]
fn archive_check_is_answered_confined() {
    answered("archive-check", &["2b"], "pdf-archive-report/1");
}

/// A question the document cannot answer is refused in the worker with the sentence
/// `--in-process` says, and the program exits non-zero with nothing on standard output.
#[test]
fn a_page_past_the_end_is_refused_alike() {
    let confined = both_routes("page", &["7"]);
    assert!(!confined.status.success());
    assert_eq!(confined.stdout, b"");
    assert!(
        said(&confined).contains("past the end"),
        "{}",
        said(&confined)
    );
}

/// **The program that is not confined never parses the document**, whatever it is asked: with
/// the worker named as a program that does not exist, `text` answers nothing and names the worker,
/// rather than reading the file itself.
#[test]
fn without_its_worker_no_question_is_answered() {
    let path = fixture("no-worker");
    let nowhere = std::env::temp_dir().join(format!(
        "pdf-retrieve-confined-no-such-worker-{}",
        std::process::id()
    ));
    let output = asked("text", &path, &[], Some(&nowhere));
    let _ = std::fs::remove_file(&path);
    assert!(!output.status.success(), "{}", said(&output));
    assert_eq!(output.stdout, b"", "{}", said(&output));
    assert!(said(&output).contains("worker"), "{}", said(&output));
}

/// A word that names no question is said before any worker starts: with no worker anywhere, the
/// sentence is still the question's.
#[test]
fn a_word_that_names_no_question_is_said_without_a_worker() {
    let path = fixture("no-question");
    let nowhere = std::env::temp_dir().join(format!(
        "pdf-retrieve-confined-no-worker-for-a-word-{}",
        std::process::id()
    ));
    let output = asked("pages", &path, &[], Some(&nowhere));
    let _ = std::fs::remove_file(&path);
    assert!(!output.status.success());
    assert_eq!(output.stdout, b"");
    assert!(
        said(&output).contains("no such question"),
        "{}",
        said(&output)
    );
}

/// A document that opens only with a password is asked its question with one from a file, on both
/// routes, and without one the exit status is 8. The password is in nothing the program says.
#[test]
fn a_document_with_a_password_is_read_with_one() {
    const SECRET: &str = "Zwetschkenknoedel mit Broesel";
    let dir = std::env::temp_dir().join(format!("quorra-retrieve-locked-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a directory");
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../doc")
        .join("PDF20_AN001-BPC.pdf");
    let document = pdf_syntax::Document::open(std::fs::read(fixture).expect("a document"))
        .expect("a document");
    let copy = pdf_syntax::write::standing_copy(
        &document,
        &pdf_syntax::Dictionary::new(),
        pdf_syntax::serialize::Options::new(pdf_syntax::serialize::Form::Table),
        pdf_syntax::write::CopyEncryption::Revision6(pdf_syntax::Protection {
            user_password: SECRET,
            ..pdf_syntax::Protection::owner_only("")
        }),
        &mut pdf_syntax::SystemEntropy,
    )
    .expect("a copy");
    let locked = dir.join("locked.pdf");
    std::fs::write(&locked, copy.bytes).expect("written");
    let (right, wrong) = (dir.join("right"), dir.join("wrong"));
    std::fs::write(&right, format!("{SECRET}\r\n")).expect("written");
    std::fs::write(&wrong, "wrong").expect("written");
    let by = |file: &Path| format!("--password-file={}", file.display());
    for route in [None, Some("--in-process")] {
        for (password, status) in [(None, 8), (Some(by(&wrong)), 8), (Some(by(&right)), 0)] {
            let mut rest: Vec<&str> = password.as_deref().into_iter().collect();
            rest.extend(route);
            let ran = asked("document", &locked, &rest, None);
            let said = format!(
                "{}{}",
                String::from_utf8_lossy(&ran.stdout),
                String::from_utf8_lossy(&ran.stderr)
            );
            assert_eq!(ran.status.code(), Some(status), "{said}");
            assert!(!said.contains(SECRET), "{said}");
        }
    }
    std::fs::remove_dir_all(&dir).expect("removed");
}
