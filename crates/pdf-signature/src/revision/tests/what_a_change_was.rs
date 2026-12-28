//! What an update changed is decided by the signed revision, never by what the update calls it
//! (ISO 32000-2 §12.8.2.2.2, Table 257), each case beside the honest update it must not refuse.

use super::*;

/// The fixture's page drawing object 6, so that a test can change what the page shows.
const DRAWN_PAGE: &str =
    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Contents 6 0 R /Annots [5 0 R 7 0 R] >>";
/// That content.
const CONTENT: &str = "<< /Length 9 >>\nstream\n1 1 11 11\nendstream";
/// A catalog whose form holds the signature field and the text field, object 7.
const FORM: &str = "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> \
                    /AcroForm << /Fields [5 0 R 7 0 R] /SigFlags 3 >> >>";
/// A second signature value: another range and other octets than the fixture's own.
pub(super) const SECOND_VALUE: &str = "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
                            /ByteRange [0 1 2 3] /Contents <0badcafe> >>";

/// A signed file whose object 3 is `page`, with `extra` after the five fixture objects.
pub(super) fn signed_with_page(catalog: &str, page: &str, extra: &[&str]) -> Vec<u8> {
    let mut objects = vec![
        catalog,
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
        page,
        SIGNATURE,
        "<< /FT /Sig /T (Signature1) /V 4 0 R /Subtype /Widget >>",
    ];
    objects.extend_from_slice(extra);
    signed_objects(&objects, "")
}

/// The comparison of `bytes` with what its first signature signed.
pub(super) fn compared(bytes: Vec<u8>) -> Comparison {
    let document = Document::open(bytes).expect("a valid file");
    assert!(!document.was_recovered(), "read through its own table");
    let found = signatures(&document);
    let first = found.first().expect("the certification signature");
    Comparison::of(first, &document).expect("two comparable states")
}

/// `bytes` after one update writing `objects`, compared.
pub(super) fn after(mut bytes: Vec<u8>, objects: &[(u32, &str)]) -> Comparison {
    update(&mut bytes, objects, &[], 1);
    compared(bytes)
}

/// The three levels Table 257 states.
pub(super) const LEVELS: [Modification; 3] = [
    Modification::None,
    Modification::FormFilling,
    Modification::FormFillingAndAnnotation,
];

/// Asserts that `level` does not permit what changed.
pub(super) fn refused(comparison: &Comparison, level: Modification) {
    let judgement = comparison.against(level);
    assert!(
        matches!(judgement, Judgement::NotPermitted { .. }),
        "{level:?}: {judgement:?}, {:?}",
        detail(comparison, level)
    );
}

/// Asserts that `level` permits everything that changed.
pub(super) fn permitted(comparison: &Comparison, level: Modification) {
    let judgement = comparison.against(level);
    assert!(
        matches!(judgement, Judgement::WithinWhatIsPermitted { .. }),
        "{level:?}: {judgement:?}, {:?}",
        detail(comparison, level)
    );
}

/// **A page's content rewritten is refused whatever type the update gives it.** Table 257's
/// lists name filling in, instantiating, signing and annotating; a content stream is none of
/// them, and a name the update writes into its dictionary does not make it one.
#[test]
fn a_content_stream_is_what_the_page_draws_whatever_type_the_update_writes_in_it() {
    for named in [
        "/Type /DocTimeStamp",
        "/Type /Sig",
        "/Type /Annot",
        "/Subtype /Widget /Rect [0 0 1 1]",
        "/FT /Tx",
        "/FT /Sig",
        "/Type /XRef",
    ] {
        let rewritten = format!("<< {named} /Length 9 >>\nstream\n2 2 22 22\nendstream");
        let comparison = after(
            signed_with_page(FORM, DRAWN_PAGE, &[CONTENT, EMPTY_FIELD]),
            &[(6, &rewritten)],
        );
        for level in LEVELS {
            refused(&comparison, level);
        }
    }
}

/// The same content stream where the **signed** revision already gave it an annotation's or a
/// field's entries: the page draws it, and that is what it is.
#[test]
fn a_content_stream_signed_with_an_annotations_entries_is_still_the_pages_content() {
    for named in ["/Type /Annot", "/FT /Tx", "/FT /Sig"] {
        let signed = format!("<< {named} /Length 9 >>\nstream\n1 1 11 11\nendstream");
        let rewritten = format!("<< {named} /Length 9 >>\nstream\n2 2 22 22\nendstream");
        let comparison = after(
            signed_with_page(FORM, DRAWN_PAGE, &[&signed, EMPTY_FIELD]),
            &[(6, &rewritten)],
        );
        for level in LEVELS {
            refused(&comparison, level);
        }
    }
}

/// **A redefined object is not validation material because a new store names it, nor a timestamp
/// field because the update gives it one's entries.** Table 257's exception is for updates
/// "which include only the data necessary to add DSS's" and document timestamps.
#[test]
fn a_page_or_its_content_named_by_a_new_store_or_timestamp_is_not_carved_out() {
    let store = FORM.replace("/AcroForm", "/DSS << /Certs [6 0 R] >> /AcroForm");
    let comparison = after(
        signed_with_page(FORM, DRAWN_PAGE, &[CONTENT, EMPTY_FIELD]),
        &[
            (1, &store),
            (6, "<< /Length 9 >>\nstream\n2 2 22 22\nendstream"),
        ],
    );
    let judgement = comparison.against(Modification::None);
    assert!(
        matches!(
            judgement,
            Judgement::NotPermitted { .. } | Judgement::NotClassified { .. }
        ),
        "{judgement:?}"
    );

    let comparison = after(
        signed_with_page(FORM, DRAWN_PAGE, &[CONTENT, EMPTY_FIELD]),
        &[
            (
                3,
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 90 90] /Contents 6 0 R \
                 /Annots [5 0 R 7 0 R] /FT /Sig /V 8 0 R >>",
            ),
            (
                8,
                "<< /Type /DocTimeStamp /ByteRange [0 1 2 3] /Contents <0badcafe> >>",
            ),
        ],
    );
    let judgement = comparison.against(Modification::None);
    assert!(
        matches!(
            judgement,
            Judgement::NotPermitted { .. } | Judgement::NotClassified { .. }
        ),
        "{judgement:?}"
    );
}

/// The text field, object 7, filled in with `appearance` as its `/AP /N`.
fn filled(appearance: &str) -> String {
    format!(
        "<< /FT /Tx /T (Name) /Subtype /Widget /Type /Annot /Rect [100 200 300 220] /P 3 0 R \
         /V (Ada) /AP << /N {appearance} >> >>"
    )
}

/// **The page's content does not become an appearance by a filled field naming it.** The control
/// is the same filling with an appearance stream of its own.
#[test]
fn a_filled_field_naming_the_pages_content_does_not_make_it_an_appearance() {
    let signed = || signed_with_page(FORM, DRAWN_PAGE, &[CONTENT, EMPTY_FIELD]);
    let comparison = after(
        signed(),
        &[
            (6, "<< /Length 9 >>\nstream\n2 2 22 22\nendstream"),
            (7, &filled("6 0 R")),
        ],
    );
    refused(&comparison, Modification::FormFilling);
    refused(&comparison, Modification::FormFillingAndAnnotation);

    let comparison = after(signed(), &[(7, &filled("8 0 R")), (8, APPEARANCE)]);
    permitted(&comparison, Modification::FormFilling);
}

/// An appearance the field already had, redefined as the field is filled in again, is part of
/// filling it in — unless another annotation the update left alone shows it too.
#[test]
fn a_fields_own_appearance_rewritten_is_filling_in_and_a_shared_one_is_not() {
    let shown = "<< /FT /Tx /T (Name) /Subtype /Widget /Type /Annot /Rect [100 200 300 220] \
                 /P 3 0 R /V (Eve) /AP << /N 8 0 R >> >>";
    let rewritten = "<< /Type /XObject /Subtype /Form /BBox [0 0 200 20] /Length 2 >>\n\
                     stream\nq \nendstream";
    let comparison = after(
        signed_with_page(FORM, DRAWN_PAGE, &[CONTENT, shown, APPEARANCE]),
        &[(7, &filled("8 0 R")), (8, rewritten)],
    );
    permitted(&comparison, Modification::FormFilling);

    let page = DRAWN_PAGE.replace("7 0 R]", "7 0 R 9 0 R]");
    let stamp = "<< /Type /Annot /Subtype /Stamp /Rect [0 0 9 9] /AP << /N 8 0 R >> >>";
    let comparison = after(
        signed_with_page(FORM, &page, &[CONTENT, shown, APPEARANCE, stamp]),
        &[(7, &filled("8 0 R")), (8, rewritten)],
    );
    refused(&comparison, Modification::FormFilling);
}

/// **An object the signed page already named and nobody had defined is the page's content when
/// an update supplies it** (§7.3.10 reads the reference as null until then), whatever else names
/// it.
#[test]
fn an_object_the_signed_page_was_left_waiting_for_is_the_pages_content() {
    let page = DRAWN_PAGE.replace("/Contents 6 0 R", "/Contents [6 0 R 8 0 R]");
    let comparison = after(
        signed_with_page(FORM, &page, &[CONTENT, EMPTY_FIELD]),
        &[(7, &filled("8 0 R")), (8, APPEARANCE)],
    );
    refused(&comparison, Modification::FormFilling);
}

