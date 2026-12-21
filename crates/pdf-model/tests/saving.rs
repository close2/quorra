//! What ISO 32000-2 §7.5.6's update writes for a field a person changed.
//!
//! `viewer-core`'s `a_saved_document_carries_the_edit_and_the_file_under_it` is the end-to-end
//! statement — a keystroke goes in and a second viewer reads the value out of the saved bytes.
//! What is here is the half that end cannot see: **which objects the update contains**, and in
//! particular the two ways §12.7.4.3's appearance stream can be got wrong without changing what
//! this program itself draws.

#![expect(
    clippy::expect_used,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly rather than \
              pass by doing nothing"
)]

use std::fmt::Write as _;

use pdf_model::view::Entered;
use pdf_model::view::ViewState;
use pdf_syntax::object::ObjectId;
use pdf_syntax::{Document, Object};

/// One corpus document, or `None` when the submodule is not checked out.
fn corpus(name: &str) -> Option<Vec<u8>> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../doc/pdf.js/test/pdfs")
        .join(name);
    std::fs::read(path).ok()
}

/// The document `160F-2019.pdf` becomes when `field` is set to `value`.
fn saved(name: &str, field: &str, value: &str) -> Option<Document> {
    let bytes = corpus(name)?;
    let document = Document::open(bytes).expect("the fixture opens");
    let mut view = ViewState::of(&document);
    let applied = view.set_field(&document, field, &Entered::Text(value.to_owned()));
    assert!(applied > 0, "{name}: {field} is a field this document has");
    let out = view
        .save(&document)
        .expect("the fixture can be written")
        .bytes;
    Some(Document::open(out).expect("what was written can be read"))
}

/// The object `key` names in `dict`, resolved.
fn entry(document: &Document, id: ObjectId, key: &str) -> Object {
    let object = document.get(id);
    let dict = object.as_dict().expect("the object is a dictionary");
    document.get_key(dict, key)
}

#[test]
fn a_text_widget_with_no_appearance_stream_is_given_one() {
    // §7.3.8.1 makes every stream an indirect object, so a widget that had no `/AP` needs an
    // object *added* rather than replaced — which is the half of §7.5.6's "changed, replaced, or
    // deleted" (ADR 0130).
    let Some(document) = saved("160F-2019.pdf", "X.minus1", "1234.5") else {
        eprintln!("skipped: doc/pdf.js is not checked out");
        return;
    };

    // Object 417 is a text widget whose original file states no `/AP` at all.
    let widget = ObjectId {
        number: 417,
        generation: 0,
    };
    let appearances = entry(&document, widget, "AP");
    let normal = appearances
        .as_dict()
        .map(|appearances| document.get_key(appearances, "N"))
        .expect("the widget now has an /AP");
    let stream = normal.as_stream().expect("its /N is a stream");

    // §8.10.2's required entries, and §12.7.4.3's marked-content region inside them.
    assert_eq!(
        document
            .get_key(&stream.dict, "Subtype")
            .as_name()
            .map(|name| name.as_bytes().to_vec()),
        Some(b"Form".to_vec())
    );
    assert!(document.get_key(&stream.dict, "BBox").as_array().is_some());
    let content = document
        .decoded_stream_data(stream)
        .expect("the written stream decodes");
    let content = String::from_utf8_lossy(&content);
    assert!(content.contains("/Tx BMC"), "{content}");
    // The field's `/AA /F` is `AFNumber_Format(2, 0, 0, 0, "", false)`, so the saved appearance
    // shows the value through it (ADR 1579), and its `/K` is the matching keystroke script, which
    // is why the value typed is a number.
    assert!(content.contains("(1,234.50) Tj"), "{content}");
}

#[test]
fn a_check_boxs_states_are_not_replaced_by_one_stream() {
    // §12.7.5.2.3 makes a check box's states "defined by an appearance stream in the appearance
    // dictionary of the field's widget annotation", and the value *selects* among them. A writer
    // that regenerated every widget's appearance the way it regenerates a text field's would
    // replace that subdictionary with a single stream and lose the off state — a page that still
    // renders, in this program and in every other, until somebody clicks the box.
    //
    // The check box is the field *being changed*, which is what makes this discriminating: a
    // save only touches the widgets a person edited, so setting some other field would leave
    // this one alone however wrong the writer was.
    // `bug1675139.pdf`'s `C1` is the fixture rather than any check box, because it is one whose
    // `/MK` states a background *and* a border: a check box that states neither draws nothing at
    // all, so a writer without the guard would produce no stream for it and the test would pass
    // for the wrong reason.
    let Some(document) = saved("bug1675139.pdf", "C1", "On") else {
        eprintln!("skipped: doc/pdf.js is not checked out");
        return;
    };

    // Object 50 is that check box, and its `/AP` `/N` is a dictionary of states.
    let widget = ObjectId {
        number: 50,
        generation: 0,
    };
    let appearances = entry(&document, widget, "AP");
    let normal = appearances
        .as_dict()
        .map(|appearances| document.get_key(appearances, "N"))
        .expect("the check box still has an /AP");
    // `matches!` rather than `as_dict()`, and the difference is the whole test: `Object::as_dict`
    // answers for a *stream* too, so a `/N` replaced by one passes an `is_some()` check on it.
    // Confirmed by removing the guard in `appearance::for_saving` — the states really are
    // replaced, and the first version of this assertion did not notice.
    assert!(
        matches!(normal, Object::Dictionary(_)),
        "the check box's states survive: {normal:?}"
    );
}

#[test]
fn nothing_is_owed_to_the_next_reader_when_every_stream_was_written() {
    // Table 224's `/NeedAppearances` asks the next reader to construct what this program could
    // not. A document where it *could* must not set it — a reader that honours the flag would
    // redo work that is already correct, and one that does not would be right to ignore it.
    let Some(document) = saved("form_two_pages.pdf", "Text1", "Ada Lovelace") else {
        eprintln!("skipped: doc/pdf.js is not checked out");
        return;
    };
    let catalog = document.catalog().expect("a /Root");
    let form = document.get_key(&catalog, "AcroForm");
    let flag = form
        .as_dict()
        .map(|form| document.get_key(form, "NeedAppearances"));
    assert!(
        !matches!(flag, Some(Object::Boolean(true))),
        "{flag:?} — every changed widget got a stream, so nothing is owed"
    );
}

