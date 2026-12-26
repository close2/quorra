//! ISO 32000-2 §12.7.8's imported form data, checked by what the page then says.
//!
//! `crates/pdf-model/src/forms_data.rs`'s own tests check what an FDF file *contains*. These
//! check the only thing that makes reading one a renderer's business: that an imported value
//! reaches §12.7.4.3's layout and changes the ink. The instrument is
//! `Interpretation::text` — the readback of what was actually drawn, accumulated by the same
//! loop that places the glyphs — because it distinguishes "the new value was laid out" from
//! "something was laid out", which counting pixels cannot.
//!
//! Trap 8 is why these are synthetic: not one of the 974 corpus documents carries an
//! import-data action, and none is shipped with an FDF file. Nothing else defends these rules.

#![expect(
    clippy::expect_used,
    reason = "a test's failure is its purpose, and these helpers run outside #[test] bodies \
              where `allow-panic-in-tests` does not reach"
)]

use std::fmt::Write as _;

use pdf_model::forms_data::FormsData;
use pdf_model::view::Entered;
use pdf_model::view::ViewState;
use pdf_syntax::Document;

/// The same builder, with the catalog's `/Names` dictionary and extra objects given.
///
/// §12.7.7's template page is object 8: outside the page tree, with no `/Parent` and no `/B`,
/// which is exactly what the clause requires of a page "not intended to be displayed".
fn form_with_a_template() -> Vec<u8> {
    let form = String::from_utf8(form()).expect("the fixture is ASCII");
    let form = form.replace(
        "/DR << /Font << /Helv 7 0 R >> >> >> >>",
        "/DR << /Font << /Helv 7 0 R >> >> >> /Names          << /Templates << /Names [(blank) 8 0 R] >> >> >>",
    );
    let template = "8 0 obj\n<< /Type /Template /MediaBox [0 0 300 150] /Resources << >>          /Contents 9 0 R >>\nendobj\n\
         9 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n";
    rebuild(&form, template)
}

