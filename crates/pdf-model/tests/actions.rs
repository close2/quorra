//! ISO 32000-2 §12.6.4's actions, as far as they change what a page draws.
//!
//! The unit tests beside `action.rs` and `view.rs` check the *reading* — what Table 217's
//! `/State` array means, how §12.7.4.2's names are built, that a `/Next` cycle terminates.
//! What they cannot check is the claim that matters here: that performing an action
//! changes the display list the next render produces. That needs a page with marks on it, an
//! interpretation before and one after, and a comparison of the two.
//!
//! Two actions can do it, and they take different routes to the same answer:
//! §12.6.4.13 through §8.11's optional content, which decides whether a `BDC /OC` span marks
//! the page at all, and §12.6.4.11 through §12.5.3's Hidden flag, which decides whether an
//! annotation is drawn over it.

// no sandbox worker: the two walks `-- --ignored` runs read `/AA` dictionaries and count an embedded document's pages; no content stream is interpreted, so no image reaches `pdf-sandbox` (`tools/conformance/tests/sandbox_gates.rs`).

#![expect(
    clippy::expect_used,
    reason = "test code: a fixture that cannot exercise what the test is about is a failure"
)]

use std::fmt::Write as _;

use pdf_model::view::ViewState;
use pdf_syntax::{Document, Object, ObjectId};

/// Assembles a document from object bodies numbered from 1, with object 1 the catalog.
fn document(objects: &[&str]) -> Document {
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
    }
    let xref_at = out.len();
    let _ = write!(
        out,
        "xref\n0 {}\n0000000000 65535 f \n",
        objects.len().saturating_add(1)
    );
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n",
        objects.len().saturating_add(1)
    );
    Document::open(out.into_bytes()).expect("a valid fixture")
}

/// A stream object body with the right `/Length`.
fn stream(content: &str) -> String {
    format!(
        "<< /Length {} >>\nstream\n{content}\nendstream",
        content.len().saturating_add(1)
    )
}

fn id(number: u32) -> ObjectId {
    ObjectId {
        number,
        generation: 0,
    }
}

/// How many drawing commands a page produces under a given view state.
fn commands(document: &Document, state: &ViewState) -> usize {
    let pages = pdf_model::Pages::new(document);
    let page = pages.get(0).expect("the fixture has one page");
    pdf_model::content::interpret_with(document, &page, state)
        .display_list
        .commands()
        .len()
}

/// §12.6.4.13 performed: a layer switched off stops marking the page.
///
/// The fixture draws two rectangles, one of them inside a `BDC /OC` span whose group the
/// default configuration turns on. Before the action both are drawn; after it, one is.
///
/// This is the assertion that makes `interpret_with` mean something. Every other test in the
/// tree renders a page as the file states it, and this is the first that renders one as a
/// person left it.
#[test]
fn a_set_ocg_state_action_changes_what_the_next_render_draws() {
    let doc = document(&[
        "<< /Type /Catalog /Pages 2 0 R /OCProperties << /OCGs [6 0 R] /D << >> >> >>",
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R \
         /Resources << /Properties << /L1 6 0 R >> >> >>",
        &stream("0 0 10 10 re f /OC /L1 BDC 20 20 10 10 re f EMC"),
        "<< /S /SetOCGState /State [/OFF 6 0 R] >>",
        "<< /Type /OCG /Name (layer) >>",
    ]);

    let mut state = ViewState::of(&doc);
    assert_eq!(commands(&doc, &state), 2, "both rectangles, layer on");

    let actions = pdf_model::action::read(&doc, &Object::Reference(id(5)));
    state.perform_all(&doc, &actions);
    assert_eq!(
        commands(&doc, &state),
        1,
        "the layer is off, so its rectangle does not mark the page"
    );

    // And the file itself is untouched: a fresh state draws both again, which is what says
    // this is a *viewer's* state and not a mutation of the document.
    assert_eq!(commands(&doc, &ViewState::of(&doc)), 2);
}

/// A group turned back on draws again, and `Toggle` is what turns it.
#[test]
fn toggle_returns_a_layer_to_where_it_was() {
    let doc = document(&[
        "<< /Type /Catalog /Pages 2 0 R /OCProperties << /OCGs [6 0 R] /D << >> >> >>",
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R \
         /Resources << /Properties << /L1 6 0 R >> >> >>",
        &stream("0 0 10 10 re f /OC /L1 BDC 20 20 10 10 re f EMC"),
        "<< /S /SetOCGState /State [/Toggle 6 0 R] >>",
        "<< /Type /OCG /Name (layer) >>",
    ]);
    let mut state = ViewState::of(&doc);
    let toggle = pdf_model::action::read(&doc, &Object::Reference(id(5)));
    state.perform_all(&doc, &toggle);
    assert_eq!(commands(&doc, &state), 1);
    state.perform_all(&doc, &toggle);
    assert_eq!(commands(&doc, &state), 2, "toggled back");
}