/// A template instantiated onto a page whose `/Contents` is another page's own content stream,
/// redefined to say what the template says, changes that other page.
#[test]
fn an_instantiated_page_does_not_take_another_pages_content_with_it() {
    let catalog = CATALOG_WITH_A_TEMPLATE;
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Contents 8 0 R >>";
    let signed = || signed_with_page(catalog, page, &[TEMPLATE, TEMPLATE_CONTENT, CONTENT]);
    let comparison = after(
        signed(),
        &[
            (2, "<< /Type /Pages /Count 2 /Kids [3 0 R 9 0 R] >>"),
            (8, TEMPLATE_CONTENT),
            (9, page),
        ],
    );
    refused(&comparison, Modification::FormFilling);

    let added = page.replace("8 0 R", "7 0 R");
    let comparison = after(
        signed(),
        &[
            (2, "<< /Type /Pages /Count 2 /Kids [3 0 R 9 0 R] >>"),
            (9, &added),
        ],
    );
    permitted(&comparison, Modification::FormFilling);
}

/// A page is a template's only with the resources and boxes the template states: the same content
/// under other resources draws other marks.
#[test]
fn a_page_with_a_templates_content_and_other_resources_is_not_that_template() {
    let resources = "/Resources << /XObject << /Im0 8 0 R >> >>";
    let comparison = after(
        signed_file_under(
            CATALOG_WITH_A_TEMPLATE,
            &[TEMPLATE, TEMPLATE_CONTENT, APPEARANCE],
        ),
        &[
            (2, "<< /Type /Pages /Count 2 /Kids [3 0 R 9 0 R] >>"),
            (
                9,
                &format!(
                    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Contents 7 0 R \
                     {resources} >>"
                ),
            ),
        ],
    );
    refused(&comparison, Modification::FormFilling);
}

/// **The signed pages keep their order when a template joins them.** Instantiating adds a page;
/// it does not move or repeat the pages the signer saw.
#[test]
fn pages_reordered_or_repeated_beside_an_instantiation_are_not_permitted() {
    let second = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>";
    let added = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Contents 7 0 R >>";
    let with_kids = |kids: &str| {
        let pages = format!("<< /Type /Pages /Count 3 /Kids [{kids}] >>");
        after(
            signed_file_over(
                CATALOG_WITH_A_TEMPLATE,
                "<< /Type /Pages /Count 2 /Kids [3 0 R 8 0 R] >>",
                SIGNATURE,
                &[TEMPLATE, TEMPLATE_CONTENT, second],
            ),
            &[(2, &pages), (9, added)],
        )
    };
    for kids in [
        "3 0 R 8 0 R 9 0 R",
        "3 0 R 9 0 R 8 0 R",
        "9 0 R 3 0 R 8 0 R",
    ] {
        permitted(&with_kids(kids), Modification::FormFilling);
    }
    for kids in ["8 0 R 3 0 R 9 0 R", "3 0 R 8 0 R 3 0 R 9 0 R"] {
        refused(&with_kids(kids), Modification::FormFilling);
    }
}

/// The signed file of the signing tests: an approval signature on field 6, value 7, beside the
/// certification.
fn twice_signed() -> Vec<u8> {
    signed_with_page(
        "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> \
         /AcroForm << /Fields [5 0 R 6 0 R] /SigFlags 3 >> >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [6 0 R] >>",
        &[
            "<< /FT /Sig /T (Approval) /Subtype /Widget /Rect [0 0 5 5] /V 7 0 R >>",
            SECOND_VALUE,
        ],
    )
}

/// **Taking a signature away, or changing one, is not signing** (Table 257: "other changes shall
/// invalidate the signature"), at either level that permits signing.
#[test]
fn a_signature_removed_or_altered_is_not_signing() {
    let cleared = "<< /FT /Sig /T (Approval) /Subtype /Widget /Rect [0 0 5 5] >>";
    let altered = SECOND_VALUE.replace("/Type /Sig", "/Type /Sig /Name (Mallory)");
    let replaced = SECOND_VALUE.replace("0badcafe", "0badbeef");
    for objects in [
        vec![(6, cleared)],
        vec![(7, altered.as_str())],
        vec![(7, replaced.as_str())],
        vec![(
            3,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [] >>",
        )],
        vec![(
            1,
            "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> \
             /AcroForm << /Fields [5 0 R] /SigFlags 3 >> >>",
        )],
    ] {
        let comparison = after(twice_signed(), &objects);
        refused(&comparison, Modification::FormFilling);
        refused(&comparison, Modification::FormFillingAndAnnotation);
    }
    let mut freed = twice_signed();
    update(&mut freed, &[], &[6, 7], 1);
    refused(&compared(freed), Modification::FormFillingAndAnnotation);
}

/// An unsigned signature field added with an appearance of its own is not signing; the same field
/// with a signature in it is, and so is a signature put in a field the signer left empty.
#[test]
fn a_signature_field_is_signing_only_with_a_signature_in_it() {
    let catalog = "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> \
                   /AcroForm << /Fields [5 0 R 6 0 R] /SigFlags 3 >> >>";
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [6 0 R] >>";
    let field = |value: &str| {
        format!(
            "<< /FT /Sig /T (Approval) /Subtype /Widget /Rect [0 0 5 5] /AP << /N 7 0 R >> \
             {value} >>"
        )
    };
    let unsigned = after(
        signed_file(&[]),
        &[(1, catalog), (3, page), (6, &field("")), (7, APPEARANCE)],
    );
    refused(&unsigned, Modification::FormFilling);
    refused(&unsigned, Modification::FormFillingAndAnnotation);

    let objects = [
        (1, catalog),
        (3, page),
        (6, &*field("/V 8 0 R")),
        (7, APPEARANCE),
        (8, SECOND_VALUE),
    ];
    permitted(
        &after(signed_file(&[]), &objects),
        Modification::FormFilling,
    );

    // The field as the signer left it, empty, and its signature applied later.
    let empty = "<< /FT /Sig /T (Approval) /Subtype /Widget /Rect [0 0 5 5] >>";
    let comparison = after(signed_with_page(catalog, page, &[empty]), &objects[2..]);
    permitted(&comparison, Modification::FormFilling);

    // A field added pointing at the signature the document already had is no new signature.
    let comparison = after(
        signed_file(&[]),
        &[
            (1, catalog),
            (3, page),
            (6, &field("/V 4 0 R")),
            (7, APPEARANCE),
        ],
    );
    refused(&comparison, Modification::FormFilling);
}

/// An annotation order changed beside a signature placed is a change of its own.
#[test]
fn annotations_reordered_beside_a_new_signature_are_not_signing() {
    let page = |annots: &str| {
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [{annots}] >>")
    };
    let note = "<< /Type /Annot /Subtype /Square /Rect [0 0 5 5] >>";
    let catalog = "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> \
                   /AcroForm << /Fields [5 0 R 8 0 R] /SigFlags 3 >> >>";
    let with = |annots: &str| {
        after(
            signed_with_page(CATALOG, &page("6 0 R 7 0 R"), &[note, note]),
            &[
                (1, catalog),
                (3, &page(annots)),
                (
                    8,
                    "<< /FT /Sig /T (Approval) /Subtype /Widget /Rect [0 0 0 0] /V 9 0 R >>",
                ),
                (9, SECOND_VALUE),
            ],
        )
    };
    permitted(&with("6 0 R 7 0 R 8 0 R"), Modification::FormFilling);
    refused(&with("7 0 R 6 0 R 8 0 R"), Modification::FormFilling);
}

/// **A trailer that names another information dictionary is a change the update made** (§7.5.6: the added trailer "shall contain all the entries except the Prev
/// entry (if present) from the previous trailer, whether modified or not").
/// Table 15's `/ID` says which file this is (§14.4) and not what it holds, so neither half of it
/// is one.
#[test]
fn a_trailer_that_names_another_information_dictionary_is_a_change() {
    let signed = || {
        signed_objects(
            &[
                CATALOG,
                "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
                SIGNATURE,
                "<< /FT /Sig /T (Signature1) /V 4 0 R /Subtype /Widget >>",
                "<< /Title (one) >>",
                "<< /Title (two) >>",
            ],
            "/Info 6 0 R /ID [<AA> <AA>]",
        )
    };
    let with = |trailer: &str| {
        let mut bytes = signed();
        update_under(&mut bytes, &[], &[], 1, trailer);
        compared(bytes)
    };
    for level in LEVELS {
        refused(&with("/Info 7 0 R /ID [<AA> <BB>]"), level);
        for identifier in ["<AA> <BB>", "<CC> <BB>"] {
            assert_eq!(
                with(&format!("/Info 6 0 R /ID [{identifier}]")).against(level),
                Judgement::NoChangeToRank
            );
        }
    }
}

/// The `FieldMDP` ranking of `bytes` after one update, for a transform including `Total`.
pub(super) fn total_locked(bytes: Vec<u8>, objects: &[(u32, &str)]) -> FieldJudgement {
    locked_total(&after(bytes, objects))
}

/// What a transform including `Total` says of `comparison`.
pub(super) fn locked_total(comparison: &Comparison) -> FieldJudgement {
    comparison
        .against_transform(&transform(FieldSelection::Include(vec![
            "Total".to_owned(),
        ])))
        .expect("a transform scoped to the catalog")
}

/// **A locked field's value and appearance are the field, wherever the file keeps them**
/// (§12.8.2.4: "any modifications to specific form fields shall invalidate that recipient's
/// signature"): an indirect `/V`, an indirect `/AP`, an indirect state subdictionary and what an
/// appearance draws with are each changed without the field dictionary being touched.
#[test]
fn a_locked_fields_indirect_value_and_appearance_are_the_field() {
    let field = "<< /FT /Tx /T (Total) /Subtype /Widget /Type /Annot /Rect [0 0 9 9] \
                 /V 8 0 R /AP 9 0 R >>";
    let other = "<< /FT /Tx /T (Other) /V 13 0 R >>";
    let catalog = FORM.replace("7 0 R]", "7 0 R 6 0 R]");
    let signed = || {
        signed_with_page(
            &catalog,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [7 0 R] >>",
            &[
                other,
                field,
                "(100)",
                "<< /N 10 0 R >>",
                "<< /On 11 0 R >>",
                "<< /Type /XObject /Subtype /Form /BBox [0 0 9 9] /Length 0 \
                 /Resources << /Font << /F0 12 0 R >> >> >>\nstream\n\nendstream",
                "<< /Type /Font /BaseFont /Helvetica >>",
                "(free)",
            ],
        )
    };
    for (number, body) in [
        (8, "(900)"),
        (9, "<< /N 11 0 R >>"),
        (10, "<< /On 11 0 R /Off 11 0 R >>"),
        (11, APPEARANCE),
        (12, "<< /Type /Font /BaseFont /Symbol >>"),
    ] {
        assert_eq!(
            total_locked(signed(), &[(number, body)]),
            FieldJudgement::CoveredFieldChanged { objects: 1 },
            "object {number}"
        );
    }
    assert_eq!(
        total_locked(signed(), &[(13, "(changed)")]),
        FieldJudgement::NoCoveredFieldChanged {
            outside: 1,
            excluded: 0
        },
        "a field the transform does not name is left free"
    );
}