/// §14.3.4's one requirement that binds a program which modifies an existing document.
///
/// The clause states four rules for a *writer* and the second is the only one this tree can
/// break:
///
/// > When writing modifications to an existing PDF document, if the PDF document already contains
/// > time and date of creation in both the document information dictionary and in the document's
/// > metadata stream, and the two are not equivalent, a PDF processor should leave the
/// > inconsistent values unchanged.
///
/// It is met by construction rather than by code, and that is worth a test rather than a
/// sentence: §7.5.6's update *appends*, `carry_forward` repeats the trailer's `/Info` as the same
/// indirect reference, and the catalog's `/Metadata` is never among the objects written. So both
/// sources survive a save byte for byte, whatever they said and whether or not they agreed.
///
/// The other three rules are conditioned on writing a date, which this program does not do, and
/// **that is the deliberate part**: adding a `/ModDate` on save would put the clause's fourth
/// rule — a `shall` — into force, and satisfying it would mean writing `xmp:ModifyDate` into the
/// document's metadata stream as well. Table 349 makes `/ModDate` optional except beside a
/// `/PieceInfo` this program never adds, so the cost of the date is an XMP *writer* and the
/// benefit is a field nobody asked for.
#[test]
fn saving_leaves_both_of_a_documents_metadata_sources_exactly_as_they_were() {
    let Some(original) = corpus("160F-2019.pdf") else {
        println!("the pdf.js submodule is not checked out; skipping");
        return;
    };
    let before = Document::open(original).expect("the fixture opens");
    let information = pdf_model::metadata::Information::read(&before);
    assert!(
        information.created.is_some() && information.modified.is_some(),
        "the fixture states both of Table 349's dates, which is what the rule is about"
    );
    let packet = pdf_model::xmp::Xmp::document(&before)
        .expect("the fixture carries §14.3.2's stream")
        .expect("which reads");

    let after = saved("160F-2019.pdf", "X.minus1", "1234.5")
        .expect("the fixture is checked out and has that field");

    assert_eq!(
        pdf_model::metadata::Information::read(&after),
        information,
        "§14.3.3's dictionary is repeated by reference and not rewritten"
    );
    assert_eq!(
        pdf_model::xmp::Xmp::document(&after)
            .expect("the stream is still named")
            .expect("and still reads"),
        packet,
        "§14.3.2's stream is not among the objects an update writes"
    );
}

/// §12.5.6.10's markup a person added reaches the file, and reaches its page.
///
/// Two objects, because §12.5.2 says where an annotation lives: the annotation itself, and the
/// page's `/Annots` with the reference appended. Both are checked by reading the saved bytes
/// back with this crate's own parser, which is the only reader that can be pointed at an
/// arbitrary object number — `viewer-core`'s end-to-end test says the picture changes and cannot
/// say which objects carry it.
#[test]
fn a_markup_a_person_added_is_written_and_attached_to_its_page() {
    let Some(bytes) = corpus("160F-2019.pdf") else {
        eprintln!("skipped: doc/pdf.js is not checked out");
        return;
    };
    let document = Document::open(bytes.clone()).expect("the fixture opens");
    let page = pdf_model::Pages::new(&document)
        .get(0)
        .expect("page one")
        .id
        .expect("a page reached through the tree is an object");
    let before = match entry(&document, page, "Annots") {
        Object::Array(entries) => entries.len(),
        _ => 0,
    };

    let mut view = ViewState::of(&document);
    let added = view
        .add_markup(
            &document,
            page,
            pdf_model::view::Markup::Highlight,
            [1.0, 1.0, 0.0],
            &[[100.0, 700.0, 300.0, 700.0, 100.0, 690.0, 300.0, 690.0]],
        )
        .expect("one quadrilateral is something to mark up");
    let out = view.save(&document).expect("it can be written").bytes;
    assert!(
        out.starts_with(&bytes),
        "§7.5.6 appends: the producer's bytes are untouched underneath"
    );

    let saved = Document::open(out).expect("what was written can be read");
    assert_eq!(
        entry(&saved, added, "Subtype")
            .as_name()
            .map(|name| name.as_bytes().to_vec()),
        Some(b"Highlight".to_vec())
    );
    // Read raw rather than through `entry`, which resolves: what is being checked is that the
    // entry *is* a reference, which Table 166 requires of `/P`.
    let annotation = saved.get(added);
    assert_eq!(
        annotation
            .as_dict()
            .and_then(|dict| dict.get("P"))
            .and_then(Object::as_reference),
        Some(page),
        "Table 166's /P names the page the annotation was added to"
    );
    let quads = entry(&saved, added, "QuadPoints");
    assert_eq!(
        quads.as_array().map(<[Object]>::len),
        Some(8),
        "one quadrilateral is eight numbers"
    );

    // And the marks themselves, because a reader that constructs no appearance would otherwise
    // show the page unmarked (ADR 0130's argument, one clause over). §12.5.5 maps a form's
    // `/BBox` onto its `/Rect`, and §12.5.6.10's quadrilaterals are in default user space, so
    // the two rectangles are the same one and the map is the identity.
    let appearance = entry(&saved, added, "AP");
    let normal = appearance
        .as_dict()
        .map(|appearances| saved.get_key(appearances, "N"))
        .expect("the annotation carries an /AP");
    let stream = normal.as_stream().expect("its /N is a stream");
    assert_eq!(
        saved.get_key(&stream.dict, "BBox").as_array().map(|box_| {
            box_.iter()
                .filter_map(Object::as_number)
                .collect::<Vec<f64>>()
        }),
        entry(&saved, added, "Rect").as_array().map(|rect| {
            rect.iter()
                .filter_map(Object::as_number)
                .collect::<Vec<f64>>()
        }),
        "the appearance's box is the annotation's rectangle"
    );
    let content = saved
        .decoded_stream_data(stream)
        .expect("the stream this program wrote decodes");
    let content = String::from_utf8_lossy(&content);
    assert!(
        content.contains("gs"),
        "§11.3.5.2's mode is what keeps the text under a highlight readable: {content}"
    );
    // And the state that operator names is in the stream's own resources, which is the half a
    // content stream cannot state: a `gs` naming nothing draws in `Normal` and hides the words.
    let named = saved
        .get_key(&stream.dict, "Resources")
        .as_dict()
        .map(|resources| saved.get_key(resources, "ExtGState"))
        .and_then(|states| states.as_dict().cloned())
        .expect("the appearance carries the graphics state it names");
    let blend = named
        .iter()
        .next()
        .map(|(_, state)| saved.resolve(state))
        .and_then(|state| state.as_dict().map(|state| saved.get_key(state, "BM")))
        .and_then(|mode| mode.as_name().map(|name| name.as_bytes().to_vec()));
    assert_eq!(blend, Some(b"Multiply".to_vec()));

    // And the page names it, after whatever it already had: §12.5.2 makes the array's order the
    // drawing order, so a mark made last is drawn on top.
    let annotations = entry(&saved, page, "Annots");
    let entries = annotations.as_array().expect("the page has an /Annots now");
    assert_eq!(entries.len(), before + 1);
    assert_eq!(
        entries.last().and_then(Object::as_reference),
        Some(added),
        "appended rather than inserted"
    );
}