/// §12.6.4.11 performed: an annotation named by a hide action is not drawn.
///
/// The annotation is a `Square` with no `/AP`, whose appearance §12.5.6.8 has this tree
/// construct — so it produces commands of its own, and the count is what says whether it was
/// drawn. Its identity is what the action names, which is why the fixture writes it as an
/// indirect object in `/Annots`.
#[test]
fn a_hide_action_stops_an_annotation_being_drawn() {
    let doc = document(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R \
         /Annots [6 0 R] >>",
        &stream("0 0 10 10 re f"),
        "<< /S /Hide /T 6 0 R >>",
        "<< /Type /Annot /Subtype /Square /Rect [20 20 60 60] /IC [1 0 0] /C [0 0 1] >>",
    ]);

    let mut state = ViewState::of(&doc);
    let with_annotation = commands(&doc, &state);
    assert!(
        with_annotation > 1,
        "the square's constructed appearance draws something: {with_annotation}"
    );

    state.perform_all(
        &doc,
        &pdf_model::action::read(&doc, &Object::Reference(id(5))),
    );
    assert_eq!(
        commands(&doc, &state),
        1,
        "only the page's own rectangle is left"
    );
}

/// Table 214's `/H false` shows an annotation the file itself marks Hidden.
///
/// §12.6.4.11 makes the action "hide or show" by "setting or clearing their Hidden flags", so
/// the flag the file wrote is exactly the flag the action clears — and clearing it is not the
/// same as ignoring §12.5.3, which is why the fixture's annotation stays hidden until the
/// action runs.
#[test]
fn a_show_action_clears_the_flag_the_file_set() {
    let doc = document(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R \
         /Annots [6 0 R] >>",
        &stream("0 0 10 10 re f"),
        "<< /S /Hide /T 6 0 R /H false >>",
        "<< /Type /Annot /Subtype /Square /Rect [20 20 60 60] /IC [1 0 0] /C [0 0 1] /F 2 >>",
    ]);

    let mut state = ViewState::of(&doc);
    assert_eq!(
        commands(&doc, &state),
        1,
        "Table 167 bit 2 is set, so §12.5.3 hides it"
    );

    state.perform_all(
        &doc,
        &pdf_model::action::read(&doc, &Object::Reference(id(5))),
    );
    assert!(
        commands(&doc, &state) > 1,
        "the action cleared the Hidden flag"
    );
}

/// Table 167's `Hidden` is one flag for the page and the person: "do not render the annotation or
/// allow it to interact with the user". So what §12.6.4.11's action hides, the pointer no longer
/// lands on and the keyboard no longer stops at, and what it shows again answers again.
#[test]
fn what_a_hide_action_hides_answers_no_pointer_until_it_is_shown_again() {
    let doc = document(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R \
         /Annots [7 0 R 8 0 R] >>",
        &stream("0 0 10 10 re f"),
        "<< /S /Hide /T [7 0 R 8 0 R] >>",
        "<< /S /Hide /T [7 0 R 8 0 R] /H false >>",
        "<< /Type /Annot /Subtype /Link /Rect [20 20 40 40] /A << /S /URI /URI (a:b) >> >>",
        "<< /Type /Annot /Subtype /Widget /FT /Btn /Ff 65536 /T (target) /Rect [60 60 80 80] >>",
    ]);
    let page = pdf_model::Pages::new(&doc).get(0).expect("page one");
    let mut state = ViewState::of(&doc);
    let asked = |state: &ViewState, answers: bool| {
        for (annotation, at) in [(id(7), 30.0), (id(8), 70.0)] {
            assert_eq!(
                pdf_model::view::annotation_at(&doc, &page, state, at, at),
                answers.then_some(annotation)
            );
            assert_eq!(
                pdf_model::view::annotation_interacts(&doc, annotation, state),
                answers
            );
            assert_eq!(
                pdf_model::view::annotation_present(&doc, annotation, state),
                answers
            );
        }
    };
    asked(&state, true);
    for (action, answers) in [(id(5), false), (id(6), true)] {
        state.perform_all(
            &doc,
            &pdf_model::action::read(&doc, &Object::Reference(action)),
        );
        asked(&state, answers);
    }
}