/// **A locked field taken out of the form, or off its page, has been modified**, though its own
/// dictionary still says what it said.
#[test]
fn a_locked_field_dropped_from_the_form_or_its_page_is_named() {
    let field = "<< /FT /Tx /T (Total) /Subtype /Widget /Type /Annot /Rect [0 0 9 9] /V (1) >>";
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [7 0 R] >>";
    let signed = || signed_with_page(FORM, page, &[CONTENT, field]);
    for (number, body) in [
        (1, FORM.replace(" 7 0 R]", "]")),
        (3, page.replace("7 0 R", "")),
    ] {
        let comparison = after(signed(), &[(number, &body)]);
        let ranking = comparison
            .against_field_mdp(&transform(FieldSelection::Include(vec![
                "Total".to_owned(),
            ])))
            .expect("a scoped transform");
        assert_eq!(ranking.covered.named(), [7], "{ranking:?}");
    }
}

/// A value a locked field inherits (Table 226 makes `/V` inheritable) changes with its parent's.
#[test]
fn a_value_a_locked_field_inherits_is_its_own() {
    let signed = signed_with_page(
        FORM,
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
        &[
            CONTENT,
            "<< /FT /Tx /T (Form) /V (1) /Kids [8 0 R] >>",
            "<< /T (Total) /Parent 7 0 R >>",
        ],
    );
    let ranking = after(
        signed,
        &[(7, "<< /FT /Tx /T (Form) /V (2) /Kids [8 0 R] >>")],
    );
    assert_eq!(
        ranking.against_transform(&transform(FieldSelection::Include(vec![
            "Form.Total".to_owned()
        ]))),
        Ok(FieldJudgement::CoveredFieldChanged { objects: 1 })
    );
}

/// **The same of a value that is an object of its own** (§7.3.10, review 3390 C02), and of every other
/// entry a field takes from the field above it (§12.7.4.1; Tables 226, 228, 232 and 234): the update
/// writes the entry's object and touches no field.
#[test]
fn an_object_a_locked_field_inherits_is_its_own() {
    for (key, was, now) in [
        ("V", "(1)", "(2)"),
        ("V", "[(1) 10 0 R]", "[(1) (2)]"),
        ("DV", "(1)", "(2)"),
        ("FT", "/Tx", "/Ch"),
        ("Ff", "0", "1"),
        ("DA", "(/Helv 9 Tf)", "(/Helv 0.1 Tf)"),
        ("Q", "0", "2"),
        ("MaxLen", "9", "1"),
        ("Opt", "[(a) (b)]", "[(b) (a)]"),
    ] {
        let kind = if key == "FT" { "" } else { "/FT /Tx" };
        let above = format!("<< {kind} /T (Form) /{key} 9 0 R /Kids [8 0 R 11 0 R] >>");
        // The field that takes the entry stands two below the one that states it.
        let signed = signed_with_page(
            FORM,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
            &[
                CONTENT,
                &above,
                "<< /T (Part) /Parent 7 0 R /Kids [12 0 R] >>",
                was,
                "(three)",
                &format!("<< /T (Own) /{key} 13 0 R /Parent 7 0 R >>"),
                "<< /T (Total) /Parent 8 0 R >>",
                was,
            ],
        );
        let comparison = after(signed, &[(9, now)]);
        let judged = |selection| {
            comparison
                .against_transform(&transform(selection))
                .expect("a transform scoped to the catalog")
        };
        let named = |name: &str| vec![name.to_owned()];
        let changed = FieldJudgement::CoveredFieldChanged { objects: 1 };
        let total = named("Form.Part.Total");
        assert_eq!(judged(FieldSelection::Include(total)), changed, "{key}");
        let others = vec!["Form".to_owned(), "Form.Part".to_owned()];
        assert_eq!(judged(FieldSelection::Exclude(others)), changed, "{key}");
        // One that states its own takes nothing from above, and the lock on it says nothing.
        assert!(
            matches!(
                judged(FieldSelection::Include(named("Form.Own"))),
                FieldJudgement::NoCoveredFieldChanged { .. }
            ),
            "{key}"
        );
    }
}

/// A member of an inherited array is the field's too, and so is what a field takes from the field its
/// `/Parent` names, whether or not the form lists that one.
#[test]
fn what_a_locked_field_takes_from_beside_the_form_is_its_own() {
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>";
    let signed = |parent: &str| {
        signed_with_page(
            FORM,
            page,
            &[
                CONTENT,
                &format!("<< /T (Total) /Parent {parent} 0 R >>"),
                "<< /FT /Ch /V 9 0 R >>",
                "[10 0 R]",
                "(1)",
            ],
        )
    };
    for (number, body) in [(9, "[(2)]"), (10, "(2)")] {
        assert_eq!(
            total_locked(signed("8"), &[(number, body)]),
            FieldJudgement::CoveredFieldChanged { objects: 1 },
            "object {number}"
        );
        assert!(matches!(
            total_locked(signed("6"), &[(number, body)]),
            FieldJudgement::NoCoveredFieldChanged { .. }
        ));
    }
}

/// **A form deeper than the walk is judged as cut**: what changed below the cut is not said to be
/// outside the transform. The control is the same chain inside the bound.
#[test]
fn a_form_deeper_than_the_walk_is_not_read_as_a_whole_one() {
    let deep = |levels: u32| {
        let mut objects = vec![CONTENT.to_owned()];
        for level in 0..levels {
            objects.push(format!("<< /T (a) /Kids [{} 0 R] >>", 8 + level));
        }
        objects.push("<< /FT /Tx /T (Total) /V (1) >>".to_owned());
        let extra: Vec<&str> = objects.iter().map(String::as_str).collect();
        let signed = signed_with_page(
            FORM,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
            &extra,
        );
        let mut name = "a.".repeat(usize::try_from(levels).unwrap_or(0));
        name.push_str("Total");
        let comparison = after(signed, &[(7 + levels, "<< /FT /Tx /T (Total) /V (2) >>")]);
        (
            comparison.form_was_cut(),
            comparison
                .against_transform(&transform(FieldSelection::Include(vec![name])))
                .expect("a scoped transform"),
        )
    };
    assert_eq!(
        deep(3),
        (false, FieldJudgement::CoveredFieldChanged { objects: 1 })
    );
    assert_eq!(
        deep(60),
        (true, FieldJudgement::NotClassified { objects: 1 })
    );
}

/// The signature is the signer's: an update that rewrites its dictionary leaves the signed
/// revision's reading of it in place.
#[test]
fn a_signature_dictionary_rewritten_by_an_update_is_read_from_the_revision_it_signed() {
    let certified = SIGNATURE.replace(
        "/Type /Sig",
        "/Type /Sig /Name (Ada) /Reference [<< /TransformMethod /DocMDP \
         /TransformParams << /P 1 /V /1.2 >> >>]",
    );
    let mut bytes = signed_file_over(
        CATALOG,
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
        &certified,
        &[],
    );
    let text = String::from_utf8(bytes.clone()).expect("ascii");
    let at = text.find("4 0 obj\n").expect("the signature") + "4 0 obj\n".len();
    let stated = &text[at..at + text[at..].find("\nendobj").expect("its end")];
    let from = stated.find("/Name").expect("the signer's name");
    let to = stated.find("/Filter").expect("the next entry");
    let stripped = format!("{}/Name (Mallory) {}", &stated[..from], &stated[to..]);
    update(&mut bytes, &[(4, &stripped)], &[], 1);
    let document = Document::open(bytes).expect("a valid file");
    let current = only_signature(&document);
    assert_eq!(current.name.as_deref(), Some("Mallory"), "the control");
    let comparison = Comparison::of(&current, &document).expect("two comparable states");
    assert_eq!(comparison.stated().name.as_deref(), Some("Ada"));
    assert_eq!(
        crate::signature::certification(comparison.signed_revision(), &current),
        Some(Modification::None)
    );
}

/// **A signature below an added field is found however many levels down it is** (§12.7.4.1: "An
/// interactive PDF processor shall not limit the range of inheritance for field dictionaries").
#[test]
fn a_signature_ten_kids_below_an_added_field_is_signing() {
    let catalog = "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> \
                   /AcroForm << /Fields [5 0 R 10 0 R] /SigFlags 3 >> >>";
    let with = |value: &str| {
        let mut objects = vec![(1, catalog.to_owned())];
        for number in 10..20_u32 {
            let above = if number == 10 {
                "/FT /Sig".to_owned()
            } else {
                format!("/Parent {} 0 R", number - 1)
            };
            objects.push((
                number,
                format!("<< {above} /T (a) /Kids [{} 0 R] >>", number + 1),
            ));
        }
        objects.push((20, format!("<< /Parent 19 0 R /T (a) {value} >>")));
        objects.push((21, SECOND_VALUE.to_owned()));
        let objects: Vec<(u32, &str)> = objects
            .iter()
            .map(|(number, body)| (*number, body.as_str()))
            .collect();
        after(signed_file(&[]), &objects)
    };
    permitted(&with("/V 21 0 R"), Modification::FormFilling);
    refused(&with(""), Modification::FormFilling);
}

