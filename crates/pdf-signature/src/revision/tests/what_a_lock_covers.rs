//! What reaches a field a signature locked without being the field (ISO 32000-2 §12.8.2.4): the
//! entries the form states for all of them, and what a later timestamp adds beside them.

use super::what_a_change_was::{
    SECOND_VALUE, TIMESTAMP, after, compared, locked_total, total_locked,
};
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

/// **The same where the update leaves the signed page tree alone and names another**: the catalog of
/// the new trailer states the same form over a tree without the page.
#[test]
fn a_locked_field_whose_page_another_tree_leaves_out_is_changed() {
    let page = |annots: &str| {
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 9 9] /Annots [{annots}] >>")
    };
    let catalog = |tree: u32| {
        format!(
            "<< /Type /Catalog /Pages {tree} 0 R /Perms << /DocMDP 4 0 R >> \
             /AcroForm << /Fields [5 0 R 6 0 R 7 0 R] /SigFlags 3 >> >>"
        )
    };
    let judged = |kids: &str| {
        let mut bytes = signed_file_over(
            &catalog(2),
            "<< /Type /Pages /Count 3 /Kids [3 0 R 8 0 R 9 0 R] >>",
            SIGNATURE,
            &[OTHER, &total(""), &page("7 0 R"), &page("")],
        );
        let node = format!("<< /Type /Pages /Count 2 /Kids [{kids}] >>");
        update(&mut bytes, &[(20, &catalog(21)), (21, &node)], &[], 20);
        locked_total(&compared(bytes))
    };
    assert!(is_broken(&judged("3 0 R 9 0 R")));
    assert!(stands(&judged("3 0 R 8 0 R 9 0 R")));
    // Which page one written in the array itself is, nobody can say.
    let direct = format!("3 0 R 8 0 R {}", page(""));
    assert!(matches!(
        judged(&direct),
        FieldJudgement::NotClassified { .. }
    ));
}

/// **What a locked field does is the field's**, in the field or in an object of its own: the script
/// its trigger names, and the action after that one. What an action acts on is not.
#[test]
fn a_locked_field_whose_script_changed_is_changed() {
    let script = |code: &str, more: &str| format!("<< /S /JavaScript /JS ({code}) {more} >>");
    let judged = |field: &str, was: [&str; 2], now: &[(u32, &str)]| {
        let signed = signed_file_under(
            CATALOG,
            &[
                OTHER,
                &total(field),
                FORM,
                HELVETICA,
                HELVETICA,
                was[0],
                was[1],
            ],
        );
        total_locked(signed, now)
    };
    let (first, second) = (script("a", "/Next 12 0 R"), script("b", ""));
    let was = [first.as_str(), second.as_str()];
    let other = script("paid", "");
    // `/D` of an action is where it goes to, and of `/AA` what the mouse button does (Table 197).
    for field in ["/AA << /C 11 0 R >>", "/A 11 0 R", "/AA << /D 11 0 R >>"] {
        assert!(is_broken(&judged(field, was, &[(11, &other)])), "{field}");
        assert!(is_broken(&judged(field, was, &[(12, &other)])), "{field}");
    }
    assert!(stands(&judged("", was, &[(11, &other)])));
    // The triggers may be an object of their own.
    let triggers = ["<< /D 12 0 R >>", second.as_str()];
    assert!(is_broken(&judged("/AA 11 0 R", triggers, &[(12, &other)])));
    let filled = OTHER.replace("free", "filled in");
    for target in ["/Fields [6 0 R]", "/T 6 0 R", "/D [6 0 R /Fit]"] {
        let action = format!("/A << /S /Hide {target} >>");
        assert!(stands(&judged(&action, was, &[(6, &filled)])), "{target}");
    }
}

/// **A layer's state is said by what `/AS` names as well** (§8.11.4.4, Table 101): rewritten in an
/// object of its own, it may switch a locked field off and touches neither the configuration nor the
/// group. The usage of the field's own group is a part of what the field shows.
#[test]
fn a_locked_field_whose_layers_are_applied_otherwise_is_undecided() {
    let catalog = "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> /AcroForm 8 0 R \
                   /OCProperties << /OCGs [12 0 R 13 0 R] /D << /AS [16 0 R] >> >> >>";
    let group = |usage: u32| format!("<< /Type /OCG /Name (a layer) /Usage {usage} 0 R >>");
    let usage = |state: &str| format!("<< /View << /ViewState /{state} >> >>");
    let applied = |event: &str| format!("<< /Event /{event} /Category [/View] /OCGs [12 0 R] >>");
    let judged = |now: &[(u32, &str)]| {
        let signed = signed_file_under(
            catalog,
            &[
                OTHER,
                &total("/OC 12 0 R"),
                FORM,
                HELVETICA,
                HELVETICA,
                SHOWS,
                &group(14),
                &group(15),
                &usage("ON"),
                &usage("ON"),
                &applied("Print"),
            ],
        );
        total_locked(signed, now)
    };
    let (off, view) = (usage("OFF"), applied("View"));
    assert!(is_broken(&judged(&[(14, &off)])));
    let applied_otherwise = judged(&[(16, &view)]);
    assert!(
        matches!(applied_otherwise, FieldJudgement::NotClassified { .. }),
        "{applied_otherwise:?}"
    );
    // Another layer's usage says nothing of this one.
    assert!(stands(&judged(&[(15, &off)])));
}