/// The fields a host is handed for its keyboard and its assistive technology are the ones a person
/// can reach: Table 167's `Hidden` does not "allow it to interact with the user", whether the file
/// set it or §12.6.4.11's action did; a widget whose `NoView` the pointer toggles is one of them.
#[test]
fn a_hidden_widget_is_no_field_of_the_page_until_it_is_shown_again() {
    let doc = document(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [7 0 R 8 0 R 9 0 R] >> >>",
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R \
         /Annots [7 0 R 8 0 R 9 0 R] >>",
        &stream("0 0 10 10 re f"),
        "<< /S /Hide /T (shown) >>",
        "<< /S /Hide /T [(shown) (stated)] /H false >>",
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (shown) /Rect [0 0 20 20] >>",
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (stated) /F 2 /Rect [20 0 40 20] >>",
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (toggled) /F 288 /Rect [40 0 60 20] >>",
    ]);
    let page = pdf_model::Pages::new(&doc).get(0).expect("page one");
    let mut state = ViewState::of(&doc);
    let names = |state: &ViewState| {
        pdf_model::form::fields(&doc, &page, state)
            .iter()
            .map(|field| field.name.qualified.to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(names(&state), ["shown", "toggled"]);
    for (action, expected) in [
        (id(5), vec!["toggled"]),
        (id(6), vec!["shown", "stated", "toggled"]),
    ] {
        state.perform_all(
            &doc,
            &pdf_model::action::read(&doc, &Object::Reference(action)),
        );
        assert_eq!(names(&state), expected);
    }
}

/// `interpret` and `interpret_with` at the opening state are the same interpretation.
///
/// The one property that keeps every existing caller — both gates, every other test, the
/// viewer's first frame — meaning what it means with no action performed.
#[test]
fn the_opening_state_draws_what_the_file_states() {
    let doc = document(&[
        "<< /Type /Catalog /Pages 2 0 R /OCProperties << /OCGs [5 0 R] /D << /OFF [5 0 R] >> >> >>",
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R \
         /Resources << /Properties << /L1 5 0 R >> >> >>",
        &stream("0 0 10 10 re f /OC /L1 BDC 20 20 10 10 re f EMC"),
        "<< /Type /OCG /Name (layer) >>",
    ]);
    let pages = pdf_model::Pages::new(&doc);
    let page = pages.get(0).expect("one page");
    let plain = pdf_model::interpret(&doc, &page);
    let opened = pdf_model::content::interpret_with(&doc, &page, &ViewState::of(&doc));
    assert_eq!(plain.display_list.commands().len(), 1, "the layer is off");
    assert_eq!(
        plain.display_list.commands().len(),
        opened.display_list.commands().len()
    );
    assert_eq!(plain.unsupported, opened.unsupported);
}

/// §12.6.3's trigger events: a press on an annotation performs what Table 197 names.
///
/// The events are the same four §12.5.5's appearances answer to, and this is the other half —
/// what a press *does* rather than what it looks like. The fixture's widget turns a layer off
/// on `/D` and on again on `/X`, so performing the events through `ViewState` changes what the
/// next render draws, which is the only thing worth asserting about an action.
#[test]
fn an_annotations_trigger_events_perform_their_actions() {
    let doc = document(&[
        "<< /Type /Catalog /Pages 2 0 R /OCProperties << /OCGs [6 0 R] /D << >> >> >>",
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R /Annots [5 0 R] \
         /Resources << /Properties << /L1 6 0 R >> >> >>",
        &stream("/OC /L1 BDC 20 20 10 10 re f EMC"),
        "<< /Type /Annot /Subtype /Widget /Rect [0 0 20 20] /F 4 \
         /AA << /D 7 0 R /X 8 0 R >> >>",
        "<< /Type /OCG /Name (layer) >>",
        "<< /S /SetOCGState /State [/OFF 6 0 R] >>",
        "<< /S /SetOCGState /State [/ON 6 0 R] >>",
    ]);
    let pages = pdf_model::Pages::new(&doc);
    let page = pages.get(0).expect("one page");
    let annotation = doc
        .get_key(&page.dict, "Annots")
        .as_array()
        .and_then(|entries| entries.first().cloned())
        .expect("one annotation");
    let annotation = doc.resolve(&annotation);
    let annotation = annotation.as_dict().expect("a dictionary");

    let marks = |state: &ViewState| {
        pdf_model::content::interpret_with(&doc, &page, state)
            .display_list
            .commands()
            .len()
    };

    let mut state = ViewState::of(&doc);
    assert_eq!(marks(&state), 1, "the layer opens on");

    let down =
        pdf_model::action::for_annotation(&doc, annotation, pdf_model::action::Trigger::Down);
    assert_eq!(down.len(), 1, "one action for `/D`");
    state.perform_all(&doc, &down);
    assert_eq!(marks(&state), 0, "pressing it switched the layer off");

    let exit =
        pdf_model::action::for_annotation(&doc, annotation, pdf_model::action::Trigger::Exit);
    state.perform_all(&doc, &exit);
    assert_eq!(
        marks(&state),
        1,
        "and leaving it switched the layer back on"
    );

    assert!(
        pdf_model::action::for_annotation(&doc, annotation, pdf_model::action::Trigger::Focus)
            .is_empty(),
        "an event the file states nothing for performs nothing"
    );
}

/// §12.6.3's one precedence rule: Table 176's `/A` beats Table 197's `/AA /U`.
///
/// The annotation below is a link, so 176 is the table that gives it an `/A`; Table 191 states
/// the same entry for a widget, and there is no `/A` common to all annotations.
///
/// > For backward compatibility, the A entry in an annotation dictionary, if present, takes
/// > precedence over this entry
///
/// So an annotation stating both performs its `/A` on mouse-up — which is what a click on a
/// link already follows — and never its `/AA /U`. Every other event is unaffected, which is
/// the half a looser reading would break.
#[test]
fn an_annotations_own_action_takes_precedence_over_its_mouse_up_trigger() {
    let doc = document(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /Link /Rect [0 0 20 20] /A 5 0 R \
         /AA << /U 6 0 R /D 6 0 R >> >>",
        "<< /S /GoTo /D [3 0 R /Fit] >>",
        "<< /S /SetOCGState /State [/OFF 7 0 R] >>",
        "<< /Type /OCG /Name (layer) >>",
    ]);
    let pages = pdf_model::Pages::new(&doc);
    let page = pages.get(0).expect("one page");
    let entry = doc
        .get_key(&page.dict, "Annots")
        .as_array()
        .and_then(|entries| entries.first().cloned())
        .expect("one annotation");
    let resolved = doc.resolve(&entry);
    let annotation = resolved.as_dict().expect("a dictionary");

    let performed = |event| pdf_model::action::for_annotation(&doc, annotation, event);
    assert!(
        matches!(
            performed(pdf_model::action::Trigger::Up).as_slice(),
            [pdf_model::action::Action::GoTo(_)]
        ),
        "mouse-up performs /A: {:?}",
        performed(pdf_model::action::Trigger::Up)
    );
    assert!(
        matches!(
            performed(pdf_model::action::Trigger::Down).as_slice(),
            [pdf_model::action::Action::SetOcgState(_)]
        ),
        "and every other event still reads its own entry"
    );
}

