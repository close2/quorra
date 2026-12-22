//! One save's new objects are numbered by one count (ISO 32000-2 §7.5.6's update adds objects, and
//! §7.3.10 makes an object's number its identity), whichever of a save's writers makes them.
//!
//! A person's attachments and annotations are given their numbers when they are made, and a save
//! numbers more: the `/EmbeddedFiles` tree, appearance streams, the pages an import appended and
//! the copies of their fields. Each kind of change is one [`Change`] here — the edit, and what the
//! saved file states if it reached it — and every ordered pair of them is saved together and read
//! back, so that two writers sharing a number lose a change of one of them and fail their pair.

#![expect(
    clippy::expect_used,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly rather than \
              pass by doing nothing"
)]

use std::fmt::Write as _;
use std::process::Command;

use pdf_model::forms_data::FormsData;
use pdf_model::view::{Detached, Entered, Filing, FilingHome, Markup, ViewState};
use pdf_syntax::{Document, Object, ObjectId};

const CATALOG: ObjectId = ObjectId::new(1, 0);
const PAGE: ObjectId = ObjectId::new(3, 0);
const NOTE: ObjectId = ObjectId::new(8, 0);
const SQUARE: ObjectId = ObjectId::new(9, 0);
const CIRCLE: ObjectId = ObjectId::new(10, 0);

/// A file built from its objects, numbered from 1, with `/Root 1 0 R`, under `header`.
fn file(header: &str, objects: &[&str]) -> Document {
    let mut out = format!("{header}\n");
    let mut offsets = Vec::new();
    for (body, number) in objects.iter().zip(1_u32..) {
        offsets.push(out.len());
        let _ = write!(out, "{number} 0 obj\n{body}\nendobj\n");
    }
    let xref_at = out.len();
    let size = objects.len().saturating_add(1);
    let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    Document::open(out.into_bytes()).expect("a valid file")
}

/// One page with three text fields, a free text note, two shapes and a template page beside it.
/// The `/EmbeddedFiles` tree holds two files and is a direct dictionary, so a rewritten tree needs a
/// number of its own.
fn document() -> Document {
    file(
        "%PDF-1.7",
        &[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R 6 0 R 7 0 R] \
             /DA (/Helv 12 Tf 0 g) /DR << /Font << /Helv 4 0 R >> >> >> \
             /Names << /EmbeddedFiles << /Names [(kept.txt) 11 0 R (old.txt) 12 0 R] >> \
             /Templates << /Names [(stamp) 15 0 R] >> >> >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources << >> \
             /Annots [5 0 R 6 0 R 7 0 R 8 0 R 9 0 R 10 0 R] >>",
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
            "<< /Type /Annot /Subtype /Widget /FT /Tx /T (typed) /F 4 /Rect [10 10 90 30] >>",
            "<< /Type /Annot /Subtype /Widget /FT /Tx /T (imported) /F 4 /Rect [10 40 90 60] >>",
            "<< /Type /Annot /Subtype /Widget /FT /Tx /T (reset) /V (changed) /DV (default) /F 4 \
             /Rect [10 70 90 90] >>",
            "<< /Type /Annot /Subtype /FreeText /Rect [110 10 190 40] /DA (/Helv 12 Tf 0 g) \
             /Contents (as it was) >>",
            "<< /Type /Annot /Subtype /Square /Rect [110 60 130 80] >>",
            "<< /Type /Annot /Subtype /Circle /Rect [150 60 170 80] >>",
            "<< /Type /Filespec /F (kept.txt) /UF (kept.txt) /EF << /F 13 0 R >> >>",
            "<< /Type /Filespec /F (old.txt) /UF (old.txt) /EF << /F 14 0 R >> >>",
            "<< /Type /EmbeddedFile /Length 4 >>\nstream\nkept\nendstream",
            "<< /Type /EmbeddedFile /Length 3 >>\nstream\nold\nendstream",
            "<< /Type /Template /MediaBox [0 0 100 100] /Resources << >> /Annots [16 0 R] >>",
            "<< /Type /Annot /Subtype /Square /Rect [10 10 30 30] >>",
        ],
    )
}