/// §12.5.6.6's annotation, written whole, with the `/DR` §12.7.4.3 requires beside it.
///
/// The free text half of the test above, and it asks one thing that one cannot: §12.7.4.3 puts a
/// `shall` on the `/DA` this program *writes*, and it is about a different dictionary —
///
/// > The specified font value shall match a resource name in the Font entry of the default
/// > resource dictionary (referenced from the DR entry of the interactive form dictionary; see
/// > "Table 224 -Entries in the interactive form dictionary").
///
/// — so a file this program produced that named a font `/DR` did not define would be a file
/// breaking a clause this program otherwise recovers six corpus documents from. `alphatrans.pdf`
/// states no interactive form dictionary at all, which is the case that has to build one.
#[test]
fn a_free_text_annotation_carries_the_font_its_default_appearance_names() {
    let Some(bytes) = corpus("alphatrans.pdf") else {
        eprintln!("skipped: doc/pdf.js is not checked out");
        return;
    };
    let document = Document::open(bytes.clone()).expect("the fixture opens");
    let page = pdf_model::Pages::new(&document)
        .get(0)
        .expect("page one")
        .id
        .expect("a page reached through the tree is an object");
    assert!(
        document
            .catalog()
            .expect("the fixture has a catalog")
            .get("AcroForm")
            .is_none(),
        "the point of this fixture is that it has no interactive form dictionary"
    );

    let mut view = ViewState::of(&document);
    let added = view
        .add_free_text(
            &document,
            page,
            [72.0, 600.0, 300.0, 680.0],
            "note",
            [0.7, 0.1, 0.1],
        )
        .expect("a rectangle with area is something to write in");
    let out = view
        .save(&document)
        .expect("the fixture can be written")
        .bytes;
    assert!(
        out.starts_with(&bytes),
        "§7.5.6 appends: the producer's bytes are untouched underneath"
    );
    let saved = Document::open(out).expect("what was written can be read");

    assert_eq!(
        entry(&saved, added, "Subtype")
            .as_name()
            .map(|name| name.as_bytes().to_vec()),
        Some(b"FreeText".to_vec()),
        "Table 177 makes the subtype Required"
    );
    let contents = entry(&saved, added, "Contents");
    let contents = contents
        .as_string()
        .expect("Table 166's /Contents is a string");
    assert_eq!(
        pdf_syntax::text_string::text_string(contents),
        "note",
        "the text is what a person typed"
    );
    let default_appearance = entry(&saved, added, "DA");
    let default_appearance = String::from_utf8_lossy(
        default_appearance
            .as_string()
            .expect("Table 177 makes /DA Required"),
    )
    .into_owned();
    assert!(
        default_appearance.contains("/Helv 12 Tf") && default_appearance.contains("rg"),
        "§12.7.4.3: the string shall include a Tf with its two operands — {default_appearance}"
    );

    // The `shall` this test exists for. Table 224's `/DR` is where §12.7.4.3 says the name is
    // resolved, and the whole chain — catalog, form, `/DR`, `/Font` — had to be created here.
    let catalog = saved.catalog().expect("the saved file has a catalog");
    let form = saved.get_key(&catalog, "AcroForm");
    let form = form.as_dict().expect("an interactive form dictionary now");
    assert!(
        matches!(saved.get_key(form, "Fields"), Object::Array(ref fields) if fields.is_empty()),
        "Table 224 makes /Fields Required, and this document has no fields"
    );
    let resources = saved.get_key(form, "DR");
    let resources = resources.as_dict().expect("Table 224's /DR");
    let fonts = saved.get_key(resources, "Font");
    let fonts = fonts.as_dict().expect("its /Font");
    let helvetica = saved.get_key(fonts, "Helv");
    let helvetica = helvetica.as_dict().expect("the name the /DA states");
    assert_eq!(
        saved
            .get_key(helvetica, "BaseFont")
            .as_name()
            .map(|name| name.as_bytes().to_vec()),
        Some(b"Helvetica".to_vec()),
        "one of §9.6.2.2's fourteen, which is what /Helv denotes"
    );

    // And the appearance, because a reader that constructs none would show the page unmarked.
    let appearance = entry(&saved, added, "AP");
    let normal = appearance
        .as_dict()
        .map(|appearances| saved.get_key(appearances, "N"))
        .expect("the annotation carries an /AP");
    let stream = normal.as_stream().expect("its /N is a stream");
    let content = saved
        .decoded_stream_data(stream)
        .expect("the stream this program wrote decodes");
    let content = String::from_utf8_lossy(&content);
    assert!(
        content.contains("Tj") || content.contains("TJ"),
        "§12.5.6.6's text is what the annotation is, so the stream shows some: {content}"
    );
}

/// A document that already defines the name is left exactly as it was.
///
/// §12.7.4.3's sentence is satisfied the moment `/DR` states the name, and what it states is then
/// the document's own opinion about its own resource — the same rule `variable_text`'s
/// `Resolution::Named` follows when drawing. `160F-2019.pdf` defines `/Helv` already.
#[test]
fn a_documents_own_default_font_is_not_replaced() {
    let Some(bytes) = corpus("160F-2019.pdf") else {
        eprintln!("skipped: doc/pdf.js is not checked out");
        return;
    };
    let document = Document::open(bytes).expect("the fixture opens");
    let catalog = document.catalog().expect("a catalog");
    let form = catalog
        .get("AcroForm")
        .and_then(Object::as_reference)
        .expect("this fixture states its form indirectly");
    let before = document.get(form);
    let page = pdf_model::Pages::new(&document)
        .get(0)
        .expect("page one")
        .id
        .expect("a page reached through the tree is an object");

    let mut view = ViewState::of(&document);
    view.add_free_text(
        &document,
        page,
        [72.0, 600.0, 300.0, 680.0],
        "note",
        [0.0, 0.0, 0.0],
    )
    .expect("a rectangle with area is something to write in");
    let out = view
        .save(&document)
        .expect("the fixture can be written")
        .bytes;
    let saved = Document::open(out).expect("what was written can be read");
    assert_eq!(
        format!("{:?}", saved.get(form)),
        format!("{before:?}"),
        "the form dictionary is untouched where /DR already names the font"
    );
}