/// §12.6.4.12's named actions reach the viewer as a request rather than a state change.
///
/// The whole of what a `ViewState` can do with `NextPage` is *say so*: which page is on
/// screen is the window's, and the clause's four commands are stated relative to it. So the
/// assertion is about the boundary — a document's `/Named` action becomes a
/// [`pdf_model::view::Request::Page`], and `Named::page_from` turns it into an index against
/// the page count the caller holds.
#[test]
fn a_named_action_asks_the_viewer_to_turn_the_page() {
    let doc = document(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Count 2 /Kids [3 0 R 4 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
        "<< /S /Named /N /LastPage >>",
    ]);
    let mut state = ViewState::of(&doc);
    let before = state.clone();
    let actions = pdf_model::action::read(&doc, &Object::Reference(id(5)));
    let requests = state.perform_all(&doc, &actions);
    assert_eq!(
        state, before,
        "a page command changes nothing in the document"
    );

    let [pdf_model::view::Request::Page(named)] = requests.as_slice() else {
        panic!("one page request, got {requests:?}");
    };
    assert_eq!(
        named.page_from(0, pdf_model::Pages::new(&doc).len()),
        Some(1)
    );
}

/// §12.6.4.8's URI reaches the viewer resolved, and nothing here opens it.
///
/// The document is `issue14802.pdf`'s shape: a catalog `/URI` dictionary with Table 211's
/// `/Base`, and an action whose `/URI` is a partial reference. What the gate pins is that the
/// two are combined *before* the request leaves this crate — a caller that received the
/// document's own string would have to implement RFC 3986 to use it.
#[test]
fn a_uri_action_arrives_at_the_viewer_already_resolved() {
    let doc = document(&[
        "<< /Type /Catalog /Pages 2 0 R /URI << /Base (http://example.com/docs/a.pdf) >> >>",
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
        "<< /S /URI /URI (../other/b.html#top) >>",
    ]);
    let mut state = ViewState::of(&doc);
    let requests = state.perform_all(
        &doc,
        &pdf_model::action::read(&doc, &Object::Reference(id(4))),
    );
    let [pdf_model::view::Request::Resolve(uri)] = requests.as_slice() else {
        panic!("one URI request, got {requests:?}");
    };
    assert_eq!(uri.uri, "http://example.com/other/b.html#top");
    assert!(!uri.relative);
}

/// §12.6.4.4's embedded go-to, against the one corpus document that writes one.
///
/// `issue17056.pdf` states 30 of them, each `/T << /R /C /N (destination-doc.pdf) >>` with an
/// explicit destination `[n /Fit]` — the child form of Table 205, and §12.3.2.2's integer page
/// number, which is the form the clause reserves for a destination in *another* document.
///
/// The assertion is that the target opens and its pages are there. That is the whole of what
/// separates this action from `GoToR` beside it: the target is bytes this file already holds.
#[test]
#[ignore = "needs the pdf.js submodule"]
fn an_embedded_go_to_opens_the_document_inside_this_one() {
    use pdf_model::action::{Action, EmbeddedGoTo, TargetStep};

    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../doc/pdf.js/test/pdfs/issue17056.pdf");
    let Ok(bytes) = std::fs::read(&path) else {
        println!("the pdf.js submodule is not checked out; skipping");
        return;
    };
    let document = Document::open(bytes).expect("issue17056.pdf opens");

    // Every embedded go-to in the document, found the way a link would find one.
    let mut actions: Vec<EmbeddedGoTo> = Vec::new();
    // The numbers the table holds, each at its own generation (§7.3.10, ADR 10313).
    let numbers: Vec<u32> = document.xref().object_numbers().collect();
    for number in numbers {
        let object = document.get(document.defined_id(number));
        let Some(dict) = object.as_dict() else {
            continue;
        };
        if document
            .get_key(dict, "S")
            .as_name()
            .is_none_or(|kind| kind.as_bytes() != b"GoToE")
        {
            continue;
        }
        let read = pdf_model::action::read(&document, &Object::Dictionary(dict.clone()));
        let [Action::GoToE(target)] = read.as_slice() else {
            panic!("a GoToE dictionary reads as one embedded go-to, got {read:?}");
        };
        actions.push(target.clone());
    }
    assert_eq!(actions.len(), 30, "the document states 30 of them");

    let first = actions.first().expect("at least one");
    assert_eq!(
        first.path,
        [TargetStep::NamedChild(b"destination-doc.pdf".to_vec())],
        "Table 205's child form, by its key in the EmbeddedFiles name tree"
    );
    assert_eq!(first.root, None, "the target shares this document's root");
    assert_eq!(first.new_window, Some(true));

    let document = std::sync::Arc::new(document);
    let lineage = first
        .target_in(&[std::sync::Arc::clone(&document)])
        .expect("the target opens");
    assert_eq!(
        lineage.len(),
        2,
        "the target, after the document it came out of"
    );
    let opened = lineage.last().expect("the target is last");
    let pages = pdf_model::Pages::new(opened);
    assert!(pages.len() > 1, "the embedded document has pages");

    // §12.3.2.2's integer form: the destination names a page *number* in the target, and every
    // one of the 30 names a different one.
    let mut indices: Vec<usize> = actions
        .iter()
        .filter_map(|action| {
            pdf_model::destination::Destination::read(opened, &action.destination)?
                .page_index_in_target(opened, &pages)
        })
        .collect();
    indices.sort_unstable();
    indices.dedup();
    assert!(
        indices.len() > 1,
        "the actions name more than one page of the target: {indices:?}"
    );
}