/// An import of an FDF file whose `/FDF` dictionary holds `entries`, object 2 a form `XObject`.
fn import(view: &mut ViewState, document: &Document, entries: &str) {
    let fdf = file(
        "%FDF-1.4",
        &[
            &format!("<< /FDF << {entries} >> >>"),
            "<< /Type /XObject /Subtype /Form /BBox [0 0 80 20] /Length 14 >>\nstream\n0 0 9 9 re \
             f % i\nendstream",
        ],
    );
    let data = FormsData::read(&fdf).expect("an FDF file");
    view.import(document, &data);
}

/// One kind of change a save writes.
struct Change {
    name: &'static str,
    make: fn(&mut ViewState, &Document),
    /// Whether the saved file states it.
    written: fn(&Document) -> bool,
}

fn attach(view: &mut ViewState, document: &Document, name: &str, home: FilingHome) {
    view.attach(
        document,
        Filing {
            bytes: name.as_bytes().to_vec().into(),
            name: name.to_owned(),
            description: None,
            media_type: None,
            home,
        },
    )
    .expect("a free name");
}

/// The embedded files the document lists, each with its decoded bytes.
fn listed(document: &Document) -> Vec<(String, Vec<u8>)> {
    pdf_model::attachment::attachments(document)
        .into_iter()
        .map(|file| {
            let bytes = document
                .decoded_stream_data(&file.stream)
                .map_or_else(Vec::new, |bytes| bytes.to_vec());
            (file.name, bytes)
        })
        .collect()
}

fn lists(document: &Document, name: &str, bytes: &[u8]) -> bool {
    listed(document)
        .iter()
        .any(|(at, held)| at == name && held == bytes)
}

/// Every annotation of page one, resolved, by its `/Subtype`.
fn on_page(document: &Document, subtype: &str) -> Vec<pdf_syntax::Dictionary> {
    let page = document.get(PAGE);
    let annots = document.get_key(page.as_dict().expect("the page"), "Annots");
    annots
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|entry| document.resolve(entry).as_dict().cloned())
        .filter(|annotation| {
            document
                .get_key(annotation, "Subtype")
                .as_name()
                .is_some_and(|name| name.as_bytes() == subtype.as_bytes())
        })
        .collect()
}

/// Whether the annotation's normal appearance is a stream whose content holds `shown`, which may
/// be empty.
fn draws(document: &Document, annotation: &pdf_syntax::Dictionary, shown: &[u8]) -> bool {
    let appearances = document.get_key(annotation, "AP");
    let Some(appearances) = appearances.as_dict() else {
        return false;
    };
    let normal = document.get_key(appearances, "N");
    let Some(stream) = normal.as_stream() else {
        return false;
    };
    document.decoded_stream_data(stream).is_some_and(|content| {
        shown.is_empty() || content.windows(shown.len()).any(|window| window == shown)
    })
}

/// Whether the field whose widget is object `number` states `value` and draws `shown`.
fn field_holds(document: &Document, number: u32, value: &[u8], shown: &[u8]) -> bool {
    let widget = document.get(ObjectId::new(number, 0));
    let Some(widget) = widget.as_dict() else {
        return false;
    };
    matches!(document.get_key(widget, "V"), Object::String(held) if &held[..] == value)
        && draws(document, widget, shown)
}