/// **A signature the walk of the signed form did not come to is still one the signer saw.** The
/// walk stops at a depth; the dictionary the update rewrote says what it was.
#[test]
fn a_signature_below_the_walk_of_the_signed_form_is_not_a_new_one() {
    let mut fields: Vec<String> = (7..47_u32)
        .map(|number| format!("<< /T (a) /Kids [{} 0 R] >>", number + 1))
        .collect();
    fields.push("<< /FT /Sig /T (Approval) /V 48 0 R >>".to_owned());
    fields.push(SECOND_VALUE.to_owned());
    let mut extra = vec![CONTENT];
    extra.extend(fields.iter().map(String::as_str));
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>";
    let replaced = SECOND_VALUE.replace("0badcafe", "0badbeef");
    let comparison = after(
        signed_with_page(FORM, page, &extra),
        &[(48, &replaced), (49, "<< /FT /Sig /T (b) /V 48 0 R >>")],
    );
    refused(&comparison, Modification::FormFilling);
}

/// **Nor is one whose dictionary the update left alone, whatever new field names it.**
#[test]
fn a_new_field_that_names_a_signature_the_walk_did_not_come_to_signs_nothing() {
    let extra = [CONTENT, SECOND_VALUE];
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>";
    let comparison = after(
        signed_with_page(FORM, page, &extra),
        &[
            (1, &FORM.replace("7 0 R]", "7 0 R 49 0 R]")),
            (49, "<< /FT /Sig /T (b) /V 7 0 R >>"),
        ],
    );
    refused(&comparison, Modification::FormFilling);
}

/// The catalog of the signing tests with an entry naming object 50, which nothing defines.
fn waiting_in_the_catalog(entry: &str) -> String {
    CATALOG.replace("/AcroForm", &format!("{entry} /AcroForm"))
}

/// **What the signed revision left undefined, an update that defines it changes** (§7.3.10: a
/// reference to an undefined object "shall be treated as a reference to the null object"). The
/// signed catalog's layers were null; whatever the update calls the object that switches them, it
/// switched them.
#[test]
fn an_object_the_signed_catalog_was_left_waiting_for_is_not_what_the_update_calls_it() {
    let layers = "/OCGs [6 0 R] /D << /OFF [6 0 R] >>";
    let timestamp = "<< /Type /DocTimeStamp /ByteRange [0 1 2 3] /Contents <0badcafe> >>";
    let field = format!("<< /FT /Sig /T (t) /V 60 0 R {layers} >>");
    let note = format!("<< /Type /Annot /Subtype /Text /Rect [0 0 0 0] {layers} >>");
    let page =
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Contents 7 0 R {layers} >>");
    let layer = "<< /Type /OCG /Name (Terms) >>";
    let waiting = waiting_in_the_catalog("/OCProperties 50 0 R");
    let signed = || signed_file_under(&waiting, &[layer]);
    refused(
        &after(signed(), &[(50, &field), (60, timestamp)]),
        Modification::None,
    );
    refused(
        &after(signed(), &[(50, &field), (60, SECOND_VALUE)]),
        Modification::FormFilling,
    );
    refused(
        &after(signed(), &[(50, &note)]),
        Modification::FormFillingAndAnnotation,
    );
    let template = CATALOG_WITH_A_TEMPLATE.replace("/Names", "/OCProperties 50 0 R /Names");
    refused(
        &after(
            signed_file_under(&template, &[TEMPLATE, TEMPLATE_CONTENT]),
            &[(50, &page)],
        ),
        Modification::FormFilling,
    );
    // The value of a timestamp field, waited for as something else: the field beside it is
    // validation material and the value is not, so the update is not one Table 257 disregards.
    let value = timestamp.replace(
        "/Type /DocTimeStamp",
        &format!("/Type /DocTimeStamp {layers}"),
    );
    let field = "<< /FT /Sig /T (t) /V 50 0 R >>";
    let listed = waiting.replace("[5 0 R]", "[5 0 R 60 0 R]");
    let judgement =
        after(signed(), &[(1, &listed), (50, &value), (60, field)]).against(Modification::None);
    assert!(
        matches!(judgement, Judgement::NotClassified { .. }),
        "{judgement:?}"
    );
}

/// **An annotation that is also something else is ranked as that.** The signed file's layers stand
/// in the page's `/Annots` too, so an update that switches one off writes what looks like an
/// annotation modified, and Table 257's third level permits that and no change to what is shown.
/// The control is an annotation named by every entry the standard names one by.
#[test]
fn an_annotation_the_signed_revision_uses_for_something_else_is_not_only_an_annotation() {
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [5 0 R 6 0 R 8 0 R] >>";
    let layers = |off: &str| {
        format!(
            "<< /Type /Annot /Subtype /Text /Rect [0 0 0 0] /OCGs [7 0 R] /D << /OFF [{off}] >> >>"
        )
    };
    let layer = "<< /Type /OCG /Name (Terms) >>";
    let popup = "<< /Type /Annot /Subtype /Popup /Rect [0 0 0 0] /Parent 6 0 R >>";
    let named = CATALOG.replace("/AcroForm", "/OCProperties 6 0 R /AcroForm");
    let signed = |catalog: &str, six: &str, more: &[&str]| {
        let mut extra = vec![six, layer, popup];
        extra.extend_from_slice(more);
        signed_with_page(catalog, page, &extra)
    };
    refused(
        &after(signed(&named, &layers(""), &[]), &[(6, &layers("7 0 R"))]),
        Modification::FormFillingAndAnnotation,
    );
    let mut removed = signed(&named, &layers(""), &[]);
    update(&mut removed, &[], &[6], 1);
    refused(&compared(removed), Modification::FormFillingAndAnnotation);

    let named = CATALOG.replace(
        "/AcroForm",
        "/OpenAction 9 0 R /StructTreeRoot << /K [<< /Type /OBJR /Obj 6 0 R /Pg 3 0 R >>] >> \
         /AcroForm",
    );
    let hide = "<< /S /Hide /T [6 0 R] /Next << /S /Rendition /OP 0 /AN 6 0 R >> >>";
    let note = |more: &str| {
        format!("<< /Type /Annot /Subtype /Text /Rect [0 0 0 0] /Popup 8 0 R {more} >>")
    };
    let comparison = after(
        signed(&named, &note(""), &[hide]),
        &[
            (6, &note("/Contents (said later)")),
            (8, &popup.replace("[0 0 0 0]", "[0 0 1 1]")),
        ],
    );
    permitted(&comparison, Modification::FormFillingAndAnnotation);
    refused(&comparison, Modification::FormFilling);
}

/// The entries a page takes from the node its `/Parent` names (Table 31) are the page's, and so
/// are its resources: a node or a resource dictionary supplied later is no signature field and no
/// template's page.
#[test]
fn a_parent_or_resources_the_signed_page_was_left_waiting_for_are_the_pages() {
    let page = "<< /Type /Page /Parent 50 0 R /Contents 6 0 R >>";
    let node = "<< /FT /Sig /T (t) /V 60 0 R /MediaBox [0 0 90 90] /Rotate 90 >>";
    let comparison = after(
        signed_with_page(CATALOG, page, &[CONTENT]),
        &[(50, node), (60, SECOND_VALUE)],
    );
    refused(&comparison, Modification::FormFilling);

    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources 50 0 R >>";
    let resources = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Contents 7 0 R \
                     /XObject << /Im0 7 0 R >> >>";
    let signed = signed_with_page(CATALOG_WITH_A_TEMPLATE, page, &[TEMPLATE, TEMPLATE_CONTENT]);
    refused(
        &after(signed, &[(50, resources)]),
        Modification::FormFilling,
    );
}

/// The controls: a page's `/Annots` and a form's `/Fields` are where an annotation and a field are
/// put, so one supplied under a number they already named is what it is; and a reference at another
/// generation names another object, which the update did not define.
#[test]
fn an_annotation_or_field_the_signed_arrays_were_left_waiting_for_is_what_it_is() {
    let note = "<< /Type /Annot /Subtype /Text /Rect [0 0 0 0] >>";
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [50 0 R] >>";
    let comparison = after(signed_with_page(CATALOG, page, &[]), &[(50, note)]);
    permitted(&comparison, Modification::FormFillingAndAnnotation);
    refused(&comparison, Modification::FormFilling);

    let form = CATALOG.replace("[5 0 R]", "[5 0 R 50 0 R]");
    let comparison = after(
        signed_file_under(&form, &[]),
        &[(50, "<< /FT /Sig /T (t) /V 60 0 R >>"), (60, SECOND_VALUE)],
    );
    permitted(&comparison, Modification::FormFilling);

    // The value a signed signature field was left waiting for is a signature or nothing.
    let empty = "<< /FT /Sig /T (Approval) /V 50 0 R >>";
    let form = CATALOG.replace("[5 0 R]", "[5 0 R 6 0 R]");
    let signed = || signed_file_under(&form, &[empty]);
    permitted(
        &after(signed(), &[(50, SECOND_VALUE)]),
        Modification::FormFilling,
    );
    refused(
        &after(signed(), &[(50, note)]),
        Modification::FormFillingAndAnnotation,
    );

    let comparison = after(
        signed_file_under(&waiting_in_the_catalog("/OCProperties 50 1 R"), &[]),
        &[(50, note)],
    );
    permitted(&comparison, Modification::FormFillingAndAnnotation);
}

