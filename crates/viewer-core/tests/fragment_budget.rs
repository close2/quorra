//! Annex O's fragment held to a budget and to the page: review 2501's I07 and I08.
//!
//! A fragment reaches the core from a command line, a C caller or a program that starts the
//! viewer on a URL, none of which is the person typing it, so what it costs is bounded and what
//! it cannot mean is said (ADR 9052).

use std::fmt::Write as _;

use viewer_core::{Answer, Command, DocumentId, Event, Query, Viewer};

const DOCUMENT: DocumentId = DocumentId(1);

/// One blank 300 × 400 page.
fn one_page() -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 400] /Resources << >> >>",
    ];
    let mut bytes = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(bytes.len());
        bytes.extend_from_slice(
            format!("{} 0 obj\n{object}\nendobj\n", index.saturating_add(1)).as_bytes(),
        );
    }
    let xref = bytes.len();
    let size = objects.len().saturating_add(1);
    bytes.extend_from_slice(format!("xref\n0 {size}\n0000000000 65535 f \n").as_bytes());
    for offset in offsets {
        bytes.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    bytes.extend_from_slice(
        format!("trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    bytes
}

fn opened(fragment: &str) -> (Viewer, Vec<String>) {
    let mut viewer = Viewer::new(800, 1000, 1.0);
    let events: Vec<Event> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: one_page().into(),
            password: None,
            fragment: Some(fragment.to_owned()),
        })
        .collect();
    let notes = events
        .iter()
        .filter_map(|event| match event {
            Event::Reported {
                page: None, notes, ..
            } => Some(notes.clone()),
            _ => None,
        })
        .flatten()
        .collect();
    (viewer, notes)
}

/// Ten thousand `highlight`s keep 256, and ten thousand search words search for 256; each cut
/// is said once (review 2501-I07).
#[test]
fn a_fragments_parameters_are_honoured_to_a_budget_and_the_rest_said() {
    let mut fragment = String::new();
    for _ in 0..10_000 {
        fragment.push_str("highlight=10,20,30,40&");
    }
    fragment.push_str("search=");
    for at in 0..10_000 {
        let _ = write!(fragment, "w{at} ");
    }
    let (viewer, notes) = opened(&fragment);
    let Answer::Highlighted(quads) = viewer.query(Query::Highlight) else {
        panic!("an open document answers its highlights");
    };
    assert_eq!(quads.len(), 256);
    let said: Vec<&String> = notes
        .iter()
        .filter(|note| note.contains("first 256"))
        .collect();
    assert_eq!(
        said.len(),
        2,
        "one note for the highlights, one for the words: {notes:?}"
    );
    assert!(
        said.iter()
            .any(|note| note.contains("`highlight` 10000 times")),
        "{said:?}"
    );
    assert!(
        said.iter().any(|note| note.contains("10000 words")),
        "{said:?}"
    );
}

/// A negative zoom is said, as an out-of-range positive one is, and a view rectangle far off the
/// page leaves the view finite (review 2501-I08).
#[test]
fn a_negative_zoom_is_said_and_a_huge_rectangle_stays_finite() {
    let (_, notes) = opened("zoom=-300,10,10");
    assert!(
        notes.iter().any(|note| note.contains("-300%")),
        "a negative zoom is said: {notes:?}"
    );
    for fragment in ["viewrect=0,0,3.4e38,1", "zoom=100,3.4e38,3.4e38"] {
        let (viewer, _) = opened(fragment);
        let Answer::View(view) = viewer.query(Query::View) else {
            panic!("an open document answers its view");
        };
        assert!(
            view.scroll.0.is_finite() && view.scroll.1.is_finite(),
            "{fragment}: {view:?}"
        );
    }
}