/// A one-page document with the choice field the caller spells.
///
/// The `/Opt` array is Table 234's second form throughout — "an array consisting of two text
/// strings: the option's export value and the text that shall be displayed as the name of the
/// option" — because that is the form that makes the export value and the label two different
/// strings, and §12.7.5.4 says only the second reaches `/V`.
fn choice_document(flags: i64, entries: &str) -> Document {
    let objects = format!(
        "1 0 obj << /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] >> >> endobj\n\
         2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 >> endobj\n\
         3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [4 0 R] >> endobj\n\
         4 0 obj << /Type /Annot /Subtype /Widget /Rect [10 20 210 120] /FT /Ch /T (databases) \
         /Ff {flags} /DA (/Helv 9 Tf 0 g) {entries} \
         /Opt [[(oracle) (Oracle)] [(sqlServer) (SQL Server)] [(db2) (DB2)] [(pg) (PostgreSQL)]] \
         >> endobj\n"
    );
    Document::open(assembled(&objects)).expect("the fixture parses")
}

/// A fixture with §7.5.4's cross-reference table actually written.
///
/// Not a nicety: `pdf_syntax::write::incremental_update` refuses a document whose table it had to
/// rebuild by scanning (`UpdateError::Recovered`), because §7.5.6's update is defined against the
/// offsets the *file* states and this program may not invent them.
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

/// Table 233 bit 22 set, and what §12.7.5.4 then says `/V` and Table 234's `/I` are.
///
/// > If multiple items are selected, V is an array of such strings.
#[test]
fn several_selected_items_are_written_as_an_array_and_an_index_list() {
    // Bit 22 is 1 << 21.
    let document = choice_document(1 << 21, "");
    let mut view = ViewState::of(&document);
    assert_eq!(
        view.set_field(&document, "databases", &Entered::Chosen(vec![2, 0])),
        1,
        "one widget takes it"
    );

    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let described = pdf_model::form::fields(&document, &page, &view);
    let pdf_model::form::Control::Choice(choice) = &described[0].control else {
        panic!("{:?}", described[0].control)
    };
    assert_eq!(
        choice.selected,
        vec![0, 2],
        "ascending, whatever order the host clicked in"
    );

    let out = view.save(&document).expect("the fixture writes").bytes;
    let saved = Document::open(out).expect("what was written can be read");
    let field = ObjectId {
        number: 4,
        generation: 0,
    };
    let value = entry(&saved, field, "V");
    let items = value.as_array().expect("/V is an array for several items");
    let labels: Vec<String> = items
        .iter()
        .filter_map(|item| item.as_string().map(pdf_syntax::text_string))
        .collect();
    assert_eq!(
        labels,
        vec!["Oracle".to_owned(), "DB2".to_owned()],
        "§12.7.5.4: of a two-element /Opt entry, /V names the second element"
    );
    let indices = entry(&saved, field, "I");
    let indices: Vec<i64> = indices
        .as_array()
        .expect("Table 234's /I")
        .iter()
        .filter_map(Object::as_integer)
        .collect();
    assert_eq!(indices, vec![0, 2], "sorted in ascending order");

    // And the file says the same thing to a reader that has never seen this session: `/V` and
    // `/I` agree, so §12.7.5.4's tie-break has nothing to arbitrate.
    let reopened = ViewState::of(&saved);
    let page = pdf_model::Pages::new(&saved).get(0).expect("page one");
    let described = pdf_model::form::fields(&saved, &page, &reopened);
    let pdf_model::form::Control::Choice(choice) = &described[0].control else {
        panic!("{:?}", described[0].control)
    };
    assert_eq!(choice.selected, vec![0, 2]);
}

/// Table 233 bit 22 clear: "if clear, at most one item shall be selected".
#[test]
fn a_single_select_choice_field_takes_the_first_of_what_was_chosen() {
    let document = choice_document(0, "");
    let mut view = ViewState::of(&document);
    assert_eq!(
        view.set_field(&document, "databases", &Entered::Chosen(vec![1, 3])),
        1
    );
    let out = view.save(&document).expect("the fixture writes").bytes;
    let saved = Document::open(out).expect("what was written can be read");
    let field = ObjectId {
        number: 4,
        generation: 0,
    };
    // "V is a text string representing the selected item", not an array of one.
    let value = entry(&saved, field, "V");
    assert_eq!(
        value.as_string().map(pdf_syntax::text_string),
        Some("SQL Server".to_owned()),
        "{value:?}"
    );
    let indices: Vec<i64> = entry(&saved, field, "I")
        .as_array()
        .expect("Table 234's /I")
        .iter()
        .filter_map(Object::as_integer)
        .collect();
    assert_eq!(indices, vec![1]);
}

/// An index past the end of Table 234's `/Opt` names no option, and none left is no selection.
///
/// ISO 32000-2 §12.7.5.4:
///
/// > The default value of V is null , indicating that no item is currently selected.
#[test]
fn a_selection_of_nothing_removes_both_entries() {
    // The file states a selection of its own, so what is being tested is a *removal*.
    let document = choice_document(1 << 21, "/V [(Oracle) (DB2)] /I [0 2]");
    let mut view = ViewState::of(&document);
    assert_eq!(
        view.set_field(&document, "databases", &Entered::Chosen(vec![9])),
        1,
        "the edit applies; it is the index that names nothing"
    );
    let out = view.save(&document).expect("the fixture writes").bytes;
    let saved = Document::open(out).expect("what was written can be read");
    let field = ObjectId {
        number: 4,
        generation: 0,
    };
    assert_eq!(entry(&saved, field, "V"), Object::Null, "V is removed");
    assert_eq!(entry(&saved, field, "I"), Object::Null, "and so is /I");
}