/// Reassembles a fixture whose objects have changed length, keeping every object number.
fn rebuild(document: &str, extra: &str) -> Vec<u8> {
    let body: String = document
        .split_inclusive("endobj\n")
        .filter(|part| part.contains(" 0 obj"))
        .collect::<String>()
        + extra;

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

/// A one-page form with a text field, a check box, and a `/DR` naming `/Helv`.
///
/// The text field's own `/V` is `stored` and its `/DV` is `factory`, so the three statements
/// §12.7.4.3 can lay out — the file's value, §12.7.6.3's default and §12.7.8's import — are all
/// distinguishable in the readback.
fn form() -> Vec<u8> {
    let body = "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /AcroForm \
         << /Fields [5 0 R 6 0 R] /DR << /Font << /Helv 7 0 R >> >> >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] \
         /Resources << >> /Contents 4 0 R /Annots [5 0 R 6 0 R] >>\nendobj\n\
         4 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n\
         5 0 obj\n<< /Type /Annot /Subtype /Widget /Rect [20 40 180 70] /F 4 /FT /Tx \
         /T (name) /V (stored) /DV (factory) /DA (/Helv 12 Tf 0 g) >>\nendobj\n\
         6 0 obj\n<< /Type /Annot /Subtype /Widget /Rect [20 10 40 30] /F 4 /FT /Btn \
         /T (agree) /V /Off /AS /Off /MK << /BG [0.9] /CA (4) >> /DA (/Helv 0 Tf 0 g) >>\nendobj\n\
         7 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica \
         /Encoding /WinAnsiEncoding >>\nendobj\n"
        .to_owned();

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

/// The same form, with a **stored appearance stream** on the text field and no
/// `/NeedAppearances`.
///
/// The one shape [`form`] cannot exercise: a widget with no `/AP` has its appearance
/// *constructed* from the value, so a replaced value is drawn by construction. A widget that
/// states one is the case where the file's own artwork could be shown instead, and where a
/// processor that only regenerated under Table 224's flag would draw the value the field had
/// before the import.
///
/// The stream is written the way §12.7.4.3 asks a writer to write one — the variable text inside
/// a `/Tx BMC` … `EMC` region — so that the splice has a region to replace.
fn form_with_appearance() -> Vec<u8> {
    let appearance = "/Tx BMC\nBT /Helv 12 Tf 0 g 2 8 Td (stored) Tj ET\nEMC\n";
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /AcroForm \
         << /Fields [5 0 R] /DR << /Font << /Helv 7 0 R >> >> >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] \
         /Resources << >> /Contents 4 0 R /Annots [5 0 R] >>\nendobj\n\
         4 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n\
         5 0 obj\n<< /Type /Annot /Subtype /Widget /Rect [20 40 180 70] /F 4 /FT /Tx \
         /T (name) /V (stored) /DA (/Helv 12 Tf 0 g) /AP << /N 8 0 R >> >>\nendobj\n\
         6 0 obj\nnull\nendobj\n\
         7 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica \
         /Encoding /WinAnsiEncoding >>\nendobj\n\
         8 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 160 30] \
         /Resources << /Font << /Helv 7 0 R >> >> /Length {} >>\nstream\n\
         {appearance}endstream\nendobj\n",
        appearance.len()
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

/// The same form with Table 227's `ReadOnly` bit set on its text field.
fn read_only_form() -> Vec<u8> {
    let form = String::from_utf8(form()).expect("the fixture is ASCII");
    // The fixture's own offsets stay valid because the replacement is the same length.
    let with_flag = form.replace("/T (name) /V (stored)", "/Ff 1 /T (name) /V (stored)");
    assert_ne!(with_flag, form, "the fixture states the field this edits");
    rebuilt(&with_flag)
}

/// Re-writes a fixture's cross-reference table after its objects have moved.
fn rebuilt(document: &str) -> Vec<u8> {
    let body = document
        .split_once("xref\n")
        .map_or(document, |(body, _)| body);
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in body
        .trim_start_matches("%PDF-1.7\n")
        .split_inclusive("endobj\n")
    {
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

/// An FDF file with the header §12.7.8.2.2 states, the trailer §12.7.8.2.4 does, and no
/// cross-reference table — which §12.7.8.1 makes optional and which is how they are written.
fn fdf(fdf_dictionary: &str) -> Document {
    let bytes = format!(
        "%FDF-1.2\n1 0 obj\n<< /FDF {fdf_dictionary} >>\nendobj\ntrailer\n<< /Root 1 0 R >>\n%%EOF\n"
    );
    Document::open(bytes.into_bytes()).expect("an FDF file is opened by the PDF reader")
}

/// What page one draws, as the text readback and the reports beside it.
fn drawn(document: &Document, view: &ViewState) -> (String, Vec<String>) {
    let pages = pdf_model::Pages::new(document);
    let page = pages.get(0).expect("page one");
    let interpretation = pdf_model::content::interpret_with(document, &page, view);
    (
        interpretation.text.clone(),
        interpretation
            .unsupported
            .iter()
            .map(|item| format!("{item:?}"))
            .collect(),
    )
}

/// §12.7.8.3.2's one sentence, end to end: "importing a field causes the values of the entries
/// in the FDF field dictionary to replace those of the corresponding entries in the field with
/// the same fully qualified name in the target document" — and the value that replaces `/V` is
/// what §12.7.4.3 lays out.
#[test]
fn an_imported_value_is_the_one_that_is_drawn() {
    let document = Document::open(form()).expect("the fixture is a valid PDF");
    let mut view = ViewState::of(&document);
    let (before, reports) = drawn(&document, &view);
    assert!(before.contains("stored"), "the file's own /V: {before:?}");
    assert!(reports.is_empty(), "{reports:?}");

    let data = FormsData::read(&fdf("<< /Fields [ << /T (name) /V (imported) >> ] >>"))
        .expect("an FDF catalog");
    let outcome = view.import(&document, &data);
    assert_eq!(outcome.widgets, 1);
    assert!(outcome.unmatched.is_empty(), "{:?}", outcome.unmatched);

    let (after, reports) = drawn(&document, &view);
    assert!(after.contains("imported"), "{after:?}");
    assert!(!after.contains("stored"), "replaced, not added: {after:?}");
    assert!(reports.is_empty(), "{reports:?}");
}

/// The same sentence over §12.7.6.4's *other* named format: a hand-written XFDF file with two
/// fields and an `<f href>`, imported and drawn.
///
/// The two readers meet at `FormsData`, so this test asserts the one thing that would show if they
/// did not — that the value a target document draws after an XFDF import is the value the XML
/// stated, matched by §12.7.4.2's fully qualified name exactly as an FDF's is. ISO 19444-1:2019
/// section 5.6.1 is what is being exercised: importing XFDF updates the values of form fields the
/// target document already has.
#[test]
fn an_imported_xfdf_value_is_the_one_that_is_drawn() {
    let document = Document::open(form()).expect("the fixture is a valid PDF");
    let mut view = ViewState::of(&document);

    let data = pdf_model::xfdf::read(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <xfdf xmlns=\"http://ns.adobe.com/xfdf/\" xml:space=\"preserve\">\n\
         <f href=\"form.pdf\"/>\n\
         <fields>\n\
         <field name=\"name\"><value>from the XML</value></field>\n\
         <field name=\"agree\"><value>On</value></field>\n\
         </fields>\n\
         </xfdf>\n"
            .as_bytes(),
    )
    .expect("a hand-written XFDF file");
    // Section 5.6.2's `<f href>` points at the PDF document holding the form fields, which is
    // Table 246's `/F` — a name for a person and not a path this crate opens.
    assert_eq!(data.source.as_deref(), Some("form.pdf"));

    let outcome = view.import(&document, &data);
    assert_eq!(outcome.widgets, 2, "both fields reached a widget");
    assert!(outcome.unmatched.is_empty(), "{:?}", outcome.unmatched);

    let (after, reports) = drawn(&document, &view);
    assert!(after.contains("from the XML"), "{after:?}");
    assert!(!after.contains("stored"), "replaced, not added: {after:?}");
    assert!(reports.is_empty(), "{reports:?}");
}

/// The value a saved copy of the document gives the field `name`, or `None` where it states none.
fn saved_value(document: &Document, view: &ViewState) -> Option<String> {
    let written = view.save(document).expect("the view saves");
    let saved = Document::open(written.bytes).expect("the saved file opens");
    let catalog = saved.catalog().expect("the saved file has a catalog");
    let form = saved.get_key(&catalog, "AcroForm");
    let form = form.as_dict()?;
    let list = saved.get_key(form, "Fields");
    list.as_array()?.iter().find_map(|field| {
        let field = saved.resolve(field);
        let field = field.as_dict()?;
        let name = saved.get_key(field, "T");
        (name.as_string().map(pdf_syntax::text_string).as_deref() == Some("name")).then(|| {
            saved
                .get_key(field, "V")
                .as_string()
                .map(pdf_syntax::text_string)
        })?
    })
}

/// ISO 32000-2 §12.7.8.3.2 replaces "the values of the entries in the FDF field dictionary"
/// with those "of the corresponding entries" in the target field, and Table 249 makes `/V`
/// optional: an FDF field that only changes Table 227's flags states no value, so the field's
/// own value stands and only its flags change.
#[test]
fn an_fdf_field_with_only_setff_leaves_the_value_standing() {
    let document = Document::open(form()).expect("the fixture is a valid PDF");
    let mut view = ViewState::of(&document);
    let data = FormsData::read(&fdf("<< /Fields [ << /T (name) /SetFf 1 >> ] >>"))
        .expect("an FDF catalog");
    assert_eq!(view.import(&document, &data).widgets, 1);

    let (after, reports) = drawn(&document, &view);
    assert!(after.contains("stored"), "the value stands: {after:?}");
    assert!(reports.is_empty(), "{reports:?}");
    // Table 227 bit 1, ReadOnly, which the import did state: a person may no longer type.
    assert_eq!(
        view.set_field(&document, "name", &Entered::Text("typed".to_owned())),
        0,
        "the imported ReadOnly bit holds"
    );
    assert_eq!(saved_value(&document, &view).as_deref(), Some("stored"));
}

/// What a person typed is the field's value too, and an import that states no value replaces
/// none of it — whichever of Table 249's other entries it states.
#[test]
fn a_typed_value_survives_an_import_that_states_no_value() {
    for entries in ["/SetFf 4096", "/F 4", "/Opt [(a) (b)]", "/V null"] {
        let document = Document::open(form()).expect("the fixture is a valid PDF");
        let mut view = ViewState::of(&document);
        assert_eq!(
            view.set_field(&document, "name", &Entered::Text("typed".to_owned())),
            1
        );
        let data = FormsData::read(&fdf(&format!(
            "<< /Fields [ << /T (name) {entries} >> ] >>"
        )))
        .expect("an FDF catalog");
        assert_eq!(view.import(&document, &data).widgets, 1, "{entries}");
        let (after, _) = drawn(&document, &view);
        assert!(after.contains("typed"), "{entries}: {after:?}");
        assert_eq!(
            saved_value(&document, &view).as_deref(),
            Some("typed"),
            "{entries}"
        );
    }
}

/// An `/AP`-only FDF field — Table 249's push-button appearance — states no value either.
#[test]
fn an_appearance_only_import_keeps_the_value() {
    let document = Document::open(form()).expect("the fixture is a valid PDF");
    let mut view = ViewState::of(&document);
    let bytes = "%FDF-1.2\n1 0 obj\n<< /FDF << /Fields [ << /T (name) /AP << /N 2 0 R >> >> ] >> \
                 >>\nendobj\n2 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n\
                 trailer\n<< /Root 1 0 R >>\n%%EOF\n";
    let fdf = Document::open(bytes.as_bytes().to_vec()).expect("an FDF file");
    let data = FormsData::read(&fdf).expect("an FDF catalog");
    assert_eq!(view.import(&document, &data).widgets, 1);
    assert_eq!(saved_value(&document, &view).as_deref(), Some("stored"));
}

/// Two imports are two statements, and the later one replaces only what it states: a value
/// one file gave stays beside the flags the next one changes, and a reset's `/DV` stays too.
#[test]
fn a_valueless_import_keeps_an_earlier_import_and_a_reset() {
    let document = Document::open(form()).expect("the fixture is a valid PDF");
    let mut view = ViewState::of(&document);
    let first = FormsData::read(&fdf("<< /Fields [ << /T (name) /V (imported) >> ] >>"))
        .expect("an FDF catalog");
    view.import(&document, &first);
    let second = FormsData::read(&fdf("<< /Fields [ << /T (name) /SetFf 1 >> ] >>"))
        .expect("an FDF catalog");
    view.import(&document, &second);
    assert!(drawn(&document, &view).0.contains("imported"));
    assert_eq!(saved_value(&document, &view).as_deref(), Some("imported"));

    let mut view = ViewState::of(&document);
    let reset = pdf_model::action::Action::ResetForm(pdf_model::action::ResetForm {
        fields: None,
        exclude: false,
    });
    view.perform(&document, &reset);
    view.import(&document, &second);
    assert!(drawn(&document, &view).0.contains("factory"), "the /DV");
    assert_eq!(saved_value(&document, &view).as_deref(), Some("factory"));
}

/// §12.7.8.3.2's replacement is of "the values of the entries in the FDF field dictionary", one
/// dictionary at a time, so two dictionaries of one name in one file compose as two files do: the
/// second's `/SetFf` replaces the flags and leaves the first's value standing (ADR 6176).
#[test]
fn two_fields_of_one_name_in_one_file_replace_entry_by_entry() {
    let document = Document::open(form()).expect("the fixture is a valid PDF");
    let mut view = ViewState::of(&document);
    let data = FormsData::read(&fdf(
        "<< /Fields [ << /T (name) /V (imported) >> << /T (name) /SetFf 1 >> ] >>",
    ))
    .expect("an FDF catalog");
    view.import(&document, &data);
    assert!(drawn(&document, &view).0.contains("imported"));
    assert_eq!(saved_value(&document, &view).as_deref(), Some("imported"));
}

/// The way an FDF file empties a field is to state the empty value: `/V ()` is a text string
/// with no characters, and it replaces what the field held.
#[test]
fn an_empty_value_is_the_import_that_empties_a_field() {
    let document = Document::open(form()).expect("the fixture is a valid PDF");
    let mut view = ViewState::of(&document);
    let data =
        FormsData::read(&fdf("<< /Fields [ << /T (name) /V () >> ] >>")).expect("an FDF catalog");
    view.import(&document, &data);
    let (after, _) = drawn(&document, &view);
    assert!(!after.contains("stored"), "{after:?}");
    assert!(!after.contains("factory"), "{after:?}");
}

/// XFDF 3.0's `field` element has the content model `( field* | value* | (value? &
/// value-richtext?) )`, and its `value` "corresponds to the V key in the FDF field dictionary":
/// a `<field>` with no `<value>` states no `/V`, and the target's value — the file's and a
/// person's alike — stands.
#[test]
fn an_xfdf_field_with_no_value_keeps_the_target_value() {
    let xfdf = "<xfdf xmlns=\"http://ns.adobe.com/xfdf/\"><fields><field name=\"name\"/>\
                </fields></xfdf>";
    let document = Document::open(form()).expect("the fixture is a valid PDF");
    let mut view = ViewState::of(&document);
    let data = pdf_model::xfdf::read(xfdf.as_bytes()).expect("well-formed XFDF");
    view.import(&document, &data);
    assert!(drawn(&document, &view).0.contains("stored"));

    let mut view = ViewState::of(&document);
    view.set_field(&document, "name", &Entered::Text("typed".to_owned()));
    view.import(&document, &data);
    assert!(drawn(&document, &view).0.contains("typed"));
    assert_eq!(saved_value(&document, &view).as_deref(), Some("typed"));
}

/// The two clauses that replace a field's value are two statements about the same thing, so
/// the later one stands alone. A reset after an import gives the document's `/DV` back.
#[test]
fn a_reset_after_an_import_takes_the_documents_own_default() {
    let document = Document::open(form()).expect("the fixture is a valid PDF");
    let mut view = ViewState::of(&document);
    let data = FormsData::read(&fdf("<< /Fields [ << /T (name) /V (imported) >> ] >>"))
        .expect("an FDF catalog");
    view.import(&document, &data);
    assert!(drawn(&document, &view).0.contains("imported"));

    // Table 241 with no `/Fields`: "all fields in the document's interactive form are reset".
    let reset = pdf_model::action::Action::ResetForm(pdf_model::action::ResetForm {
        fields: None,
        exclude: false,
    });
    view.perform(&document, &reset);
    let (after, _) = drawn(&document, &view);
    assert!(after.contains("factory"), "the /DV: {after:?}");
    assert!(!after.contains("imported"), "{after:?}");
}

/// §12.7.8.3.2 matches "the field with the same fully qualified name", so a name this form has
/// not got imports into nothing — and is reported rather than dropped, because a caller looking
/// at both files is the only one who can say whether it is the wrong FDF or a changed form.
#[test]
fn a_name_this_form_has_not_got_is_named_rather_than_dropped() {
    let document = Document::open(form()).expect("the fixture is a valid PDF");
    let mut view = ViewState::of(&document);
    let data = FormsData::read(&fdf(
        "<< /Fields [ << /T (name) /V (here) >> << /T (nowhere) /V (x) >> ] >>",
    ))
    .expect("an FDF catalog");
    let outcome = view.import(&document, &data);
    assert_eq!(outcome.widgets, 1);
    assert_eq!(outcome.unmatched, ["nowhere"]);
    assert!(drawn(&document, &view).0.contains("here"));
}

/// Table 249's `/F` "shall replace that of the F entry in the form's corresponding annotation
/// dictionary" — so an import can hide a widget, which §12.5.3's Hidden flag decides and which
/// is a display change with no value in it at all.
#[test]
fn an_imported_annotation_flag_hides_a_widget() {
    let document = Document::open(form()).expect("the fixture is a valid PDF");
    let mut view = ViewState::of(&document);
    assert!(drawn(&document, &view).0.contains("stored"));

    // Table 167 bit 2 is Hidden; bit 3, Print, is what the fixture's own `/F 4` sets.
    let data =
        FormsData::read(&fdf("<< /Fields [ << /T (name) /SetF 2 >> ] >>")).expect("an FDF catalog");
    view.import(&document, &data);
    let (after, reports) = drawn(&document, &view);
    assert!(!after.contains("stored"), "hidden: {after:?}");
    assert!(
        reports.is_empty(),
        "a hidden annotation is not a gap: {reports:?}"
    );
}

/// §12.7.5.2.3 makes `/AS` decide a check box's state, and §12.7.6.3's argument applies to an
/// import for the same reason: the `/AS` in the file describes the state the import replaced.
/// So an imported `/V` turns the box on even though the document's `/AS` says `Off`.
#[test]
fn an_imported_check_box_answers_from_its_new_value_rather_than_the_stored_as() {
    let document = Document::open(form()).expect("the fixture is a valid PDF");
    let mut view = ViewState::of(&document);
    let stated = view.annotation(pdf_syntax::ObjectId::new(6, 0));
    assert_eq!(stated.value, pdf_model::view::FieldValue::Stored);

    let data =
        FormsData::read(&fdf("<< /Fields [ << /T (agree) /V /On >> ] >>")).expect("an FDF catalog");
    assert_eq!(view.import(&document, &data).widgets, 1);
    let (after, reports) = drawn(&document, &view);
    // A check box with no appearance stream has its mark constructed, and §12.7.5.2.3's own
    // ZapfDingbats check is what `appearance.rs` draws — read back as the character it is.
    assert!(after.contains('4'), "the check mark's own code: {after:?}");
    assert!(reports.is_empty(), "{reports:?}");
}

/// §12.7.6.4's import-data action is read rather than refused, and what it carries is a file
/// name for a caller to resolve — never a path this crate opens.
#[test]
fn an_import_data_action_names_its_file_and_its_format() {
    let document = Document::open(form()).expect("the fixture is a valid PDF");
    let mut dictionary = pdf_syntax::Dictionary::new();
    dictionary.insert(
        pdf_syntax::Name::new(b"S".to_vec()),
        pdf_syntax::Object::Name(pdf_syntax::Name::new(b"ImportData".to_vec())),
    );
    dictionary.insert(
        pdf_syntax::Name::new(b"F".to_vec()),
        pdf_syntax::Object::String(b"answers.FDF".to_vec().into()),
    );
    let actions = pdf_model::action::read(&document, &pdf_syntax::Object::Dictionary(dictionary));
    let [pdf_model::action::Action::ImportData(import)] = actions.as_slice() else {
        panic!("one import-data action, got {actions:?}");
    };
    assert_eq!(import.file, "answers.FDF");
    assert_eq!(
        import.format,
        pdf_model::action::DataFormat::Fdf,
        "§12.7.8.1's extension, whatever case the exporting platform wrote it in"
    );
}

/// §12.7.7 and §12.7.8.3.3 together: an FDF page names a template, the template names a page
/// this document already holds outside its page tree, and importing adds it.
#[test]
fn an_imported_template_adds_a_page_the_document_already_held() {
    let document = Document::open(form_with_a_template()).expect("the fixture is a valid PDF");
    assert_eq!(pdf_model::Pages::new(&document).len(), 1, "the page tree");

    let mut view = ViewState::of(&document);
    assert_eq!(view.appended_pages(), []);

    let data = FormsData::read(&fdf(
        "<< /Pages [ << /Templates [ << /TRef << /Name (blank) >> >> ] >> ] >>",
    ))
    .expect("an FDF catalog");
    let outcome = view.import(&document, &data);
    assert_eq!(outcome.pages, 1);
    assert!(outcome.refused.is_empty(), "{:?}", outcome.refused);
    assert_eq!(
        view.appended_pages(),
        [pdf_model::view::AppendedPage::Named(
            pdf_syntax::ObjectId::new(8, 0)
        )]
    );

    // §7.7.3.4's inheritance runs up `/Parent` and a template has none, so the page states its
    // own geometry and `Pages::detached` reads it from the dictionary alone.
    let pages = pdf_model::Pages::new(&document);
    let object = document.get(pdf_syntax::ObjectId::new(8, 0));
    let template = pages.detached(object.as_dict().expect("a page dictionary"));
    assert_eq!((template.width(), template.height()), (300.0, 150.0));

    // Table 252's `/TRef` names "new pages that shall be added to the target document", and the
    // save writes the page the import showed where it showed it, after the document's own: a new
    // page object, its node's `/Kids` and `/Count` (ADR 6110).
    let written = view
        .save(&document)
        .expect("the fixture can take an update");
    assert_eq!(written.unwritten_pages, 0);
    assert!(
        written.appended_without.is_empty(),
        "{:?}",
        written.appended_without
    );
    let reread = Document::open(written.bytes).expect("the written file opens");
    let pages = pdf_model::Pages::new(&reread);
    assert_eq!(pages.len(), 2, "the page is in the file");
    let added = pages.get(1).expect("the second page");
    assert_eq!((added.width(), added.height()), (300.0, 150.0));
    assert_ne!(added.id, Some(pdf_syntax::ObjectId::new(8, 0)));
    // §12.7.7: the named page "shall have an object type of Template", and it still has.
    let template = reread.get(pdf_syntax::ObjectId::new(8, 0));
    assert_eq!(
        template
            .as_dict()
            .and_then(|dict| dict.get("Type"))
            .and_then(pdf_syntax::Object::as_name)
            .map(|name| name.as_bytes().to_vec()),
        Some(b"Template".to_vec())
    );
}

/// The template of [`form_with_a_template`] with one widget, `extra` written after it.
///
/// The widget is object 10, a text field named `widget_name` that `/Fields` does not list — a
/// template is outside the page tree, so its fields are the form's only where a producer listed
/// them — with a stored appearance stream, object 11, that the save must carry as written.
fn template_with_a_widget(widget_name: &str, extra: &str) -> Document {
    let form = String::from_utf8(form_with_a_template()).expect("the fixture is ASCII");
    let form = form.replace(
        "/Resources << >>          /Contents 9 0 R >>",
        "/Resources << >> /Annots [10 0 R] /Contents 9 0 R >>",
    );
    let objects = format!(
        "10 0 obj\n<< /Type /Annot /Subtype /Widget /FT /Tx /T ({widget_name}) /V (kept) \
         /DA (/Helv 0 Tf 0 g) /Rect [0 0 10 10] /P 8 0 R /AP << /N 11 0 R >> >>\nendobj\n\
         11 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 10 10] /Length 0 >>\nstream\n\
         \nendstream\nendobj\n{extra}"
    );
    Document::open(rebuild(&form, &objects)).expect("the fixture is a valid PDF")
}

/// Imports `fdf_dictionary` into `document`, saves, and answers the written file reread.
fn imported_and_saved(document: &Document, fdf_dictionary: &str) -> Document {
    let mut view = ViewState::of(document);
    let data = FormsData::read(&fdf(fdf_dictionary)).expect("an FDF catalog");
    let outcome = view.import(document, &data);
    assert!(outcome.refused.is_empty(), "{:?}", outcome.refused);
    let written = view.save(document).expect("the fixture can take an update");
    assert_eq!(written.unwritten_pages, 0);
    assert!(
        written.appended_without.is_empty(),
        "{:?}",
        written.appended_without
    );
    Document::open(written.bytes).expect("the written file opens")
}

/// Which written page each widget of the field named `name` is on, by its Table 166 `/P`, and
/// the appearance stream its `/AP` `/N` names.
fn placed(document: &Document, name: &str) -> Vec<(usize, Option<pdf_syntax::ObjectId>)> {
    let pages = pdf_model::Pages::new(document);
    let table = pdf_model::view::widgets_by_field_name(document);
    table
        .get(name)
        .expect("the table has the field")
        .iter()
        .map(|widget| {
            let object = document.get(*widget);
            let dict = object.as_dict().expect("a widget dictionary");
            // §12.5.2: the page lists the annotation, and where its Table 166 `/P` is stated it
            // names that page.
            let page = (0..pages.len())
                .find(|index| {
                    let listed = pages
                        .get(*index)
                        .and_then(|page| page.dict.get("Annots").cloned());
                    listed
                        .map(|annots| document.resolve(&annots))
                        .as_ref()
                        .and_then(pdf_syntax::Object::as_array)
                        .is_some_and(|annots| {
                            annots.contains(&pdf_syntax::Object::Reference(*widget))
                        })
                })
                .expect("a page of the tree lists the widget");
            if let Some(stated) = dict.get("P").and_then(pdf_syntax::Object::as_reference) {
                assert_eq!(pages.get(page).and_then(|page| page.id), Some(stated));
            }
            let appearance = document
                .get_key(dict, "AP")
                .as_dict()
                .and_then(|ap| ap.get("N"))
                .and_then(pdf_syntax::Object::as_reference);
            (page, appearance)
        })
        .collect()
}

/// A template page's widget is carried onto the page the save writes: a new widget whose Table
/// 166 `/P` is the new page, a new field the form's `/Fields` lists, its appearance stream the
/// producer's own. No field of the form has its name, so Table 252's `/Rename` renames nothing
/// (ADR 6157).
#[test]
fn a_template_pages_widget_is_carried_under_its_own_name_where_no_field_has_it() {
    let document = template_with_a_widget("stamped", "");
    let reread = imported_and_saved(
        &document,
        "<< /Pages [ << /Templates [ << /TRef << /Name (blank) >> >> ] >> ] >>",
    );
    assert_eq!(pdf_model::Pages::new(&reread).len(), 2);
    let carried = placed(&reread, "stamped");
    assert_eq!(carried, [(1, Some(pdf_syntax::ObjectId::new(11, 0)))]);
    let table = pdf_model::view::widgets_by_field_name(&reread);
    let widget = table.get("stamped").expect("the carried field")[0];
    assert_ne!(widget, pdf_syntax::ObjectId::new(10, 0), "a new object");
    // The template's own widget is untouched: §12.7.7's page stays what it was.
    let original = reread.get(pdf_syntax::ObjectId::new(10, 0));
    assert_eq!(
        original
            .as_dict()
            .and_then(|dict| dict.get("P"))
            .and_then(pdf_syntax::Object::as_reference),
        Some(pdf_syntax::ObjectId::new(8, 0))
    );
}

/// The same template appended twice is two copies and two names: Table 252's default `true`
/// says "fields with such conflicting names shall be renamed to guarantee their uniqueness", and
/// the second copy's name conflicts with the first's. The renaming is this program's choice from
/// the clause's NOTE — page number, template name and ordinal prepended (ADR 6157).
#[test]
fn a_template_appended_twice_is_two_fields_under_two_names() {
    let document = template_with_a_widget("stamped", "");
    let reread = imported_and_saved(
        &document,
        "<< /Pages [ << /Templates [ << /TRef << /Name (blank) >> >> ] >> \
         << /Templates [ << /TRef << /Name (blank) >> >> ] >> ] >>",
    );
    assert_eq!(pdf_model::Pages::new(&reread).len(), 3);
    let appearance = Some(pdf_syntax::ObjectId::new(11, 0));
    assert_eq!(placed(&reread, "stamped"), [(1, appearance)]);
    assert_eq!(placed(&reread, "P2_blank_0_stamped"), [(2, appearance)]);
}

/// A template field named as a field of the document already is renamed on the first copy, and
/// the document's own field keeps its one widget and its value.
#[test]
fn a_template_field_named_as_a_document_field_is_renamed() {
    let document = template_with_a_widget("name", "");
    let reread = imported_and_saved(
        &document,
        "<< /Pages [ << /Templates [ << /TRef << /Name (blank) >> >> ] >> ] >>",
    );
    assert_eq!(placed(&reread, "name"), [(0, None)]);
    assert_eq!(
        placed(&reread, "P1_blank_0_name"),
        [(1, Some(pdf_syntax::ObjectId::new(11, 0)))]
    );
}

/// The other branch: `false` — "the fields shall not be renamed; this results in multiple fields
/// with the same name in the target document". Two copies, one name, two widgets.
#[test]
fn a_template_appended_twice_without_renaming_is_two_fields_under_one_name() {
    let document = template_with_a_widget("stamped", "");
    let reread = imported_and_saved(
        &document,
        "<< /Pages [ << /Templates [ << /TRef << /Name (blank) >> /Rename false >> ] >> \
         << /Templates [ << /TRef << /Name (blank) >> /Rename false >> ] >> ] >>",
    );
    let appearance = Some(pdf_syntax::ObjectId::new(11, 0));
    assert_eq!(
        placed(&reread, "stamped"),
        [(1, appearance), (2, appearance)]
    );
}

/// A field above the widget is carried with it, and the renaming is the root's: the copy's name
/// is the template's hierarchy under a new root partial name (§12.7.4.2).
#[test]
fn a_template_fields_hierarchy_is_carried_and_renamed_at_its_root() {
    let form = String::from_utf8(form_with_a_template()).expect("the fixture is ASCII");
    let form = form
        .replace(
            "/Resources << >>          /Contents 9 0 R >>",
            "/Resources << >> /Annots [10 0 R] /Contents 9 0 R >>",
        )
        .replace("/Fields [5 0 R 6 0 R]", "/Fields [5 0 R 6 0 R 11 0 R]");
    let document = Document::open(rebuild(
        &form,
        "10 0 obj\n<< /Type /Annot /Subtype /Widget /T (line) /Parent 11 0 R \
         /Rect [0 0 10 10] /P 8 0 R >>\nendobj\n\
         11 0 obj\n<< /T (address) /FT /Tx /Kids [10 0 R] >>\nendobj\n",
    ))
    .expect("the fixture is a valid PDF");
    let reread = imported_and_saved(
        &document,
        "<< /Pages [ << /Templates [ << /TRef << /Name (blank) >> >> ] >> ] >>",
    );
    // The template's own field is the form's, so the first copy already conflicts.
    let table = pdf_model::view::widgets_by_field_name(&reread);
    assert_eq!(
        table.get("address.line"),
        Some(&vec![pdf_syntax::ObjectId::new(10, 0)]),
        "the template's own field keeps its one widget: {:?}",
        table.keys().map(ToString::to_string).collect::<Vec<_>>()
    );
    assert_eq!(placed(&reread, "P1_blank_0_address.line"), [(1, None)]);
}

/// The `/V` the written file states for the field `name`, whose widget is its field dictionary
/// in these fixtures (§12.7.4.1's merged form); `None` where it states no string.
fn written_value(document: &Document, name: &str) -> Option<String> {
    let table = pdf_model::view::widgets_by_field_name(document);
    let widget = table.get(name).expect("the table has the field")[0];
    let object = document.get(widget);
    let dict = object.as_dict().expect("a widget dictionary");
    match document.get_key(dict, "V") {
        pdf_syntax::Object::String(bytes) => Some(pdf_syntax::text_string(&bytes)),
        _ => None,
    }
}

/// The text page `index` of `document` draws with nothing interacted with.
fn page_text(document: &Document, index: usize) -> String {
    let page = pdf_model::Pages::new(document)
        .get(index)
        .expect("the page exists");
    pdf_model::content::interpret_with(document, &page, &ViewState::of(document)).text
}

/// Table 252's `/Fields` under its default `/Rename true` are "the root fields that shall be
/// imported" *from the template*, and the field the template brings is the renamed copy: the value
/// lands on `P1_blank_0_name` with an appearance built from it (§12.7.4.3), and the document's own
/// `name`, whose name the template's conflicted with, keeps its value (ADR 6205).
#[test]
fn a_renaming_templates_field_value_is_saved_on_the_renamed_copy() {
    let document = template_with_a_widget("name", "");
    let reread = imported_and_saved(
        &document,
        "<< /Pages [ << /Templates [ << /TRef << /Name (blank) >> \
         /Fields [ << /T (name) /V (filled in) >> ] >> ] >> ] >>",
    );
    assert_eq!(
        written_value(&reread, "P1_blank_0_name").as_deref(),
        Some("filled in")
    );
    assert_eq!(written_value(&reread, "name").as_deref(), Some("stored"));
    let carried = placed(&reread, "P1_blank_0_name");
    assert_eq!(carried.len(), 1, "one carried widget: {carried:?}");
    assert_eq!(carried[0].0, 1, "on the appended page");
    assert_ne!(
        carried[0].1,
        Some(pdf_syntax::ObjectId::new(11, 0)),
        "the producer's stream drew the template's old value"
    );
    assert!(page_text(&reread, 1).contains("filled in"));
    assert!(!page_text(&reread, 0).contains("filled in"));
}

/// The same template appended twice, each FDF page stating its own value: each value is its own
/// copy's, in the saved file and on the screen alike — the two pages draw one template widget, so
/// the screen's value is the appended page's and not the widget's (ADR 6205).
#[test]
fn a_template_appended_twice_keeps_each_pages_value() {
    let document = template_with_a_widget("stamped", "");
    let fdf_dictionary = "<< /Pages [ \
         << /Templates [ << /TRef << /Name (blank) >> /Fields [ << /T (stamped) /V (first) >> ] >> ] >> \
         << /Templates [ << /TRef << /Name (blank) >> /Fields [ << /T (stamped) /V (second) >> ] >> ] >> ] >>";
    let mut view = ViewState::of(&document);
    let data = FormsData::read(&fdf(fdf_dictionary)).expect("an FDF catalog");
    let outcome = view.import(&document, &data);
    assert!(outcome.refused.is_empty(), "{:?}", outcome.refused);
    assert_eq!(outcome.widgets, 2, "one copy's widget per appended page");
    let pages = view.pages_of(&document);
    let file = pdf_model::Pages::new(&document).len();
    let shown = |offset: usize| {
        let page = pages
            .get(file.saturating_add(offset))
            .expect("an appended page");
        pdf_model::content::interpret_with(&document, &page, &view).text
    };
    assert!(shown(0).contains("first") && !shown(0).contains("second"));
    assert!(shown(1).contains("second") && !shown(1).contains("first"));

    let reread = imported_and_saved(&document, fdf_dictionary);
    assert_eq!(written_value(&reread, "stamped").as_deref(), Some("first"));
    assert_eq!(
        written_value(&reread, "P2_blank_0_stamped").as_deref(),
        Some("second")
    );
    assert!(page_text(&reread, 1).contains("first"));
    assert!(page_text(&reread, 2).contains("second"));
    // The template's own widget keeps the value it had: §12.7.7's page stays what it was.
    let original = reread.get(pdf_syntax::ObjectId::new(10, 0));
    assert_eq!(
        original.as_dict().and_then(|dict| dict.get("V")),
        Some(&pdf_syntax::Object::String(b"kept".to_vec().into()))
    );
}

/// A name in a renaming template's `/Fields` that the template holds no field under is imported
/// nowhere: the entry describes a field the template brings, and applying it to the document's
/// field of that name is what `true` exists to prevent. It is named, not dropped.
#[test]
fn a_renaming_templates_field_the_template_lacks_is_named() {
    let document = template_with_a_widget("stamped", "");
    let mut view = ViewState::of(&document);
    let data = FormsData::read(&fdf(
        "<< /Pages [ << /Templates [ << /TRef << /Name (blank) >> \
         /Fields [ << /T (name) /V (elsewhere) >> ] >> ] >> ] >>",
    ))
    .expect("an FDF catalog");
    let outcome = view.import(&document, &data);
    assert_eq!(outcome.widgets, 0);
    assert_eq!(outcome.refused.len(), 1, "{:?}", outcome.refused);
    assert!(outcome.refused[0].contains("name"), "{:?}", outcome.refused);
    let (after, _) = drawn(&document, &view);
    assert!(!after.contains("elsewhere"), "{after:?}");
}

/// A carried field with a calculation action joins Table 224's `/CO` beside the field it was
/// copied from: Table 224 requires the entry where any field's additional actions hold a `C`
/// entry, and the copy's do.
#[test]
fn a_carried_field_that_calculates_joins_the_calculation_order() {
    let form = String::from_utf8(form_with_a_template()).expect("the fixture is ASCII");
    let form = form
        .replace(
            "/Resources << >>          /Contents 9 0 R >>",
            "/Resources << >> /Annots [10 0 R] /Contents 9 0 R >>",
        )
        .replace(
            "/Fields [5 0 R 6 0 R]",
            "/Fields [5 0 R 6 0 R 10 0 R] /CO [10 0 R]",
        );
    let document = Document::open(rebuild(
        &form,
        "10 0 obj\n<< /Type /Annot /Subtype /Widget /FT /Tx /T (total) /Rect [0 0 10 10] \
         /AA << /C << /S /JavaScript /JS (event.value = 1;) >> >> >>\nendobj\n",
    ))
    .expect("the fixture is a valid PDF");
    let reread = imported_and_saved(
        &document,
        "<< /Pages [ << /Templates [ << /TRef << /Name (blank) >> >> ] >> ] >>",
    );
    assert_eq!(placed(&reread, "P1_blank_0_total"), [(1, None)]);
    let copy = pdf_model::view::widgets_by_field_name(&reread)
        .get("P1_blank_0_total")
        .expect("the copy")[0];
    let catalog = reread.catalog().expect("a catalog");
    let acro = reread.get_key(&catalog, "AcroForm");
    let order = reread.get_key(acro.as_dict().expect("a form"), "CO");
    assert_eq!(
        order.as_array().map(<[pdf_syntax::Object]>::to_vec),
        Some(vec![
            pdf_syntax::Object::Reference(pdf_syntax::ObjectId::new(10, 0)),
            pdf_syntax::Object::Reference(copy),
        ])
    );
}

/// Two answers and they are not the same answer: a template in another file is a **question**,
/// and a name this document does not have is a refusal.
///
/// Table 253 divides them itself — `/F` is "[t]he file containing the named page", and a `/TRef`
/// with no `/F` names a page of the document being read. So the first waits for a host and the
/// second cannot be answered by anybody. ADR 1239.
#[test]
fn a_template_this_document_cannot_reach_is_named() {
    let document = Document::open(form_with_a_template()).expect("the fixture is a valid PDF");
    let mut view = ViewState::of(&document);
    let data = FormsData::read(&fdf("<< /Pages [ << /Templates [ \
         << /TRef << /Name (blank) /F (library.pdf) >> >> \
         << /TRef << /Name (absent) >> >> ] >> ] >>"))
    .expect("an FDF catalog");
    let outcome = view.import(&document, &data);
    assert_eq!(outcome.pages, 0);
    assert_eq!(outcome.refused.len(), 1, "{:?}", outcome.refused);
    assert!(outcome.refused[0].contains("names no page absent"));
    assert_eq!(outcome.awaiting.len(), 1, "{:?}", outcome.awaiting);
    assert!(outcome.awaiting[0].contains("library.pdf"));
    assert_eq!(view.file_awaited(), Some("library.pdf"));
    assert_eq!(view.appended_pages(), []);
}

/// Table 253's `/F` end to end: the import asks for the file, a caller supplies it, and the page
/// is added to the document — copied, so that it names nothing of the file it came from.
///
/// §12.7.8.3.3, Table 253:
///
/// > The file containing the named page. If this entry is absent, it shall be assumed that the
/// > page resides in the associated PDF file.
///
/// ADR 1239.
#[test]
fn a_template_in_another_file_is_supplied_and_added() {
    let document = Document::open(form_with_a_template()).expect("the fixture is a valid PDF");
    let library = Document::open(library("elsewhere")).expect("the second file is a valid PDF");
    let mut view = ViewState::of(&document);
    let data = FormsData::read(&fdf(
        "<< /Pages [ << /Templates [ << /TRef << /Name (stamp) /F (library.pdf) >> >> ] >> ] >>",
    ))
    .expect("an FDF catalog");
    let outcome = view.import(&document, &data);
    assert_eq!(outcome.pages, 0, "nothing is added before the file arrives");
    assert_eq!(view.file_awaited(), Some("library.pdf"));

    let supplied = view.supply_named_pages(&document, "library.pdf", &library);
    assert_eq!(supplied.pages, 1, "{:?}", supplied.refused);
    assert!(supplied.refused.is_empty(), "{:?}", supplied.refused);
    assert_eq!(view.file_awaited(), None, "nothing is left outstanding");

    let [pdf_model::view::AppendedPage::Named(page)] = view.appended_pages() else {
        panic!("one page of the document, got {:?}", view.appended_pages());
    };
    // The file has no such object, and says so still: what came is beside it (ADR 10082).
    assert!(page.number >= document.xref().next_object_number());
    assert!(document.get(*page).is_null());
    let standing = standing(&document, &view);
    assert!(standing.get(*page).as_dict().is_some());

    // The marks are the other producer's, drawn through the page this import added.
    let built = view
        .pages_of(&standing)
        .get(pdf_model::Pages::new(&standing).len())
        .expect("the page");
    let interpretation = pdf_model::content::interpret_with(&standing, &built, &view);
    assert!(
        interpretation.text.contains("elsewhere"),
        "{:?}",
        interpretation.text
    );

    // And the save writes it: §7.3.8.1 makes its carried content stream an object of its own, and
    // the page drawn from the file shows the other producer's text (ADR 6110).
    let written = view
        .save(&document)
        .expect("the fixture can take an update");
    assert_eq!(written.unwritten_pages, 0);
    let reread = Document::open(written.bytes).expect("the written file opens");
    let pages = pdf_model::Pages::new(&reread);
    assert_eq!(pages.len(), 2, "the carried page is in the file");
    let added = pages.get(1).expect("the second page");
    let drawn = pdf_model::interpret(&reread, &added);
    assert!(drawn.text.contains("elsewhere"), "{:?}", drawn.text);
}

/// A template's fields that arrive with the second file change values, and Table 224's `/CO`
/// is "the calculation order in which their values will be recalculated when the value of any
/// field changes" — so the supply recalculates, exactly as an import whose template is in this
/// file does (ADR 1239).
#[test]
fn a_template_in_another_file_recalculates_once_its_fields_arrive() {
    let form = String::from_utf8(form_with_a_template()).expect("the fixture is ASCII");
    let form = form
        .replace(
            "/Fields [5 0 R 6 0 R]",
            "/Fields [5 0 R 6 0 R 10 0 R] /CO [10 0 R]",
        )
        .replace("/Annots [5 0 R 6 0 R]", "/Annots [5 0 R 6 0 R 10 0 R]");
    let copy = "10 0 obj\n<< /Type /Annot /Subtype /Widget /Rect [100 10 180 30] /F 4 /FT /Tx \
         /T (copy) /DA (/Helv 12 Tf 0 g) /AA << /C << /S /JavaScript \
         /JS (AFSimple_Calculate\\(\"SUM\", [\"name\"]\\)) >> >> >>\nendobj\n";
    let document = Document::open(rebuild(&form, copy)).expect("the fixture is a valid PDF");
    let library = Document::open(library("elsewhere")).expect("the second file is a valid PDF");
    let mut view = ViewState::of(&document);
    let data = FormsData::read(&fdf(
        "<< /Pages [ << /Templates [ << /TRef << /Name (stamp) /F (library.pdf) >> \
         /Rename false /Fields [ << /T (name) /V (7) >> ] >> ] >> ] >>",
    ))
    .expect("an FDF catalog");
    view.import(&document, &data);
    let value =
        |view: &ViewState, name: &str| view.field_value(&document, name).map(|shown| shown.text);
    assert_ne!(
        value(&view, "name").as_deref(),
        Some("7"),
        "not before the file"
    );

    let supplied = view.supply_named_pages(&document, "library.pdf", &library);
    assert_eq!(supplied.widgets, 1, "{:?}", supplied.refused);
    assert_eq!(value(&view, "name").as_deref(), Some("7"));
    assert_eq!(
        value(&view, "copy").as_deref(),
        Some("7"),
        "the calculation order ran after the supplied value"
    );
}

/// A file nobody supplies is named rather than forgotten (trap 5).
#[test]
fn a_template_in_another_file_that_is_not_supplied_is_named() {
    let document = Document::open(form_with_a_template()).expect("the fixture is a valid PDF");
    let mut view = ViewState::of(&document);
    let data = FormsData::read(&fdf(
        "<< /Pages [ << /Templates [ << /TRef << /Name (stamp) /F (library.pdf) >> >> ] >> ] >>",
    ))
    .expect("an FDF catalog");
    view.import(&document, &data);
    let said = view.decline_named_pages("library.pdf", "was not supplied");
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains("library.pdf"), "{said:?}");
    assert!(said[0].contains("stamp"), "{said:?}");
    assert_eq!(view.file_awaited(), None);
    assert_eq!(view.appended_pages(), []);
}

/// `document` as it is read once `view` holds what a second file brought.
fn standing(document: &Document, view: &ViewState) -> Document {
    view.document_with_supplement(document)
        .expect("a page of a second file was supplied")
}

/// The one page an import added, as the window draws it and as the saved file holds it.
///
/// The two are one page, and Table 31's geometry is part of what was shown.
fn drawn_and_saved(document: &Document, view: &ViewState) -> [pdf_model::page::Page; 2] {
    let standing = document.supplemented(view.supplement().cloned());
    let drawn = view
        .pages_of(&standing)
        .get(pdf_model::Pages::new(&standing).len())
        .expect("the page is drawn");
    let written = view.save(document).expect("the fixture can take an update");
    assert_eq!(written.unwritten_pages, 0);
    let reread = Document::open(written.bytes).expect("the written file opens");
    let pages = pdf_model::Pages::new(&reread);
    let saved = pages
        .get(pages.len().saturating_sub(1))
        .expect("the last page");
    [drawn, saved]
}

/// The form with a template, its root node stating a rotation and a crop its own page sets aside.
fn form_under_a_turned_root() -> String {
    String::from_utf8(form_with_a_template())
        .expect("the fixture is ASCII")
        .replace(
            "/Kids [3 0 R] /Count 1",
            "/Kids [3 0 R] /Count 1 /Rotate 90 /CropBox [0 0 50 50]",
        )
        .replace(
            "/MediaBox [0 0 200 100]",
            "/MediaBox [0 0 200 100] /CropBox [0 0 200 100] /Rotate 0",
        )
}

/// ISO 32000-2 §7.7.3.4: "If the attribute is optional and no inherited value is specified, the
/// default value shall be used." A §12.7.7 template has no `/Parent`, so one stating no `/Rotate`
/// and no `/CropBox` is upright on its whole medium, on screen and in the file, whatever the node
/// it is written under states.
#[test]
fn a_saved_template_page_is_not_turned_or_cropped_by_the_tree_it_joins() {
    let document = Document::open(rebuild(&form_under_a_turned_root(), ""))
        .expect("the fixture is a valid PDF");
    let mut view = ViewState::of(&document);
    let data = FormsData::read(&fdf(
        "<< /Pages [ << /Templates [ << /TRef << /Name (blank) >> >> ] >> ] >>",
    ))
    .expect("an FDF catalog");
    assert_eq!(view.import(&document, &data).pages, 1);
    for page in drawn_and_saved(&document, &view) {
        assert_eq!(page.rotate, 0);
        assert_eq!(page.crop_box, [0.0, 0.0, 300.0, 150.0]);
    }
}

/// The same for a template of a second file, whose tree is not this one either.
#[test]
fn a_saved_page_of_another_file_is_not_turned_by_the_tree_it_joins() {
    let document = Document::open(rebuild(&form_under_a_turned_root(), ""))
        .expect("the fixture is a valid PDF");
    let library = Document::open(library("elsewhere")).expect("the second file is a valid PDF");
    let view = supplied(&document, &library);
    for page in drawn_and_saved(&document, &view) {
        assert_eq!(page.rotate, 0);
        assert_eq!(page.crop_box, [0.0, 0.0, 160.0, 30.0]);
    }
}

/// §7.7.3.4's inheritance runs up `/Parent`, and a page §12.7.7's `/Pages` tree names has one: it
/// is shown added as it is shown where it stands, turned and measured by its node.
#[test]
fn an_added_page_of_the_tree_keeps_what_it_inherits() {
    let form = String::from_utf8(form_with_a_template())
        .expect("the fixture is ASCII")
        .replace("<< /Templates <<", "<< /Pages <<")
        .replace(
            "/Kids [3 0 R] /Count 1",
            "/Kids [3 0 R 8 0 R] /Count 2 /Rotate 90 /MediaBox [0 0 300 150]",
        )
        .replace(
            "/Type /Template /MediaBox [0 0 300 150]",
            "/Type /Page /Parent 2 0 R",
        );
    assert!(form.contains("<< /Pages <<") && form.contains("/Type /Page /Parent 2 0 R /R"));
    let document = Document::open(rebuild(&form, "")).expect("the fixture is a valid PDF");
    let mut view = ViewState::of(&document);
    let data = FormsData::read(&fdf(
        "<< /Pages [ << /Templates [ << /TRef << /Name (blank) >> >> ] >> ] >>",
    ))
    .expect("an FDF catalog");
    assert_eq!(view.import(&document, &data).pages, 1);
    for page in drawn_and_saved(&document, &view) {
        assert_eq!(page.rotate, 90);
        assert_eq!(page.media_box, [0.0, 0.0, 300.0, 150.0]);
    }
}

/// ISO 32000-2 §7.7.3.3's Table 31 makes `/UserUnit` "the size of default user space units", so a
/// page of unit 2 carried without it is half as wide; and `/TrimBox` is "the intended dimensions
/// of the finished page after trimming", which the page alone states.
#[test]
fn a_page_of_another_file_keeps_its_unit_and_its_boundaries() {
    let document = Document::open(form_with_a_template()).expect("the fixture is a valid PDF");
    let sized = String::from_utf8(library("elsewhere"))
        .expect("the fixture is ASCII")
        .replace(
            "/MediaBox [0 0 160 30]",
            "/MediaBox [0 0 160 30] /UserUnit 2 /TrimBox [5 5 155 25]",
        );
    let library = Document::open(rebuild(&sized, "")).expect("the second file is a valid PDF");
    let view = supplied(&document, &library);
    for page in drawn_and_saved(&document, &view) {
        assert_eq!(page.user_unit.to_bits(), 2.0_f32.to_bits());
        assert_eq!(page.trim_box, [5.0, 5.0, 155.0, 25.0]);
    }
}

/// Two templates on one page make the first one's page, so its unit is the page's.
#[test]
fn a_page_two_templates_serve_keeps_the_first_one_s_unit() {
    let form = String::from_utf8(form_with_a_template())
        .expect("the fixture is ASCII")
        .replace(
            "/Type /Template /MediaBox [0 0 300 150]",
            "/Type /Template /UserUnit 2 /MediaBox [0 0 300 150]",
        );
    let document = Document::open(rebuild(&form, "")).expect("the fixture is a valid PDF");
    let mut view = ViewState::of(&document);
    let data = FormsData::read(&fdf(
        "<< /Pages [ << /Templates [ << /TRef << /Name (blank) >> >> \
         << /TRef << /Name (blank) >> >> ] >> ] >>",
    ))
    .expect("an FDF catalog");
    assert_eq!(view.import(&document, &data).pages, 1);
    for page in drawn_and_saved(&document, &view) {
        assert_eq!(page.user_unit.to_bits(), 2.0_f32.to_bits());
    }
}

/// `document`'s view after an import whose one template is in a second file, and that file handed
/// over.
fn supplied(document: &Document, library: &Document) -> ViewState {
    let mut view = ViewState::of(document);
    let data = FormsData::read(&fdf(
        "<< /Pages [ << /Templates [ << /TRef << /Name (stamp) /F (library.pdf) >> >> ] >> ] >>",
    ))
    .expect("an FDF catalog");
    view.import(document, &data);
    let outcome = view.supply_named_pages(document, "library.pdf", library);
    assert_eq!(outcome.pages, 1, "{:?}", outcome.refused);
    view
}

/// A second PDF whose §12.7.7 `/Templates` tree names one page, for Table 253's `/F` to point at.
///
/// Its template's `/Resources` name the font by **reference**, which is the entry that makes the
/// copy do something: a carried page whose `/Font` still named object 6 of this file would draw
/// nothing in the document it crossed into.
fn library(text: &str) -> Vec<u8> {
    let marks = format!("BT /Helv 12 Tf 0 g 2 8 Td ({text}) Tj ET\n");
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R \
         /Names << /Templates << /Names [(stamp) 5 0 R] >> >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Resources << >> \
         /Contents 4 0 R >>\nendobj\n\
         4 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n\
         5 0 obj\n<< /Type /Template /MediaBox [0 0 160 30] \
         /Resources << /Font << /Helv 6 0 R >> >> /Contents 7 0 R >>\nendobj\n\
         6 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica \
         /Encoding /WinAnsiEncoding >>\nendobj\n\
         7 0 obj\n<< /Length {} >>\nstream\n{marks}endstream\nendobj\n",
        marks.len()
    );
    rebuilt(&format!("%PDF-1.7\n{body}"))
}

/// A value this program replaced makes a *stored* appearance stale, whatever Table 224 says.
///
/// §12.7.2 obliges the file to keep its appearance "consistent with the object's current value
/// as a field", and the file kept it — the stream matches the `/V` the file states. What breaks
/// the promise is the import, and at that point drawing the stored stream would show a value the
/// field no longer has. Regenerating only under `/NeedAppearances` would leave an imported value
/// unseen on every document that states an appearance and not that flag (ADR 0120).
#[test]
fn a_replaced_value_is_drawn_even_where_the_file_stores_an_appearance() {
    let document = Document::open(form_with_appearance()).expect("the fixture is a valid PDF");
    let mut view = ViewState::of(&document);
    let (before, reports) = drawn(&document, &view);
    assert!(
        before.contains("stored"),
        "the file's own artwork: {before:?}"
    );
    assert!(reports.is_empty(), "{reports:?}");

    let data = FormsData::read(&fdf("<< /Fields [ << /T (name) /V (imported) >> ] >>"))
        .expect("an FDF catalog");
    assert_eq!(view.import(&document, &data).widgets, 1);

    let (after, reports) = drawn(&document, &view);
    assert!(after.contains("imported"), "{after:?}");
    assert!(
        !after.contains("stored"),
        "spliced, not added to: {after:?}"
    );
    assert!(reports.is_empty(), "{reports:?}");
}

/// Table 227's `ReadOnly` flag refuses a *person*, and not the document's own actions.
///
/// ISO 32000-2 §12.7.4.1, Table 227, bit 1:
///
/// > If set, an interactive PDF processor shall not allow a user to change the value of the
/// > field.
///
/// The distinction is the whole of the flag: §12.7.6.3's reset and §12.7.8's import are the
/// document changing its own value and neither is a user, so both still apply. Only
/// `ViewState::set_field` — what somebody typed — is refused.
#[test]
fn a_read_only_field_refuses_a_person_and_not_an_import() {
    let document = Document::open(read_only_form()).expect("the fixture is a valid PDF");
    let mut view = ViewState::of(&document);

    assert_eq!(
        view.set_field(&document, "name", &Entered::Text("typed".to_owned())),
        0
    );
    let (after, _) = drawn(&document, &view);
    assert!(!after.contains("typed"), "{after:?}");
    assert!(
        after.contains("stored"),
        "the file's own value stands: {after:?}"
    );

    let data = FormsData::read(&fdf("<< /Fields [ << /T (name) /V (imported) >> ] >>"))
        .expect("an FDF catalog");
    assert_eq!(view.import(&document, &data).widgets, 1);
    let (after, _) = drawn(&document, &view);
    assert!(after.contains("imported"), "{after:?}");
}

/// A parser/policy fixture for §12.7.5.5's `/Lock` actions and optional `/P`.
///
/// `action` is Table 236's `/Action`, `fields` supplies the names, and `signed` selects
/// whether `/V` is present. The present value is deliberately only a signature stub:
/// its `/ByteRange` is not meaningful and it has no `/Contents`. These tests establish
/// how that stub is classified, not that a genuinely signed field activates a lock.
/// `signature_field_lock_spec_audit` supplies the independently verified `CAdES` witness;
/// viewer-core's `signed_field_lock_spec_audit` checks actual edit refusal and controls.
fn form_locking(action: &str, fields: &[&str], signed: bool, permission: Option<i64>) -> Vec<u8> {
    let form = String::from_utf8(form()).expect("the fixture is ASCII");
    let with_field = form.replace("/Fields [5 0 R 6 0 R]", "/Fields [5 0 R 6 0 R 8 0 R]");
    assert_ne!(with_field, form, "the fixture states a field list");
    let mut names = String::new();
    for name in fields {
        let _ = write!(names, "({name}) ");
    }
    let value = if signed { "/V 9 0 R " } else { "" };
    // Table 236's `/P`, where the caller states one: the entry is optional and "[t]here is no
    // default value", so a fixture without it is a lock that states no permission rather than one
    // that states a permissive level.
    let permission = permission.map_or_else(String::new, |level| format!("/P {level} "));
    let objects = format!(
        "8 0 obj\n<< /Type /Annot /Subtype /Widget /Rect [0 0 0 0] /F 4 /FT /Sig \
         /T (sig) {value}/Lock 10 0 R >>\nendobj\n\
         9 0 obj\n<< /Type /Sig /ByteRange [0 100 200 300] >>\nendobj\n\
         10 0 obj\n<< /Type /SigFieldLock /Action /{action} {permission}/Fields [{names}] >>\n\
         endobj\n"
    );
    let body = with_field
        .split_once("xref\n")
        .map_or(with_field.as_str(), |(body, _)| body);
    rebuilt(&format!("{body}{objects}"))
}

/// §12.7.5.5's signature field lock, in all three of Table 236's actions and unsigned.
///
/// The clause states the prohibition in prose and the vocabulary in the table, and the two are
/// worded differently — the table's column says the fields "should be locked" and the sentence
/// under it, about the lock dictionary, is a `shall`:
///
/// > contains the names of form fields whose values shall no longer be changed after this
/// > signature has been signed.
///
/// **Nothing in the corpus states one**, which is trap 8's shape and why this is a hand-built
/// file: six of the 974 documents carry a signature and none of the six carries a `/Lock`. So the
/// fixture exercises each action as a parser/policy control. The genuine signature and
/// public edit controls now live in the separate spec-audit tests named above.
///
/// The last case is the clause's own condition rather than the table's, and it is the one a
/// reader is most likely to get wrong: an *unsigned* signature field with a `/Lock` locks
/// nothing. §12.7.5.5's NOTE 1 says what such a field is for — it "can also hold information
/// needed later when the actual signing takes place" — so the entry is an instruction to the
/// signer until there is a signature to have been signed.
#[test]
fn a_signed_signature_field_locks_the_fields_its_lock_names() {
    use pdf_model::restriction::{Operation, Restriction, asserted};

    let locked = vec![Restriction::FieldLocked];

    // Include: "All fields specified in Fields".
    let include =
        Document::open(form_locking("Include", &["name"], true, None)).expect("a valid PDF");
    assert_eq!(
        asserted(&include, Operation::FillInForm, Some("name"), None),
        locked
    );
    assert_eq!(
        asserted(&include, Operation::FillInForm, Some("agree"), None),
        Vec::new()
    );
    // The lock is about a field's *value*; §12.7.5.5 says nothing about annotating.
    assert_eq!(
        asserted(&include, Operation::Annotate, Some("name"), None),
        Vec::new()
    );

    // All: "All fields in the document".
    let all = Document::open(form_locking("All", &[], true, None)).expect("a valid PDF");
    for field in ["name", "agree", "sig"] {
        assert_eq!(
            asserted(&all, Operation::FillInForm, Some(field), None),
            locked,
            "{field} is a field in the document"
        );
    }

    // Exclude: "All fields except those specified in Fields".
    let exclude =
        Document::open(form_locking("Exclude", &["name"], true, None)).expect("a valid PDF");
    assert_eq!(
        asserted(&exclude, Operation::FillInForm, Some("name"), None),
        Vec::new()
    );
    assert_eq!(
        asserted(&exclude, Operation::FillInForm, Some("agree"), None),
        locked
    );

    // A name Table 236 does not define states nothing this clause defines, and a lock is not
    // guessed at: falling back to `All` would close a document on a word the standard does not
    // use.
    let unknown = Document::open(form_locking("Everything", &[], true, None)).expect("a valid PDF");
    assert_eq!(
        asserted(&unknown, Operation::FillInForm, Some("name"), None),
        Vec::new()
    );

    // And the condition the clause states: the same lock, on a field nobody has signed.
    let unsigned = Document::open(form_locking("All", &[], false, None)).expect("a valid PDF");
    assert_eq!(
        asserted(&unsigned, Operation::FillInForm, Some("name"), None),
        Vec::new(),
        "a /Lock binds after this signature has been signed, and this one has not"
    );
}

/// §12.7.5.5's Table 236 `/P`, which is the same dictionary's statement about the *document*.
///
/// The entry opens "[t]he access permissions granted for this document" and says what they reach:
///
/// > The new permission applies to any incremental changes to the document following the signature
/// > of which this key is part.
///
/// §7.5.6's incremental update is what this program appends when a person fills a field in, adds an
/// annotation or attaches a file, so the entry binds this reader and not only a validator. Its
/// three values are Table 257's, so `certification_permits` asks one question of either and the
/// levels part company where that table parts them: 2 permits form filling and not annotating.
///
/// **Calibrated against the reading it replaces** (trap 13): every assertion below that names a
/// restriction fails if `field_lock_permissions` answers `None`, and every one that names none
/// fails if it answers the level unconditionally — so the test cannot pass by the entry being
/// ignored, which is what it was until ADR 1156.
///
/// Nothing in the corpus curated here states a `/P`; `examples/absence_audit --crawl` found 28 of
/// 65 944 crawled documents that do, every one of them `/P` 1 (ADR 0502). So this is a hand-built
/// witness beside that population, which is trap 8's shape.
#[test]
fn a_signed_locks_permission_entry_states_what_may_still_be_changed() {
    use pdf_model::restriction::{Operation, Restriction, asserted};
    use pdf_signature::signature::Modification;

    // `/P` 1: "No changes to the document are permitted".
    let final_document =
        Document::open(form_locking("Include", &["name"], true, Some(1))).expect("a valid PDF");
    for operation in [
        Operation::FillInForm,
        Operation::Annotate,
        Operation::Modify,
    ] {
        assert!(
            asserted(&final_document, operation, Some("agree"), None).contains(
                &Restriction::LockPermission {
                    level: Modification::None
                }
            ),
            "{operation:?} is a change to the document and /P 1 permits none"
        );
    }
    // And the two the entry's own levels say are not changes to the document at all — the same
    // reading `certification_permits` takes of Table 257, because the two tables state the three
    // levels in the same words.
    for operation in [Operation::Print, Operation::Extract] {
        assert_eq!(
            asserted(&final_document, operation, None, None),
            Vec::new(),
            "{operation:?} changes nothing, so no level of /P withholds it"
        );
    }

    // `/P` 2: "Permitted changes shall be filling in forms, instantiating page templates, and
    // signing". Annotating is the operation that parts company from form filling here, which is
    // the whole of why the level is carried rather than answered yes or no.
    let forms_only =
        Document::open(form_locking("Include", &["name"], true, Some(2))).expect("a valid PDF");
    assert_eq!(
        asserted(&forms_only, Operation::Annotate, None, None),
        vec![Restriction::LockPermission {
            level: Modification::FormFilling
        }]
    );
    assert_eq!(
        asserted(&forms_only, Operation::FillInForm, Some("agree"), None),
        Vec::new(),
        "filling a field the /Fields list does not name is what /P 2 permits"
    );
    // The two statements of one dictionary, both arriving: the lock names `name` and the `/P`
    // permits form filling, so filling *that* field is refused by the selection alone.
    assert_eq!(
        asserted(&forms_only, Operation::FillInForm, Some("name"), None),
        vec![Restriction::FieldLocked]
    );

    // `/P` 3 adds "annotation creation, deletion, and modification", so nothing this window does
    // to a page is withheld by it — and the entry says a document with no author signature is at
    // 3 already, which is why this has to be the arm that withholds nothing.
    let annotatable =
        Document::open(form_locking("Include", &["name"], true, Some(3))).expect("a valid PDF");
    assert_eq!(
        asserted(&annotatable, Operation::Annotate, None, None),
        Vec::new()
    );

    // A value outside 1..=3 states no level: refusing on a number Table 236 does not define would
    // let a malformed integer lock a document a person is entitled to change, which is the reading
    // `Modification::Unknown` already gets of Table 257.
    let malformed =
        Document::open(form_locking("Include", &["name"], true, Some(7))).expect("a valid PDF");
    assert_eq!(
        asserted(&malformed, Operation::Annotate, None, None),
        Vec::new()
    );

    // The condition is the lock's own, and it is the clause's: "after this signature has been
    // signed". An unsigned signature field's `/Lock` states a permission nobody has granted yet.
    let unsigned =
        Document::open(form_locking("Include", &["name"], false, Some(1))).expect("a valid PDF");
    assert_eq!(
        asserted(&unsigned, Operation::Annotate, None, None),
        Vec::new()
    );

    // And the calibration in the other direction: the same fixture with no `/P` at all, which is
    // what every assertion above is compared against.
    let silent =
        Document::open(form_locking("Include", &["name"], true, None)).expect("a valid PDF");
    for operation in [
        Operation::FillInForm,
        Operation::Annotate,
        Operation::Modify,
    ] {
        assert_eq!(
            asserted(&silent, operation, Some("agree"), None),
            Vec::new(),
            "a lock with no /P grants nothing and withholds nothing about {operation:?}"
        );
    }
}

/// The same form with a signature stating §12.8.2.4's `FieldMDP` transform, signed or not.
///
/// The signature field carries **no** `/Lock`: this fixture is about the copy that lives inside
/// the signature, and a file stating both would not distinguish a reader that consulted the
/// transform from one that consulted only §12.7.5.5.
///
/// Everything under `/Reference` is written as a *direct* object, which is the shape §12.8.2.4's
/// NOTE explains — "all objects in a signature dictionary are direct objects if the dictionary
/// contains a byte range signature. Therefore, the transform parameters dictionary cannot
/// reference the signature field lock dictionary indirectly" — and is the reason the copy exists
/// at all. Table 256's `/Data` is "(Required when `TransformMethod` is `FieldMDP`, shall be an
/// indirect reference)" and names the interactive form dictionary's own object here.
fn form_field_mdp(action: &str, fields: &[&str], signed: bool) -> Vec<u8> {
    let form = String::from_utf8(form()).expect("the fixture is ASCII");
    let with_field = form.replace("/Fields [5 0 R 6 0 R]", "/Fields [5 0 R 6 0 R 8 0 R]");
    assert_ne!(with_field, form, "the fixture states a field list");
    let mut names = String::new();
    for name in fields {
        let _ = write!(names, "({name}) ");
    }
    let value = if signed { "/V 9 0 R " } else { "" };
    let objects = format!(
        "8 0 obj\n<< /Type /Annot /Subtype /Widget /Rect [0 0 0 0] /F 4 /FT /Sig \
         /T (sig) {value}>>\nendobj\n\
         9 0 obj\n<< /Type /Sig /ByteRange [0 100 200 300] /Reference [ \
         << /Type /SigRef /TransformMethod /FieldMDP /Data 1 0 R /DigestMethod /SHA256 \
         /TransformParams << /Type /TransformParams /Action /{action} /Fields [{names}] \
         /V /1.2 >> >> ] >>\nendobj\n"
    );
    let body = with_field
        .split_once("xref\n")
        .map_or(with_field.as_str(), |(body, _)| body);
    rebuilt(&format!("{body}{objects}"))
}

/// §12.8.2.4's `FieldMDP` transform, in all three of Table 259's actions and unsigned.
///
/// > The FieldMDP transform method shall be used to detect changes to the values of a list of
/// > form fields.
///
/// **The clause states a consequence rather than a prohibition**, which is why the restriction it
/// asserts is its own and not §12.7.5.5's: the sentence addressed to the author asking for it is
/// "any modifications to specific form fields shall invalidate that recipient's signature". A
/// reader who would accept that cost may still refuse an edit the document forbids outright, so
/// the two reach a host as two reasons.
///
/// **Nothing in any corpus checked out here states one**, which is trap 8's shape and why this is
/// a hand-built file — a `grep` for `FieldMDP` over the pdf.js corpus and the four under
/// `doc/corpora/` finds no document at all, exactly as for §12.7.5.5's `/Lock`. So the fixture is
/// the only witness there is, and each case below is one line of Table 259.
///
/// The last case is the same condition §12.7.5.5's test ends on, and it is this clause's too: the
/// transform describes what invalidates *this recipient's* signature, so a signature field with
/// no `/V` has no signature for a later edit to invalidate.
#[test]
fn a_signature_covers_the_fields_its_field_mdp_transform_names() {
    use pdf_model::restriction::{Operation, Restriction, asserted};

    let covered = vec![Restriction::FieldCovered];

    // Include: "Only those form fields specified in Fields".
    let include = Document::open(form_field_mdp("Include", &["name"], true)).expect("a valid PDF");
    assert_eq!(
        asserted(&include, Operation::FillInForm, Some("name"), None),
        covered
    );
    assert_eq!(
        asserted(&include, Operation::FillInForm, Some("agree"), None),
        Vec::new()
    );
    // The transform is about the *values* of form fields; §12.8.2.4 says nothing about annotating.
    assert_eq!(
        asserted(&include, Operation::Annotate, Some("name"), None),
        Vec::new()
    );

    // All: "All form fields".
    let all = Document::open(form_field_mdp("All", &[], true)).expect("a valid PDF");
    for field in ["name", "agree", "sig"] {
        assert_eq!(
            asserted(&all, Operation::FillInForm, Some(field), None),
            covered,
            "{field} is a form field"
        );
    }

    // Exclude: "Only those form fields not specified in Fields".
    let exclude = Document::open(form_field_mdp("Exclude", &["name"], true)).expect("a valid PDF");
    assert_eq!(
        asserted(&exclude, Operation::FillInForm, Some("name"), None),
        Vec::new()
    );
    assert_eq!(
        asserted(&exclude, Operation::FillInForm, Some("agree"), None),
        covered
    );

    // A name Table 259 does not define states nothing this clause defines, and the selection is
    // not guessed at — the same rule Table 236's reading follows, and the same table cell the
    // markdown conversion drops the values out of.
    let unknown = Document::open(form_field_mdp("Everything", &[], true)).expect("a valid PDF");
    assert_eq!(
        asserted(&unknown, Operation::FillInForm, Some("name"), None),
        Vec::new()
    );

    // And the condition: a transform on a signature field nobody has signed.
    let unsigned = Document::open(form_field_mdp("All", &[], false)).expect("a valid PDF");
    assert_eq!(
        asserted(&unsigned, Operation::FillInForm, Some("name"), None),
        Vec::new(),
        "a FieldMDP transform describes what invalidates a signature, and there is none"
    );
}

/// A document stating both places §12.8.2.4 has a writer put the same field list.
///
/// > The Action and Fields entries in the transform parameters dictionary shall be copied from
/// > the corresponding fields in the signature field lock dictionary.
///
/// This is what a *conforming* writer produces, and it is the case that decides whether the two
/// clauses are one restriction or two. They are two, and both arrive: §12.8.6's composition rule
/// — "[f]or a permission to be actually granted for a document, it shall be allowed by each
/// permission handler that is present" — is why [`asserted`] returns a list rather than the first
/// reason it finds, and a person deciding whether to fill the field in is owed both sentences.
///
/// The converse is the case the clause's NOTE is about: a `/Lock` sits in the field dictionary,
/// which a later incremental update can replace without touching a byte the signature covered,
/// while the transform is inside the signature. A reader consulting only the first would then see
/// nothing — which `a_signature_covers_the_fields_its_field_mdp_transform_names` is the witness
/// for.
#[test]
fn a_lock_and_the_transform_copied_from_it_are_two_reasons_rather_than_one() {
    use pdf_model::restriction::{Operation, Restriction, asserted};

    let form = String::from_utf8(form()).expect("the fixture is ASCII");
    let with_field = form.replace("/Fields [5 0 R 6 0 R]", "/Fields [5 0 R 6 0 R 8 0 R]");
    let objects = "8 0 obj\n<< /Type /Annot /Subtype /Widget /Rect [0 0 0 0] /F 4 /FT /Sig \
         /T (sig) /V 9 0 R /Lock 10 0 R >>\nendobj\n\
         9 0 obj\n<< /Type /Sig /ByteRange [0 100 200 300] /Reference [ \
         << /Type /SigRef /TransformMethod /FieldMDP /Data 1 0 R /DigestMethod /SHA256 \
         /TransformParams << /Type /TransformParams /Action /Include /Fields [(name)] \
         /V /1.2 >> >> ] >>\nendobj\n\
         10 0 obj\n<< /Type /SigFieldLock /Action /Include /Fields [(name)] >>\nendobj\n";
    let body = with_field
        .split_once("xref\n")
        .map_or(with_field.as_str(), |(body, _)| body);
    let document = Document::open(rebuilt(&format!("{body}{objects}"))).expect("a valid PDF");

    assert_eq!(
        asserted(&document, Operation::FillInForm, Some("name"), None),
        vec![Restriction::FieldLocked, Restriction::FieldCovered],
        "one field list written in both of the places the standard puts it is two statements"
    );
    assert_eq!(
        asserted(&document, Operation::FillInForm, Some("agree"), None),
        Vec::new()
    );
}

/// A form whose author certified the document with §12.8.2.2's `/P`.
///
/// The catalog gains §12.8.6's `/Perms /DocMDP`, pointing at a signature whose `/Reference`
/// names the `DocMDP` transform and states the level. Objects are appended, so the
/// cross-reference table is rebuilt.
fn certified_form(level: i64) -> Vec<u8> {
    let form = String::from_utf8(form()).expect("the fixture is ASCII");
    let with_perms = form.replace(
        "<< /Type /Catalog /Pages 2 0 R /AcroForm",
        "<< /Type /Catalog /Perms << /DocMDP 8 0 R >> /Pages 2 0 R /AcroForm",
    );
    assert_ne!(with_perms, form, "the fixture states a catalog");
    let signature = format!(
        "8 0 obj\n<< /Type /Sig /Reference [9 0 R] >>\nendobj\n\
         9 0 obj\n<< /Type /SigRef /TransformMethod /DocMDP \
         /TransformParams << /Type /TransformParams /P {level} /V /1.2 >> >>\nendobj\n"
    );
    let body = with_perms
        .split_once("xref\n")
        .map_or(with_perms.as_str(), |(body, _)| body);
    rebuilt(&format!("{body}{signature}"))
}

/// A form whose author attached §12.8.2.3's usage rights signature, granting `form` rights.
///
/// The `/UR3` sits in the catalog's `/Perms` as a *direct* dictionary here, which is the harder
/// of the two shapes `withdrawn_usage_rights` handles: a direct dictionary has no object number
/// of its own, so the catalog is what has to be rewritten.
fn form_with_usage_rights(form_rights: &str) -> Vec<u8> {
    let form = String::from_utf8(form()).expect("the fixture is ASCII");
    let with_perms = form.replace(
        "<< /Type /Catalog /Pages 2 0 R /AcroForm",
        "<< /Type /Catalog /Perms << /UR3 8 0 R >> /Pages 2 0 R /AcroForm",
    );
    assert_ne!(with_perms, form, "the fixture states a catalog");
    let signature = format!(
        "8 0 obj\n<< /Type /Sig /Reference [9 0 R] >>\nendobj\n\
         9 0 obj\n<< /Type /SigRef /TransformMethod /UR3 \
         /TransformParams << /Type /TransformParams /V /2.2 /P true \
         /Document [/FullSave] /Form [{form_rights}] >> >>\nendobj\n"
    );
    let body = with_perms
        .split_once("xref\n")
        .map_or(with_perms.as_str(), |(body, _)| body);
    rebuilt(&format!("{body}{signature}"))
}

/// §12.8.2.3: a save in excess of what a usage rights signature grants withdraws it.
///
/// > A PDF processor that modifies a PDF, with a UR signature in excess of the rights that are
/// > granted by that signature, should remove that signature prior to writing the newly modified
/// > PDF.
///
/// The two fixtures differ in one name — `/Form [/FillIn]` against `/Form [/Import]` — so the
/// same edit is inside the grant in one and outside it in the other, which is what makes this a
/// test of the clause rather than of a flag. Both state `/P true`, because Table 258's default
/// of `false` says "any possible restriction may be ignored" and a fixture at the default would
/// pass whatever the code did.
///
/// **What is removed is the `/Perms` entry, not the object.** `CLAUDE.md` permits only §7.5.6's
/// incremental update, so the signature's bytes stay where the producer put them; §12.8.6 makes
/// a usage rights signature the one "referred to from the UR3 entry in the permissions
/// dictionary", and after this save there is no such entry. ADR 0159.
#[test]
fn a_save_beyond_the_granted_usage_rights_withdraws_the_signature() {
    let granted = Document::open(form_with_usage_rights("/FillIn")).expect("a valid PDF");
    let mut view = ViewState::of(&granted);
    assert_eq!(
        view.set_field(&granted, "name", &Entered::Text("typed".to_owned())),
        1
    );
    let saved = view
        .save(&granted)
        .expect("the fixture can be updated")
        .bytes;
    let reopened = Document::open(saved).expect("what was written is a PDF");
    assert!(
        pdf_signature::signature::permissions(&reopened)
            .usage_rights
            .is_some(),
        "filling in a field is what /Form [/FillIn] grants, so the signature stands"
    );

    let withheld = Document::open(form_with_usage_rights("/Import")).expect("a valid PDF");
    let mut view = ViewState::of(&withheld);
    assert_eq!(
        view.set_field(&withheld, "name", &Entered::Text("typed".to_owned())),
        1
    );
    let saved = view
        .save(&withheld)
        .expect("the fixture can be updated")
        .bytes;
    let reopened = Document::open(saved).expect("what was written is a PDF");
    assert!(
        pdf_signature::signature::permissions(&reopened)
            .usage_rights
            .is_none(),
        "/Form [/Import] does not grant filling in, so the signature is withdrawn"
    );
    // The rest of the permissions dictionary survives: this removes one entry, not the feature.
    let catalog = reopened.catalog().expect("the fixture has a catalog");
    assert!(
        reopened.get_key(&catalog, "Perms").as_dict().is_some(),
        "the permissions dictionary is still there, without its /UR3"
    );
    // And the value the person typed is in the file that came back.
    let (after, _) = drawn(&reopened, &ViewState::of(&reopened));
    assert!(after.contains("typed"), "{after:?}");
}

/// Table 258's `/Form` `SpawnTemplate` "\[p]ermits new pages to be instantiated from named page
/// templates", and `Add` "\[p]ermits the user to add form fields to the document", so a save that
/// adds a page needs the first, and the second where the page holds a field. Its other annotations
/// are created on a page the document did not have, which `/Annots` `Create` permits (ADR 10230).
#[test]
fn a_page_added_beyond_the_granted_usage_rights_withdraws_the_signature() {
    let stands = |granted: &str, annotation: Option<&str>| {
        // The template takes numbers 8 to 11 as in [`template_with_a_widget`], and the signature
        // the two after them.
        let form = String::from_utf8(form_with_a_template()).expect("the fixture is ASCII");
        let form = form
            .replace(
                "<< /Type /Catalog /Pages 2 0 R /AcroForm",
                "<< /Type /Catalog /Perms << /UR3 11 0 R >> /Pages 2 0 R /AcroForm",
            )
            .replace(
                "<< /Type /Template /MediaBox [0 0 300 150]",
                if annotation.is_some() {
                    "<< /Type /Template /MediaBox [0 0 300 150] /Annots [10 0 R]"
                } else {
                    "<< /Type /Template /MediaBox [0 0 300 150]"
                },
            );
        assert!(form.contains("/UR3"), "the fixture states a catalog");
        let objects = format!(
            "10 0 obj\n<< /Type /Annot {} /Rect [0 0 10 10] /P 8 0 R /AP << /N 13 0 R >> >>\n\
             endobj\n\
             11 0 obj\n<< /Type /Sig /Reference [12 0 R] >>\nendobj\n\
             12 0 obj\n<< /Type /SigRef /TransformMethod /UR3 \
             /TransformParams << /Type /TransformParams /V /2.2 /P true \
             /Document [/FullSave] {granted} >> >>\nendobj\n\
             13 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 10 10] /Length 0 >>\nstream\n\
             \nendstream\nendobj\n",
            // not a repair: a template with no annotation names none, and the object is unused.
            annotation.unwrap_or("/Subtype /Link")
        );
        let document = Document::open(rebuild(&form, &objects)).expect("a valid PDF");
        assert!(
            pdf_signature::signature::permissions(&document)
                .usage_rights
                .is_some(),
            "the fixture grants rights"
        );
        let reread = imported_and_saved(
            &document,
            "<< /Pages [ << /Templates [ << /TRef << /Name (blank) >> >> ] >> ] >>",
        );
        assert_eq!(pdf_model::Pages::new(&reread).len(), 2, "the page is added");
        pdf_signature::signature::permissions(&reread)
            .usage_rights
            .is_some()
    };
    let field = Some("/Subtype /Widget /FT /Tx /T (stamped) /V (kept) /DA (/Helv 0 Tf 0 g)");
    let link = Some("/Subtype /Link");
    assert!(!stands("/Form [/FillIn]", None), "no right to add a page");
    assert!(
        stands("/Form [/FillIn /SpawnTemplate]", None),
        "a right to it"
    );
    assert!(
        !stands("/Form [/FillIn /SpawnTemplate]", field),
        "a right to the page and none to the field it brings"
    );
    assert!(
        stands("/Form [/FillIn /SpawnTemplate /Add]", field),
        "rights to both"
    );
    assert!(
        !stands("/Form [/FillIn /SpawnTemplate /Add]", link),
        "a right to the page and none to the link it brings"
    );
    assert!(
        stands("/Form [/FillIn /SpawnTemplate] /Annots [/Create]", link),
        "rights to both"
    );
}

/// §12.8.2.2's `/P` says which operation an author forbade, and it is stated rather than obeyed.
///
/// ISO 32000-2 §12.8.2.2.1, in a parenthesis that is easy to read past:
///
/// > (These changes to the document shall also be prevented if the signature dictionary is
/// > referred from the DocMDP entry in the permissions dictionary.)
///
/// Table 257 makes `/P` 1 "no changes to the document shall be permitted", `/P` 2 "filling in
/// forms, instantiating page templates, and signing", and `/P` 3 the same "as well as annotation
/// creation, deletion, and modification". So one fixture at three levels gives **different
/// answers for two different operations**, which is what makes this a test of the clause rather
/// than of a flag: level 2 is where filling in and annotating part company.
///
/// **What matters is who acts on it.** A refusal by returning zero widgets from
/// `ViewState::set_field` would be a number three other things also produce;
/// `restriction::asserted` says *which clause* and *which level*, and the host
/// holding the reader's policy decides. `CLAUDE.md` makes that policy the reader's, with four
/// levels, and two of them have to describe the operation to a person before it happens — which a
/// count of widgets cannot. ADR 0212.
#[test]
fn a_certified_document_states_which_operation_its_author_forbade() {
    use pdf_model::restriction::{Operation, Restriction, asserted};
    use pdf_signature::signature::Modification;

    let final_document = Document::open(certified_form(1)).expect("the fixture is a valid PDF");
    for operation in [Operation::FillInForm, Operation::Annotate] {
        assert_eq!(
            asserted(&final_document, operation, None, None),
            vec![Restriction::Certified {
                level: Modification::None
            }],
            "/P 1 permits no change at all"
        );
    }

    // Level 2 is the level that separates them: "filling in forms … and signing" and not
    // annotation, which level 3 adds.
    let fillable = Document::open(certified_form(2)).expect("the fixture is a valid PDF");
    assert_eq!(
        asserted(&fillable, Operation::FillInForm, None, None),
        Vec::new()
    );
    assert_eq!(
        asserted(&fillable, Operation::Annotate, None, None),
        vec![Restriction::Certified {
            level: Modification::FormFilling
        }]
    );

    let commented = Document::open(certified_form(3)).expect("the fixture is a valid PDF");
    assert_eq!(
        asserted(&commented, Operation::Annotate, None, None),
        Vec::new()
    );

    // Table 257 defines 1, 2 and 3 and nothing else; a value outside them may not lock a
    // document a person is entitled to fill in.
    let odd = Document::open(certified_form(9)).expect("the fixture is a valid PDF");
    assert_eq!(
        asserted(&odd, Operation::FillInForm, None, None),
        Vec::new()
    );
    assert_eq!(asserted(&odd, Operation::Annotate, None, None), Vec::new());

    // And `pdf-model` itself no longer refuses: the value goes in, because whether to obey the
    // document is not a question this crate is entitled to answer.
    let mut view = ViewState::of(&final_document);
    assert_eq!(
        view.set_field(&final_document, "name", &Entered::Text("typed".to_owned())),
        1
    );
    let (after, _) = drawn(&final_document, &view);
    assert!(after.contains("typed"), "{after:?}");
}

/// §12.7.5.3's file-select control, filled from §12.7.8.3.2's import.
///
/// Table 231 bit 21 makes the field's text "the pathname of a file", and the clause says what an
/// FDF states that pathname as: "a file specification (7.11, "File specifications") identifying
/// the selected file". §7.11.1's dictionary form is therefore a value this import legitimately
/// delivers, and §12.7.4.3 has to lay out the name it gives — Table 43's `/UF` before its `/F`.
/// Laying out nothing and saying nothing would be trap 5's silence: a file *was* selected and the
/// page would show an empty box (ADR 1070).
#[test]
fn a_file_select_control_draws_the_name_of_the_specification_imported_into_it() {
    let form = String::from_utf8(form()).expect("the fixture is ASCII");
    // Table 231 bit 21 on the text field, which the fixture otherwise leaves clear.
    let selecting = form.replace("/T (name) /V (stored)", "/Ff 1048576 /T (name) /V (stored)");
    assert_ne!(selecting, form, "the fixture states the field this edits");
    let document = Document::open(rebuilt(&selecting)).expect("the fixture is a valid PDF");
    let mut view = ViewState::of(&document);

    let data = FormsData::read(&fdf(
        "<< /Fields [ << /T (name) /V << /Type /Filespec /F (r.txt) /UF (report.txt) >> >> ] >>",
    ))
    .expect("an FDF catalog");
    assert_eq!(view.import(&document, &data).widgets, 1);

    let (after, reports) = drawn(&document, &view);
    assert!(
        after.contains("report.txt"),
        "Table 43 prefers /UF: {after:?}"
    );
    assert!(!after.contains("stored"), "replaced: {after:?}");
    assert!(reports.is_empty(), "{reports:?}");
}

/// §12.7.8.3.3, Table 252's `/Fields`: "[a]n array of references to FDF field dictionaries …
/// describing the root fields that shall be imported (those with no ancestors in the field
/// hierarchy)."
///
/// Imported into the target document, by the same §12.7.4.2 name Table 246's `/Fields` are matched
/// on — and whether they may be is Table 252's `/Rename`, which decides what happens to a name the
/// document already has. `false` is the branch this program can carry out: "the fields shall not be
/// renamed … Each time the FDF file provides attributes for a given field name, all fields with
/// that name shall be updated."
#[test]
fn a_templates_own_fields_are_imported_where_rename_says_not_to_rename() {
    let document = Document::open(form_with_a_template()).expect("the fixture is a valid PDF");
    let mut view = ViewState::of(&document);
    let data = FormsData::read(&fdf(
        "<< /Pages [ << /Templates [ << /TRef << /Name (blank) >> /Rename false \
         /Fields [ << /T (name) /V (from the template) >> ] >> ] >> ] >>",
    ))
    .expect("an FDF catalog");
    let outcome = view.import(&document, &data);
    assert_eq!(outcome.pages, 1);
    assert_eq!(outcome.widgets, 1, "the template's field reached a widget");
    assert!(outcome.refused.is_empty(), "{:?}", outcome.refused);

    let (after, reports) = drawn(&document, &view);
    assert!(after.contains("from the template"), "{after:?}");
    assert!(reports.is_empty(), "{reports:?}");
}

/// The other branch of the same flag, which is its **default**: "[i]f this flag is true , fields
/// with such conflicting names shall be renamed to guarantee their uniqueness."
///
/// The values are the copies' the template brings (ADR 6205), and this template brings no field
/// named `name` — so the entry is refused by name rather than applied as though the flag had been
/// `false`, which would write it onto the very field the flag exists to leave alone.
#[test]
fn a_template_asking_for_renaming_is_refused_rather_than_imported_over_the_document() {
    let document = Document::open(form_with_a_template()).expect("the fixture is a valid PDF");
    let mut view = ViewState::of(&document);
    // No `/Rename` at all, so Table 252's default `true` applies.
    let data = FormsData::read(&fdf(
        "<< /Pages [ << /Templates [ << /TRef << /Name (blank) >> \
         /Fields [ << /T (name) /V (from the template) >> ] >> ] >> ] >>",
    ))
    .expect("an FDF catalog");
    let outcome = view.import(&document, &data);
    assert_eq!(outcome.pages, 1, "the page is still added");
    assert_eq!(outcome.widgets, 0);
    assert_eq!(outcome.refused.len(), 1, "{:?}", outcome.refused);
    assert!(
        outcome.refused[0].contains("/Rename"),
        "{:?}",
        outcome.refused
    );

    let (after, _) = drawn(&document, &view);
    assert!(
        after.contains("stored"),
        "the document's own value: {after:?}"
    );
    assert!(!after.contains("from the template"), "{after:?}");
}

/// A one-page form whose only field is §12.7.5.2.2's push-button, with an appearance of its own.
///
/// Table 249's `/AP` is "[a]n appearance dictionary specifying the appearance of a push-button
/// field", so a push-button is the field the entry is defined for — and its appearance is stored
/// artwork rather than §12.7.4.3's variable text, which is what makes the readback below a
/// statement about *which stream ran* and nothing else.
fn form_with_a_button() -> Vec<u8> {
    let appearance = "BT /Helv 12 Tf 0 g 2 8 Td (original) Tj ET\n";
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /AcroForm \
         << /Fields [5 0 R] /DR << /Font << /Helv 7 0 R >> >> >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] \
         /Resources << >> /Contents 4 0 R /Annots [5 0 R] >>\nendobj\n\
         4 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n\
         5 0 obj\n<< /Type /Annot /Subtype /Widget /Rect [20 40 180 70] /F 4 /FT /Btn \
         /Ff 65536 /T (press) /DA (/Helv 12 Tf 0 g) /AP << /N 8 0 R >> >>\nendobj\n\
         6 0 obj\nnull\nendobj\n\
         7 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica \
         /Encoding /WinAnsiEncoding >>\nendobj\n\
         8 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 160 30] \
         /Resources << /Font << /Helv 7 0 R >> >> /Length {} >>\nstream\n\
         {appearance}endstream\nendobj\n",
        appearance.len()
    );
    rebuilt(&format!("%PDF-1.7\n{body}"))
}