/// What the lock says of `field` once an update sets the configuration of layers 12 and 13 to
/// `layers`. Object 11 is its appearance, stating `appearance`; object 14 a membership of layer 12;
/// object 15 a form, stating `form`; and object 16 a reference to object 11.
fn under_layers(field: &str, appearance: &str, form: &str, layers: &str) -> FieldJudgement {
    let with = |layers: &str| {
        format!(
            "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> /AcroForm 8 0 R \
             /OCProperties << /OCGs [12 0 R 13 0 R] /D << {layers} >> >> >>"
        )
    };
    let group = "<< /Type /OCG /Name (a layer) >>";
    let shows = SHOWS.replace("/BBox", &format!("{appearance} /BBox"));
    let nested = format!(
        "<< /Type /XObject /Subtype /Form /BBox [0 0 9 9] {form} /Length 3 >>\nstream\n\
         q Q\nendstream"
    );
    let membership = "<< /Type /OCMD /OCGs [12 0 R] >>";
    let objects = [
        OTHER, field, FORM, HELVETICA, HELVETICA, &shows, group, group, membership, &nested,
        "11 0 R",
    ];
    let signed = signed_file_under(&with(""), &objects);
    total_locked(signed, &[(1, &with(layers))])
}

/// **So has one whose layer is off** (§8.11.4.3, Table 99), and it is undecided where a layer's
/// state is not the two lists' word alone (`/AS`). Another layer's going off says nothing of it.
#[test]
fn a_locked_field_whose_layer_went_off_is_changed() {
    let judged = |widget: &str, layers: &str| under_layers(&total(widget), "", "", layers);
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

/// **The appearance stream's own `/OC` hides the field as the widget's does** (Table 93), in the
/// state the widget is in and in no other. What the appearance draws may name a layer too, and
/// whether that is seen is not answered.
#[test]
fn a_locked_field_whose_appearances_layer_went_off_is_changed() {
    let shown = "/AP << /N 11 0 R >>";
    let state = |selected: &str| format!("/AS /{selected} /AP << /N << /a 11 0 R >> >>");
    for (widget, layers, breaks) in [
        (shown, "/OFF [12 0 R]", true),
        (shown, "/OFF [13 0 R]", false),
        (&state("a"), "/OFF [12 0 R]", true),
        (&state("b"), "/OFF [12 0 R]", false),
        // A reference to a reference is followed (§7.3.10).
        ("/AP << /N 16 0 R >>", "/OFF [12 0 R]", true),
        ("/AS /a /AP << /N << /a 16 0 R >> >>", "/OFF [12 0 R]", true),
    ] {
        let judgement = under_layers(&total(widget), "/OC 12 0 R", "", layers);
        assert_eq!(
            is_broken(&judgement),
            breaks,
            "{widget} {layers}: {judgement:?}"
        );
        assert_eq!(
            stands(&judgement),
            !breaks,
            "{widget} {layers}: {judgement:?}"
        );
    }
    let marked = "/Resources << /Properties << /L 12 0 R >> >>";
    let through = "/Resources << /XObject << /F 15 0 R >> >>";
    for (appearance, form, layers, is_decided) in [
        (marked, "", "/OFF [12 0 R]", false),
        (marked, "", "/OFF [13 0 R]", true),
        (through, "/OC 14 0 R", "/OFF [12 0 R]", false),
        (through, marked, "/OFF [12 0 R]", false),
        (through, marked, "/OFF [13 0 R]", true),
        (through, "", "/OFF [12 0 R]", true),
    ] {
        let judgement = under_layers(&total(shown), appearance, form, layers);
        assert!(!is_broken(&judgement), "{appearance} {form}: {judgement:?}");
        assert_eq!(
            stands(&judgement),
            is_decided,
            "{appearance} {form}: {judgement:?}"
        );
    }

    // A check box states no `/AS`: its value names the state (§12.7.5.2.3), and `Off` is shown
    // where there is none of that name. A push-button has no value and shows none.
    let button = |more: &str, states: &str| {
        let button = total(&format!("{more} /AP << /N << {states} >> >>"));
        let button = button.replace("/FT /Tx", "/FT /Btn");
        button.replace("/V (100)", "/V /a")
    };
    for (field, breaks) in [
        (button("", "/a 11 0 R"), true),
        (button("", "/b 11 0 R"), false),
        (button("", "/Off 11 0 R"), true),
        (button("/Ff 65536", "/a 11 0 R"), false),
    ] {
        let judgement = under_layers(&field, "/OC 12 0 R", "", "/OFF [12 0 R]");
        assert_eq!(is_broken(&judgement), breaks, "{field}: {judgement:?}");
        assert_eq!(stands(&judgement), !breaks, "{field}: {judgement:?}");
    }
}

/// **A widget its own layer hides in both states was seen in neither**, so its appearance's going
/// off with another layer is not said to have changed the field. Whoever shows the first layer
/// sees the difference, so nothing is said for certain.
#[test]
fn a_locked_field_nobody_saw_is_undecided() {
    let judged = |own: &str| {
        let with = |off: &str| {
            format!(
                "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> /AcroForm 8 0 R \
                 /OCProperties << /OCGs [12 0 R 13 0 R 14 0 R] /D << /OFF [{off}] >> >> >>"
            )
        };
        let field = total(&format!("/OC {own} /AP << /N 11 0 R >>"));
        let shows = SHOWS.replace("/BBox", "/OC 12 0 R /BBox");
        let group = "<< /Type /OCG /Name (a layer) >>";
        let objects = [
            OTHER, &field, FORM, HELVETICA, HELVETICA, &shows, group, group, group,
        ];
        let signed = signed_file_under(&with("13 0 R"), &objects);
        total_locked(signed, &[(1, &with("12 0 R 13 0 R"))])
    };
    let hidden = judged("13 0 R");
    assert!(
        matches!(hidden, FieldJudgement::NotClassified { .. }),
        "{hidden:?}"
    );
    assert!(is_broken(&judged("14 0 R")));
}

/// **An appearance that states no resources names the page's** (§7.8.3), so a layer of the page may
/// hide a mark of the field's. Where the page the widget is on cannot be told, or its resources
/// lead to the layer, nothing is decided.
#[test]
fn a_locked_field_may_be_hidden_by_a_layer_of_its_page() {
    let with = |layers: &str| {
        format!(
            "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> /AcroForm 8 0 R \
             /OCProperties << /OCGs [12 0 R 13 0 R] /D << {layers} >> >> >>"
        )
    };
    let group = "<< /Type /OCG /Name (a layer) >>";
    let content = "/OC /L BDC BT (100) Tj ET EMC";
    let form = |resources: &str, content: &str| {
        format!(
            "<< /Type /XObject /Subtype /Form /BBox [0 0 9 9] {resources} /Length {} >>\nstream\n\
             {content}\nendstream",
            content.len()
        )
    };
    let (on_it, elsewhere, unsaid) = ("/P 15 0 R", "/P 16 0 R", "");
    let stated = "/Resources << /XObject << /F 14 0 R >> >>";
    for (place, named, shows, nested, is_decided) in [
        (on_it, "12 0 R", form("", content), "", false),
        (on_it, "13 0 R", form("", content), "", true),
        // It names nothing of the page's.
        (on_it, "12 0 R", form("", "BT (100) Tj ET"), "", true),
        (on_it, "12 0 R", form("/Resources << >>", content), "", true),
        // The page `/P` names does not show the widget, or none is named.
        (elsewhere, "13 0 R", form("", content), "", false),
        (unsaid, "13 0 R", form("", content), "", false),
        // Its own resources lead to a form without any, which takes the page's all the same.
        (on_it, "12 0 R", form(stated, "/F Do"), content, false),
        (on_it, "13 0 R", form(stated, "/F Do"), content, true),
    ] {
        let page = |annotations: &str| {
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 9 9] /Annots [{annotations}] \
                 /Resources << /Properties << /L {named} >> >> >>"
            )
        };
        let field = total(&format!("{place} /AP << /N 11 0 R >>"));
        let objects = [
            OTHER,
            &field,
            FORM,
            HELVETICA,
            HELVETICA,
            &shows,
            group,
            group,
            &form("", nested),
            &page("7 0 R"),
            &page(""),
        ];
        let signed = signed_file_under(&with(""), &objects);
        let judgement = total_locked(signed, &[(1, &with("/OFF [12 0 R]"))]);
        assert!(!is_broken(&judgement), "{place} {named}: {judgement:?}");
        assert_eq!(
            stands(&judgement),
            is_decided,
            "{place} {named} {shows}: {judgement:?}"
        );
    }
}