/// **An instantiated page carries what its template carries** (§12.7.7). An annotation written in
/// the page's own array has no object number, so nothing but this comparison sees it; the same
/// holds for the page's actions and its transparency group.
#[test]
fn a_page_with_what_its_template_lacks_is_not_that_template() {
    let square = "<< /Type /Annot /Subtype /Square /Rect [0 0 5 5] >>";
    let copying = |template: &str, page: &str, copy: &str| {
        let template = TEMPLATE.replace("/Contents", &format!("{template} /Contents"));
        let added =
            format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Contents 7 0 R {page} >>");
        after(
            signed_file_under(
                CATALOG_WITH_A_TEMPLATE,
                &[&template, TEMPLATE_CONTENT, square, "null", square],
            ),
            &[
                (2, "<< /Type /Pages /Count 2 /Kids [3 0 R 11 0 R] >>"),
                (11, &added),
                (12, copy),
            ],
        )
    };
    let with = |template: &str, page: &str| copying(template, page, square);
    let direct = "/Annots [<< /Type /Annot /Subtype /FreeText /Rect [0 0 9 9] /DA (/F0 9 Tf) \
                  /Contents (Paid) >>]";
    let actions = "/AA << /O << /S /URI /URI (http://example.com) >> >>";
    let group = "/Group << /S /Transparency /CS /DeviceCMYK >>";
    let signed_one = "/Annots [8 0 R]";
    for carried in [direct, actions, group, signed_one] {
        refused(&with("", carried), Modification::FormFilling);
        permitted(&with(carried, carried), Modification::FormFilling);
    }
    refused(&with(group, ""), Modification::FormFilling);
    refused(&with(signed_one, ""), Modification::FormFilling);
    // Another order draws another page (§12.5.2), and one annotation twice is another as well.
    let both = "/Annots [8 0 R 10 0 R]";
    permitted(&with(both, both), Modification::FormFilling);
    for other in ["/Annots [10 0 R 8 0 R]", "/Annots [8 0 R 10 0 R 8 0 R]"] {
        refused(&with(both, other), Modification::FormFilling);
    }
    // The template's annotation as an object of the new page's, and another in its place.
    let copy = square.replace("/Rect", "/P 11 0 R /Rect");
    let level = Modification::FormFillingAndAnnotation;
    permitted(&copying(signed_one, "/Annots [12 0 R]", &copy), level);
    let another = copy.replace("0 0 5 5", "0 0 0 0");
    refused(&copying(signed_one, "/Annots [12 0 R]", &another), level);
    permitted(
        &with("", "/LastModified (D:20260101000000Z)"),
        Modification::FormFilling,
    );
}

/// A certified file after one update adding a store, `store` being the update's objects past the
/// catalog that names object 6 as its `/DSS`.
fn with_a_store(store: &[(u32, &str)]) -> Comparison {
    let catalog = CATALOG.replace("/AcroForm", "/DSS 6 0 R /AcroForm");
    let mut objects = vec![(1, catalog.as_str())];
    objects.extend_from_slice(store);
    after(signed_file(&[]), &objects)
}

/// **A store is the same store however its values are written.** ISO 32000-2 §7.3.10: "Any object
/// in a PDF file may be labelled as an indirect object", and §12.8.4.3's own example writes the
/// store's `/VRI` as one. So the dictionary of signatures, an array and a time-stamp token are
/// data the store is made of, as the streams are, and so is a stream's length.
#[test]
fn a_store_whose_values_are_objects_of_their_own_is_not_a_change_to_the_document() {
    const STREAM: &str = "<< /Length 0 >>\nstream\n\nendstream";
    let comparison = with_a_store(&[
        (6, "<< /Certs 7 0 R /CRLs [12 0 R] /VRI 8 0 R >>"),
        (7, "[9 0 R]"),
        (
            8,
            "<< /4B783B9A6D0D69E4E881BFDF080835E896735416 10 0 R \
             /123456789ABCDEF987654321FEDCBA1234567890 << /TU 14 0 R >> >>",
        ),
        (9, STREAM),
        (10, "<< /Cert 7 0 R /CRL 11 0 R /TS 13 0 R >>"),
        (11, "[12 0 R]"),
        (12, "<< /Length 15 0 R >>\nstream\n\nendstream"),
        (13, STREAM),
        (14, "(D:20260101000000Z)"),
        (15, "0"),
    ]);
    let expected: Vec<String> = std::iter::once(1)
        .chain(6..=15)
        .map(|number| format!("{number} ValidationMaterial Disregarded"))
        .collect();
    assert_eq!(detail(&comparison, Modification::None), expected);
    for level in LEVELS {
        permitted(&comparison, level);
    }
}

/// The carve-out is Table 257's "only the data necessary": an object the catalog names beside the
/// store, an object the store names that is not there, an array the signed page draws and an entry of the catalog
/// other than `/DSS` stay what they are.
#[test]
fn what_the_store_does_not_hold_is_not_carved_out_with_it() {
    let named_beside = CATALOG.replace("/AcroForm", "/DSS 6 0 R /Beside 8 0 R /AcroForm");
    let store = [(1, &*named_beside), (6, "<< /Certs [] >>"), (8, "[1 2]")];
    let beside = after(signed_file(&[]), &store);
    let nothing = with_a_store(&[(6, "<< /Certs 7 0 R >>"), (7, "null")]);
    let catalog = CATALOG.replace("/AcroForm", "/DSS 7 0 R /AcroForm");
    let drawn = after(
        signed_with_page(
            CATALOG,
            "<< /Type /Page /Parent 2 0 R /MediaBox 6 0 R >>",
            &["[0 0 10 10]"],
        ),
        &[(1, &catalog), (6, "[0 0 90 90]"), (7, "<< /Certs 6 0 R >>")],
    );
    for comparison in [beside, nothing, drawn] {
        for level in LEVELS {
            assert!(
                matches!(comparison.against(level), Judgement::NotClassified { .. }),
                "{level:?}: {:?}",
                detail(&comparison, level)
            );
        }
    }
}

/// A `/FieldMDP` names a field by the name its `/T` holds, and that string may be an object of
/// its own (§7.3.10, §12.7.4.2).
#[test]
fn a_field_named_by_an_indirect_string_is_the_field_a_lock_names() {
    let field = EMPTY_FIELD.replace("(Name)", "7 0 R");
    let filled = field.replace("/P 3 0 R", "/P 3 0 R /V (Ada)");
    let comparison = after(
        signed_file_under(CATALOG_WITH_A_FIELD, &[&field, "(Name)"]),
        &[(6, &filled)],
    );
    for (names, covers) in [("Name", "Covered"), ("Other", "Outside")] {
        let named = transform(FieldSelection::Include(vec![names.to_owned()]));
        assert_eq!(scoped(&comparison, &named), [format!("6 Name {covers}")]);
    }
}

/// Filling in a check box writes the state it is now in, and Table 166's `/N` may be the states'
/// dictionary as an object of its own (§12.5.5).
#[test]
fn a_check_box_filled_in_through_an_indirect_dictionary_of_states_is_a_filled_field() {
    let field = "<< /FT /Btn /T (Name) /Subtype /Widget /Type /Annot /Rect [0 0 9 9] /P 3 0 R \
                 /V /Off /AS /Off /AP << /N 7 0 R >> >>";
    let filled = field.replace(
        "/V /Off /AS /Off /AP << /N 7 0 R >>",
        "/V /On /AS /On /AP << /N 8 0 R >>",
    );
    let comparison = after(
        signed_file_under(CATALOG_WITH_A_FIELD, &[field, "<< /Off null >>"]),
        &[(6, &filled), (8, "<< /On 9 0 R >>"), (9, APPEARANCE)],
    );
    permitted(&comparison, Modification::FormFilling);
}

/// A layer that is off where the usage of its group is consulted (ISO 32000-2 Tables 99 and 100).
const HIDDEN_LAYER: &str =
    "<< /Type /OCG /Name (Terms) /Usage << /View << /ViewState /OFF >> >> >>";
/// The auto state array that has it consulted when the document opens.
const CONSULTED: &str = "/AS [<< /Event /View /Category [/View] /OCGs [7 0 R] >>]";
/// A document timestamp's dictionary, as far as anybody can write one without a timestamp.
pub(super) const TIMESTAMP: &str =
    "<< /Type /DocTimeStamp /ByteRange [0 1 2 3] /Contents <0badcafe> >>";

/// **What an object is, the signed file's uses of it say, and no entry it carries.** The layers'
/// default configuration with a field's `/FT` is still the layers' (§8.11.4.3), so an update that
/// gives it an auto state array changes what every page shows. The object is prepared by whoever
/// wrote the file before it was signed.
#[test]
fn a_layer_configuration_signed_with_a_fields_entries_is_no_field() {
    let catalog = CATALOG.replace(
        "/AcroForm",
        "/OCProperties << /OCGs [7 0 R] /D 6 0 R >> /AcroForm",
    );
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [6 0 R] >>";
    for listed in [page.replace("6 0 R", ""), page.to_owned()] {
        for entries in [
            "/FT /Tx /T (n)",
            "/FT /Tx /T (n) /Type /Annot /Subtype /Widget /Rect [0 0 0 0]",
            "/FT /Sig /T (n)",
            "/Type /Annot /Subtype /Text /Rect [0 0 0 0]",
        ] {
            let signed = || {
                signed_with_page(
                    &catalog,
                    &listed,
                    &[&format!("<< {entries} >>"), HIDDEN_LAYER],
                )
            };
            let switched = format!("<< {entries} {CONSULTED} >>");
            let stamped = format!("<< {entries} {CONSULTED} /V 60 0 R >>");
            for objects in [
                vec![(6, switched.as_str())],
                vec![(6, stamped.as_str()), (60, TIMESTAMP)],
                vec![(6, stamped.as_str()), (60, SECOND_VALUE)],
            ] {
                let comparison = after(signed(), &objects);
                for level in LEVELS {
                    refused_or_not_ranked(&comparison, level);
                }
            }
            let mut removed = signed();
            update(&mut removed, &[], &[6], 1);
            refused(&compared(removed), Modification::FormFillingAndAnnotation);
        }
    }
}

