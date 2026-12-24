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
const SECOND_VALUE: &str = "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
                            /ByteRange [0 1 2 3] /Contents <0badcafe> >>";

/// A signed file whose object 3 is `page`, with `extra` after the five fixture objects.
fn signed_with_page(catalog: &str, page: &str, extra: &[&str]) -> Vec<u8> {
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
fn compared(bytes: Vec<u8>) -> Comparison {
    let document = Document::open(bytes).expect("a valid file");
    assert!(!document.was_recovered(), "read through its own table");
    let found = signatures(&document);
    let first = found.first().expect("the certification signature");
    Comparison::of(first, &document).expect("two comparable states")
}

/// `bytes` after one update writing `objects`, compared.
fn after(mut bytes: Vec<u8>, objects: &[(u32, &str)]) -> Comparison {
    update(&mut bytes, objects, &[], 1);
    compared(bytes)
}

/// The three levels Table 257 states.
const LEVELS: [Modification; 3] = [
    Modification::None,
    Modification::FormFilling,
    Modification::FormFillingAndAnnotation,
];

/// Asserts that `level` does not permit what changed.
fn refused(comparison: &Comparison, level: Modification) {
    let judgement = comparison.against(level);
    assert!(
        matches!(judgement, Judgement::NotPermitted { .. }),
        "{level:?}: {judgement:?}, {:?}",
        detail(comparison, level)
    );
}

/// Asserts that `level` permits everything that changed.
fn permitted(comparison: &Comparison, level: Modification) {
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
fn total_locked(bytes: Vec<u8>, objects: &[(u32, &str)]) -> FieldJudgement {
    after(bytes, objects)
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
        &[(49, "<< /FT /Sig /T (b) /V 7 0 R >>")],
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
    let judgement = after(signed(), &[(50, &value), (60, field)]).against(Modification::None);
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
    let with = |template: &str, page: &str| {
        let template = TEMPLATE.replace("/Contents", &format!("{template} /Contents"));
        let added =
            format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Contents 7 0 R {page} >>");
        after(
            signed_file_under(
                CATALOG_WITH_A_TEMPLATE,
                &[&template, TEMPLATE_CONTENT, square],
            ),
            &[
                (2, "<< /Type /Pages /Count 2 /Kids [3 0 R 9 0 R] >>"),
                (9, &added),
            ],
        )
    };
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

/// The carve-out is Table 257's "only the data necessary": an object the store does not name, an
/// object it names that is not there, an array the signed page draws and an entry of the catalog
/// other than `/DSS` stay what they are.
#[test]
fn what_the_store_does_not_hold_is_not_carved_out_with_it() {
    let beside = with_a_store(&[(6, "<< /Certs 7 0 R >>"), (7, "[]"), (8, "[1 2]")]);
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
    // ISO 32000-2 §7.12.1 calls the developer extensions a catalog declares "optional", so naming
    // one is not data the store needs (ADR 9797).
    let declared = catalog.replace(
        "/DSS 7 0 R",
        "/DSS 7 0 R /Extensions << /ESIC << /BaseVersion /1.7 /ExtensionLevel 5 >> >>",
    );
    let declaring = after(signed_file(&[]), &[(1, &declared), (7, "<< /Certs [] >>")]);
    for comparison in [beside, nothing, drawn, declaring] {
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