/// What the corpus states for §12.6.3's page-scoped events, counted rather than assumed.
///
/// Trap 11's discipline for a feature rather than for a report: the six events are implemented
/// (ADR 0164) and the population they reach is a fact worth having beside them. Table 197's
/// `/PO`, `/PC`, `/PV` and `/PI` on an annotation, Table 198's
/// `/O` and `/C` on a page.
///
/// Ratcheted at the numbers the run below prints, in both directions: a corpus that stops
/// exercising a feature is as much news as one that starts.
///
/// **The population is small and specific.** Three pages of `doc_actions.pdf` state Table 198's
/// `/O` and `/C`, and one annotation of `issue18305.pdf` states `/PO` and `/PC`. **No corpus
/// document states `/PV` or `/PI` at all** — which is what §12.6.3 would predict, since those two
/// exist only to distinguish open pages from visible ones in a multi-page layout, and a producer
/// writing for a single-page reader has no use for them. So the two events this viewer folds
/// into `/PO` and `/PC` are the two nothing here exercises, and that is measured rather than
/// convenient.
#[test]
#[ignore = "needs the pdf.js submodule"]
fn the_corpus_states_these_page_scoped_triggers() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/pdf.js/test/pdfs");
    let Ok(entries) = std::fs::read_dir(&root) else {
        println!("the pdf.js submodule is not checked out; skipping");
        return;
    };
    let mut files: Vec<std::path::PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "pdf"))
        .collect();
    files.sort();

    let mut found: std::collections::BTreeMap<&str, Vec<String>> =
        std::collections::BTreeMap::new();
    for path in &files {
        let Ok(bytes) = std::fs::read(path) else {
            continue;
        };
        let Ok(document) = Document::open(bytes) else {
            continue;
        };
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        // The numbers the table holds, each at its own generation (§7.3.10, ADR 10313).
        let numbers: Vec<u32> = document.xref().object_numbers().collect();
        for number in numbers {
            let object = document.get(document.defined_id(number));
            let Some(dict) = object.as_dict() else {
                continue;
            };
            let additional = document.get_key(dict, "AA");
            let Some(additional) = additional.as_dict() else {
                continue;
            };
            // A page's `/AA` and an annotation's are told apart by the dictionary that holds
            // them, not by the key: Table 198's `/O` and `/C` are page entries and Table 197's
            // four are an annotation's, and no dictionary has both meanings.
            let page = document
                .get_key(dict, "Type")
                .as_name()
                .is_some_and(|kind| kind.as_bytes() == b"Page");
            let keys: &[&str] = if page {
                &["O", "C"]
            } else {
                &["PO", "PC", "PV", "PI"]
            };
            for key in keys {
                if additional.get(key).is_some() {
                    found
                        .entry(key)
                        .or_default()
                        .push(format!("{name} object {number}"));
                }
            }
        }
    }

    for (key, where_) in &found {
        println!("/{key}: {} in {:?}", where_.len(), where_);
    }
    let count = |key: &str| found.get(key).map_or(0, Vec::len);
    assert_eq!(
        [
            count("O"),
            count("C"),
            count("PO"),
            count("PC"),
            count("PV"),
            count("PI")
        ],
        [3, 3, 1, 1, 0, 0],
        "page /O and /C, then annotation /PO, /PC, /PV and /PI"
    );
}