/// Asserts that `level` does not read what changed as permitted, whether it says so of the change
/// or of the whole update.
pub(super) fn refused_or_not_ranked(comparison: &Comparison, level: Modification) {
    let judgement = comparison.against(level);
    assert!(
        matches!(
            judgement,
            Judgement::NotPermitted { .. } | Judgement::NotClassified { .. }
        ),
        "{level:?}: {judgement:?}, {:?}",
        detail(comparison, level)
    );
}

/// The same of every other place a prepared object may stand: whatever the signed revision uses
/// it for, `/FT`, `/Subtype /Widget` and `/Type /Annot` in it do not make a change to it a field
/// filled in, a signature or an annotation modified.
#[test]
fn an_object_the_signed_file_uses_is_what_it_is_used_for_whatever_it_carries() {
    let uses = [
        // The page, what it draws with, and the node above it that no `/Kids` names.
        ("", "/Contents 6 0 R"),
        ("", "/Resources 6 0 R"),
        ("", "/Resources << /ExtGState << /G0 6 0 R >> >>"),
        ("", "/Group 6 0 R"),
        ("", "/AA << /O 6 0 R >>"),
        // The catalog's entries, each an object of its own or an entry of one.
        ("/OpenAction 6 0 R", ""),
        ("/OpenAction << /S /GoToE /D [0 /Fit] /T 6 0 R >>", ""),
        (
            "/OpenAction << /S /GoToE /T << /R /C /N (a) /S /Hide /T 6 0 R >> >>",
            "",
        ),
        (
            "/OpenAction << /S /Rendition /OP 0 /R << /S /MR /P 6 0 R >> >>",
            "",
        ),
        ("/Names << /EmbeddedFiles 6 0 R >>", ""),
        ("/Names << /AP 6 0 R >>", ""),
        ("/Names << /JavaScript << /Names [(a) 6 0 R] >> >>", ""),
        ("/ViewerPreferences 6 0 R", ""),
        ("/StructTreeRoot << /K 6 0 R >>", ""),
        ("/Metadata 6 0 R", ""),
        ("/Threads [6 0 R]", ""),
        ("/DSS 6 0 R", ""),
    ];
    let carried = [
        "/FT /Tx /T (n)",
        "/FT /Tx /T (n) /Type /Annot /Subtype /Widget /Rect [0 0 0 0]",
        "/FT /Sig /T (n) /Subtype /Widget /Rect [0 0 0 0]",
        "/Type /Annot /Subtype /Text /Rect [0 0 0 0]",
    ];
    for (of_the_catalog, of_the_page) in uses {
        let catalog = CATALOG.replace("/AcroForm", &format!("{of_the_catalog} /AcroForm"));
        let page = format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [6 0 R] {of_the_page} >>"
        );
        for entries in carried {
            let signed = signed_with_page(&catalog, &page, &[&format!("<< {entries} >>")]);
            for (more, value) in [
                ("/AP << /N null >> /M (b)", None),
                ("/V 60 0 R", Some(TIMESTAMP)),
                ("/V 60 0 R", Some(SECOND_VALUE)),
            ] {
                let changed = format!("<< {entries} {more} >>");
                let mut objects = vec![(6, changed.as_str())];
                objects.extend(value.map(|value| (60, value)));
                let comparison = after(signed.clone(), &objects);
                for level in LEVELS {
                    refused_or_not_ranked(&comparison, level);
                }
            }
        }
    }
}

/// A page takes what it does not state from the node its `/Parent` names (Table 31), and that
/// node is the page's though no `/Kids` leads to it.
#[test]
fn a_node_only_a_page_names_is_the_pages() {
    let node = "/Type /Annot /Subtype /Text /Rect [0 0 0 0]";
    let comparison = after(
        signed_with_page(
            CATALOG,
            "<< /Type /Page /Parent 6 0 R /MediaBox [0 0 10 10] >>",
            &[&format!("<< {node} >>")],
        ),
        &[(6, &format!("<< {node} /Rotate 90 >>"))],
    );
    refused(&comparison, Modification::FormFillingAndAnnotation);
}

/// **The controls: a field or an annotation is one, however many entries the standard has name
/// it.** Table 357's `/StmOwn` names the annotation that owns an appearance stream, Table 358's
/// `/Obj` the annotation itself, Table 324's `/3DA` the annotation a comment is about and a 3D
/// measurement's `/S` the one that shows it (§13.6.7.4).
#[test]
fn a_field_or_an_annotation_named_by_the_standards_entries_is_still_one() {
    let shown =
        "<< /Type /XObject /Subtype /Form /BBox [0 0 9 9] /Length 0 >>\nstream\n\nendstream";
    let names = [
        "/StructTreeRoot << /K << /Type /StructElem /S /Form /P 3 0 R /K << /Type /MCR \
         /Pg 3 0 R /Stm 7 0 R /StmOwn 6 0 R /MCID 0 >> >> >>",
        "/StructTreeRoot << /K [<< /Type /OBJR /Obj 6 0 R /Pg 3 0 R >>] >>",
        "/OpenAction << /S /Hide /T [6 0 R] /Next << /S /Rendition /OP 0 /AN 6 0 R >> >>",
        "/OpenAction << /S /GoTo3DView /TA 6 0 R >>",
        "/OpenAction << /S /ResetForm /Fields [6 0 R] >>",
        "/Measures [<< /Type /3DMeasure /Subtype /3DC /S 6 0 R >>]",
        "/Comment << /Type /ExData /Subtype /Markup3D /3DA 6 0 R >>",
    ];
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [5 0 R 6 0 R] >>";
    let field = "/Type /Annot /Subtype /Widget /Rect [0 0 9 9] /P 3 0 R /AP << /N 7 0 R >>";
    let rewritten =
        "<< /Type /XObject /Subtype /Form /BBox [0 0 9 9] /Length 2 >>\nstream\nq \nendstream";
    for named in names {
        let catalog = CATALOG
            .replace("/AcroForm", &format!("{named} /AcroForm"))
            .replace("[5 0 R]", "[5 0 R 6 0 R]");
        let with = |six: &str| signed_with_page(&catalog, page, &[six, shown]);

        let text = format!("<< /FT /Tx /T (n) {field} >>");
        let filled = format!("<< /FT /Tx /T (n) /V (Ada) /M (D:2026) {field} >>");
        permitted(
            &after(with(&text), &[(6, &filled), (7, rewritten)]),
            Modification::FormFilling,
        );

        let empty = format!("<< /FT /Sig /T (n) {field} >>");
        let applied = format!("<< /FT /Sig /T (n) /V 60 0 R {field} >>");
        permitted(
            &after(with(&empty), &[(6, &applied), (60, SECOND_VALUE)]),
            Modification::FormFilling,
        );

        let note = field.replace("/Widget", "/Text");
        let said = format!("<< {note} /Contents (said later) >>");
        let comparison = after(with(&format!("<< {note} >>")), &[(6, &said)]);
        permitted(&comparison, Modification::FormFillingAndAnnotation);
        refused(&comparison, Modification::FormFilling);
    }
}

/// **A stamp with a field's `/FT` is a stamp** (§12.5.6.19 merges a field with a widget and with
/// nothing else): another appearance for it is an annotation modified, and one placed with a
/// signature in it is not signing.
#[test]
fn an_annotation_that_is_no_widget_is_neither_filled_in_nor_signed() {
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [6 0 R] >>";
    let stamp = |more: &str| {
        format!("<< /Type /Annot /Subtype /Stamp /Rect [0 0 9 9] /FT /Tx /T (n) {more} >>")
    };
    let comparison = after(
        signed_with_page(CATALOG, page, &[&stamp("")]),
        &[(6, &stamp("/AP << /N 7 0 R >>")), (7, APPEARANCE)],
    );
    refused(&comparison, Modification::FormFilling);
    permitted(&comparison, Modification::FormFillingAndAnnotation);
}