/// A `/I` the file states does not survive a value that is not a selection.
///
/// Table 234 defines the entry against `/Opt` positions, and §12.7.5.4 makes the value decide
/// where they disagree — so leaving a stale one beside a new `/V` would write a file whose two
/// entries describe different selections and rely on the reader's tie-break to hide it.
#[test]
fn typing_into_a_combo_box_takes_the_stated_index_list_out() {
    // Bit 18 (Combo) and bit 19 (Edit): "the user can type a value other than the predefined
    // choices".
    let document = choice_document((1 << 17) | (1 << 18), "/V (DB2) /I [2]");
    let mut view = ViewState::of(&document);
    assert_eq!(
        view.set_field(
            &document,
            "databases",
            &Entered::Text("something else".to_owned())
        ),
        1
    );
    let out = view.save(&document).expect("the fixture writes").bytes;
    let saved = Document::open(out).expect("what was written can be read");
    let field = ObjectId {
        number: 4,
        generation: 0,
    };
    assert_eq!(
        entry(&saved, field, "V")
            .as_string()
            .map(pdf_syntax::text_string),
        Some("something else".to_owned())
    );
    assert_eq!(entry(&saved, field, "I"), Object::Null);
}

/// [`Entered::Chosen`] on a field that is not §12.7.5.4's is refused rather than reinterpreted.
///
/// Table 230's `/Opt` is a *button's* export values and carries the same key, so resolving an
/// index against it would write an export value where §12.7.5.2.3 wants an appearance-state name.
#[test]
fn choosing_an_option_of_a_text_field_applies_to_nothing() {
    let objects = "1 0 obj << /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] >> >> \
                   endobj\n\
                   2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 >> endobj\n\
                   3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [4 0 R] \
                   >> endobj\n\
                   4 0 obj << /Type /Annot /Subtype /Widget /Rect [10 20 210 60] /FT /Tx \
                   /T (address) /Opt [(one) (two)] >> endobj\n";
    let document = Document::open(assembled(objects)).expect("the fixture parses");
    let mut view = ViewState::of(&document);
    assert_eq!(
        view.set_field(&document, "address", &Entered::Chosen(vec![0])),
        0
    );
    assert_eq!(view.edits().count(), 0, "and nothing is logged");
}

/// Forgetting an edit leaves the file's own value, and leaves §7.5.6's update with nothing to say.
///
/// [`ViewState::clear_field`] is the operation an undo needs, and its doc comment states what
/// makes it not "set it back to the old value": the old value may be the *file's*, and re-stating
/// it as an edit would put a change nobody made into every later save. This asserts both halves —
/// the log is empty and the value read back is the one object 4 states — because the difference
/// between the two designs is invisible until a document is written.
///
/// `doc/todo/01`'s fifth sweep, run over `tools/` and `fuzz/`, found this the one `pub fn` in
/// `pdf-model` that nothing in the tree named at all — no host, no tool, no fuzz target and no
/// test (ADR 0265).
#[test]
fn forgetting_an_edit_restores_the_documents_own_value_without_logging_one() {
    let objects = "1 0 obj << /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] >> >> \
                   endobj\n\
                   2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 >> endobj\n\
                   3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [4 0 R] \
                   >> endobj\n\
                   4 0 obj << /Type /Annot /Subtype /Widget /Rect [10 20 210 60] /FT /Tx \
                   /T (address) /V (what the producer wrote) /DA (/Helv 12 Tf 0 g) >> endobj\n";
    let document = Document::open(assembled(objects)).expect("the fixture parses");
    let mut view = ViewState::of(&document);

    assert_eq!(
        view.set_field(
            &document,
            "address",
            &Entered::Text("a person typed this".to_owned())
        ),
        1,
        "the fixture has one widget under that name"
    );
    assert_eq!(view.edits().count(), 1, "and the edit is logged");

    assert_eq!(
        view.clear_field(&document, "address"),
        1,
        "the same one widget is forgotten, and the count says which"
    );
    assert_eq!(
        view.edits().count(),
        0,
        "the log is empty rather than holding the old value"
    );
    assert_eq!(
        view.field_value(&document, "address")
            .map(|shown| shown.text),
        Some("what the producer wrote".to_owned()),
        "what is read back is object 4's own /V, which was never an edit"
    );

    // The half the log alone cannot show: a save after the undo carries no field object, so a
    // reader of the written bytes sees the producer's document rather than a value set back to
    // what it already was.
    let written = view
        .save(&document)
        .expect("the fixture can be written")
        .bytes;
    let saved = Document::open(written).expect("what was written can be read");
    let widget = ObjectId {
        number: 4,
        generation: 0,
    };
    assert_eq!(
        entry(&saved, widget, "V")
            .as_string()
            .map(pdf_syntax::text_string),
        Some("what the producer wrote".to_owned())
    );

    // A name the document does not have is answered with zero rather than with a panic, which is
    // what lets a host send an undo for a field it has since navigated away from.
    assert_eq!(view.clear_field(&document, "no such field"), 0);
}

/// ISO 32000-2 §7.9.4's date, on a widget whose value a person changed (Table 166's `/M`).
///
/// The entry is "[t]he date and time when the annotation was most recently modified", and this
/// crate has no clock — so what is asserted is the whole of the contract: a host states an
/// instant, that instant reaches the file as §7.9.4's string, and it lands on the *annotation*
/// rather than on whichever ancestor §12.7.4.1 keeps the value on.
///
/// The expected string is the clause's own grammar, `D:YYYYMMDDHHmmSSOHH'mm`, with `Z00'00` for the
/// UT zone the fields below state: §7.9.4 makes the offset's hours and minutes each "the absolute
/// value of the offset from UT", which is zero for UT, and its NOTE 3 says "The letter Z can
/// optionally be followed by hour and minute offsets, which are zero in this case." No apostrophe
/// follows the minutes; NOTE 2 gives that terminating one to "PDF versions up to and including
/// 1.7" (ADR 6333).
#[test]
fn a_host_that_says_what_time_it_is_gets_the_modification_date_written() {
    let Some(bytes) = corpus("form_two_pages.pdf") else {
        eprintln!("skipped: doc/pdf.js is not checked out");
        return;
    };
    let document = Document::open(bytes.clone()).expect("the fixture opens");
    let widgets = pdf_model::view::widgets_by_field_name(&document);
    let widgets = widgets.get("Text1").expect("the fixture has Text1").clone();
    assert!(
        !widgets.is_empty(),
        "a field is reached through its widgets"
    );

    let mut view = ViewState::of(&document);
    view.set_modification_time(Some(pdf_syntax::Date {
        year: 1998,
        month: 12,
        day: 23,
        hour: 19,
        minute: 52,
        second: 7,
        offset: Some(0),
    }));
    assert!(view.set_field(&document, "Text1", &Entered::Text("Ada".to_owned())) > 0);
    let written = view
        .save(&document)
        .expect("the fixture can be written")
        .bytes;
    assert!(
        written.starts_with(&bytes),
        "§7.5.6 appends: the producer's bytes are untouched underneath"
    );

    let saved = Document::open(written).expect("what was written can be read");
    for widget in &widgets {
        assert_eq!(
            entry(&saved, *widget, "M")
                .as_string()
                .map(pdf_syntax::text_string),
            Some("D:19981223195207Z00'00".to_owned()),
            "Table 166's /M is the annotation's, on object {}",
            widget.number
        );
    }
}