/// An FDF file carrying more than its catalog: the objects its `/FDF` dictionary refers to.
///
/// §12.7.8.2.3 makes an FDF body "a sequence of indirect objects representing the file's catalog
/// dictionary … and any additional objects that the catalog dictionary references", so an `/AP`
/// whose streams are objects of the FDF file is an ordinary FDF file and not a special one.
fn fdf_with_objects(fdf_dictionary: &str, extra: &str) -> Document {
    let bytes = format!(
        "%FDF-1.2\n1 0 obj\n<< /FDF {fdf_dictionary} >>\nendobj\n{extra}\
         trailer\n<< /Root 1 0 R >>\n%%EOF\n"
    );
    Document::open(bytes.into_bytes()).expect("an FDF file is opened by the PDF reader")
}

/// The FDF objects for an appearance stream drawing one word, under the number given.
fn imported_appearance(word: &str) -> String {
    let content = format!("BT /Helv 12 Tf 0 g 2 8 Td ({word}) Tj ET\n");
    format!(
        "2 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 160 30] \
         /Resources << /Font << /Helv 3 0 R >> >> /Length {} >>\nstream\n\
         {content}endstream\nendobj\n\
         3 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica \
         /Encoding /WinAnsiEncoding >>\nendobj\n",
        content.len()
    )
}

