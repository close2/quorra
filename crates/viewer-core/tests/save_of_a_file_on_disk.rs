//! A save of a document on disk is handed over as what the update appends (ISO 32000-2 §7.5.6; ADR
//! 10158), and after a copy of the file it is, to the last byte, the file a save of the same
//! document held in memory hands over whole: for a field, an annotation, a signature's store, a
//! second save after the first, and a save with nothing to write.

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly"
)]

use std::fmt::Write as _;
use std::path::PathBuf;

use pdf_model::view::{Entered, QualifiedName};
use pdf_syntax::FileBytes;
use viewer_core::{Command, DocumentId, Edit, Event, SaveNumber, Viewer};

const DOCUMENT: DocumentId = DocumentId(1);
/// A signed document whose signer names two lists (`fetched_crl_signer`'s).
const SIGNED: &[u8] = include_bytes!("fixtures/fetched_crl_signer/signed.pdf");
const ROOT: &[u8] = include_bytes!("fixtures/fetched_crl_signer/root.der");
const ROOT_CRL: &[u8] = include_bytes!("fixtures/fetched_crl_signer/root.crl");

/// Within the fixture's certificates, as `fetched_crl_signer.rs` has it.
const AT: i64 = 1_790_812_800;

/// One page with one text field.
fn form() -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] /DA (/Helv 12 Tf 0 g) \
         /DR << /Font << /Helv 5 0 R >> >> >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /Rect [10 10 190 30] /P 3 0 R \
         /DA (/Helv 12 Tf 0 g) >>",
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    ];
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (number, object) in (1..).zip(objects) {
        offsets.push(out.len());
        let _ = write!(out, "{number} 0 obj\n{object}\nendobj\n");
    }
    let xref_at = out.len();
    out.push_str("xref\n0 6\n0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

fn viewer_of(bytes: FileBytes) -> Viewer {
    let mut viewer = Viewer::new(400, 400, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes,
            password: None,
            fragment: None,
        })
        .for_each(drop);
    viewer
}

/// The field filled with `text`.
fn typed(text: &str) -> Command {
    Command::Edit(Edit::SetField {
        field: QualifiedName::root("name"),
        value: Entered::Text(text.to_owned()),
    })
}

/// The host's word about the last save, whose number [`saves_agree`] puts in.
fn on_disk_now() -> Command {
    Command::Written {
        document: DOCUMENT,
        save: SaveNumber::new(0),
    }
}

/// `command`, about the save `last` where it is the host's word about one.
fn about(command: Command, last: Option<SaveNumber>) -> Command {
    match command {
        Command::Written { document, .. } => Command::Written {
            document,
            save: last.expect("a save was made before the word about it"),
        },
        other => other,
    }
}

/// Runs `commands` over `source` held in memory and over it on disk, and holds every save among
/// them to the same file and every save's word to the host to the same notes.
fn saves_agree(name: &str, source: &[u8], commands: impl Fn() -> Vec<Command>) {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("on-disk-{name}.pdf"));
    std::fs::write(&path, source).expect("the fixture is written");
    let mut held = viewer_of(source.to_vec().into());
    let mut on_disk = viewer_of(FileBytes::on_disk(&path).expect("opens"));
    let mut saves = Vec::new();
    let mut last = (None, None);
    for (of_held, of_disk) in commands().into_iter().zip(commands()) {
        let whole: Vec<Event> = held.handle(about(of_held, last.0)).collect();
        let parts: Vec<Event> = on_disk.handle(about(of_disk, last.1)).collect();
        last.0 = whole.iter().find_map(Event::save).or(last.0);
        last.1 = parts.iter().find_map(Event::save).or(last.1);
        let notes = |events: &[Event]| -> Vec<Vec<String>> {
            events
                .iter()
                .filter_map(|event| match event {
                    Event::Reported { notes, .. } => Some(notes.clone()),
                    _ => None,
                })
                .collect()
        };
        assert_eq!(notes(&whole), notes(&parts), "{name}");
        let whole = whole.into_iter().find_map(|event| match event {
            Event::Saved { bytes, .. } => Some(bytes),
            Event::Appended { .. } => panic!("{name}: a document in memory has no file to copy"),
            _ => None,
        });
        let parts = parts.into_iter().find_map(|event| match event {
            Event::Appended {
                document, update, ..
            } => {
                let file = on_disk.file_of(document).expect("the document is open");
                let mut copied = Vec::new();
                update.prefix.copy(&file, &mut copied).expect("copied");
                assert_eq!(copied, source, "{name}: the file under the update");
                copied.extend_from_slice(&update.section);
                Some(copied)
            }
            Event::Saved { .. } => panic!("{name}: a document on disk is not carried back"),
            _ => None,
        });
        assert_eq!(whole.is_some(), parts.is_some(), "{name}");
        if let (Some(whole), Some(parts)) = (whole, parts) {
            assert!(
                whole == parts,
                "{name}: the save after {} others differs",
                saves.len()
            );
            saves.push(whole.len());
        }
    }
    assert!(!saves.is_empty(), "{name}: nothing was saved");
    std::fs::remove_file(path).expect("this test's own file");
}

#[test]
fn a_field_an_annotation_and_a_second_save_are_the_file_written_whole() {
    saves_agree("a-field", &form(), || {
        vec![
            typed("Ada"),
            Command::Save,
            on_disk_now(),
            typed("Grace"),
            Command::Save,
        ]
    });
    saves_agree("an-annotation", &form(), || {
        vec![
            Command::Edit(Edit::FreeText {
                from: (100.0, 100.0),
                to: (300.0, 160.0),
                colour: [1.0, 0.0, 0.0],
            }),
            Command::Save,
        ]
    });
    saves_agree("nothing", &form(), || vec![Command::Save]);
}

/// §12.8.4.3's store is a second update over the first one's file, and both are appended to the
/// signed document, whose bytes are the ones the signature covers.
#[test]
fn a_signed_documents_store_is_appended_to_the_file_on_disk() {
    saves_agree("a-signature", SIGNED, || {
        vec![
            // A list is read only where a certificate on a path to an anchor names its location.
            Command::Trust(viewer_core::TrustPolicy {
                anchors: pdf_signature::trust::Supply::of(
                    vec![("root.der".to_owned(), ROOT.to_vec())],
                    "the fixture's root".to_owned(),
                    pdf_signature::x509::Instant::from_unix_seconds(AT),
                ),
                acceptance: pdf_signature::verdict::Acceptance::RevocationMustBeGood,
                lists: pdf_signature::trusted_list::Lists::none(),
                suites: pdf_signature::verdict::SuiteConstraint::default(),
            }),
            Command::RevocationMaterial {
                document: DOCUMENT,
                url: "http://crl.example.test/root.crl".to_owned(),
                material: ROOT_CRL.to_vec(),
            },
            Command::SaveRevocation,
            on_disk_now(),
            Command::Save,
        ]
    });
}