/// Every one of Table 201's twenty action types is answered, and each answer is its own.
///
/// §12.6.2 makes `/S` "[t]he type of action that this dictionary describes; see 'Table 201 -
/// Action types' for specific values", and §12.6's and §12.6.4's rows both summarise this
/// tree's answer as a count. A count is what goes stale — both rows carried one that five
/// rounds had left behind — so what holds it is the enumeration itself: the table's twenty
/// names, each with the entries its own subclause makes required, and each classified into
/// exactly one of three dispositions.
///
/// The three are different claims and the test keeps them apart:
///
/// - **performed** — the action reaches a variant of its own, which a viewer acts on;
/// - **read, not acted on** — `/URI`, which §12.6.4.8 says "shall be resolved" and which this
///   program hands to the host as text instead, because principle 3 gives it no network;
/// - **refused by name** — an [`Action::Refused`] whose sentence begins with the type's own
///   keyword, so a person is told which of the twenty was declined rather than that something
///   was.
///
/// The fourth possibility is the one this test exists to catch, and it is trap 5's: a type
/// that produces *nothing at all*, which is indistinguishable from a document that asked for
/// nothing. `/Thread` is why the classification is per-fixture rather than per-name — §12.6.4.7
/// is performed for a thread in this file and refused for one in another, which is the clause's
/// distinction and not this function's.
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "the length is Table 201's twenty rows plus the three dispositions they fall \
              into; splitting the table out would put the standard's list in one place and \
              what this tree answers it with in another, which is the separation this test \
              exists to close"
)]
fn every_action_type_table_201_names_is_performed_read_or_refused_by_name() {
    /// What a fixture's `/S` is expected to produce.
    ///
    /// [`Performed`] carries the [`Action`] variant's own name, because "one action came back"
    /// is not the claim: a `/GoTo` answered with a `Hide` would satisfy a test that only
    /// counted, and this tree has been bitten by a count before.
    #[derive(Debug, PartialEq, Eq)]
    enum Disposition {
        Performed(&'static str),
        Read,
        Refused,
    }
    use Disposition::{Performed, Read, Refused};

    /// The variant an action reached, as this enumeration names it.
    fn variant(action: &pdf_model::action::Action) -> &'static str {
        use pdf_model::action::Action as A;
        match action {
            A::GoTo(_) => "GoTo",
            A::SetOcgState(_) => "SetOCGState",
            A::Hide(_) => "Hide",
            A::Named(_) => "Named",
            A::Uri(_) => "URI",
            A::Thread(_) => "Thread",
            A::ResetForm(_) => "ResetForm",
            A::ImportData(_) => "ImportData",
            A::SubmitForm(_) => "SubmitForm",
            A::GoToE(_) => "GoToE",
            A::GoToR(_) => "GoToR",
            A::Launch(_) => "Launch",
            A::GoToDp(_) => "GoToDp",
            A::Trans(_) => "Trans",
            A::Rendition(_) => "Rendition",
            A::Movie(_) => "Movie",
            A::Sound(_) => "Sound",
            A::Refused(_) => "Refused",
        }
    }

    // Table 201's twenty, in the table's own order, each with the entries its subclause makes
    // required — an action missing those would produce nothing for a reason that is the
    // fixture's rather than this tree's.
    let cases: &[(&str, &str, Disposition)] = &[
        ("GoTo", "/S /GoTo /D [3 0 R /Fit]", Performed("GoTo")),
        (
            "GoToR",
            "/S /GoToR /F (other.pdf) /D [0 /Fit]",
            Performed("GoToR"),
        ),
        ("GoToE", "/S /GoToE /D [0 /Fit]", Performed("GoToE")),
        ("GoToDp", "/S /GoToDp /Dp 4 0 R", Performed("GoToDp")),
        // Table 207's `/F` names a file to ask for, which a host opens if its bytes are a PDF;
        // with no `/F` the table's own "it shall do nothing" declines it (ADR 1358).
        ("Launch", "/S /Launch /F (other.pdf)", Performed("Launch")),
        ("Launch", "/S /Launch", Refused),
        ("Thread", "/S /Thread /D 0", Performed("Thread")),
        // Table 209's `/F` is performed too since ADR 1239: the file crosses to a host and the
        // jump is made in the document that comes back.
        (
            "Thread",
            "/S /Thread /F (other.pdf) /D 0",
            Performed("Thread"),
        ),
        // The one refusal §12.6.4.7 has left, and it is the table's: `/D`'s reference form says
        // "the thread shall be in the current file", so a reference beside a `/F` is a file
        // saying the thread is both here and elsewhere.
        ("Thread", "/S /Thread /F (other.pdf) /D 8 0 R", Refused),
        ("URI", "/S /URI /URI (https://example.invalid)", Read),
        // Read since ADR 2382: the clause 13 entry admits the media file handed over, and both
        // clauses hand themselves to 13.2, so a sound's or a movie's file crosses as a clip does.
        ("Sound", "/S /Sound /Sound 5 0 R", Performed("Sound")),
        ("Movie", "/S /Movie", Performed("Movie")),
        ("Hide", "/S /Hide /T 6 0 R", Performed("Hide")),
        ("Named", "/S /Named /N /NextPage", Performed("Named")),
        (
            "SubmitForm",
            "/S /SubmitForm /F << /FS /URL /F (https://example.invalid) >>",
            Performed("SubmitForm"),
        ),
        ("ResetForm", "/S /ResetForm", Performed("ResetForm")),
        (
            "ImportData",
            "/S /ImportData /F (data.fdf)",
            Performed("ImportData"),
        ),
        (
            "SetOCGState",
            "/S /SetOCGState /State [/OFF 7 0 R]",
            Performed("SetOCGState"),
        ),
        // Read since ADR 1960: the clause 13 entry admits §13.2.2's viability and the hand-off,
        // so the action reaches a variant whose rendition `pdf_model::media` judges.
        ("Rendition", "/S /Rendition /OP 0", Performed("Rendition")),
        (
            "Trans",
            "/S /Trans /Trans << /S /Wipe >>",
            Performed("Trans"),
        ),
        ("GoTo3DView", "/S /GoTo3DView /TA 8 0 R", Refused),
        (
            "JavaScript",
            "/S /JavaScript /JS (app.alert\\(1\\))",
            Refused,
        ),
        (
            "RichMediaExecute",
            "/S /RichMediaExecute /TA 8 0 R /CMD << /C (start) >>",
            Refused,
        ),
    ];

    let mut wrong = Vec::new();
    for (name, body, expected) in cases {
        let doc = document(&[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
            "<< /Type /DPart /DParts [] >>",
            "<< /Type /Filespec /F (sound.wav) >>",
            "<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] >>",
            "<< /Type /OCG /Name (layer) >>",
            "<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] >>",
            &format!("<< {body} >>"),
        ]);
        let actions = pdf_model::action::read(&doc, &Object::Reference(id(9)));
        let got = match actions.as_slice() {
            [pdf_model::action::Action::Refused(sentence)] => {
                if sentence.starts_with(&format!("{name}:")) {
                    Some(Refused)
                } else {
                    wrong.push(format!(
                        "/{name} was refused as {sentence:?}, not by its own name"
                    ));
                    continue;
                }
            }
            [pdf_model::action::Action::Uri(_)] => Some(Read),
            [only] => Some(Performed(variant(only))),
            other => {
                wrong.push(format!(
                    "/{name} ({body}) produced {} actions, not one: {other:?}",
                    other.len()
                ));
                continue;
            }
        };
        if got.as_ref() != Some(expected) {
            wrong.push(format!("/{name} was {got:?}, expected {expected:?}"));
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));

    // §12.6.2 sends a reader to Table 201 "for specific values", so a name the table does not
    // hold is not an action this standard defines: reporting it as one would claim knowledge of
    // it. It produces no entry, which is the one place silence is the right answer here.
    let doc = document(&["<< /Type /Catalog >>", "<< /S /Fictional /Whatever (x) >>"]);
    assert!(
        pdf_model::action::read(&doc, &Object::Reference(id(2))).is_empty(),
        "a name outside Table 201 is not an action"
    );
}