/// §12.7.8.3.2's replacing sentence over Table 249's `/AP`, end to end.
///
/// The entry is "[a]n appearance dictionary specifying the appearance of a push-button field",
/// whose `/N`, `/R` and `/D` "shall all be streams" — and those streams are objects of the **FDF**
/// file. `pdf_model::forms_data`'s copy is what brings them across, so the page draws the FDF
/// producer's marks and the interpreter still holds one document. ADR 1223.
///
/// The imported stream's own `/Resources` name a font that exists only in the FDF file, which is
/// the half a shallow copy would lose: the word would be laid out with no font and the readback
/// would be empty.
#[test]
fn an_imported_appearance_is_the_one_that_is_drawn() {
    let document = Document::open(form_with_a_button()).expect("the fixture is a valid PDF");
    let mut view = ViewState::of(&document);
    let (before, reports) = drawn(&document, &view);
    assert!(
        before.contains("original"),
        "the file's own /AP: {before:?}"
    );
    assert!(reports.is_empty(), "{reports:?}");

    let data = FormsData::read(&fdf_with_objects(
        "<< /Fields [ << /T (press) /AP << /N 2 0 R >> >> ] >>",
        &imported_appearance("imported"),
    ))
    .expect("an FDF catalog");
    assert!(data.owed.is_empty(), "{:?}", data.owed);
    assert!(
        data.fields[0].appearance.is_some(),
        "the /AP crossed: {:?}",
        data.fields[0]
    );

    let outcome = view.import(&document, &data);
    assert_eq!(outcome.widgets, 1);
    let (after, reports) = drawn(&document, &view);
    assert!(after.contains("imported"), "{after:?}");
    assert!(
        !after.contains("original"),
        "replaced, not added: {after:?}"
    );
    assert!(reports.is_empty(), "{reports:?}");
}