/// The objects of an update that places `field` on the page and in the form, `value` its value.
fn placing<'a>(field: &'a str, value: &'a str, annots: &'a str) -> [(u32, &'a str); 4] {
    [
        (
            1,
            "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> \
             /AcroForm << /Fields [5 0 R 60 0 R] /SigFlags 3 >> >>",
        ),
        (3, annots),
        (60, field),
        (61, value),
    ]
}

/// **Nothing a page shows is carved out with a timestamp nobody checked.** Table 257 disregards
/// an update "which include[s] only the data necessary to add DSS's … and/or document timestamps",
/// and anybody can write a dictionary that says `/DocTimeStamp`. What is placed with it has to show
/// nothing and do nothing: the control is the invisible field that a timestamp needs.
#[test]
fn a_timestamp_field_that_shows_or_does_something_is_not_disregarded() {
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [60 0 R] >>";
    let with = |field: &str, more: &[(u32, &str)]| {
        let mut objects = placing(field, TIMESTAMP, page).to_vec();
        objects.extend_from_slice(more);
        after(signed_file(&[]), &objects)
    };
    let widget = "/FT /Sig /T (t) /V 61 0 R /Type /Annot /P 3 0 R /F 132";
    let field = |more: &str| format!("<< {widget} {more} >>");
    let plain = with(&field("/Subtype /Widget /Rect [0 0 0 0]"), &[]);
    for level in LEVELS {
        permitted(&plain, level);
    }
    for more in [
        // Annotations a viewer draws from their own entries (§12.5.6).
        "/Subtype /Square /Rect [0 0 10 10] /IC [1 1 1]",
        "/Subtype /FreeText /Rect [0 0 10 10] /DA (/F0 9 Tf) /Contents (Paid)",
        "/Subtype /Widget /Rect [0 0 10 10] /MK << /BG [1 1 1] >>",
        "/Subtype /Widget /Rect [0 0 10 10] /AA << /PO << /S /URI /URI (x) >> >>",
        "/Subtype /Widget /Rect [0 0 10 10] /A << /S /URI /URI (x) >>",
    ] {
        refused_or_not_ranked(&with(&field(more), &[]), Modification::None);
    }

    // An appearance is not data of the store because the same update files it as a certificate.
    let shown = field("/Subtype /Widget /Rect [0 0 10 10] /AP << /N 70 0 R >>");
    let store = placing("", "", "")[0]
        .1
        .replace("/AcroForm", "/DSS << /Certs [70 0 R] >> /AcroForm");
    let comparison = after(
        signed_file(&[]),
        &[
            (1, &store),
            (3, page),
            (60, &shown),
            (61, TIMESTAMP),
            (70, APPEARANCE),
        ],
    );
    refused_or_not_ranked(&comparison, Modification::None);
}

/// A signature's dictionary is a field's value. One that is also a square, and that the update
/// lists among the page's annotations, is an annotation placed.
#[test]
fn a_signature_dictionary_listed_among_the_annotations_is_not_part_of_signing() {
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [60 0 R 61 0 R] >>";
    let field = "<< /FT /Sig /T (t) /V 61 0 R /Subtype /Widget /Rect [0 0 0 0] >>";
    let square = "/Subtype /Square /Rect [0 0 10 10] /IC [1 1 1] /Contents";
    let stamped = TIMESTAMP.replace("/Contents", square);
    let comparison = after(signed_file(&[]), &placing(field, &stamped, page));
    refused_or_not_ranked(&comparison, Modification::None);
    let applied = SECOND_VALUE.replace("/Contents", square);
    let comparison = after(signed_file(&[]), &placing(field, &applied, page));
    refused(&comparison, Modification::FormFilling);
}

/// **An object is identified by its number and its generation** (§7.3.10), so a page that keeps an
/// annotation's number at another generation has lost it.
#[test]
fn an_annotation_named_at_another_generation_is_gone_from_the_page() {
    let page = |note: &str| {
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [{note}] >>")
    };
    let note = "<< /Type /Annot /Subtype /FreeText /Rect [0 0 5 5] /Contents (Not agreed) >>";
    let field = "<< /FT /Sig /T (t) /V 61 0 R /Subtype /Widget /Rect [0 0 0 0] >>";
    for (named, is_gone) in [("6 0 R 60 0 R", false), ("6 1 R 60 0 R", true)] {
        let signed = || signed_with_page(CATALOG, &page("6 0 R"), &[note]);
        let changed = page(named);
        let stamped = after(signed(), &placing(field, TIMESTAMP, &changed));
        let applied = after(signed(), &placing(field, SECOND_VALUE, &changed));
        if is_gone {
            refused_or_not_ranked(&stamped, Modification::None);
            refused(&applied, Modification::FormFilling);
        } else {
            permitted(&stamped, Modification::None);
            permitted(&applied, Modification::FormFilling);
        }
    }
}

/// The same of the object itself: one written again word for word at the next generation is an
/// object no reference of the signed revision names, and what it was has gone from the page.
#[test]
fn an_object_repeated_at_another_generation_is_not_restated() {
    for (number, repeated) in [(6, CONTENT), (7, EMPTY_FIELD)] {
        for (generation, is_restated) in [(0, true), (1, false)] {
            let mut bytes = signed_with_page(FORM, DRAWN_PAGE, &[CONTENT, EMPTY_FIELD]);
            update(&mut bytes, &[(number, repeated)], &[], 1);
            let text = String::from_utf8(bytes).expect("ascii");
            let at = text.rfind(&format!("{number} 0 obj\n")).expect("the copy");
            let entry = text.rfind(" 00000 n ").expect("its entry");
            let mut text = text;
            text.replace_range(entry..entry + 9, &format!(" 0000{generation} n "));
            text.replace_range(at..at + 7, &format!("{number} {generation} obj"));
            let comparison = compared(text.into_bytes());
            for level in LEVELS {
                if is_restated {
                    permitted(&comparison, level);
                } else {
                    refused(&comparison, level);
                }
            }
        }
    }
}

/// An array that lists a page's annotations and is also something else is that too: here the
/// layers the document opens with turned off.
#[test]
fn an_array_of_annotations_that_is_also_a_list_of_layers_is_not_only_theirs() {
    let layer = "<< /Type /OCG /Name (Terms) /Subtype /Text /Rect [0 0 0 0] >>";
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots 6 0 R >>";
    let used = CATALOG.replace(
        "/AcroForm",
        "/OCProperties << /OCGs [7 0 R] /D << /OFF 6 0 R >> >> /AcroForm",
    );
    let tagged = CATALOG.replace(
        "/AcroForm",
        "/StructTreeRoot << /K << /S /P /Pg 3 0 R >> >> /AcroForm",
    );
    let with = |catalog: &str| {
        after(
            signed_with_page(catalog, page, &["[7 0 R]", layer]),
            &[(6, "[]")],
        )
    };
    refused(&with(&used), Modification::FormFillingAndAnnotation);
    for catalog in [CATALOG, &tagged] {
        permitted(&with(catalog), Modification::FormFillingAndAnnotation);
    }
}

/// **A widget is its field's, though that field's `/Kids` does not name it back** (Table 191's
/// `/Parent`): a page shows it as the locked field, so a change to it is a change to that field.
#[test]
fn a_widget_that_names_a_locked_field_from_beside_the_form_is_that_field() {
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [8 0 R 9 0 R] >>";
    let widget = "<< /Type /Annot /Subtype /Widget /Rect [0 0 9 9] /Parent 7 0 R >>";
    let shown = "<< /Type /Annot /Subtype /Widget /Rect [0 0 9 9] /Parent 7 0 R \
                 /AP << /N 10 0 R >> >>";
    for (name, covered) in [("Total", true), ("Other", false)] {
        let field = format!("<< /FT /Tx /T ({name}) /V (1) >>");
        let signed = || signed_with_page(FORM, page, &[CONTENT, &field, widget]);
        for number in [8, 9] {
            let judgement = total_locked(signed(), &[(number, shown), (10, APPEARANCE)]);
            assert_eq!(
                matches!(judgement, FieldJudgement::CoveredFieldChanged { .. }),
                covered,
                "{name}, object {number}: {judgement:?}"
            );
        }
    }
}

/// **A widget on a page whose field the form does not hold is no signature applied.** §12.7.5.5 has
/// a signature "be the value of a signature field", and Table 224's `/Fields` is where the
/// document's fields are found: what stands outside it shows a seal that no list of the document's
/// signatures names, over a value nobody was asked to check.
#[test]
fn a_signature_the_form_does_not_hold_is_not_signing() {
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [6 0 R] >>";
    let field = "<< /FT /Sig /T (Approval) /Subtype /Widget /Rect [0 0 5 5] /AP << /N 7 0 R >> \
                 /V 8 0 R >>";
    let form = "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> \
                /AcroForm << /Fields [5 0 R 6 0 R] /SigFlags 3 >> >>";
    for value in [SECOND_VALUE, TIMESTAMP] {
        let objects = [(3, page), (6, field), (7, APPEARANCE), (8, value)];
        let unlisted = after(signed_file(&[]), &objects);
        for level in LEVELS {
            refused(&unlisted, level);
        }
        let mut listed = objects.to_vec();
        listed.push((1, form));
        permitted(&after(signed_file(&[]), &listed), Modification::FormFilling);
    }
}

/// **A field of the signed page is not a part of the page added** (§12.7.7): its widget may be filled
/// in where it stands, and another page that lists it shows it where nobody put it.
#[test]
fn a_field_filled_in_is_not_placed_on_an_added_page_as_well() {
    let catalog = CATALOG_WITH_A_TEMPLATE.replace("[5 0 R]", "[5 0 R 8 0 R]");
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [8 0 R] >>";
    let field = |value: &str| {
        format!("<< /FT /Tx /T (Total) {value} /Type /Annot /Subtype /Widget /Rect [0 0 9 9] >>")
    };
    let with = |annotations: &str| {
        let added = format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Contents 7 0 R {annotations} >>"
        );
        after(
            signed_with_page(&catalog, page, &[TEMPLATE, TEMPLATE_CONTENT, &field("")]),
            &[
                (2, "<< /Type /Pages /Count 2 /Kids [3 0 R 9 0 R] >>"),
                (8, &field("/V (100)")),
                (9, &added),
            ],
        )
    };
    permitted(&with(""), Modification::FormFilling);
    let twice = with("/Annots [8 0 R]");
    refused(&twice, Modification::FormFilling);
    refused(&twice, Modification::FormFillingAndAnnotation);
}

/// **A signature field added does nothing but show its signature**, and says nothing this comparison
/// does not know: an action runs when its page is opened, whoever signed.
#[test]
fn an_added_signature_field_states_nothing_that_acts() {
    let catalog = "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> \
                   /AcroForm << /Fields [5 0 R 6 0 R] /SigFlags 3 >> >>";
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [6 0 R] >>";
    let with = |more: &str| {
        let field = format!(
            "<< /FT /Sig /T (Approval) /V 8 0 R /Type /Annot /Subtype /Widget /F 132 /P 3 0 R \
             /Rect [0 0 5 5] /AP << /N 7 0 R >> {more} >>"
        );
        after(
            signed_file(&[]),
            &[
                (1, catalog),
                (3, page),
                (6, &field),
                (7, APPEARANCE),
                (8, SECOND_VALUE),
            ],
        )
    };
    // What the signing programs write beside the seal.
    for more in [
        "",
        "/MK << /BG [1 1 1] >> /DA (/Helv 0 Tf) /DR << >> /TU (Sign here) /M (D:2026)",
        "/Lock << /Type /SigFieldLock /Action /All >> /C [0 0 1] /Border [0 0 0]",
    ] {
        permitted(&with(more), Modification::FormFilling);
    }
    for more in [
        "/AA << /PO << /S /URI /URI (https://example.com) >> >>",
        "/A << /S /URI /URI (https://example.com) >>",
        "/OC << /Type /OCG /Name (a layer) >>",
        "/Paid (yes)",
    ] {
        let comparison = with(more);
        refused(&comparison, Modification::FormFilling);
        refused(&comparison, Modification::FormFillingAndAnnotation);
    }
}