const CHANGES: [Change; 12] = [
    Change {
        name: "a file attached to the document",
        make: |view, document| attach(view, document, "new.txt", FilingHome::Document),
        written: |saved| lists(saved, "new.txt", b"new.txt"),
    },
    Change {
        name: "a file attached to a page",
        make: |view, document| {
            let home = FilingHome::Page {
                page: PAGE,
                rect: [200.0, 200.0, 220.0, 220.0],
            };
            attach(view, document, "page.txt", home);
        },
        written: |saved| {
            on_page(saved, "FileAttachment").iter().any(|annotation| {
                let specification = saved.get_key(annotation, "FS");
                specification
                    .as_dict()
                    .map(|dict| saved.get_key(dict, "EF"))
                    .and_then(|files| files.as_dict().map(|files| saved.get_key(files, "F")))
                    .and_then(|stream| saved.decoded_stream_data(stream.as_stream()?))
                    .is_some_and(|bytes| &bytes[..] == b"page.txt")
            })
        },
    },
    Change {
        name: "a file taken out",
        make: |view, document| assert_eq!(view.detach(document, "old.txt"), Detached::Unfiled),
        written: |saved| {
            lists(saved, "kept.txt", b"kept")
                && !listed(saved).iter().any(|(at, _)| at == "old.txt")
        },
    },
    Change {
        name: "a highlight",
        make: |view, document| {
            let quad = [200.0, 120.0, 260.0, 120.0, 200.0, 100.0, 260.0, 100.0];
            view.add_markup(document, PAGE, Markup::Highlight, [1.0, 1.0, 0.0], &[quad])
                .expect("a highlight");
        },
        written: |saved| {
            on_page(saved, "Highlight")
                .iter()
                .any(|annotation| draws(saved, annotation, b""))
        },
    },
    Change {
        name: "a note with its window",
        make: |view, document| {
            view.add_note(document, PAGE, [240.0, 240.0], "a note")
                .expect("a note");
        },
        written: |saved| {
            on_page(saved, "Text").iter().any(|note| {
                let popup = saved.get_key(note, "Popup");
                draws(saved, note, b"")
                    && popup.as_dict().is_some_and(|popup| {
                        saved
                            .get_key(popup, "Subtype")
                            .as_name()
                            .is_some_and(|name| name.as_bytes() == b"Popup")
                    })
            })
        },
    },
    Change {
        name: "a free text note retyped",
        make: |view, document| assert!(view.set_free_text(document, NOTE, "retyped")),
        written: |saved| {
            let note = saved.get(NOTE);
            note.as_dict().is_some_and(|note| {
                matches!(saved.get_key(note, "Contents"), Object::String(held) if &held[..] == b"retyped")
                    && draws(saved, note, b"Tj")
            })
        },
    },
    Change {
        name: "a value typed",
        make: |view, document| {
            assert_eq!(
                view.set_field(document, "typed", &Entered::Text("person".to_owned())),
                1
            );
        },
        written: |saved| field_holds(saved, 5, b"person", b"(person)"),
    },
    Change {
        name: "a value imported with its appearance",
        make: |view, document| {
            import(
                view,
                document,
                "/Fields [<< /T (imported) /V (server) /AP << /N 2 0 R >> >>]",
            );
        },
        written: |saved| field_holds(saved, 6, b"server", b"0 0 9 9 re"),
    },
    Change {
        name: "a value reset",
        make: |view, document| {
            let action = pdf_model::action::ResetForm {
                fields: Some(vec![pdf_model::action::ResetTarget::Name(
                    "reset".to_owned(),
                )]),
                exclude: false,
            };
            view.perform(document, &pdf_model::action::Action::ResetForm(action));
        },
        written: |saved| field_holds(saved, 7, b"default", b"(default)"),
    },
    Change {
        name: "a template page appended",
        make: |view, document| {
            import(
                view,
                document,
                "/Pages [<< /Templates [<< /TRef << /Name (stamp) >> >>] >>]",
            );
            assert_eq!(view.appended_pages().len(), 1);
        },
        written: |saved| {
            let pages = pdf_model::Pages::new(saved);
            pages.len() == 2
                && pages.get(1).is_some_and(|page| {
                    let annots = saved.get_key(&page.dict, "Annots");
                    let square = annots.as_array().and_then(|annots| annots.first());
                    square.is_some_and(|square| {
                        saved.resolve(square).as_dict().is_some_and(|square| {
                            square.get("P").and_then(Object::as_reference) == page.id
                                && page.id.is_some()
                        })
                    })
                })
        },
    },
    Change {
        name: "a shape moved",
        make: |view, document| {
            view.move_annotation(document, SQUARE, [5.0, 0.0])
                .expect("a free shape");
        },
        written: |saved| {
            on_page(saved, "Square").iter().any(|square| {
                saved
                    .get_key(square, "Rect")
                    .as_array()
                    .is_some_and(|rect| {
                        rect.first()
                            .and_then(Object::as_number)
                            .is_some_and(|left| (left - 115.0).abs() < 0.01)
                    })
            })
        },
    },
    Change {
        name: "a shape deleted",
        make: |view, document| {
            view.remove_annotation(document, CIRCLE)
                .expect("a free shape");
        },
        written: |saved| on_page(saved, "Circle").is_empty() && saved.get(CIRCLE).is_null(),
    },
];