/// A host that says nothing writes no date at all, which is the bytes this program wrote before
/// it could be asked.
///
/// Table 166 makes the entry Optional and `CLAUDE.md`'s rule 3 gives this crate no clock, so the
/// absence is the answer rather than a gap: an instant invented here would be a claim about a
/// machine nothing in this crate can see. Planted back by the test above, which is the same save
/// with one statement made (trap 13).
#[test]
fn a_host_that_says_nothing_writes_no_modification_date() {
    let Some(document) = saved("form_two_pages.pdf", "Text1", "Ada") else {
        eprintln!("skipped: doc/pdf.js is not checked out");
        return;
    };
    let widgets = pdf_model::view::widgets_by_field_name(&document);
    for widget in widgets.get("Text1").expect("the fixture has Text1") {
        assert!(
            matches!(entry(&document, *widget, "M"), Object::Null),
            "no clock, so no date, on object {}",
            widget.number
        );
    }
}

/// A value §12.7.4.3's layout cannot spell sets Table 224's flag **and** names the field.
///
/// The entry binds a writer "if it has not provided appearance streams for all visible widget
/// annotations present in the document", so a file written with it set has something outstanding
/// in it — and the flag names no widget. [`pdf_model::view::Written::unconstructed`] does, which
/// is trap 5 on the one path where a save falls short of the clause.
///
/// The value is Arabic, which is `doc/todo/22`'s standing refusal: no face this binary carries
/// has the glyphs and §9.6.5.2's encodings have no codes for them, so the layout declines whole
/// rather than drawing the spaces and full stops of a line it cannot set.
#[test]
fn a_value_that_cannot_be_laid_out_sets_the_flag_and_names_its_field() {
    let Some(bytes) = corpus("form_two_pages.pdf") else {
        eprintln!("skipped: doc/pdf.js is not checked out");
        return;
    };
    let document = Document::open(bytes).expect("the fixture opens");
    let mut view = ViewState::of(&document);
    assert!(view.set_field(&document, "Text1", &Entered::Text("مرحبا".to_owned())) > 0);
    let written = view.save(&document).expect("the fixture can be written");
    assert_eq!(
        written.unconstructed,
        vec!["Text1".to_owned()],
        "the field whose stream this program could not produce in full"
    );

    let saved = Document::open(written.bytes).expect("what was written can be read");
    let catalog = saved.catalog().expect("a /Root");
    let form = saved.get_key(&catalog, "AcroForm");
    let flag = form
        .as_dict()
        .map(|form| saved.get_key(form, "NeedAppearances"));
    assert!(
        matches!(flag, Some(Object::Boolean(true))),
        "{flag:?} — a widget without its whole stream is what Table 224's entry is for"
    );
}

/// The same entry on an annotation a person *added* (Table 166's `/M`, §12.5.2).
///
/// The other site the date is written at, and it is the one ADR 0196 left for a host: an
/// annotation this program creates is one this program knows the modification time of, once a host
/// has said what time it is. The string is §7.9.4's grammar, `D:YYYYMMDDHHmmSSOHH'mm`.
#[test]
fn an_annotation_a_person_added_carries_the_date_a_host_stated() {
    let Some(bytes) = corpus("160F-2019.pdf") else {
        eprintln!("skipped: doc/pdf.js is not checked out");
        return;
    };
    let document = Document::open(bytes).expect("the fixture opens");
    let page = pdf_model::Pages::new(&document)
        .get(0)
        .expect("page one")
        .id
        .expect("a page reached through the tree is an object");

    let mut view = ViewState::of(&document);
    view.set_modification_time(Some(pdf_syntax::Date {
        year: 2026,
        month: 9,
        day: 21,
        hour: 8,
        minute: 15,
        second: 0,
        offset: Some(-90),
    }));
    let added = view
        .add_markup(
            &document,
            page,
            pdf_model::view::Markup::Highlight,
            [1.0, 1.0, 0.0],
            &[[100.0, 700.0, 300.0, 700.0, 100.0, 690.0, 300.0, 690.0]],
        )
        .expect("one quadrilateral is something to mark up");
    let written = view.save(&document).expect("it can be written").bytes;
    let saved = Document::open(written).expect("what was written can be read");
    assert_eq!(
        entry(&saved, added, "M")
            .as_string()
            .map(pdf_syntax::text_string),
        Some("D:20260921081500-01'30".to_owned()),
        "§7.9.4 writes the zone the host stated, in hours and minutes"
    );
}