/// The same import, written back by §7.5.6's incremental update.
///
/// The carried streams have no numbers of their own — a copy names nothing, which is what makes
/// it a copy — so the save gives them numbers and puts the references where they belong. What the
/// test asserts is the only thing that matters about that: the saved file, read back, draws what
/// the screen showed.
#[test]
fn an_imported_appearance_is_written_into_the_saved_file() {
    let document = Document::open(form_with_a_button()).expect("the fixture is a valid PDF");
    let mut view = ViewState::of(&document);
    let data = FormsData::read(&fdf_with_objects(
        "<< /Fields [ << /T (press) /AP << /N 2 0 R >> >> ] >>",
        &imported_appearance("imported"),
    ))
    .expect("an FDF catalog");
    view.import(&document, &data);

    let written = view
        .save(&document)
        .expect("the fixture can take an update");
    let reopened = Document::open(written.bytes.clone()).expect("the update is a valid PDF");
    let (after, reports) = drawn(&reopened, &ViewState::of(&reopened));
    assert!(
        after.contains("imported"),
        "the saved file draws the imported appearance: {after:?}"
    );
    assert!(!after.contains("original"), "{after:?}");
    assert!(reports.is_empty(), "{reports:?}");
}

/// The same one-page form with a push-button, and a §12.7.7 **named page** beside it.
///
/// The named page is in the catalog's `/Templates` tree, which §12.7.7 reserves for a page "not
/// intended to be displayed by the PDF processor" — the state a page that exists to be used as a
/// button's artwork is in. Its own content draws one word, so what an `/APRef` put on the widget
/// is legible in the readback.
fn form_with_a_button_and_a_named_page() -> Vec<u8> {
    let original = "BT /Helv 12 Tf 0 g 2 8 Td (original) Tj ET\n";
    let stamp = "BT /Helv 12 Tf 0 g 2 8 Td (stamped) Tj ET\n";
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /AcroForm \
         << /Fields [5 0 R] /DR << /Font << /Helv 7 0 R >> >> >> \
         /Names << /Templates << /Names [(stamp) 9 0 R] >> >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] \
         /Resources << >> /Contents 4 0 R /Annots [5 0 R] >>\nendobj\n\
         4 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n\
         5 0 obj\n<< /Type /Annot /Subtype /Widget /Rect [20 40 180 70] /F 4 /FT /Btn \
         /Ff 65536 /T (press) /DA (/Helv 12 Tf 0 g) /AP << /N 8 0 R >> >>\nendobj\n\
         6 0 obj\nnull\nendobj\n\
         7 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica \
         /Encoding /WinAnsiEncoding >>\nendobj\n\
         8 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 160 30] \
         /Resources << /Font << /Helv 7 0 R >> >> /Length {} >>\nstream\n\
         {original}endstream\nendobj\n\
         9 0 obj\n<< /Type /Template /MediaBox [0 0 160 30] \
         /Resources << /Font << /Helv 7 0 R >> >> /Contents 10 0 R >>\nendobj\n\
         10 0 obj\n<< /Length {} >>\nstream\n{stamp}endstream\nendobj\n",
        original.len(),
        stamp.len()
    );
    rebuilt(&format!("%PDF-1.7\n{body}"))
}

