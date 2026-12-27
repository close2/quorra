//! A document whose name is as long as a directory takes is saved, copied and converted beside
//! itself like any other (3206-W08, ADR 10550).
#![forbid(unsafe_code)]
#![expect(
    clippy::expect_used,
    reason = "test code: a scratch directory that cannot be made is a test fault to say loudly"
)]

use std::path::{Path, PathBuf};

use viewer_host::archiving::{Converted, chosen, write_beside};

/// The most bytes one name may hold on the file systems this program writes to.
const MOST: usize = 255;

/// An empty directory of this test's own holding a document whose name is `name`.
fn a_document(test: &str, name: &str) -> PathBuf {
    let directory =
        std::env::temp_dir().join(format!("quorra-long-names-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("a scratch directory");
    let document = directory.join(name);
    std::fs::write(&document, b"%PDF-1.7 original").expect("the document");
    document
}

/// The names in `document`'s directory but its own, in order.
fn beside(document: &Path) -> Vec<String> {
    let directory = document.parent().expect("a directory");
    let mut names: Vec<String> = std::fs::read_dir(directory)
        .expect("the directory reads")
        .map(|entry| entry.expect("an entry").file_name())
        .filter(|name| Some(name.as_os_str()) != document.file_name())
        .map(|name| name.into_string().expect("UTF-8"))
        .collect();
    names.sort();
    names
}

#[test]
fn a_document_named_to_the_limit_is_saved_twice_and_copied() {
    for letter in ["a", "é", "€", "𝔸"] {
        let stem = letter.repeat((MOST - ".pdf".len()) / letter.len());
        let document = a_document("saved", &format!("{stem}.pdf"));
        for bytes in [b"%PDF-1.7 one", b"%PDF-1.7 two"] {
            let said = viewer_host::saving::saved(&document, bytes).expect("an update is written");
            assert!(said.contains(letter), "{said}");
        }
        viewer_host::saving::fresh_copy(&document, b"%PDF-1.7 copy").expect("a copy is written");
        let names = beside(&document);
        assert_eq!(names.len(), 3, "{names:?}");
        for ending in [".edited (2).pdf", ".edited.pdf", ".fresh-copy.pdf"] {
            let name = names
                .iter()
                .find(|name| name.ends_with(ending))
                .unwrap_or_else(|| panic!("no {ending} in {names:?}"));
            assert!(name.len() <= MOST, "{}", name.len());
            assert!(name.starts_with(letter), "{name}");
        }
        assert_eq!(
            std::fs::read(&document).expect("the document"),
            b"%PDF-1.7 original"
        );
        let _ = std::fs::remove_dir_all(document.parent().expect("a directory"));
    }
}

/// Two documents alike but for the end of their long names would be converted to one name; the
/// second conversion takes the next one, and the first file keeps its bytes.
#[test]
fn a_conversion_fits_and_writes_over_nothing() {
    let stem = "a".repeat(MOST - ".pdf".len() - 1);
    let first = a_document("converted", &format!("{stem}1.pdf"));
    let second = first.with_file_name(format!("{stem}2.pdf"));
    std::fs::write(&second, b"%PDF-1.7 another").expect("the second document");
    for (document, bytes) in [(&first, b"one"), (&second, b"two")] {
        let converted = Converted {
            document: viewer_core::DocumentId(0),
            asked: chosen("2b:at-least-a-scan").expect("a target and a profile"),
            written: Some(bytes.to_vec()),
            lines: Vec::new(),
            json: None,
        };
        let said = write_beside(document, &converted);
        assert!(said.contains("wrote 3 bytes to "), "{said}");
    }
    let made: Vec<Vec<u8>> = beside(&first)
        .into_iter()
        .filter(|name| name.contains(".pdfa-2b"))
        .map(|name| std::fs::read(first.with_file_name(name)).expect("a conversion"))
        .collect();
    assert_eq!(made.len(), 2);
    assert!(made.contains(&b"one".to_vec()) && made.contains(&b"two".to_vec()));
    let _ = std::fs::remove_dir_all(first.parent().expect("a directory"));
}