/// **One signature is shown in one place.** ISO 32000-2 §12.7.5.5: "The location of a signature
/// within a document can have a bearing on its legal meaning. For this reason, signature fields shall
/// never refer to more than one annotation." Two seals of one signature may stand beside two texts,
/// and one of them was never signed.
#[test]
fn one_signature_shown_by_two_widgets_is_not_one_signature_applied() {
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [9 0 R 10 0 R] >>";
    let catalog = |fields: &str| {
        format!(
            "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> \
             /AcroForm << /Fields [5 0 R {fields}] /SigFlags 3 >> >>"
        )
    };
    let widget = |own: &str, flags: u32, rect: &str| {
        format!(
            "<< {own} /Type /Annot /Subtype /Widget /P 3 0 R /F {flags} /Rect {rect} \
             /AP << /N 7 0 R >> >>"
        )
    };
    let field = "<< /FT /Sig /T (Approval) /V 8 0 R /Kids [9 0 R 10 0 R] >>";
    let (seen, nowhere) = ("[0 0 5 5]", "[0 0 0 0]");
    let below = |flags: u32, rect: &str| {
        let (first, second) = (
            widget("/Parent 6 0 R", 132, seen),
            widget("/Parent 6 0 R", flags, rect),
        );
        after(
            signed_file(&[]),
            &[
                (1, &catalog("6 0 R")),
                (3, page),
                (6, field),
                (7, APPEARANCE),
                (8, SECOND_VALUE),
                (9, &first),
                (10, &second),
            ],
        )
    };
    permitted(&below(132, nowhere), Modification::FormFilling);
    // Hidden, which shows nowhere (Table 167, bit 2), and NoView (bit 6) where nothing else shows it.
    permitted(&below(134, seen), Modification::FormFilling);
    permitted(&below(160, seen), Modification::FormFilling);
    // Beside NoView, Print shows it on paper and ToggleNoView under the pointer.
    for flags in [132, 164, 288, 416] {
        for level in LEVELS {
            refused(&below(flags, seen), level);
        }
    }
    // One that leaves out what an annotation is required to state is drawn all the same.
    let ordinary = widget("/Parent 6 0 R", 132, seen);
    for second in [
        "<< /Parent 6 0 R /P 3 0 R /F 132 /Rect [0 0 5 5] /AP << /N 7 0 R >> >>",
        "<< /Parent 6 0 R /Subtype /Widget /P 3 0 R /F 132 /AP << /N 7 0 R >> >>",
        "<< /Parent 6 0 R /P 3 0 R /F 132 /AP << /N 7 0 R >> >>",
        "<< /Parent 6 0 R /P 3 0 R /F 132 /Rect [0 0 5 5] /MK << /BG [1 0 0] >> >>",
    ] {
        let comparison = after(
            signed_file(&[]),
            &[
                (1, &catalog("6 0 R")),
                (3, page),
                (6, field),
                (7, APPEARANCE),
                (8, SECOND_VALUE),
                (9, &ordinary),
                (10, second),
            ],
        );
        for level in LEVELS {
            refused(&comparison, level);
        }
    }
    // The same by two fields of one value, and by two that write one signature each.
    let own = |value: &str| widget(&format!("/FT /Sig /T (a) /V {value}"), 132, seen);
    for second in ["8 0 R", "11 0 R", SECOND_VALUE] {
        let comparison = after(
            signed_file(&[]),
            &[
                (1, &catalog("9 0 R 10 0 R")),
                (3, page),
                (7, APPEARANCE),
                (8, SECOND_VALUE),
                (9, &own("8 0 R")),
                (10, &own(second)),
                (11, SECOND_VALUE),
            ],
        );
        refused(&comparison, Modification::FormFilling);
    }
}

/// **What a kid written in the array itself is, no number says**, so a field that holds one is not
/// only a signature's; and neither is one whose kid the signed revision held as something else.
#[test]
fn an_added_signature_field_has_no_kid_but_its_own_widget() {
    let catalog = "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> \
                   /AcroForm << /Fields [5 0 R 6 0 R] /SigFlags 3 >> >>";
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [9 0 R] >>";
    let with = |kids: &str| {
        let field = format!("<< /FT /Sig /T (Approval) /V 8 0 R /Kids [{kids}] >>");
        after(
            signed_file(&[]),
            &[
                (1, catalog),
                (3, page),
                (6, &field),
                (8, SECOND_VALUE),
                (
                    9,
                    "<< /Parent 6 0 R /Type /Annot /Subtype /Widget /P 3 0 R /F 132 /Rect [0 0 5 5] >>",
                ),
            ],
        )
    };
    permitted(&with("9 0 R"), Modification::FormFilling);
    for more in [
        "<< /FT /Tx /T (Total) /V (100) /Subtype /Widget /Rect [0 0 5 5] >>",
        "5 0 R",
        "null",
    ] {
        refused(&with(&format!("9 0 R {more}")), Modification::FormFilling);
    }
}

/// **What a field's value means is not its annotation's.** Level 3 adds "annotation creation,
/// deletion, and modification", so an entry of Table 166 or 191 may move in a widget; the text an
/// exported value stands for (Table 234's `/Opt`), the lock a signer was to apply and the field's
/// length are the form's.
#[test]
fn an_entry_of_the_field_is_no_modification_of_its_annotation() {
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [7 0 R] >>";
    let with = |field: &str, more: [&str; 2]| {
        let stating = |more: &str| format!("<< {field} /Type /Annot /Subtype /Widget {more} >>");
        after(
            signed_with_page(FORM, page, &[CONTENT, &stating(more[0])]),
            &[(7, &stating(more[1]))],
        )
    };
    let choice = "/FT /Ch /T (Answer) /V (1)";
    let rect = "/Rect [0 0 5 5]";
    for (field, was, now) in [
        (
            choice,
            "/Rect [0 0 5 5] /Opt [[(1) (Yes)]]",
            "/Rect [0 0 5 5] /Opt [[(1) (No)]]",
        ),
        (choice, "/Rect [0 0 5 5] /Opt [[(1) (Yes)]]", rect),
        (
            "/FT /Sig /T (Approval)",
            "/Rect [0 0 5 5] /Lock << /Type /SigFieldLock /Action /All >>",
            rect,
        ),
        ("/FT /Tx /T (Name)", "/Rect [0 0 5 5] /MaxLen 3", rect),
        ("/FT /Tx /T (Name)", rect, "/Rect [0 0 5 5] /Paid (yes)"),
    ] {
        for level in LEVELS {
            refused(&with(field, [was, now]), level);
        }
    }
    for now in [
        "/Rect [0 0 7 7]",
        "/Rect [0 0 5 5] /MK << /BG [1 1 1] >> /F 4",
    ] {
        let moved = with(choice, [rect, now]);
        refused(&moved, Modification::FormFilling);
        permitted(&moved, Modification::FormFillingAndAnnotation);
    }
}

/// **A field taken off its page is not an annotation deleted**, whatever else the update changed in
/// its widget: a filled field disappears from what the signer certified.
#[test]
fn a_field_taken_off_its_page_is_no_annotation_deleted() {
    let page = |annotations: &str| {
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [5 0 R {annotations}] >>"
        )
    };
    let field = |rect: &str| {
        format!("<< /FT /Tx /T (Total) /V (100) /Type /Annot /Subtype /Widget /Rect {rect} >>")
    };
    let signed = || signed_with_page(FORM, &page("7 0 R"), &[CONTENT, &field("[0 0 5 5]")]);
    let moved = field("[0 0 4 4]");
    let still_there = after(signed(), &[(7, &moved)]);
    permitted(&still_there, Modification::FormFillingAndAnnotation);
    for objects in [vec![(3, page("")), (7, moved.clone())], vec![(3, page(""))]] {
        let objects: Vec<(u32, &str)> = objects
            .iter()
            .map(|(number, body)| (*number, body.as_str()))
            .collect();
        for level in LEVELS {
            refused(&after(signed(), &objects), level);
        }
    }
}

/// **An empty signature field is signed where it stands.** Listed by a second page as well, its seal
/// is shown on a page its author gave no place for it (§12.5.2: "A given annotation dictionary shall
/// be referenced from the Annots array of only one page").
#[test]
fn a_field_signed_is_not_placed_on_a_second_page() {
    let page = |annotations: &str| {
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [{annotations}] >>")
    };
    let field = |more: &str| {
        format!(
            "<< /FT /Sig /T (Approval) /Type /Annot /Subtype /Widget /P 3 0 R /F 4 \
             /Rect [0 0 5 5] {more} >>"
        )
    };
    let with = |first: &str, objects: &[(u32, &str)]| {
        let signed = signed_file_over(
            FORM,
            "<< /Type /Pages /Count 2 /Kids [3 0 R 6 0 R] >>",
            SIGNATURE,
            &[&page(first), &field("")],
        );
        let mut all = vec![(8, SECOND_VALUE)];
        all.extend_from_slice(objects);
        after(signed, &all)
    };
    let applied = field("/V 8 0 R");
    permitted(&with("7 0 R", &[(7, &applied)]), Modification::FormFilling);
    let placed = page("7 0 R");
    permitted(
        &with("", &[(7, &applied), (3, &placed)]),
        Modification::FormFilling,
    );
    refused(
        &with("7 0 R", &[(7, &applied), (3, &placed)]),
        Modification::FormFilling,
    );
}