/// Table 249's `/APRef` with no Table 253 `/F`, end to end.
///
/// The entry holds "references to external PDF files containing the pages to use for the
/// appearances of a push-button field", and Table 253 makes the file optional with a sentence
/// about its absence: "[i]f this entry is absent, it shall be assumed that the page resides in
/// the associated PDF file." So this branch names a page **this** document holds under §12.7.7,
/// and what it costs is a name lookup and the conversion of that page into the form §12.5.5
/// places. Nothing crosses between files and nothing is composed: the marks are the target
/// document's own producer's. ADR 1235.
#[test]
fn an_apref_naming_a_page_of_this_document_becomes_the_widgets_appearance() {
    let document =
        Document::open(form_with_a_button_and_a_named_page()).expect("the fixture is a valid PDF");
    let mut view = ViewState::of(&document);
    let (before, reports) = drawn(&document, &view);
    assert!(
        before.contains("original"),
        "the file's own /AP: {before:?}"
    );
    assert!(reports.is_empty(), "{reports:?}");

    let data = FormsData::read(&fdf(
        "<< /Fields [ << /T (press) /APRef << /N << /Name (stamp) >> >> >> ] >>",
    ))
    .expect("an FDF catalog");
    assert!(data.owed.is_empty(), "{:?}", data.owed);
    assert_eq!(
        data.fields[0]
            .appearance_reference
            .iter()
            .map(|(state, reference)| (*state, reference.name.clone()))
            .collect::<Vec<_>>(),
        [("N", "stamp".to_owned())]
    );

    let outcome = view.import(&document, &data);
    assert_eq!(outcome.widgets, 1);
    assert!(outcome.refused.is_empty(), "{:?}", outcome.refused);
    let (after, reports) = drawn(&document, &view);
    assert!(
        after.contains("stamped"),
        "the named page is what the widget draws: {after:?}"
    );
    assert!(
        !after.contains("original"),
        "replaced, not added: {after:?}"
    );
    assert!(reports.is_empty(), "{reports:?}");
}

/// Table 249 ranks the two entries itself: "[t]his entry shall be ignored if an AP entry is
/// present."
#[test]
fn an_apref_is_ignored_where_the_field_also_states_an_ap() {
    let document =
        Document::open(form_with_a_button_and_a_named_page()).expect("the fixture is a valid PDF");
    let mut view = ViewState::of(&document);
    let data = FormsData::read(&fdf_with_objects(
        "<< /Fields [ << /T (press) /AP << /N 2 0 R >> \
         /APRef << /N << /Name (stamp) >> >> >> ] >>",
        &imported_appearance("imported"),
    ))
    .expect("an FDF catalog");
    assert!(
        data.fields[0].appearance_reference.is_empty(),
        "the /APRef is not even read where an /AP is present"
    );

    view.import(&document, &data);
    let (after, _) = drawn(&document, &view);
    assert!(
        after.contains("imported"),
        "the /AP is what draws: {after:?}"
    );
    assert!(!after.contains("stamped"), "{after:?}");
}

/// The `/F` branch is a **host question**, and it is asked rather than refused: Table 253's entry
/// puts the page in a second PDF file, which §12.7.6.4 makes a file a *document* named — and a
/// file a document named is a question about this machine rather than an impossibility (ADR
/// 1239). Until it is answered, the widget keeps its own artwork.
#[test]
fn an_apref_naming_another_file_is_asked_for() {
    let document =
        Document::open(form_with_a_button_and_a_named_page()).expect("the fixture is a valid PDF");
    let mut view = ViewState::of(&document);
    let data = FormsData::read(&fdf("<< /Fields [ << /T (press) /APRef \
         << /N << /Name (stamp) /F (library.pdf) >> >> >> ] >>"))
    .expect("an FDF catalog");
    let outcome = view.import(&document, &data);
    assert!(outcome.refused.is_empty(), "{:?}", outcome.refused);
    assert_eq!(outcome.awaiting.len(), 1, "{:?}", outcome.awaiting);
    assert!(
        outcome.awaiting[0].contains("library.pdf"),
        "{:?}",
        outcome.awaiting
    );
    assert_eq!(view.file_awaited(), Some("library.pdf"));

    let (after, _) = drawn(&document, &view);
    assert!(
        after.contains("original"),
        "the widget keeps its own artwork until the file arrives: {after:?}"
    );
}

/// The same reference, answered: the page of the second file becomes the widget's appearance.
///
/// Table 249's `/APRef` is "[a] dictionary holding references to external PDF files containing
/// the pages to use for the appearances of a push-button field", and this is the *external* half
/// of it. What crosses is a copy, so the appearance names nothing of the file it came from and
/// `pdf_syntax::Document` stays immutable and singular (ADRs 1223, 1239).
#[test]
fn an_apref_naming_another_file_is_drawn_once_the_file_arrives() {
    let document =
        Document::open(form_with_a_button_and_a_named_page()).expect("the fixture is a valid PDF");
    let library = Document::open(library("elsewhere")).expect("the second file is a valid PDF");
    let mut view = ViewState::of(&document);
    let data = FormsData::read(&fdf("<< /Fields [ << /T (press) /APRef \
         << /N << /Name (stamp) /F (library.pdf) >> >> >> ] >>"))
    .expect("an FDF catalog");
    view.import(&document, &data);

    let supplied = view.supply_named_pages(&document, "library.pdf", &library);
    assert_eq!(supplied.widgets, 1, "{:?}", supplied.refused);
    assert!(supplied.refused.is_empty(), "{:?}", supplied.refused);
    assert_eq!(view.file_awaited(), None);

    let (after, _) = drawn(&document, &view);
    assert!(
        after.contains("elsewhere"),
        "the other file's page is what draws: {after:?}"
    );
    assert!(
        !after.contains("original"),
        "and it replaces the widget's own artwork: {after:?}"
    );
}

/// A file nobody supplies leaves the button its own artwork, and says which button (trap 5).
#[test]
fn an_apref_naming_another_file_that_is_not_supplied_is_named() {
    let document =
        Document::open(form_with_a_button_and_a_named_page()).expect("the fixture is a valid PDF");
    let mut view = ViewState::of(&document);
    let data = FormsData::read(&fdf("<< /Fields [ << /T (press) /APRef \
         << /N << /Name (stamp) /F (library.pdf) >> >> >> ] >>"))
    .expect("an FDF catalog");
    view.import(&document, &data);
    let said = view.decline_named_pages("library.pdf", "was not supplied");
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains("/APRef /N"), "{said:?}");
    assert!(said[0].contains("library.pdf"), "{said:?}");

    let (after, _) = drawn(&document, &view);
    assert!(after.contains("original"), "{after:?}");
}

/// A name neither §12.7.7 tree holds is a file asking for something the document does not
/// contain, which only somebody who can see both files can resolve.
#[test]
fn an_apref_naming_no_page_of_this_document_is_named() {
    let document =
        Document::open(form_with_a_button_and_a_named_page()).expect("the fixture is a valid PDF");
    let mut view = ViewState::of(&document);
    let data = FormsData::read(&fdf(
        "<< /Fields [ << /T (press) /APRef << /N << /Name (absent) >> >> >> ] >>",
    ))
    .expect("an FDF catalog");
    let outcome = view.import(&document, &data);
    assert_eq!(outcome.refused.len(), 1, "{:?}", outcome.refused);
    assert!(
        outcome.refused[0].contains("names no page absent"),
        "{:?}",
        outcome.refused
    );
}

/// The same import, written back by §7.5.6's incremental update and read again.
///
/// The form the conversion makes holds its content directly, so the save gives it a number —
/// §7.3.8.1 requires a stream in a file to be an indirect object — and the widget's `/AP` names
/// it. What the test asserts is the only thing that matters: the saved file draws what the
/// screen showed.
#[test]
fn an_apref_appearance_is_written_into_the_saved_file() {
    let document =
        Document::open(form_with_a_button_and_a_named_page()).expect("the fixture is a valid PDF");
    let mut view = ViewState::of(&document);
    let data = FormsData::read(&fdf(
        "<< /Fields [ << /T (press) /APRef << /N << /Name (stamp) >> >> >> ] >>",
    ))
    .expect("an FDF catalog");
    view.import(&document, &data);

    let written = view
        .save(&document)
        .expect("the fixture can take an update");
    let reopened = Document::open(written.bytes.clone()).expect("the update is a valid PDF");
    let (after, reports) = drawn(&reopened, &ViewState::of(&reopened));
    assert!(
        after.contains("stamped"),
        "the saved file draws the named page: {after:?}"
    );
    assert!(!after.contains("original"), "{after:?}");
    assert!(reports.is_empty(), "{reports:?}");
}

/// §12.7.8.3.4's one requirement: "[e]ach annotation dictionary in an FDF file shall have a Page
/// entry … that shall indicate the page of the source document to which the annotation is
/// attached", and Table 254 makes page 0 the first page.
///
/// Everything else in such a dictionary is §12.5's — an FDF annotation is an annotation — so once
/// the copy names nothing of the other file there is nothing left to read it by. ADR 1224.
#[test]
fn an_fdf_annotation_is_placed_on_the_page_its_ordinal_names() {
    let document = Document::open(form()).expect("the fixture is a valid PDF");
    let mut view = ViewState::of(&document);
    let (before, _) = drawn(&document, &view);
    assert!(!before.contains("from the other file"), "{before:?}");

    let data = FormsData::read(&fdf(
        "<< /Annots [ << /Type /Annot /Subtype /FreeText /Page 0 \
         /Rect [10 70 190 95] /F 4 /Contents (from the other file) \
         /DA (/Helv 10 Tf 0 g) >> ] >>",
    ))
    .expect("an FDF catalog");
    let outcome = view.import(&document, &data);
    assert_eq!(outcome.annotations, 1, "{outcome:?}");
    assert!(outcome.refused.is_empty(), "{:?}", outcome.refused);

    let (after, _) = drawn(&document, &view);
    assert!(after.contains("from the other file"), "{after:?}");
}

/// Table 246's exclusion, which is a rule about what an FDF file may carry: "[t]he array may
/// include annotations of any of the standard types listed in "Table 171 - Annotation types"
/// except Link, Movie, Widget, PrinterMark, Screen, and TrapNet ".
///
/// A file that wrote one has broken that rule, and placing it anyway would act on a document this
/// reader knows to be wrong — so it is refused by name. The table states the exclusion and no
/// consequence for a file that breaks it: refusing, rather than ignoring or placing the entry, is
/// this reader's choice, and the test pins that choice, not a requirement.
#[expect(
    clippy::doc_markdown,
    reason = "a verbatim quotation: Table 246 spells the subtype names without backticks"
)]
#[test]
fn an_fdf_annotation_of_an_excluded_subtype_is_refused_by_name() {
    let document = Document::open(form()).expect("the fixture is a valid PDF");
    let mut view = ViewState::of(&document);
    let data = FormsData::read(&fdf(
        "<< /Annots [ << /Type /Annot /Subtype /Widget /Page 0 /Rect [10 70 190 95] >> ] >>",
    ))
    .expect("an FDF catalog");
    let outcome = view.import(&document, &data);
    assert_eq!(outcome.annotations, 0);
    assert_eq!(outcome.refused.len(), 1, "{:?}", outcome.refused);
    assert!(
        outcome.refused[0].contains("Widget"),
        "{:?}",
        outcome.refused
    );
}

/// An annotation naming a page this document has not got is refused rather than dropped.
///
/// Table 254's `/Page` is "[t]he ordinal page number on which this annotation shall appear", and
/// a file whose ordinals do not fit this document is either the wrong FDF or a document that has
/// changed — which only somebody who can see both can say (trap 5).
#[test]
fn an_fdf_annotation_naming_a_page_this_document_has_not_got_is_refused() {
    let document = Document::open(form()).expect("the fixture is a valid PDF");
    let mut view = ViewState::of(&document);
    let data = FormsData::read(&fdf(
        "<< /Annots [ << /Type /Annot /Subtype /Square /Page 7 /Rect [10 70 190 95] >> ] >>",
    ))
    .expect("an FDF catalog");
    let outcome = view.import(&document, &data);
    assert_eq!(outcome.annotations, 0);
    assert_eq!(outcome.refused.len(), 1, "{:?}", outcome.refused);
    assert!(
        outcome.refused[0].contains("page 7"),
        "{:?}",
        outcome.refused
    );
}

/// ISO 32000-2 §12.5.2: Table 166's `/NM` is "\[t]he annotation name, a text string uniquely
/// identifying it among all the annotations on its page". Two annotations of one import naming one
/// name contradict the table in the file itself, and the second is refused by name; a name the page
/// holds on a widget names its form field's annotation, which no import takes away (§12.5.6.19), so
/// that one is refused by name too (ADR 8357).
#[test]
fn an_imported_annotation_whose_name_cannot_be_replaced_is_refused_by_name() {
    let named = String::from_utf8(form())
        .expect("the fixture is ASCII")
        .replace("/T (name) /V", "/T (name) /NM (taken) /V");
    let document = Document::open(rebuilt(&named)).expect("the fixture is a valid PDF");
    let mut view = ViewState::of(&document);
    let data = FormsData::read(&fdf(
        "<< /Annots [ << /Type /Annot /Subtype /Square /Page 0 /NM (taken) \
         /Rect [10 70 190 95] >> << /Type /Annot /Subtype /Square /Page 0 /NM (fresh) \
         /Rect [10 70 190 95] >> << /Type /Annot /Subtype /Circle /Page 0 /NM (fresh) \
         /Rect [10 70 190 95] >> ] >>",
    ))
    .expect("an FDF catalog");
    assert_eq!(view.import_replacements(&document, &data), Vec::new());
    let outcome = view.import(&document, &data);
    assert_eq!(outcome.annotations, 1, "{outcome:?}");
    assert!(outcome.replaced.is_empty(), "{outcome:?}");
    assert_eq!(outcome.refused.len(), 2, "{:?}", outcome.refused);
    assert!(
        outcome.refused[0].contains("\"taken\"") && outcome.refused[0].contains("widget"),
        "{:?}",
        outcome.refused
    );
    assert!(
        outcome.refused[1].contains("\"fresh\"")
            && outcome.refused[1].contains("earlier in this import"),
        "{:?}",
        outcome.refused
    );
}

/// ISO 32000-2 §12.7.8.3.4 with Table 166's `/NM`: an imported annotation naming one the page
/// already holds replaces it — the owner's option 1 of `doc/questions/A1347` (ADR 8357) — so the
/// same file imported twice leaves one annotation under the name, the second import's, and says
/// which annotation it replaced. The replacement is asked about before it is made:
/// `import_replacements` names it without changing anything.
#[test]
fn an_imported_annotation_whose_name_the_page_holds_replaces_it() {
    let document = Document::open(form()).expect("the fixture is a valid PDF");
    let mut view = ViewState::of(&document);
    let first = FormsData::read(&fdf(
        "<< /Annots [ << /Type /Annot /Subtype /Square /Page 0 /NM (box) \
         /Rect [10 70 190 95] /Contents (first) >> ] >>",
    ))
    .expect("an FDF catalog");
    let outcome = view.import(&document, &first);
    assert_eq!((outcome.annotations, outcome.replaced.len()), (1, 0));
    let held = view.additions()[0].id;

    let second = FormsData::read(&fdf(
        "<< /Annots [ << /Type /Annot /Subtype /Square /Page 0 /NM (box) \
         /Rect [20 70 190 95] /Contents (second) >> ] >>",
    ))
    .expect("an FDF catalog");
    let asked = view.import_replacements(&document, &second);
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert_eq!(
        (asked[0].name.as_str(), asked[0].page, asked[0].annotation),
        ("box", 0, held)
    );
    assert_eq!(view.additions().len(), 1, "asking changes nothing");

    let again = view.import(&document, &second);
    assert_eq!(again.annotations, 1, "{again:?}");
    assert!(again.refused.is_empty(), "{:?}", again.refused);
    assert_eq!(again.replaced, asked);
    assert_eq!(view.additions().len(), 1);
    assert_eq!(
        view.additions()[0]
            .dict
            .get("Contents")
            .and_then(pdf_syntax::Object::as_string),
        Some(&b"second"[..]),
        "the page's annotation under the name is the second import's"
    );
}

/// Review 2471's M07, ADR 9205: Table 166's `/NM` check reads each page's names once per imported
/// file, not once per imported annotation, so a page of many annotations met by an ordinary import
/// costs their sum and not their product. 20 000 annotations on the page and 2 000 imported, each
/// named afresh: read per annotation that is 40 million resolutions, each with a dictionary cloned,
/// and the bound below is a generous multiple of what the sum costs.
#[test]
fn an_import_onto_a_crowded_page_reads_its_names_once() {
    let on_page = 20_000_usize;
    let imported = 2_000_usize;
    let mut document = String::from("%PDF-1.7\n");
    let kids: Vec<String> = (0..on_page)
        .map(|at| format!("{} 0 R", at.saturating_add(4)))
        .collect();
    let _ = write!(
        document,
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Count 1 /Kids [3 0 R] >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [{}] >>\nendobj\n",
        kids.join(" ")
    );
    for at in 0..on_page {
        let _ = write!(
            document,
            "{} 0 obj\n<< /Type /Annot /Subtype /Square /Rect [0 0 1 1] /NM (page{at}) >>\nendobj\n",
            at.saturating_add(4)
        );
    }
    let document = Document::open(rebuilt(&document)).expect("the fixture is a valid PDF");
    let mut view = ViewState::of(&document);
    let mut annots = String::new();
    for at in 0..imported {
        let _ = write!(
            annots,
            "<< /Type /Annot /Subtype /Square /Page 0 /NM (import{at}) /Rect [0 0 1 1] >> "
        );
    }
    let data =
        FormsData::read(&fdf(&format!("<< /Annots [ {annots}] >>"))).expect("an FDF catalog");
    let started = std::time::Instant::now();
    let outcome = view.import(&document, &data);
    let took = started.elapsed();
    assert_eq!(outcome.annotations, imported, "{:?}", outcome.refused);
    assert!(
        took < std::time::Duration::from_secs(5),
        "an import of {imported} onto a page of {on_page} took {took:?}"
    );
}

