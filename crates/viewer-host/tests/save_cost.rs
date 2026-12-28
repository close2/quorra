//! What one save of a filled field holds in memory, over a document far larger than the edit
//! (review 3303's P11, ADR 10158).
//!
//! ISO 32000-2 §7.5.6 appends what changed, so the cost of a save is the section's and not the
//! file's: a window that reads the document where its offsets point must not read it whole to save
//! one field of it. A save that carried the file held 201 647 611 bytes at once here, three times
//! the document. The document is made here, on disk, and the bound is a count of bytes held at
//! once, which no other work of the machine moves. Alone in a child, under review 2498's harness.

#![expect(
    clippy::expect_used,
    reason = "test code: a fixture that cannot be made must fail loudly"
)]

#[path = "../../../tools/conformance/test-support/counting_allocator.rs"]
mod counting_allocator;
#[path = "../../../tools/conformance/test-support/hostile_shapes.rs"]
mod hostile_shapes;

use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use pdf_model::view::{Entered, QualifiedName};
use viewer_core::{Command, DocumentId, Edit, Event, Viewer};

/// The document every command names.
const DOCUMENT: DocumentId = DocumentId(1);

/// The stream no page names, which is what makes the file large: 64 MiB.
const BALLAST: usize = 64 << 20;

/// One page with one text field, and [`BALLAST`] bytes nothing on the page reads, at `path`.
fn large_form(path: &Path) {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] /DA (/Helv 12 Tf 0 g) \
         /DR << /Font << /Helv 5 0 R >> >> >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Annots [4 0 R] >>".to_owned(),
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /Rect [10 10 190 30] /P 3 0 R \
         /DA (/Helv 12 Tf 0 g) >>"
            .to_owned(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
    ];
    let mut head = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (number, object) in (1..).zip(&objects) {
        offsets.push(head.len());
        let _ = write!(head, "{number} 0 obj\n{object}\nendobj\n");
    }
    offsets.push(head.len());
    let _ = write!(head, "6 0 obj\n<< /Length {BALLAST} >>\nstream\n");
    let ending = "\nendstream\nendobj\n";
    let xref_at = head
        .len()
        .saturating_add(BALLAST)
        .saturating_add(ending.len());
    let mut tail = format!("{ending}xref\n0 7\n0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(tail, "{offset:010} 00000 n ");
    }
    let _ = write!(
        tail,
        "trailer\n<< /Size 7 /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    let mut file = std::fs::File::create(path).expect("the fixture is made");
    file.write_all(head.as_bytes()).expect("written");
    let chunk = vec![b'x'; 1 << 20];
    for _ in 0..BALLAST >> 20 {
        file.write_all(&chunk).expect("written");
    }
    file.write_all(tail.as_bytes()).expect("written");
}

/// A directory of this test's own, empty.
fn scratch(test: &str) -> PathBuf {
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("save-cost-{test}"));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("a scratch directory");
    directory
}

#[test]
fn one_field_saved_holds_the_section_and_not_the_file() {
    let directory = scratch("field");
    let path = directory.join("large.pdf");
    large_form(&path);
    let bounds = hostile_shapes::Bounds::new(Duration::from_secs(60), 4 << 20).counted_by(
        counting_allocator::count_from_here,
        counting_allocator::peak,
    );
    let asked = path.clone();
    let outcome = hostile_shapes::in_a_child(bounds, move || {
        let mut viewer = Viewer::new(200, 100, 1.0);
        viewer
            .handle(Command::Open {
                id: DOCUMENT,
                bytes: pdf_syntax::FileBytes::on_disk(&asked).expect("opens"),
                password: None,
                fragment: None,
            })
            .for_each(drop);
        viewer
            .handle(Command::Edit(Edit::SetField {
                field: QualifiedName::root("name"),
                value: Entered::Text("Ada".to_owned()),
            }))
            .for_each(drop);
        let events: Vec<Event> = viewer.handle(Command::Save).collect();
        for event in events {
            match event {
                Event::Appended {
                    document, update, ..
                } => {
                    let file = viewer.file_of(document).expect("the document is open");
                    viewer_host::saving::appended(&asked, &file, &update).expect("written");
                }
                Event::Saved { bytes, .. } => {
                    viewer_host::saving::saved(&asked, &bytes).expect("written");
                }
                _ => {}
            }
        }
        let saved = asked.with_extension("edited.pdf");
        let written = pdf_syntax::FileBytes::on_disk(&saved).expect("a file was written");
        assert!(
            written.len() > BALLAST,
            "it is the document with the update after it"
        );
        let read = pdf_syntax::Document::open(written).expect("it reads");
        assert!(
            !read.was_recovered(),
            "through its own cross-reference section"
        );
    });
    println!(
        "one field saved: peak {:?} bytes, {:?}",
        outcome.peak, outcome.processor
    );
    let checked = outcome.within_bounds();
    let _ = std::fs::remove_dir_all(&directory);
    checked.expect("the save holds what it appends");
}