/// A check box's `/V` and `/AS`, written by the update that changed it.
///
/// ISO 32000-2 §12.7.5.2.3: "The V entry in the field dictionary (see "Table 226 -Entries common
/// to all field dictionaries") holds a name object representing the check box's appearance state",
/// and "[t]he value of the V key shall also be the value of the AS key. If they are not equal,
/// then the value of the AS key shall be used instead of the V key to determine which appearance
/// to use." An update that wrote the value as a string and left `/AS` alone produced a file every
/// reader draws in the old state — found by saving a ticked box in all three windows and opening
/// the file again (ADR 1453).
fn a_saved_check_box(on: &str, initially: &str) -> Document {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] >> >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>".to_owned(),
        format!(
            "<< /Type /Annot /Subtype /Widget /FT /Btn /T (box) /Rect [10 10 30 30] \
             /V /{initially} /AS /{initially} /AP << /N << /Yes 5 0 R /Off 6 0 R >> >> >>"
        ),
        "<< /Type /XObject /Subtype /Form /BBox [0 0 20 20] /Length 14 >>\n\
         stream\n0 0 20 20 re f\nendstream"
            .to_owned(),
        "<< /Type /XObject /Subtype /Form /BBox [0 0 20 20] /Length 0 >>\nstream\n\nendstream"
            .to_owned(),
    ];
    // A cross-reference table the writer can extend: §7.5.6 refuses to update a file whose table
    // had to be rebuilt by scanning.
    let mut body = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (number, object) in (1_u32..).zip(&objects) {
        offsets.push(body.len());
        write!(body, "{number} 0 obj\n{object}\nendobj\n").expect("a String takes any write");
    }
    let table = body.len();
    // Six objects and the free head of the list.
    body.push_str("xref\n0 7\n0000000000 65535 f \n");
    for offset in offsets {
        writeln!(body, "{offset:010} 00000 n ").expect("a String takes any write");
    }
    write!(
        body,
        "trailer << /Root 1 0 R /Size 7 >>\nstartxref\n{table}\n%%EOF\n"
    )
    .expect("a String takes any write");
    let document = Document::open(body.into_bytes()).expect("the fixture parses");
    let mut view = ViewState::of(&document);
    assert_eq!(
        view.set_field(&document, "box", &Entered::Text(on.to_owned())),
        1
    );
    let out = view
        .save(&document)
        .expect("the fixture can be written")
        .bytes;
    Document::open(out).expect("what was written can be read")
}

/// The name an entry of object 4 holds, or `None` where it is not a name.
fn name_of(document: &Document, key: &str) -> Option<Vec<u8>> {
    let widget = ObjectId {
        number: 4,
        generation: 0,
    };
    entry(document, widget, key)
        .as_name()
        .map(|name| name.as_bytes().to_vec())
}

#[test]
fn a_ticked_check_box_is_saved_with_its_value_a_name_and_its_state_the_same() {
    let document = a_saved_check_box("Yes", "Off");
    assert_eq!(
        name_of(&document, "V"),
        Some(b"Yes".to_vec()),
        "/V is a name"
    );
    assert_eq!(
        name_of(&document, "AS"),
        Some(b"Yes".to_vec()),
        "/AS follows /V"
    );
}

#[test]
fn an_unticked_check_box_is_saved_off_in_both_entries() {
    let document = a_saved_check_box("Off", "Yes");
    assert_eq!(name_of(&document, "V"), Some(b"Off".to_vec()));
    assert_eq!(name_of(&document, "AS"), Some(b"Off".to_vec()));
}

/// One empty page and nothing else, built here so the test needs no corpus.
fn one_empty_page() -> Vec<u8> {
    let body = "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
                2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
                3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] \
                /Resources << >> /Contents 4 0 R >>\nendobj\n\
                4 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n";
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

/// An added free text annotation whose text no face this program may write covers is written
/// without an appearance **and named**, rather than written without one in silence.
///
/// §12.5.2: "A PDF writer shall include an appearance dictionary when writing or updating the
/// PDF file except for the two cases listed below", and a free text annotation is neither case,
/// so a save that cannot construct one departs from the clause and `Written::unappeared` is where
/// it says so. U+10FFFD is a private-use code point of plane 16, which no face states a glyph
/// for, so the layout declines whatever this machine holds; where a face does state one, the
/// annotation is written with its appearance and the test says so and stops (ADR 1154).
#[test]
fn an_added_note_no_face_can_set_is_named_rather_than_written_bare_in_silence() {
    let document = Document::open(one_empty_page()).expect("the fixture opens");
    let page = pdf_model::Pages::new(&document)
        .get(0)
        .expect("page one")
        .id
        .expect("a page reached through the tree is an object");
    let mut view = ViewState::of(&document);
    let added = view
        .add_free_text(
            &document,
            page,
            [20.0, 20.0, 180.0, 80.0],
            "\u{10FFFD}",
            [0.0, 0.0, 0.0],
        )
        .expect("a rectangle with area is something to write in");
    let written = view.save(&document).expect("the fixture can be written");
    let saved = Document::open(written.bytes).expect("what was written can be read");
    if entry(&saved, added, "AP").as_dict().is_some() {
        eprintln!("skipped: a face on this machine states a glyph for U+10FFFD");
        return;
    }
    assert_eq!(
        written.unappeared,
        vec![added],
        "the annotation written with no appearance is named"
    );
    assert_eq!(
        entry(&saved, added, "Contents")
            .as_string()
            .map(pdf_syntax::text_string::text_string),
        Some("\u{10FFFD}".to_owned()),
        "the text is carried for the next reader to lay out from Table 177's /DA"
    );
}

/// The content of the form `XObject` an annotation's `/AP` `/N` names, or `None` where the
/// annotation states no appearance dictionary.
fn normal_appearance_content(document: &Document, annotation: ObjectId) -> Option<Vec<u8>> {
    let appearances = entry(document, annotation, "AP");
    let normal = document.get_key(appearances.as_dict()?, "N");
    let stream = normal.as_stream()?;
    assert_eq!(
        stream
            .dict
            .get("Subtype")
            .and_then(Object::as_name)
            .and_then(|n| n.as_str()),
        Some("Form"),
        "§12.5.5: an appearance stream is a form XObject"
    );
    Some(
        document
            .decoded_stream_data(stream)
            .expect("the stream decodes")
            .to_vec(),
    )
}

/// An added free text annotation a person left empty is written with an appearance that draws
/// nothing, rather than with none.
///
/// ISO 32000-2 §12.5.2's Table 166: "A PDF writer shall include an appearance dictionary when
/// writing or updating the PDF file except for the two cases listed below" — a `/Rect` whose
/// opposite corners coincide, and a `/Subtype` of `Popup`, `Projection` or `Link`. A free text
/// annotation over a rectangle of area is neither. `add_free_text` states `/BS` with `/W 0`, so
/// with no text there is no mark at all, and the appearance that says so is an empty stream.
#[test]
fn an_added_note_left_empty_is_written_with_an_appearance_that_draws_nothing() {
    let document = Document::open(one_empty_page()).expect("the fixture opens");
    let page = pdf_model::Pages::new(&document)
        .get(0)
        .expect("page one")
        .id
        .expect("a page reached through the tree is an object");
    let mut view = ViewState::of(&document);
    let added = view
        .add_free_text(
            &document,
            page,
            [20.0, 20.0, 180.0, 80.0],
            "",
            [0.0, 0.0, 0.0],
        )
        .expect("a rectangle with area is something to write in");
    let written = view.save(&document).expect("the fixture can be written");
    assert!(
        written.unappeared.is_empty(),
        "nothing is owed: {:?}",
        written.unappeared
    );
    let saved = Document::open(written.bytes).expect("what was written can be read");
    let content = normal_appearance_content(&saved, added)
        .expect("Table 166 asks for an appearance dictionary");
    assert!(
        content.iter().all(u8::is_ascii_whitespace),
        "an empty note draws nothing: {:?}",
        String::from_utf8_lossy(&content)
    );
}