/// Table 249's `/A` and `/AA` replace the widget's corresponding entries, and §12.6.3's Table 197
/// precedence between them is still read once.
///
/// > For backward compatibility, the A entry in an annotation dictionary, if present, takes
/// > precedence over this entry
///
/// So an import that states an `/AA /U` over a widget that states an `/A` changes nothing about
/// which of the two runs — the rule is the same rule — and an import that states an `/A` replaces
/// what the widget said. `viewer_core::interact` composes the two dictionaries and asks
/// `action::for_annotation` once, which is why this test asks it the same way. ADR 1223.
#[test]
fn an_imported_action_replaces_the_widgets_own() {
    let document = Document::open(form_with_a_button()).expect("the fixture is a valid PDF");
    let mut view = ViewState::of(&document);
    let widget = pdf_syntax::ObjectId::new(5, 0);
    let stated = document.get(widget);
    let stated = stated.as_dict().expect("the fixture's push-button");
    assert!(
        pdf_model::action::for_annotation(&document, stated, pdf_model::action::Trigger::Up)
            .is_empty(),
        "the fixture's widget states no action of its own"
    );

    let data = FormsData::read(&fdf(
        "<< /Fields [ << /T (press) /A << /S /Named /N /NextPage >> >> ] >>",
    ))
    .expect("an FDF catalog");
    view.import(&document, &data);

    let imported = view
        .imported_actions(widget)
        .expect("the import stated an /A for this field");
    let mut composed = stated.clone();
    for (key, value) in imported.iter() {
        composed.insert(key.clone(), value.clone());
    }
    let actions =
        pdf_model::action::for_annotation(&document, &composed, pdf_model::action::Trigger::Up);
    assert_eq!(actions.len(), 1, "{actions:?}");
    assert!(
        matches!(actions[0], pdf_model::action::Action::Named(_)),
        "{actions:?}"
    );
}

/// Table 172's `/Popup` and Table 186's `/Parent` in an FDF file name each other, and a copy that
/// followed them would go round the pair until its depth bound refused the whole annotation. They
/// are read as links instead and written as references to the objects the import gives both, and
/// Table 172's `/IRT` — which in an FDF file "shall not be a dictionary but a text string
/// containing the contents of the NM entry of the annotation being replied to" — becomes a
/// reference to the annotation that name finds on the same page. ADR 1297.
#[test]
fn an_fdf_popup_and_reply_are_linked_by_reference_when_placed() {
    let document = Document::open(form()).expect("the fixture is a valid PDF");
    let mut view = ViewState::of(&document);
    let data = FormsData::read(&fdf_with_objects(
        "<< /Annots [2 0 R 3 0 R 4 0 R] >>",
        "2 0 obj\n<< /Type /Annot /Subtype /Text /Page 0 /Rect [10 10 30 30] /NM (first) \
         /Contents (asked) /Popup 3 0 R >>\nendobj\n\
         3 0 obj\n<< /Type /Annot /Subtype /Popup /Page 0 /Rect [40 10 120 60] /Parent 2 0 R \
         >>\nendobj\n\
         4 0 obj\n<< /Type /Annot /Subtype /Text /Page 0 /Rect [60 10 80 30] /IRT (first) \
         /RT /R /Contents (answered) >>\nendobj\n",
    ))
    .expect("an FDF catalog");
    assert!(data.owed.is_empty(), "{:?}", data.owed);
    assert_eq!(data.annotations[0].popup, Some(1));
    assert_eq!(data.annotations[1].parent, Some(0));

    let outcome = view.import(&document, &data);
    assert_eq!(outcome.annotations, 3, "{outcome:?}");
    assert!(outcome.refused.is_empty(), "{:?}", outcome.refused);
    let added = view.additions();
    assert_eq!(
        added[0].dict.get("Popup"),
        Some(&pdf_syntax::Object::Reference(added[1].id))
    );
    assert_eq!(
        added[1].dict.get("Parent"),
        Some(&pdf_syntax::Object::Reference(added[0].id))
    );
    assert_eq!(
        added[2].dict.get("IRT"),
        Some(&pdf_syntax::Object::Reference(added[0].id))
    );
}

/// A page holding a list box whose `/Opt` pairs an export value with each option, and a radio
/// set whose `/Opt` names each button's export value while `/AP` names its states `/0` and `/1`.
fn form_with_export_values() -> Document {
    Document::open(rebuilt(EXPORT_VALUES_FORM)).expect("the fixture is a valid PDF")
}

/// [`form_with_export_values`]'s objects, for the fixtures that add to them.
const EXPORT_VALUES_FORM: &str = "%PDF-1.7\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R /AcroForm \
         << /Fields [5 0 R 6 0 R] /DR << /Font << /Helv 7 0 R >> >> >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] \
         /Resources << >> /Contents 4 0 R /Annots [5 0 R 8 0 R 9 0 R] >>\nendobj\n\
         4 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n\
         5 0 obj\n<< /Type /Annot /Subtype /Widget /Rect [20 40 180 90] /F 4 /FT /Ch \
         /T (list) /Opt [[(e1) (One)] [(e2) (Two)]] /V (Two) /DA (/Helv 12 Tf 0 g) >>\nendobj\n\
         6 0 obj\n<< /FT /Btn /Ff 49152 /T (radio) /Opt [(Yes) (No)] /V /0 \
         /Kids [8 0 R 9 0 R] >>\nendobj\n\
         7 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica \
         /Encoding /WinAnsiEncoding >>\nendobj\n\
         8 0 obj\n<< /Type /Annot /Subtype /Widget /Parent 6 0 R /Rect [20 10 30 20] /F 4 \
         /AS /0 /AP << /N << /0 10 0 R /Off 10 0 R >> >> >>\nendobj\n\
         9 0 obj\n<< /Type /Annot /Subtype /Widget /Parent 6 0 R /Rect [40 10 50 20] /F 4 \
         /AS /Off /AP << /N << /1 10 0 R /Off 10 0 R >> >> >>\nendobj\n\
         10 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 10 10] /Length 0 >>\nstream\n\
         \nendstream\nendobj\n";

/// This program's own FDF export of the whole form, read back as §12.7.8 reads any FDF file.
fn exported(document: &Document, view: &ViewState) -> FormsData {
    let source = "%PDF-2.0\n1 0 obj\n<< /Type /Catalog >>\nendobj\n\
         2 0 obj\n<< /S /SubmitForm /F << /FS /URL /F (https://example.invalid/cgi) >> \
         /Flags 0 >>\nendobj\ntrailer\n<< /Root 1 0 R /Size 3 >>\n";
    let holder = Document::open(source.as_bytes().to_vec()).expect("the action parses");
    let read = pdf_model::action::read(
        &holder,
        &pdf_syntax::Object::Reference(pdf_syntax::ObjectId::new(2, 0)),
    );
    let action = read
        .into_iter()
        .find_map(|action| match action {
            pdf_model::action::Action::SubmitForm(action) => Some(action),
            _ => None,
        })
        .expect("Table 239's action is read");
    let submission =
        pdf_model::submission::compose(document, view, &action, None).expect("composes");
    let fdf = Document::open(submission.body).expect("the export is an FDF file");
    FormsData::read(&fdf).expect("an FDF catalog")
}

/// The fields page one hands a host, by partial name.
fn field<'a>(
    fields: &'a [pdf_model::form::FormField],
    name: &str,
) -> &'a pdf_model::form::FormField {
    fields
        .iter()
        .find(|field| field.partial() == name)
        .expect("the field is on page one")
}

/// §12.7.5.4: an `/Opt` pair's first element is "the export value that shall be used when
/// exporting interactive form field data from the document", and `/V` names the second. So an
/// import of what this program exported reads an export value back as the option it names, and
/// export then import selects the option the form had selected.
#[test]
fn a_choice_exported_and_imported_selects_the_same_option() {
    let document = form_with_export_values();
    let data = exported(&document, &ViewState::of(&document));
    let mut view = ViewState::of(&document);
    view.import(&document, &data);

    let pages = pdf_model::Pages::new(&document);
    let page = pages.get(0).expect("page one");
    let fields = pdf_model::form::fields(&document, &page, &view);
    let choice = match &field(&fields, "list").control {
        pdf_model::form::Control::Choice(choice) => Some(choice),
        _ => None,
    }
    .expect("a list box");
    assert_eq!(choice.selected, [1], "the option (Two) is selected again");

    let saved = Document::open(view.save(&document).expect("saves").bytes).expect("opens");
    let list = saved.get(pdf_syntax::ObjectId::new(5, 0));
    let value = saved.get_key(list.as_dict().expect("the field"), "V");
    assert_eq!(
        value.as_string().map(pdf_syntax::text_string).as_deref(),
        Some("Two")
    );
}

/// Table 230's `/Opt` for a radio set: "[e]ach entry shall be a text string representing the on
/// state of the corresponding widget annotation", and a button that is on is exported by it. An
/// import of that string turns on the widget whose position it holds, under that widget's own
/// state name.
#[test]
fn a_radio_group_with_opt_survives_export_and_import() {
    let document = form_with_export_values();
    let data = exported(&document, &ViewState::of(&document));
    let mut view = ViewState::of(&document);
    view.import(&document, &data);

    let pages = pdf_model::Pages::new(&document);
    let page = pages.get(0).expect("page one");
    let fields = pdf_model::form::fields(&document, &page, &view);
    let radio = field(&fields, "radio");
    let on: Vec<bool> = radio.widgets.iter().map(|widget| widget.on).collect();
    assert_eq!(on, [true, false], "the first button is on again");

    let saved = Document::open(view.save(&document).expect("saves").bytes).expect("opens");
    let parent = saved.get(pdf_syntax::ObjectId::new(6, 0));
    let value = saved.get_key(parent.as_dict().expect("the field"), "V");
    assert_eq!(
        value.as_name().map(|name| name.as_bytes().to_vec()),
        Some(b"0".to_vec())
    );
}

/// Table 252's `/Fields` is "\[a]n array of references to FDF field dictionaries", which it
/// cites Table 249 for, "describing the root fields that shall be imported", so a template's
/// field is imported on §12.7.8.3.2's one rule — "importing a field causes the values of the
/// entries in the FDF field dictionary to replace those of the corresponding entries in the field"
/// — exactly as a `/Fields` entry of the FDF catalog is (ADR 3965). A field that states only
/// Table 249's `/Ff` replaces the flags and not the value, and after §12.7.6.3's reset the value
/// is the field's `/DV`.
#[test]
fn a_flags_only_template_field_keeps_a_reset() {
    let document = Document::open(form_with_a_template()).expect("the fixture is a valid PDF");
    let mut view = ViewState::of(&document);
    // Table 241 with no `/Fields`: "all fields in the document's interactive form are reset".
    let reset = pdf_model::action::Action::ResetForm(pdf_model::action::ResetForm {
        fields: None,
        exclude: false,
    });
    view.perform(&document, &reset);
    let data = FormsData::read(&fdf(
        "<< /Pages [ << /Templates [ << /TRef << /Name (blank) >> /Rename false \
         /Fields [ << /T (name) /Ff 1 >> ] >> ] >> ] >>",
    ))
    .expect("an FDF catalog");
    assert_eq!(view.import(&document, &data).widgets, 1);

    let (after, _) = drawn(&document, &view);
    assert!(after.contains("factory"), "the /DV: {after:?}");
    assert!(!after.contains("stored"), "{after:?}");
    assert_eq!(saved_value(&document, &view).as_deref(), Some("factory"));
}

/// The same rule over two imports: a template field that states no `/V` replaces no value, so
/// the value an earlier import stated stands (§12.7.8.3.2, Table 252, ADR 3965).
#[test]
fn a_valueless_template_field_keeps_an_earlier_import() {
    let document = Document::open(form_with_a_template()).expect("the fixture is a valid PDF");
    let mut view = ViewState::of(&document);
    let first = FormsData::read(&fdf("<< /Fields [ << /T (name) /V (imported) >> ] >>"))
        .expect("an FDF catalog");
    view.import(&document, &first);
    let template = FormsData::read(&fdf(
        "<< /Pages [ << /Templates [ << /TRef << /Name (blank) >> /Rename false \
         /Fields [ << /T (name) /SetFf 1 >> ] >> ] >> ] >>",
    ))
    .expect("an FDF catalog");
    assert_eq!(view.import(&document, &template).widgets, 1);

    let (after, _) = drawn(&document, &view);
    assert!(after.contains("imported"), "{after:?}");
    assert!(!after.contains("stored"), "{after:?}");
    assert_eq!(saved_value(&document, &view).as_deref(), Some("imported"));
}

/// §12.7.5.4's `/Opt` pair: the first element is "the export value that shall be used when
/// exporting interactive form field data from the document", and `/V` names the second. A
/// template's field is a Table 249 field (Table 252), so its `/V (e2)` reads back as the option
/// `Two` just as a catalog `/Fields` entry's does (ADR 3968).
#[test]
fn a_template_fields_export_value_selects_its_option() {
    let body = EXPORT_VALUES_FORM.replace("/V (Two)", "/V (One)").replace(
        "/DR << /Font << /Helv 7 0 R >> >> >> >>",
        "/DR << /Font << /Helv 7 0 R >> >> >> \
             /Names << /Templates << /Names [(blank) 11 0 R] >> >> >>",
    ) + "11 0 obj\n<< /Type /Template /MediaBox [0 0 300 150] /Resources << >> \
           /Contents 12 0 R >>\nendobj\n\
           12 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n";
    let document = Document::open(rebuilt(&body)).expect("the fixture is a valid PDF");
    let mut view = ViewState::of(&document);
    let data = FormsData::read(&fdf(
        "<< /Pages [ << /Templates [ << /TRef << /Name (blank) >> /Rename false \
         /Fields [ << /T (list) /V (e2) >> ] >> ] >> ] >>",
    ))
    .expect("an FDF catalog");
    assert_eq!(view.import(&document, &data).widgets, 1);

    let pages = pdf_model::Pages::new(&document);
    let page = pages.get(0).expect("page one");
    let fields = pdf_model::form::fields(&document, &page, &view);
    let choice = match &field(&fields, "list").control {
        pdf_model::form::Control::Choice(choice) => Some(choice),
        _ => None,
    }
    .expect("a list box");
    assert_eq!(choice.selected, [1], "the option (Two) is selected");

    let saved = Document::open(view.save(&document).expect("saves").bytes).expect("opens");
    let list = saved.get(pdf_syntax::ObjectId::new(5, 0));
    let value = saved.get_key(list.as_dict().expect("the field"), "V");
    assert_eq!(
        value.as_string().map(pdf_syntax::text_string).as_deref(),
        Some("Two")
    );
}

/// A template page's field of two widgets, its `/Kids` stated as `kids`, and object 9 the array
/// of the two for a reference to name.
fn template_of_two_widgets(kids: &str) -> Document {
    Document::open(rebuilt(&format!(
        "%PDF-1.7\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] \
         /DA (/Helv 12 Tf 0 g) /DR << /Font << /Helv 8 0 R >> >> >> \
         /Names << /Templates << /Names [(stamp) 4 0 R] >> >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Resources << >> >>\nendobj\n\
         4 0 obj\n<< /Type /Template /MediaBox [0 0 200 100] /Resources << >> \
         /Annots [6 0 R 7 0 R] >>\nendobj\n\
         5 0 obj\n<< /FT /Tx /T (twice) /Kids {kids} >>\nendobj\n\
         6 0 obj\n<< /Type /Annot /Subtype /Widget /Parent 5 0 R /Rect [20 10 90 30] /F 4 >>\nendobj\n\
         7 0 obj\n<< /Type /Annot /Subtype /Widget /Parent 5 0 R /Rect [20 50 90 70] /F 4 >>\nendobj\n\
         8 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n\
         9 0 obj\n[6 0 R 7 0 R]\nendobj\n"
    )))
    .expect("the fixture is a valid PDF")
}

/// ISO 32000-2 §7.3.10 lets any value be an indirect reference, so a field whose `/Kids` is one is
/// copied onto the appended page as one whose `/Kids` is direct is: the copy names the two copied
/// widgets, each naming it in `/Parent` (§12.7.4.1), and the original goes on naming its own.
#[test]
fn a_template_fields_kids_are_copied_whether_direct_or_a_reference() {
    use pdf_syntax::{Object, ObjectId};

    for kids in ["[6 0 R 7 0 R]", "9 0 R"] {
        let document = template_of_two_widgets(kids);
        let data = FormsData::read(&fdf(
            "<< /Pages [ << /Templates [ << /TRef << /Name (stamp) >> >> ] >> ] >>",
        ))
        .expect("an FDF catalog");
        let mut view = ViewState::of(&document);
        assert_eq!(view.import(&document, &data).pages, 1);
        let saved = Document::open(view.save(&document).expect("saves").bytes).expect("opens");
        let references = |object: &Object| -> Vec<ObjectId> {
            object
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Object::as_reference)
                .collect()
        };
        let kids_of = |field: ObjectId| {
            let field = saved.get(field);
            references(&saved.get_key(field.as_dict().expect("a field"), "Kids"))
        };
        let form = saved.get_key(&saved.catalog().expect("a catalog"), "AcroForm");
        let fields = references(&saved.get_key(form.as_dict().expect("a form"), "Fields"));
        let [original, copy] = fields.as_slice() else {
            panic!("{kids}: the field and its copy: {fields:?}");
        };
        let page = pdf_model::Pages::new(&saved).get(1).expect("the new page");
        let widgets = references(&saved.get_key(&page.dict, "Annots"));
        assert_eq!(widgets.len(), 2, "{kids}");
        assert_eq!(kids_of(*copy), widgets, "{kids}: the copy's own widgets");
        for widget in &widgets {
            let widget = saved.get(*widget);
            let parent = widget.as_dict().and_then(|dict| dict.get("Parent"));
            assert_eq!(parent.and_then(Object::as_reference), Some(*copy), "{kids}");
        }
        assert_eq!(
            kids_of(*original),
            [ObjectId::new(6, 0), ObjectId::new(7, 0)],
            "{kids}: the original's"
        );
    }
}

/// [`form`] with its text field below the fields `parents` states, `top` being the object number
/// of the one the form lists and `above` that of the text field's own parent.
fn nested_form(top: u32, above: u32, parents: &str) -> Document {
    let form = String::from_utf8(form()).expect("the fixture is ASCII");
    let nested = form
        .replace(
            "/Fields [5 0 R 6 0 R]",
            &format!("/Fields [{top} 0 R 6 0 R]"),
        )
        .replace(
            "/T (name) /V (stored)",
            &format!("/Parent {above} 0 R /T (name)"),
        )
        .replace("xref\n0", &format!("{parents}xref\n0"));
    Document::open(rebuilt(&nested)).expect("the fixture is a valid PDF")
}

/// Object `number` of `document` as the view's save writes it.
fn saved_object(document: &Document, view: &ViewState, number: u32) -> pdf_syntax::Object {
    let written = view.save(document).expect("the view saves");
    let saved = Document::open(written.bytes).expect("the saved file opens");
    saved.get(pdf_syntax::ObjectId::new(number, 0))
}

