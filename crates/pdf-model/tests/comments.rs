//! The three verbs `doc/todo/33` §4 builds first — place a note, reply, set a state — each
//! placed, saved by ISO 32000-2 §7.5.6's incremental update, and read back from the file that
//! update wrote (ADR 8069).
//!
//! Every expected value is a clause's: §12.5.6.4 for the note, Table 172's `/Popup`, `/IRT` and
//! `/RT`, Table 186's `/Parent`, and §12.5.6.3 with Tables 174 and 175 for the state.

#![expect(
    clippy::expect_used,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly rather than \
              pass by doing nothing"
)]

use pdf_model::popup::popups;
use pdf_model::view::{CommentState, ReplyRefusal, ViewState};
use pdf_syntax::object::ObjectId;
use pdf_syntax::{Document, Object};

/// The producer's note, object 4, and its window, object 5.
const NOTE: ObjectId = ObjectId {
    number: 4,
    generation: 0,
};
const WINDOW: ObjectId = ObjectId {
    number: 5,
    generation: 0,
};

/// One page holding a producer's text note with a popup of its own.
fn fixture() -> Vec<u8> {
    assembled(
        "1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n\
         2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 >> endobj\n\
         3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [4 0 R 5 0 R] >> \
         endobj\n\
         4 0 obj << /Type /Annot /Subtype /Text /Rect [100 300 120 320] /Contents (Check this) \
         /T (Producer) /Popup 5 0 R >> endobj\n\
         5 0 obj << /Type /Annot /Subtype /Popup /Rect [120 176 336 320] /Parent 4 0 R >> endobj\n",
    )
}