/// `changes` made in order and saved, as bytes.
fn saved(document: &Document, changes: &[&Change]) -> Vec<u8> {
    let mut view = ViewState::of(document);
    for change in changes {
        (change.make)(&mut view, document);
    }
    let written = view.save(document).expect("an update");
    assert_eq!(written.unwritten_pages, 0);
    written.bytes
}

/// Every set of changes the tests save: each ordered pair, and all of them at once both ways.
fn sets() -> Vec<Vec<&'static Change>> {
    static HELD: [Change; 12] = CHANGES;
    let mut sets = Vec::new();
    for (at, first) in HELD.iter().enumerate() {
        for (other, second) in HELD.iter().enumerate() {
            if at != other {
                sets.push(vec![first, second]);
            }
        }
    }
    sets.push(HELD.iter().collect());
    sets.push(HELD.iter().rev().collect());
    sets
}

/// Every change of every pair is in the file one save writes.
#[test]
fn no_pair_of_changes_shares_an_object_number() {
    let document = document();
    let mut lost = Vec::new();
    for changes in sets() {
        let reopened = Document::open(saved(&document, &changes)).expect("the saved file opens");
        assert!(!reopened.was_recovered());
        assert!(reopened.get(CATALOG).as_dict().is_some());
        for change in &changes {
            if !(change.written)(&reopened) {
                let made: Vec<&str> = changes.iter().map(|change| change.name).collect();
                lost.push(format!("{:?} of {made:?}", change.name));
            }
        }
    }
    assert!(lost.is_empty(), "{} lost:\n{}", lost.len(), lost.join("\n"));
}

/// The same files read by qpdf, as evidence about this reader's own reading: each checks clean, and
/// each file attached is listed.
#[test]
// not a gate: qpdf is evidence about our reading, and the test above asserts the same of every set.
#[ignore = "needs qpdf on the path"]
fn qpdf_reads_every_pair_as_it_was_saved() {
    let document = document();
    let held = std::env::temp_dir();
    let path = held.join(format!("quorra-pairs-{}.pdf", std::process::id()));
    for changes in sets() {
        let made: Vec<&str> = changes.iter().map(|change| change.name).collect();
        std::fs::write(&path, saved(&document, &changes)).expect("the file written");
        let checked = Command::new("qpdf")
            .arg("--check")
            .arg(&path)
            .output()
            .expect("qpdf runs");
        assert!(
            checked.status.success(),
            "{made:?}: {}{}",
            String::from_utf8_lossy(&checked.stdout),
            String::from_utf8_lossy(&checked.stderr)
        );
        let listing = Command::new("qpdf")
            .arg("--list-attachments")
            .arg(&path)
            .output()
            .expect("qpdf runs");
        let listing = String::from_utf8_lossy(&listing.stdout).into_owned();
        let has = |name: &str| listing.contains(name);
        assert!(has("kept.txt"), "{made:?}: {listing}");
        assert_eq!(
            has("new.txt"),
            made.contains(&"a file attached to the document"),
            "{made:?}: {listing}"
        );
        assert_eq!(
            has("old.txt"),
            !made.contains(&"a file taken out"),
            "{made:?}: {listing}"
        );
    }
}