/// **A field above others is a field of the document.** ISO 32000-2 §12.7.4.2 gives it a fully
/// qualified name of its own, and an FDF writes it as Table 249's node holding the `/Kids`; so a
/// file naming it names nothing the document lacks, and stating nothing of it asks for nothing.
#[test]
fn a_field_above_others_is_not_reported_as_missing() {
    let document = nested_form(8, 8, "8 0 obj\n<< /T (address) /Kids [5 0 R] >>\nendobj\n");
    let mut view = ViewState::of(&document);
    let data = FormsData::read(&fdf(
        "<< /Fields [ << /T (address) /Kids [ << /T (name) /V (Lovelace) >> ] >> ] >>",
    ))
    .expect("an FDF catalog");
    let outcome = view.import(&document, &data);
    assert_eq!(outcome.unmatched, [] as [String; 0]);
    assert_eq!(outcome.refused, [] as [String; 0]);
    assert_eq!(outcome.widgets, 1);
    assert!(drawn(&document, &view).0.contains("Lovelace"));

    let elsewhere = FormsData::read(&fdf(
        "<< /Fields [ << /T (addres) /Kids [ << /T (name) /V (Byron) >> ] >> ] >>",
    ))
    .expect("an FDF catalog");
    assert_eq!(
        view.import(&document, &elsewhere).unmatched,
        ["addres", "addres.name"],
        "a name that is no field's is still one"
    );
}

/// **What an FDF states of a field above others, the fields below it inherit** (§12.7.4.1), each
/// unless something between states its own: Table 226's `/V` and `/Ff`. An entry of a widget has
/// no widget there to go to, and is said.
#[test]
fn what_is_stated_of_a_field_above_others_is_what_those_below_inherit() {
    let read_only = |view: &ViewState, document: &Document| {
        let page = pdf_model::Pages::new(document).get(0).expect("page one");
        pdf_model::form::fields(document, &page, view)
            .iter()
            .map(|field| (field.name.qualified.to_string(), field.read_only))
            .collect::<Vec<_>>()
    };
    let import = |document: &Document, entries: &str| {
        let mut view = ViewState::of(document);
        let data = FormsData::read(&fdf(&format!(
            "<< /Fields [ << /T (address) {entries} >> ] >>"
        )))
        .expect("an FDF catalog");
        let outcome = view.import(document, &data);
        assert_eq!(outcome.unmatched, [] as [String; 0]);
        (view, outcome)
    };
    let inheriting = nested_form(8, 8, "8 0 obj\n<< /T (address) /Kids [5 0 R] >>\nendobj\n");

    let (view, outcome) = import(&inheriting, "/SetFf 1 /V (Lovelace)");
    assert!(drawn(&inheriting, &view).0.contains("Lovelace"));
    assert!(
        read_only(&view, &inheriting).contains(&("address.name".to_owned(), true)),
        "{:?}",
        read_only(&view, &inheriting)
    );
    assert_eq!(outcome.widgets, 1);
    assert_eq!(outcome.refused, [] as [String; 0]);

    // The child's own dictionary comes after its parent's and replaces what it states alone.
    let (view, outcome) = import(
        &inheriting,
        "/SetFf 1 /V (Lovelace) /Kids [ << /T (name) /V (Byron) >> ]",
    );
    let (text, _) = drawn(&inheriting, &view);
    assert!(
        text.contains("Byron") && !text.contains("Lovelace"),
        "{text:?}"
    );
    assert!(read_only(&view, &inheriting).contains(&("address.name".to_owned(), true)));
    assert_eq!(outcome.widgets, 1, "one widget, however many dictionaries");

    // A nameless node between the two states a value and flags of its own.
    let shadowed = nested_form(
        8,
        9,
        "8 0 obj\n<< /T (address) /Kids [9 0 R] >>\nendobj\n\
         9 0 obj\n<< /Parent 8 0 R /V (between) /Ff 0 /Kids [5 0 R] >>\nendobj\n",
    );
    let (view, _) = import(&shadowed, "/SetFf 1 /V (Lovelace)");
    assert!(drawn(&shadowed, &view).0.contains("between"));
    assert!(read_only(&view, &shadowed).contains(&("address.name".to_owned(), false)));

    let (_, outcome) = import(&inheriting, "/F 2");
    assert_eq!(outcome.widgets, 0);
    assert!(
        matches!(outcome.refused.as_slice(), [said] if said.starts_with("/F of the field address")),
        "{:?}",
        outcome.refused
    );
}

/// What happens to the text field `address.name` of a [`field_below_address`] document.
#[derive(Debug, Clone, Copy)]
enum Happens {
    /// A person types a value.
    Typed(&'static str),
    /// A person clears the field.
    Cleared,
    /// A reset-form action resets every field (§12.7.6.3).
    Reset,
    /// An FDF of these `/Fields` is imported.
    Imported(&'static str),
}

/// [`form`] with its text field a kid of a field `address` that states nothing, and `own` its own
/// value entries.
fn field_below_address(own: &str) -> Document {
    let form = String::from_utf8(form()).expect("the fixture is ASCII");
    let nested = form
        .replace("/Fields [5 0 R 6 0 R]", "/Fields [8 0 R 6 0 R]")
        .replace(
            "/T (name) /V (stored) /DV (factory)",
            &format!("/Parent 8 0 R /T (name) {own}"),
        )
        .replace(
            "xref\n0",
            "8 0 obj\n<< /T (address) /Kids [5 0 R] >>\nendobj\nxref\n0",
        );
    Document::open(rebuilt(&nested)).expect("the fixture is a valid PDF")
}

/// `step` done to `view`, and what an import said it did not do.
fn happen(view: &mut ViewState, document: &Document, step: Happens) -> Vec<String> {
    match step {
        Happens::Typed(text) => {
            let typed = Entered::Text(text.to_owned());
            assert_eq!(view.set_field(document, "address.name", &typed), 1);
        }
        Happens::Cleared => {
            let taken = view.set_field(document, "address.name", &Entered::Cleared);
            assert_eq!(taken, 1);
        }
        Happens::Reset => {
            view.perform(
                document,
                &pdf_model::action::Action::ResetForm(pdf_model::action::ResetForm {
                    fields: None,
                    exclude: false,
                }),
            );
        }
        Happens::Imported(fields) => {
            let data = FormsData::read(&fdf(&format!("<< /Fields [ {fields} ] >>")))
                .expect("an FDF catalog");
            return view.import(document, &data).refused;
        }
    }
    Vec::new()
}

/// **A value stated of a field above reaches a field below only while that field states none**, and
/// what a person typed, a reset set or an earlier import gave is a value it states. §12.7.4.1: "if
/// they are not explicitly specified for a given field, their values are taken from those of its
/// parent in the field hierarchy". Each sequence is worked by hand from that sentence, §12.7.6.3's
/// "it shall set the value of the V entry in the field dictionary to that of the DV entry" and "If
/// no default value is defined for a field, its V entry shall be removed", and §12.7.8.3.2's
/// replacement.
///
/// Every sequence is walked twice: in one view, and with the document saved and opened again after
/// each step, which has to come to the same value because a save writes what the view shows.
#[test]
fn a_value_of_a_field_above_leaves_what_the_field_was_given() {
    use Happens::{Cleared, Imported, Reset, Typed};
    const ABOVE: Happens = Imported("<< /T (address) /V (above) >>");
    const OWN: Happens = Imported("<< /T (address) /Kids [ << /T (name) /V (first) >> ] >>");
    // The field's own entries, what happens, the value it then holds, and whether the last import
    // had to say that a value given here stands.
    let sequences: [(&str, &[Happens], &str, bool); 14] = [
        ("/DV (factory)", &[ABOVE], "above", false),
        ("/DV (factory)", &[Typed("typed"), ABOVE], "typed", true),
        ("/DV (factory)", &[OWN, ABOVE], "first", true),
        (
            "/DV (factory)",
            &[ABOVE, Typed("typed"), ABOVE],
            "typed",
            true,
        ),
        ("/DV (factory)", &[Typed("typed"), OWN], "first", false),
        // A clear removes the field's /V, and the field inherits again.
        (
            "/DV (factory)",
            &[Typed("typed"), Cleared, ABOVE],
            "above",
            false,
        ),
        // A reset sets /V to the /DV, which is then the field's own.
        ("/DV (factory)", &[Reset, ABOVE], "factory", true),
        (
            "/DV (factory)",
            &[Typed("typed"), Reset, ABOVE],
            "factory",
            true,
        ),
        // With no /DV it removes the /V, and the field inherits.
        ("/V (stored)", &[Reset, ABOVE], "above", false),
        (
            "/V (stored)",
            &[Reset, Typed("typed"), ABOVE],
            "typed",
            true,
        ),
        // One that finds the /DV there already changes nothing: the document states the value.
        ("/V (kept) /DV (kept)", &[Reset, ABOVE], "kept", false),
        ("/V (stored)", &[ABOVE], "stored", false),
        // One file, the field's dictionary before the one above it: two statements of one file
        // about two fields, and nothing given here to speak of.
        (
            "/DV (factory)",
            &[Imported(
                "<< /T (address) /Kids [ << /T (name) /V (first) >> ] >> \
                 << /T (address) /V (above) >>",
            )],
            "first",
            false,
        ),
        // The later dictionary is the field's own, so nothing is kept back from it.
        (
            "/DV (factory)",
            &[
                Typed("typed"),
                Imported("<< /T (address) /V (above) /Kids [ << /T (name) /V (first) >> ] >>"),
            ],
            "first",
            false,
        ),
    ];
    let shows = |document: &Document, view: &ViewState, value: &str| {
        let (text, _) = drawn(document, view);
        let every = ["above", "typed", "first", "factory", "stored", "kept"];
        let shown: Vec<_> = every.into_iter().filter(|one| text.contains(one)).collect();
        assert_eq!(shown, [value], "{text:?}");
    };
    for (own, steps, value, keeps) in sequences {
        println!("{own}: {steps:?}");
        let document = field_below_address(own);
        let mut view = ViewState::of(&document);
        let mut said = Vec::new();
        for step in steps {
            said = happen(&mut view, &document, *step);
        }
        shows(&document, &view, value);
        assert_eq!(said.len(), usize::from(keeps), "{said:?}");
        assert!(
            said.iter().all(|line| line.contains("address.name")),
            "the field that kept its value is named: {said:?}"
        );

        let mut document = field_below_address(own);
        for step in steps {
            let mut view = ViewState::of(&document);
            let _ = happen(&mut view, &document, *step);
            let written = view.save(&document).expect("the view saves");
            document = Document::open(written.bytes).expect("the saved file opens");
        }
        shows(&document, &ViewState::of(&document), value);
    }
}

/// **The value of a field above is under what was typed, not lost to it.** Once the typing is
/// forgotten (`ViewState::clear_field`) the field is one nobody typed into, which inherits what the
/// import stated of its parent. Each later import of the parent replaces the one under the typing,
/// and the typing goes on standing.
#[test]
fn undoing_what_was_typed_leaves_the_field_inheriting_the_import() {
    let document = field_below_address("");
    let mut view = ViewState::of(&document);
    let shows = |view: &ViewState, value: &str| {
        let (text, _) = drawn(&document, view);
        assert!(text.contains(value), "{value}: {text:?}");
    };
    happen(&mut view, &document, Happens::Typed("typed"));
    for above in ["one", "two"] {
        let data = FormsData::read(&fdf(&format!(
            "<< /Fields [ << /T (address) /V ({above}) >> ] >>"
        )))
        .expect("an FDF catalog");
        let outcome = view.import(&document, &data);
        assert_eq!(outcome.widgets, 0, "no widget shows a new value");
        assert_eq!(outcome.refused.len(), 1, "{:?}", outcome.refused);
        shows(&view, "typed");
    }
    view.clear_field(&document, "address.name");
    shows(&view, "two");
    // The same after a save: what is written is the typed value alone.
    happen(&mut view, &document, Happens::Typed("again"));
    let written = view.save(&document).expect("the view saves");
    let saved = Document::open(written.bytes).expect("the saved file opens");
    let (text, _) = drawn(&saved, &ViewState::of(&saved));
    assert!(text.contains("again") && !text.contains("two"), "{text:?}");
}

/// **An import kept under what was typed is no unsaved work**: a save writes the typed value and
/// nothing of it, so the file that has the one has all there is. Its flags are written, and so is
/// the value once the typing is undone.
#[test]
fn an_import_under_what_was_typed_leaves_a_saved_document_saved() {
    let document = field_below_address("");
    let mut view = ViewState::of(&document);
    happen(&mut view, &document, Happens::Typed("typed"));
    view.mark_saved();
    let written = view.save(&document).expect("the view saves").bytes;
    let above = |entries: &str| format!("<< /Fields [ << /T (address) {entries} >> ] >>");
    let import = |view: &mut ViewState, entries: &str| {
        let data = FormsData::read(&fdf(&above(entries))).expect("an FDF catalog");
        let _ = view.import(&document, &data);
    };
    import(&mut view, "/V (above)");
    assert!(!view.unsaved(), "a save would change nothing");
    assert_eq!(view.save(&document).expect("the view saves").bytes, written);

    let mut undone = view.clone();
    undone.clear_field(&document, "address.name");
    assert!(undone.unsaved(), "the file has the typed value");
    undone.mark_saved();
    import(&mut undone, "/V (other)");
    assert!(undone.unsaved(), "the file has the first import's value");

    import(&mut view, "/Ff 1");
    assert!(view.unsaved(), "a save would write the flags");
}

/// **How near the widget a value was stated is remembered**: the field `address.home.name` takes
/// what is stated of `address`, then what is stated of `address.home`, which is nearer; a later
/// value of `address` does not reach past that one, and a later value of `address.home` replaces
/// it. Table 226's `/Ff` is inherited by the same sentence and goes the same way.
#[test]
fn a_later_import_replaces_what_was_stated_as_near_the_field_and_not_nearer() {
    let document = nested_form(
        8,
        9,
        "8 0 obj\n<< /T (address) /Kids [9 0 R] >>\nendobj\n\
         9 0 obj\n<< /Parent 8 0 R /T (home) /Kids [5 0 R] >>\nendobj\n",
    );
    let mut view = ViewState::of(&document);
    let address = |entries: &str| format!("<< /T (address) {entries} >>");
    let home = |entries: &str| address(&format!("/Kids [ << /T (home) {entries} >> ]"));
    for (fields, value) in [
        (address("/V (one)"), "one"),
        (address("/V (two)"), "two"),
        (home("/V (three)"), "three"),
        (address("/V (four)"), "three"),
        (home("/V (five)"), "five"),
    ] {
        let data =
            FormsData::read(&fdf(&format!("<< /Fields [ {fields} ] >>"))).expect("an FDF catalog");
        view.import(&document, &data);
        let (text, _) = drawn(&document, &view);
        assert!(text.contains(value), "{fields}: {text:?}");
    }

    let read_only = |view: &ViewState| view.field_read_only(&document, "address.home.name");
    let mut view = ViewState::of(&document);
    for (fields, locked) in [
        (address("/SetFf 1"), true),
        (address("/Ff 0"), false),
        (home("/SetFf 1"), true),
        (address("/Ff 0"), true),
        (home("/Ff 0"), false),
    ] {
        let data =
            FormsData::read(&fdf(&format!("<< /Fields [ {fields} ] >>"))).expect("an FDF catalog");
        view.import(&document, &data);
        assert_eq!(read_only(&view), locked, "{fields}");
    }
}

/// **A field named by the empty string is a level of the name on both sides.** §12.7.4.2: "the
/// fully qualified name shall be formed by appending the child field's partial name to the
/// parent's fully qualified name, separated by a PERIOD". An FDF stating the document's own three
/// names is about the document's own field.
#[test]
fn an_empty_partial_name_is_a_level_in_an_fdf_as_in_the_document() {
    let document = nested_form(
        8,
        9,
        "8 0 obj\n<< /T (p) /Kids [9 0 R] >>\nendobj\n\
         9 0 obj\n<< /Parent 8 0 R /T () /Kids [5 0 R] >>\nendobj\n",
    );
    let mut view = ViewState::of(&document);
    let data = FormsData::read(&fdf(
        "<< /Fields [ << /T (p) /Kids [ << /T () /Kids [ << /T (name) /V (Lovelace) >> ] >> ] >> ] >>",
    ))
    .expect("an FDF catalog");
    let names: Vec<&str> = data
        .fields
        .iter()
        .map(|field| field.name.as_str())
        .collect();
    assert_eq!(names, ["p", "p.", "p..name"]);
    assert_eq!(view.import(&document, &data).unmatched, [] as [String; 0]);
    assert!(drawn(&document, &view).0.contains("Lovelace"));
}

/// **What an import puts in the document is a value and no reference into the other file.**
/// §12.7.8.3.2 replaces "the values of the entries", and §7.3.10 makes a reference mean an object
/// of the file it stands in: object 5 of the FDF is a string, and object 5 here is the field.
#[test]
fn an_imported_array_holds_values_and_not_the_other_files_references() {
    let list = String::from_utf8(form())
        .expect("the fixture is ASCII")
        .replace(
            "/FT /Tx /T (name) /V (stored) /DV (factory)",
            "/FT /Ch /Ff 2097152 /T (name) /Opt [(red) (green)] /V (green)",
        );
    let document = Document::open(rebuilt(&list)).expect("the fixture is a valid PDF");
    let import = |entries: &str, objects: &str| {
        let bytes = format!(
            "%FDF-1.2\n1 0 obj\n<< /FDF << /Fields [ << /T (name) {entries} >> ] >> >>\nendobj\n\
             {objects}trailer\n<< /Root 1 0 R >>\n%%EOF\n"
        );
        let file = Document::open(bytes.into_bytes()).expect("an FDF file opens");
        let data = FormsData::read(&file).expect("an FDF catalog");
        assert_eq!(data.fields[0].owed, [] as [&str; 0]);
        let mut view = ViewState::of(&document);
        view.import(&document, &data);
        saved_object(&document, &view, 5)
    };
    let strings = |field: &pdf_syntax::Object, key: &str| -> Vec<Option<String>> {
        let stated = field
            .as_dict()
            .and_then(|field| field.get(key))
            .cloned()
            .expect("the entry is written");
        let one = [stated.clone()];
        stated
            .as_array()
            .unwrap_or(&one)
            .iter()
            .map(|item| item.as_string().map(pdf_syntax::text_string))
            .collect()
    };
    let field = import("/V [5 0 R]", "5 0 obj\n(red)\nendobj\n");
    assert_eq!(strings(&field, "V"), [Some("red".to_owned())]);

    let field = import(
        "/Opt [[8 0 R (/Helv 0 Tf)] (Blue)] /V (Blue)",
        "8 0 obj\n(Red)\nendobj\n",
    );
    assert_eq!(
        strings(&field, "Opt"),
        [Some("Red".to_owned()), Some("Blue".to_owned())]
    );
}

/// Table 250's `/A` in an imported `/IF` crosses as its two numbers.
#[test]
fn an_imported_icon_fit_holds_no_reference_of_the_other_file() {
    let file = Document::open(
        b"%FDF-1.2\n1 0 obj\n<< /FDF << /Fields [ << /T (name) /IF << /S /P /A [6 0 R 0.25] >> >> ] >> >>\n\
          endobj\n6 0 obj\n0.75\nendobj\ntrailer\n<< /Root 1 0 R >>\n%%EOF\n"
            .to_vec(),
    )
    .expect("an FDF file opens");
    let data = FormsData::read(&file).expect("an FDF catalog");
    let fit = data.fields[0].icon_fit.as_ref().expect("Table 249's /IF");
    let place: Vec<Option<f64>> = fit
        .get("A")
        .and_then(pdf_syntax::Object::as_array)
        .expect("Table 250's /A")
        .iter()
        .map(pdf_syntax::Object::as_number)
        .collect();
    assert_eq!(place, [Some(0.75), Some(0.25)]);
}