/// Assembles a document from object bodies given as bytes, with object 1 the catalog.
///
/// Beside [`document`] rather than instead of it because a root document has to *embed* another
/// PDF, and §7.11.4's embedded file stream holds that file's bytes: a builder that took `&str`
/// would make the fixture's inner documents a different kind of thing from its outer ones.
fn assembled(objects: &[Vec<u8>]) -> Vec<u8> {
    let mut out: Vec<u8> = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", index.saturating_add(1)).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref_at = out.len();
    let size = objects.len().saturating_add(1);
    out.extend_from_slice(format!("xref\n0 {size}\n0000000000 65535 f \n").as_bytes());
    for offset in &offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n")
            .as_bytes(),
    );
    out
}

/// A document of `pages` pages and nothing else, as the bytes a file specification would name.
fn plain(pages: usize) -> Vec<u8> {
    let kids = (0..pages).fold(String::new(), |mut kids, index| {
        let _ = write!(kids, "{} 0 R ", index.saturating_add(3));
        kids
    });
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        format!("<< /Type /Pages /Count {pages} /Kids [{kids}] >>").into_bytes(),
    ];
    objects.extend(
        (0..pages).map(|_| b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_vec()),
    );
    assembled(&objects)
}

/// A document embedding `inner` under `key` in §7.11.4's `EmbeddedFiles` name tree.
fn embedding(key: &str, inner: &[u8]) -> Vec<u8> {
    let mut stream = format!(
        "<< /Type /EmbeddedFile /Subtype /application#2Fpdf /Length {} >>\nstream\n",
        inner.len()
    )
    .into_bytes();
    stream.extend_from_slice(inner);
    stream.extend_from_slice(b"\nendstream");
    assembled(&[
        format!(
            "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles << /Names [({key}) 5 0 R] \
             >> >> >>"
        )
        .into_bytes(),
        b"<< /Type /Pages /Count 1 /Kids [3 0 R] >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_vec(),
        stream,
        format!("<< /Type /Filespec /F ({key}) /UF ({key}) /EF << /F 4 0 R >> >>").into_bytes(),
    ])
}

