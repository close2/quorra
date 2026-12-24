//! What reaches a field a signature locked without being the field (ISO 32000-2 §12.8.2.4): the
//! entries the form states for all of them, and what a later timestamp adds beside them.

use super::what_a_change_was::{SECOND_VALUE, TIMESTAMP, after, total_locked};
use super::*;

/// A catalog whose form is object 8 and holds the signature field and objects 6 and 7.
const CATALOG: &str =
    "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> /AcroForm 8 0 R >>";
/// A form with a default appearance, a quadding and a font.
const FORM: &str = "<< /Fields [5 0 R 6 0 R 7 0 R] /SigFlags 3 /DA (/Helv 9 Tf 0 g) /Q 0 \
                    /DR << /Font << /Helv 9 0 R /Other 10 0 R >> >> >>";
/// The other field, which nobody locked.
const OTHER: &str = "<< /FT /Tx /T (Other) /V (free) >>";
/// A font.
const HELVETICA: &str = "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>";
/// An appearance that shows text.
const SHOWS: &str = "<< /Type /XObject /Subtype /Form /BBox [0 0 9 9] /Length 26 >>\nstream\n\
                     /Tx BMC BT (100) Tj ET EMC\nendstream";

/// The locked field with `more` of its own.
fn total(more: &str) -> String {
    format!(
        "<< /FT /Tx /T (Total) /V (100) /Type /Annot /Subtype /Widget /Rect [0 0 9 9] {more} >>"
    )
}

/// What the lock on `Total` says of `updates`, that field stating `more`.
fn locked(more: &str, updates: &[(u32, &str)]) -> FieldJudgement {
    let field = total(more);
    let signed = signed_file_under(CATALOG, &[OTHER, &field, FORM, HELVETICA, HELVETICA, SHOWS]);
    total_locked(signed, updates)
}

/// Whether the lock found its field changed.
fn is_broken(judgement: &FieldJudgement) -> bool {
    matches!(judgement, FieldJudgement::CoveredFieldChanged { .. })
}

/// Whether the lock found nothing against its field.
fn stands(judgement: &FieldJudgement) -> bool {
    matches!(judgement, FieldJudgement::NoCoveredFieldChanged { .. })
}

/// **A field that states no default appearance of its own shows the form's** (Table 224's `/DA`
/// and `/Q`, "document-wide default value[s]"), so a change to those is one to it.
#[test]
fn a_locked_field_shows_the_forms_own_defaults() {
    let size = FORM.replace("9 Tf", "0.1 Tf");
    let turned = FORM.replace("/Q 0", "/Q 2");
    assert!(is_broken(&locked("", &[(8, &size)])));
    assert!(is_broken(&locked("", &[(8, &turned)])));
    assert!(stands(&locked("/DA (/Helv 9 Tf 0 g)", &[(8, &size)])));
    assert!(stands(&locked("/Q 1", &[(8, &turned)])));
}

/// The font its default appearance names is what its text is set in where a reader builds the
/// appearance, and is not where the field stores one that shows its text. Another font filed
/// beside it is what filling in another field adds.
#[test]
fn a_locked_field_is_shown_in_the_forms_font_where_its_appearance_is_built() {
    let symbol = HELVETICA.replace("Helvetica", "Symbol");
    let stored = "/AP << /N 11 0 R >>";
    assert!(is_broken(&locked("", &[(9, &symbol)])));
    assert!(is_broken(&locked(
        "",
        &[(8, &FORM.replace("9 0 R", "10 0 R"))]
    )));
    assert!(stands(&locked(stored, &[(9, &symbol)])));
    assert!(stands(&locked("", &[(10, &symbol)])));
    let more = FORM.replace("/Other", "/F7 12 0 R /Other");
    let filled = OTHER.replace("free", "filled in");
    let honest = [(8, more.as_str()), (12, HELVETICA), (6, filled.as_str())];
    assert!(stands(&locked("", &honest)));
    assert!(stands(&locked(stored, &honest)));
}

/// `/NeedAppearances` has a reader build again what a field stores, and whether the two show the
/// same is not answered: undecided, where the field has both. One that stored none is built
/// either way.
#[test]
fn a_flag_that_has_appearances_built_leaves_a_stored_one_undecided() {
    let flagged = FORM.replace("/SigFlags", "/NeedAppearances true /SigFlags");
    assert!(matches!(
        locked("/AP << /N 11 0 R >>", &[(8, &flagged)]),
        FieldJudgement::NotClassified { .. }
    ));
    assert!(stands(&locked("", &[(8, &flagged)])));
}