/// A free text annotation whose text a person removed keeps an appearance dictionary, and the
/// stream it names now draws nothing rather than the producer's words.
///
/// §12.5.2's Table 166 asks a writer for the dictionary, as above; Table 177's "The annotation
/// dictionary's AP entry, if present, shall take precedence over the DA entry" is why the stream
/// that drew the old text cannot be the one kept.
#[test]
fn a_note_whose_text_a_person_removed_is_written_with_an_appearance_that_draws_nothing() {
    let document = Document::open(one_empty_page()).expect("the fixture opens");
    let page = pdf_model::Pages::new(&document)
        .get(0)
        .expect("page one")
        .id
        .expect("a page reached through the tree is an object");
    let mut view = ViewState::of(&document);
    let added = view
        .add_free_text(
            &document,
            page,
            [20.0, 20.0, 180.0, 80.0],
            "old",
            [0.0, 0.0, 0.0],
        )
        .expect("a rectangle with area is something to write in");
    let first = view.save(&document).expect("the fixture can be written");
    let document = Document::open(first.bytes).expect("what was written can be read");
    let before = normal_appearance_content(&document, added).expect("the note was drawn");
    assert!(
        !before.iter().all(u8::is_ascii_whitespace),
        "the stored stream draws the old text"
    );

    let mut view = ViewState::of(&document);
    assert!(view.set_free_text(&document, added, ""));
    let written = view
        .save(&document)
        .expect("the retyped note can be written");
    assert!(
        written.unappeared.is_empty(),
        "nothing is owed: {:?}",
        written.unappeared
    );
    let saved = Document::open(written.bytes).expect("what was written can be read");
    let content = normal_appearance_content(&saved, added)
        .expect("Table 166 asks for an appearance dictionary");
    assert!(
        content.iter().all(u8::is_ascii_whitespace),
        "the note draws nothing now: {:?}",
        String::from_utf8_lossy(&content)
    );
}

/// One instant, for [`what_a_person_made_says_when_it_was_made_and_what_it_is_called`].
fn at(day: u8) -> pdf_syntax::Date {
    pdf_syntax::Date {
        year: 2026,
        month: 12,
        day,
        hour: 9,
        minute: 30,
        second: 0,
        offset: Some(0),
    }
}

/// Table 172's `/CreationDate`, "\[t]he date and time (7.9.4, "Dates") when the annotation was
/// created", and Table 166's `/NM`, "\[t]he annotation name, a text string uniquely identifying it
/// among all the annotations on its page", on each annotation a person makes: a highlight, a free
/// text box and a file put on the page. The creation date is the instant the host stated for the
/// save, which is the `/M` written beside it; a later session that retypes the box moves `/M` and
/// leaves `/CreationDate` as it was (ADR 9376). Table 167's `Print` bit is on the file's icon as on
/// the other two (ADR 9377).
#[test]
fn what_a_person_made_says_when_it_was_made_and_what_it_is_called() {
    let document = Document::open(one_empty_page()).expect("the fixture opens");
    let page = pdf_model::Pages::new(&document)
        .get(0)
        .expect("page one")
        .id
        .expect("a page reached through the tree is an object");
    let mut view = ViewState::of(&document);
    view.set_modification_time(Some(at(21)));
    let highlight = view
        .add_markup(
            &document,
            page,
            pdf_model::view::Markup::Highlight,
            [1.0, 1.0, 0.0],
            &[[10.0, 90.0, 100.0, 90.0, 10.0, 80.0, 100.0, 80.0]],
        )
        .expect("one quadrilateral is something to mark up");
    let note = view
        .add_free_text(
            &document,
            page,
            [20.0, 20.0, 180.0, 60.0],
            "Made",
            [0.0, 0.0, 0.0],
        )
        .expect("a rectangle with area is something to write in");
    view.attach(
        &document,
        pdf_model::view::Filing {
            bytes: pdf_model::attachment::filing::Payload::new(b"a,b".to_vec()),
            name: "data.csv".to_owned(),
            description: None,
            media_type: None,
            home: pdf_model::view::FilingHome::Page {
                page,
                rect: [150.0, 70.0, 170.0, 90.0],
            },
        },
    )
    .expect("nothing is filed under the name");
    let file = view
        .attached()
        .first()
        .and_then(|filed| filed.annotation)
        .expect("a page home is an annotation");
    let written = view.save(&document).expect("it can be written").bytes;
    let saved = Document::open(written).expect("what was written can be read");
    let text = |document: &Document, annotation, key| {
        entry(document, annotation, key)
            .as_string()
            .map(pdf_syntax::text_string)
    };
    let made = Some("D:20261221093000Z00'00".to_owned());
    let mut names = Vec::new();
    for annotation in [highlight, note, file] {
        assert_eq!(text(&saved, annotation, "CreationDate"), made);
        assert_eq!(text(&saved, annotation, "M"), made);
        names.push(text(&saved, annotation, "NM").expect("a name"));
    }
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), 3, "each name is its own: {names:?}");
    assert_eq!(entry(&saved, file, "F"), Object::Integer(4));

    let mut later = ViewState::of(&saved);
    later.set_modification_time(Some(at(22)));
    assert!(later.set_free_text(&saved, note, "Changed"));
    let rewritten = later.save(&saved).expect("it can be written again").bytes;
    let reopened = Document::open(rewritten).expect("what was written can be read");
    assert_eq!(text(&reopened, note, "CreationDate"), made);
    assert_eq!(
        text(&reopened, note, "M"),
        Some("D:20261222093000Z00'00".to_owned())
    );
    assert_eq!(text(&reopened, note, "NM"), text(&saved, note, "NM"));
}