/// A fixture with §7.5.4's cross-reference table actually written, which §7.5.6's update is
/// defined against.
fn assembled(objects: &str) -> Vec<u8> {
    use std::fmt::Write as _;

    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in objects.split_inclusive("endobj\n") {
        if !object.contains(" 0 obj") {
            continue;
        }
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

fn page_id(document: &Document) -> ObjectId {
    pdf_model::Pages::new(document)
        .get(0)
        .expect("page one")
        .id
        .expect("a page reached through the tree is an object")
}

/// The saved document, after checking §7.5.6's first sentence: the producer's bytes are there,
/// untouched, under what was appended.
fn saved(document: &Document, view: &ViewState, original: &[u8]) -> Document {
    let out = view.save(document).expect("it can be written").bytes;
    assert!(
        out.starts_with(original),
        "§7.5.6 appends: the producer's bytes are untouched underneath"
    );
    Document::open(out).expect("what was written can be read")
}

/// An entry as the file states it, unresolved, so that a reference is seen as one.
fn raw(document: &Document, id: ObjectId, key: &str) -> Option<Object> {
    document
        .get(id)
        .as_dict()
        .and_then(|dict| dict.get(key).cloned())
}

fn text(document: &Document, id: ObjectId, key: &str) -> Option<String> {
    document.get(id).as_dict().and_then(|dict| {
        document
            .get_key(dict, key)
            .as_string()
            .map(pdf_syntax::text_string)
    })
}

fn name(document: &Document, id: ObjectId, key: &str) -> Option<Vec<u8>> {
    document.get(id).as_dict().and_then(|dict| {
        document
            .get_key(dict, key)
            .as_name()
            .map(|name| name.as_bytes().to_vec())
    })
}

fn annots(document: &Document) -> Vec<ObjectId> {
    let page = page_id(document);
    match raw(document, page, "Annots") {
        Some(Object::Array(entries)) => entries.iter().filter_map(Object::as_reference).collect(),
        _ => Vec::new(),
    }
}

/// §12.5.6.4's note, placed: one Text annotation and its §12.5.6.14 popup, the popup's Table 186
/// `/Parent` the note and the note's Table 172 `/Popup` the popup, and the window shows the text
/// before the save and after it.
#[test]
fn a_placed_note_is_written_with_its_window_and_shows_its_text_on_both_sides_of_a_save() {
    let bytes = fixture();
    let document = Document::open(bytes.clone()).expect("the fixture opens");
    let page = page_id(&document);
    let mut view = ViewState::of(&document);
    let note = view
        .add_note(&document, page, [40.0, 380.0], "Hello")
        .expect("a finite point on a page this document has");

    let pages = pdf_model::Pages::new(&document);
    let shown = popups(&document, &pages.get(0).expect("page one"), &view);
    assert!(
        shown
            .iter()
            .any(|window| window.parent == Some(note) && window.text.as_deref() == Some("Hello")),
        "the window shows the note's text before any save: {shown:?}"
    );

    let saved = saved(&document, &view, &bytes);
    let listed = annots(&saved);
    let notes: Vec<ObjectId> = listed
        .iter()
        .copied()
        .filter(|id| *id != NOTE && name(&saved, *id, "Subtype").as_deref() == Some(b"Text"))
        .collect();
    assert_eq!(notes, vec![note], "one new Text annotation on the page");
    assert_eq!(name(&saved, note, "Name").as_deref(), Some(&b"Note"[..]));
    assert_eq!(text(&saved, note, "Contents").as_deref(), Some("Hello"));
    assert!(
        raw(&saved, note, "AP").is_some(),
        "Table 166: a writer shall include an appearance dictionary for a text annotation"
    );
    let Some(Object::Reference(window)) = raw(&saved, note, "Popup") else {
        panic!("Table 172's /Popup is an indirect reference");
    };
    assert!(
        listed.contains(&window),
        "the popup is on the page's /Annots"
    );
    assert_eq!(
        name(&saved, window, "Subtype").as_deref(),
        Some(&b"Popup"[..])
    );
    assert_eq!(raw(&saved, window, "Parent"), Some(Object::Reference(note)));
    assert!(
        raw(&saved, window, "AP").is_none() && raw(&saved, window, "T").is_none(),
        "a popup is Table 166's exception to /AP, and no markup annotation to carry /T"
    );

    let reopened = ViewState::of(&saved);
    let pages = pdf_model::Pages::new(&saved);
    let shown = popups(&saved, &pages.get(0).expect("page one"), &reopened);
    assert!(
        shown
            .iter()
            .any(|window| window.parent == Some(note) && window.text.as_deref() == Some("Hello")),
        "the saved window shows the same text: {shown:?}"
    );
}

/// Table 172's reply: `/IRT` names the note, `/RT` is absent — its default `R` — and no `/Popup`
/// is written, so §12.5.6.2's threading shows the reply in the note's window.
#[test]
fn a_reply_names_what_it_answers_and_is_shown_in_its_thread() {
    let bytes = fixture();
    let document = Document::open(bytes.clone()).expect("the fixture opens");
    let mut view = ViewState::of(&document);
    let reply = view
        .add_reply(&document, NOTE, "ok")
        .expect("a text note is a markup annotation on a page");

    let saved = saved(&document, &view, &bytes);
    assert!(annots(&saved).contains(&reply));
    assert_eq!(raw(&saved, reply, "IRT"), Some(Object::Reference(NOTE)));
    assert!(raw(&saved, reply, "RT").is_none(), "R is /RT's default");
    assert!(raw(&saved, reply, "Popup").is_none());
    assert_eq!(text(&saved, reply, "Contents").as_deref(), Some("ok"));

    let reopened = ViewState::of(&saved);
    let pages = pdf_model::Pages::new(&saved);
    let shown = popups(&saved, &pages.get(0).expect("page one"), &reopened);
    let thread = shown
        .iter()
        .find(|window| window.annotation == WINDOW)
        .expect("the note's own window");
    assert!(
        thread
            .replies
            .iter()
            .any(|comment| comment.annotation == reply && comment.text.as_deref() == Some("ok")),
        "the reply is shown together with the note: {thread:?}"
    );
}

/// §12.5.6.3: a state change is a text annotation whose `/T` specifies the user, whose `/IRT`
/// refers to the original annotation and whose `/State` and `/StateModel` — text strings, by
/// Table 175's type column — are Table 174's; and a second change by the same user answers the
/// first, "in reply to the previous reply for a given user".
#[test]
fn a_state_is_set_for_its_user_and_a_second_change_answers_the_first() {
    let bytes = fixture();
    let document = Document::open(bytes.clone()).expect("the fixture opens");
    let mut view = ViewState::of(&document);
    view.set_annotation_author(Some("Ada".to_owned()));
    let accepted = view
        .set_state(&document, NOTE, CommentState::Accepted)
        .expect("an author is set");
    let rejected = view
        .set_state(&document, NOTE, CommentState::Rejected)
        .expect("an author is set");

    let saved = saved(&document, &view, &bytes);
    assert_eq!(text(&saved, accepted, "T").as_deref(), Some("Ada"));
    assert_eq!(raw(&saved, accepted, "IRT"), Some(Object::Reference(NOTE)));
    assert_eq!(
        text(&saved, accepted, "StateModel").as_deref(),
        Some("Review")
    );
    assert_eq!(text(&saved, accepted, "State").as_deref(), Some("Accepted"));
    assert_eq!(
        raw(&saved, rejected, "IRT"),
        Some(Object::Reference(accepted)),
        "the second change replies to the user's previous one"
    );
    assert_eq!(text(&saved, rejected, "State").as_deref(), Some("Rejected"));
}

/// §12.5.6.3's chain is one user's own, and Table 174 keeps two state models apart. So a second
/// user's change answers the note and not the first user's reply, and so does the first user's own
/// mark, which is not a later state of their review.
#[test]
fn another_user_s_change_and_another_model_s_answer_the_note() {
    let bytes = fixture();
    let document = Document::open(bytes.clone()).expect("the fixture opens");
    let mut view = ViewState::of(&document);
    let mut set = |author: &str, state| {
        view.set_annotation_author(Some(author.to_owned()));
        view.set_state(&document, NOTE, state)
            .expect("an author is set")
    };
    let ada_accepts = set("Ada", CommentState::Accepted);
    let ben_rejects = set("Ben", CommentState::Rejected);
    let ada_marks = set("Ada", CommentState::Marked);
    let ada_cancels = set("Ada", CommentState::Cancelled);
    let ben_marks = set("Ben", CommentState::Marked);
    let ada_unmarks = set("Ada", CommentState::Unmarked);

    let saved = saved(&document, &view, &bytes);
    let answers = [
        (ada_accepts, NOTE),
        (ben_rejects, NOTE),
        (ada_marks, NOTE),
        (ada_cancels, ada_accepts),
        (ben_marks, NOTE),
        (ada_unmarks, ada_marks),
    ];
    for (change, answered) in answers {
        assert_eq!(
            raw(&saved, change, "IRT"),
            Some(Object::Reference(answered)),
            "{:?} by {:?}",
            text(&saved, change, "State"),
            text(&saved, change, "T")
        );
    }
}

/// The state is per user, so with no author there is no user to set it for: refused, naming the
/// reason, and nothing is added.
#[test]
fn a_state_without_an_author_is_refused_and_adds_nothing() {
    let document = Document::open(fixture()).expect("the fixture opens");
    let mut view = ViewState::of(&document);
    assert_eq!(
        view.set_state(&document, NOTE, CommentState::Marked),
        Err(ReplyRefusal::NoAuthor)
    );
    assert_eq!(view.additions(), []);
}

/// A popup is no markup annotation (Table 171), and an object no page holds has no page for a
/// reply to share (Table 172's `/IRT`).
#[test]
fn a_reply_needs_a_markup_annotation_on_a_page() {
    let document = Document::open(fixture()).expect("the fixture opens");
    let mut view = ViewState::of(&document);
    assert_eq!(
        view.add_reply(&document, WINDOW, "no"),
        Err(ReplyRefusal::NotMarkup)
    );
    assert_eq!(
        view.add_reply(
            &document,
            ObjectId {
                number: 1,
                generation: 0
            },
            "no"
        ),
        Err(ReplyRefusal::NotOnAPage)
    );
    assert_eq!(view.additions(), []);
}
