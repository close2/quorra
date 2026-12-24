//! ISO 32000-2 §7.3.3's two kinds of number, where a document-level feature asks for an integer.
//!
//! A real of integral value is the integer it spells (ADR 9716), so a file read once with its
//! integers written as integers and once with the same integers written as reals is one document:
//! the first reading is the expectation of the second.

use pdf_model::collection::Collection;
use pdf_model::outline::Outline;
use pdf_model::page::Pages;
use pdf_model::requirements::{Extensions, Requirement};
use pdf_model::viewer_preferences::ViewerPreferences;
use pdf_syntax::Document;

/// Everything the test compares, as one file states it.
type Read = (
    Outline,
    ViewerPreferences,
    Option<Collection>,
    Vec<Requirement>,
    Extensions,
);

/// A document whose outline, viewer preferences, collection, requirements and extensions each
/// state integers, every one of them followed by `suffix`.
#[expect(
    clippy::expect_used,
    reason = "test code: a fixture that does not open is a failure"
)]
fn read(suffix: &str) -> Read {
    let file = "%PDF-2.0\n\
        1 0 obj\n<< /Type /Catalog /Pages 2 0 R /Outlines 4 0 R \
          /ViewerPreferences << /NumCopies 3@ /PrintPageRange [1@ 1@] >> \
          /Extensions << /ADBE << /BaseVersion /1.7 /ExtensionLevel 3@ >> >> \
          /Requirements [<< /Type /Requirement /S /EnableJavaScripts /Penalty 40@ >>] \
          /Collection << /Type /Collection /Schema << /Size << /Subtype /Size /N (Size) /O 2@ >> \
          >> >> >>\nendobj\n\
        2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
        3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 9 9] >>\nendobj\n\
        4 0 obj\n<< /First 5 0 R /Last 5 0 R /Count 2@ >>\nendobj\n\
        5 0 obj\n<< /Title (a) /Parent 4 0 R /First 6 0 R /Last 6 0 R /Count 1@ /F 3@ >>\nendobj\n\
        6 0 obj\n<< /Title (b) /Parent 5 0 R >>\nendobj\n\
        trailer\n<< /Root 1 0 R /Size 7 >>\n%%EOF\n"
        .replace('@', suffix);
    let document = Document::open(file.into_bytes()).expect("the fixture opens");
    let pages = Pages::new(&document);
    (
        Outline::read(&document, &pages),
        ViewerPreferences::read(&document),
        Collection::read(&document),
        pdf_model::requirements::read(&document),
        Extensions::read(&document),
    )
}

/// Each value is the one the file states: an item open and bold italic (Table 151's `/Count` and
/// `/F`, Table 152's bits), three copies of page 1 (Table 147), a column's order (Table 155), a
/// penalty (Table 273) and an extension level (Table 49).
#[test]
fn the_document_s_own_features_read_an_integer_written_as_a_real() {
    let integers = read("");
    let (outline, preferences, collection, requirements, extensions) = &integers;
    assert_eq!(outline.stated_count, Some(2));
    let item = outline.items.first().expect("one item");
    assert!(item.open && item.bold && item.italic);
    assert_eq!(preferences.num_copies, Some(3));
    assert_eq!(preferences.print_page_range, [(1, 1)]);
    assert!(collection.is_some() && requirements.len() == 1 && !extensions.is_empty());

    let reals = read(".0");
    assert_eq!(reals.0, integers.0, "the outline");
    assert_eq!(reals.1, integers.1, "the viewer preferences");
    assert_eq!(reals.2, integers.2, "the collection");
    assert_eq!(reals.3, integers.3, "the requirements");
    assert_eq!(reals.4, integers.4, "the extensions");
}