/// §12.6.4.4 Table 204's `/F`: the walk suspends, and resumes against the root that arrives.
///
/// The clause makes `/F` "[t]he root document of the target relative to the root document of the
/// source", so the target is a file on somebody's disk and `CLAUDE.md` principle 3 gives this
/// process none. What is checked here is the half that is this crate's: that the action is read
/// whole, that walking from the *source* still refuses by name, and that the same action walked
/// from a root that arrived reaches the document Table 205's path describes.
///
/// Three shapes, because Table 204 states three: `/F` with a one-step `/T`, `/F` with a `/T`
/// chain two deep, and `/F` with no `/T` at all — the last being the clause's own EXAMPLE object
/// 5, "[l]ink from an embedded file to a normal file", where "Optional if F is present" makes the
/// root the target.
#[test]
fn a_root_that_arrives_resumes_the_path_where_it_stopped() {
    use pdf_model::action::{Action, TargetError, TargetRoot, TargetStep};

    let grandchild = plain(3);
    let child = embedding("grandchild.pdf", &grandchild);
    let root = Document::open(embedding("child.pdf", &child)).expect("the root opens");

    let source = |target: &str| {
        document(&[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
            &format!("<< /Type /Action /S /GoToE /D [1 /Fit] /F (target.pdf) {target} >>"),
        ])
    };
    let action = |target: &str| {
        let document = source(target);
        let read = pdf_model::action::read(&document, &Object::Reference(id(4)));
        let [Action::GoToE(embedded)] = read.as_slice() else {
            panic!("one embedded go-to, got {read:?}");
        };
        (embedded.clone(), document)
    };

    let (one, source_document) = action("/T << /R /C /N (child.pdf) >>");
    assert_eq!(
        one.root,
        Some(TargetRoot::File("target.pdf".to_owned())),
        "§7.11.2's path form, as the document wrote it and never as a path here"
    );
    assert_eq!(one.path, [TargetStep::NamedChild(b"child.pdf".to_vec())]);
    assert_eq!(
        one.target_in(&[std::sync::Arc::new(source_document)]).err(),
        Some(TargetError::AnotherRoot("target.pdf".to_owned())),
        "walked from the source there is no such root, and it is named"
    );

    let opened = one
        .target_from_root(Document::open(embedding("child.pdf", &child)).expect("opens"))
        .expect("the child of the supplied root opens");
    let opened = opened.last().expect("the target is last");
    assert_eq!(pdf_model::Pages::new(opened).len(), 1, "the child's page");

    // Two steps, into a document embedded inside the supplied root's own embedded file.
    let (two, _) = action("/T << /R /C /N (child.pdf) /T << /R /C /N (grandchild.pdf) >> >>");
    assert_eq!(
        two.path,
        [
            TargetStep::NamedChild(b"child.pdf".to_vec()),
            TargetStep::NamedChild(b"grandchild.pdf".to_vec())
        ]
    );
    let deep = two
        .target_from_root(Document::open(embedding("child.pdf", &child)).expect("opens"))
        .expect("the grandchild opens");
    assert_eq!(deep.len(), 3, "the root, the child and the grandchild");
    let deep = deep.last().expect("the target is last");
    let pages = pdf_model::Pages::new(deep);
    assert_eq!(pages.len(), 3, "the grandchild's pages, not the child's");
    // §12.3.2.2's explicit form, read in the *target*: "[t]he first page shall be numbered 0".
    assert_eq!(
        pdf_model::destination::Destination::read(deep, &two.destination)
            .and_then(|destination| destination.page_index_in_target(deep, &pages)),
        Some(1),
        "the destination is resolved against the document the walk ended in"
    );

    // Table 204: `/T` is "Optional if F is present", and the clause's EXAMPLE object 5 is it.
    let (none, _) = action("");
    assert_eq!(none.path, [] as [TargetStep; 0]);
    let itself = none
        .target_from_root(root)
        .expect("the root that arrived is the target");
    let itself = itself.last().expect("the target is last");
    assert_eq!(
        pdf_model::Pages::new(itself).len(),
        1,
        "the root document itself, which has one page"
    );
}

/// Table 204's `/F` in §7.11.5's URL form, resolved against Table 211's `/Base`.
///
/// **Errata Collection 3's Issue #256 is why the same base governs a specification.** The
/// erratum says §12.6.4.8's text about `/Base` "applies to all relative URIs in a PDF document
/// and is not limited to only URI actions as is currently implied", so a `/GoToE` naming its root
/// by a partial URL is one of those. Four answers, and each excludes a named wrong one: absolute,
/// resolved, still-partial, and the form §7.11.2.2 forbids.
#[test]
fn a_root_named_by_url_is_resolved_against_the_documents_base() {
    use pdf_model::action::{Action, TargetRoot};

    let root = |base: Option<&str>, url: &str| {
        let catalog = base.map_or_else(
            || "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            |base| format!("<< /Type /Catalog /Pages 2 0 R /URI << /Base ({base}) >> >>"),
        );
        let document = document(&[
            &catalog,
            "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
            &format!(
                "<< /Type /Action /S /GoToE /D [0 /Fit] /F << /Type /Filespec /FS /URL /F \
                 ({url}) >> >>"
            ),
        ]);
        let read = pdf_model::action::read(&document, &Object::Reference(id(4)));
        let [Action::GoToE(embedded)] = read.as_slice() else {
            panic!("one embedded go-to, got {read:?}");
        };
        embedded.root.clone()
    };

    assert_eq!(
        root(
            Some("http://example.com/docs/a.pdf"),
            "http://elsewhere/b.pdf"
        ),
        Some(TargetRoot::Url {
            url: "http://elsewhere/b.pdf".to_owned(),
            relative: false
        }),
        "an absolute reference is its own answer and the base is not consulted"
    );
    assert_eq!(
        root(Some("http://example.com/docs/a.pdf"), "sub/b.pdf"),
        Some(TargetRoot::Url {
            url: "http://example.com/docs/sub/b.pdf".to_owned(),
            relative: false
        }),
        "RFC 3986 section 5.3's merge, against the base's directory"
    );
    assert_eq!(
        root(None, "sub/b.pdf"),
        Some(TargetRoot::Url {
            url: "sub/b.pdf".to_owned(),
            relative: true
        }),
        "with no base the reference stays partial and says so"
    );
    assert_eq!(
        root(Some("http://example.com/docs/a.pdf"), "//elsewhere/b.pdf"),
        Some(TargetRoot::ForbiddenUrl("//elsewhere/b.pdf".to_owned())),
        "§7.11.2.2 forbids a network location, and resolving it is the hazard"
    );
    assert_eq!(
        root(Some("http://example.com/docs/a.pdf"), "b.pdf?v=1"),
        Some(TargetRoot::ForbiddenUrl("b.pdf?v=1".to_owned())),
        "and query information"
    );
}