/// **An archive timestamp is no change to a field, whatever the lock covers** (§12.8.2.4: the
/// signature is "validated in a similar manner to `DocMDP` signatures", for which Table 257 says a
/// timestamp and a store "shall not be considered as changes"). This is every `PAdES` B-LTA file
/// whose signature locks all its fields. A field filled in beside it is one, and so is another
/// signature.
#[test]
fn an_archive_timestamp_does_not_break_a_lock_on_every_field() {
    let catalog = "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> /DSS 90 0 R \
                   /AcroForm 8 0 R >>";
    let form = FORM.replace("7 0 R]", "7 0 R 60 0 R]");
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [60 0 R] >>";
    let widget = "<< /FT /Sig /T (stamp) /V 61 0 R /Type /Annot /Subtype /Widget /P 3 0 R \
                  /F 132 /Rect [0 0 0 0] >>";
    let filled = OTHER.replace("free", "filled in");
    let certificate = "<< /Length 0 >>\nstream\n\nendstream";
    for (value, more, breaks) in [
        (TIMESTAMP, None, false),
        (TIMESTAMP, Some((6, filled.as_str())), true),
        (SECOND_VALUE, None, true),
    ] {
        let field = total("");
        let signed = signed_file_under(CATALOG, &[OTHER, &field, FORM, HELVETICA, HELVETICA]);
        let mut objects = vec![
            (1, catalog),
            (3, page),
            (8, form.as_str()),
            (60, widget),
            (61, value),
            (90, "<< /Certs [91 0 R] >>"),
            (91, certificate),
        ];
        objects.extend(more);
        let comparison = after(signed, &objects);
        for selection in [
            FieldSelection::All,
            FieldSelection::Exclude(vec!["Nothing".to_owned()]),
        ] {
            let judgement = comparison
                .against_transform(&transform(selection))
                .expect("a transform scoped to the catalog");
            assert_eq!(is_broken(&judgement), breaks, "{judgement:?}");
        }
    }
}

/// **A locked field nobody is shown any more has changed**, though neither its object nor the
/// array that lists it was written again: its page left the tree. Another page's leaving says
/// nothing of it.
#[test]
fn a_locked_field_whose_page_left_the_document_is_changed() {
    let page = |annots: &str| {
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 9 9] /Annots [{annots}] >>")
    };
    let catalog = "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> \
                   /AcroForm << /Fields [5 0 R 6 0 R 7 0 R] /SigFlags 3 >> >>";
    let judged = |kids: &str| {
        let signed = signed_file_over(
            catalog,
            "<< /Type /Pages /Count 3 /Kids [3 0 R 8 0 R 9 0 R] >>",
            SIGNATURE,
            &[OTHER, &total(""), &page("7 0 R"), &page("")],
        );
        let node = format!("<< /Type /Pages /Count 2 /Kids [{kids}] >>");
        total_locked(signed, &[(2, &node)])
    };
    assert!(is_broken(&judged("3 0 R 9 0 R")));
    assert!(stands(&judged("3 0 R 8 0 R")));
    assert!(stands(&judged("9 0 R 8 0 R 3 0 R")));
}

/// **So has one whose layer is off** (§8.11.4.3, Table 99), and it is undecided where a layer's
/// state is not the two lists' word alone (`/AS`). Another layer's going off says nothing of it.
#[test]
fn a_locked_field_whose_layer_went_off_is_changed() {
    let with = |layers: &str| {
        format!(
            "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> /AcroForm 8 0 R \
             /OCProperties << /OCGs [12 0 R 13 0 R] /D << {layers} >> >> >>"
        )
    };
    let group = "<< /Type /OCG /Name (a layer) >>";
    let judged = |widget: &str, layers: &str| {
        let field = total(widget);
        let signed = signed_file_under(
            &with(""),
            &[
                OTHER,
                &field,
                FORM,
                HELVETICA,
                HELVETICA,
                SHOWS,
                group,
                group,
                "<< /Type /OCMD /OCGs [12 0 R] >>",
            ],
        );
        total_locked(signed, &[(1, &with(layers))])
    };
    assert!(is_broken(&judged("/OC 12 0 R", "/OFF [12 0 R]")));
    assert!(is_broken(&judged(
        "/OC 12 0 R",
        "/BaseState /OFF /ON [13 0 R]"
    )));
    assert!(stands(&judged("/OC 12 0 R", "/OFF [13 0 R]")));
    assert!(stands(&judged("/OC 14 0 R", "/OFF [13 0 R]")));
    assert!(stands(&judged("", "/OFF [12 0 R]")));
    for (widget, layers) in [
        (
            "/OC 12 0 R",
            "/AS [<< /Event /View /Category [/View] /OCGs [12 0 R] >>]",
        ),
        ("/OC 14 0 R", "/OFF [12 0 R]"),
    ] {
        let judgement = judged(widget, layers);
        assert!(
            matches!(judgement, FieldJudgement::NotClassified { .. }),
            "{widget} {layers}: {judgement:?}"
        );
    }
}
