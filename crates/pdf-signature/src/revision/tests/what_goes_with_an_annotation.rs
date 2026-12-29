//! What an annotation names goes and is written again with it, and so does a field's value (ISO
//! 32000-2 §12.8.2.2.2, Table 257's levels 2 and 3, ADR 10470); and what a store left behind is no
//! change to the document (§12.8.4.3, ADR 10471).

use super::what_a_change_was::{LEVELS, compared, permitted, refused, signed_with_page};
use super::*;
use crate::revision::Kind;

/// A file attached (6 to 8), a link (9 and 10), a script a link runs (11 to 13), and a text field whose
/// value is an object of its own (14 to 16).
const PARTS: [&str; 11] = [
    "<< /Type /Annot /Subtype /FileAttachment /FS 7 0 R /Rect [1 1 2 2] >>",
    "<< /Type /Filespec /F (a.txt) /EF << /F 8 0 R >> >>",
    "<< /Type /EmbeddedFile /Length 4 >>\nstream\ntext\nendstream",
    "<< /Type /Annot /Subtype /Link /A 10 0 R /Rect [2 2 3 3] >>",
    "<< /S /URI /URI (https://example.org/old) >>",
    "<< /Type /Annot /Subtype /Link /A 12 0 R /Rect [3 3 4 4] >>",
    "<< /S /JavaScript /JS 13 0 R >>",
    "(app.beep())",
    "<< /Type /Annot /Subtype /Widget /FT /Tx /T (Town) /V 15 0 R /AP << /N 16 0 R >> /Rect [0 0 9 9] >>",
    "(Ada)",
    "<< /Type /XObject /Subtype /Form /BBox [0 0 9 9] /Length 3 >>\nstream\nq Q\nendstream",
];

/// Another address for the link.
const NEW_ADDRESS: &str = "<< /S /URI /URI (https://example.org/new) >>";

/// The page that lists `annotations`.
fn page(annotations: &str) -> String {
    format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [{annotations}] >>")
}

/// The certified file, its catalog stating `more`, after an update that writes `objects` and frees
/// `freed`; `extra` stands after [`PARTS`], from object 17 on.
fn changed(more: &str, extra: &[&str], objects: &[(u32, &str)], freed: &[u32]) -> Comparison {
    let catalog = format!(
        "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> \
         /AcroForm << /Fields [5 0 R 14 0 R] /SigFlags 3 >> {more} >>"
    );
    let extra: Vec<&str> = PARTS.iter().chain(extra).copied().collect();
    let mut bytes = signed_with_page(&catalog, &page("5 0 R 6 0 R 9 0 R 11 0 R 14 0 R"), &extra);
    update(&mut bytes, objects, freed, 1);
    compared(bytes)
}

/// Asserts that `comparison` is permitted from `level` on, counted from 0, and refused before it.
fn permitted_from(comparison: &Comparison, level: usize) {
    for (at, &asked) in LEVELS.iter().enumerate() {
        if at < level {
            refused(comparison, asked);
        } else {
            permitted(comparison, asked);
        }
    }
}

#[test]
fn an_attached_file_is_deleted_with_its_annotation() {
    let without = page("5 0 R 9 0 R 11 0 R 14 0 R");
    let deleted = changed("", &[], &[(3, &without)], &[6, 7, 8]);
    permitted_from(&deleted, 2);
    assert_eq!(
        deleted
            .kinds()
            .iter()
            .map(|(kind, _)| *kind)
            .collect::<Vec<_>>(),
        [Kind::Annotation]
    );
    // A structure element names the annotation, and nothing it names (§14.7.5.3).
    let tagged = changed(
        "/StructTreeRoot 17 0 R",
        &["<< /Type /StructTreeRoot /K << /S /Annot /K << /Type /OBJR /Obj 6 0 R >> >> >>"],
        &[(3, &without)],
        &[6, 7, 8],
    );
    permitted_from(&tagged, 2);
    // The document's own list of files, or a second use of one of them, is not the annotation's.
    for (more, freed) in [
        ("/Names << /EmbeddedFiles << /Names [(a) 7 0 R] >> >>", 7),
        ("/AF [7 0 R]", 7),
        ("/Unheard 8 0 R", 8),
    ] {
        let comparison = changed(more, &[], &[(3, &without)], &[6, freed]);
        for level in LEVELS {
            refused(&comparison, level);
        }
    }
}

#[test]
fn what_an_annotation_names_is_changed_with_it() {
    for (number, body, acts) in [
        (
            7,
            "<< /Type /Filespec /F (b.txt) /EF << /F 8 0 R >> >>",
            false,
        ),
        (
            8,
            "<< /Type /EmbeddedFile /Length 4 >>\nstream\nmore\nendstream",
            false,
        ),
        (10, NEW_ADDRESS, true),
        (12, "<< /S /Named /N /NextPage >>", true),
        (13, "(app.alert(1))", true),
    ] {
        let comparison = changed("", &[], &[(number, body)], &[]);
        permitted_from(&comparison, 2);
        assert_eq!(comparison.brings_an_action(), acts, "{number}");
    }
    // What the part now names comes with it, as with one that was added (ADR 10434).
    let with_a_file = [
        (7, "<< /Type /Filespec /F (b.txt) /EF << /F 17 0 R >> >>"),
        (
            17,
            "<< /Type /EmbeddedFile /Length 4 >>\nstream\nmore\nendstream",
        ),
    ];
    permitted_from(&changed("", &[], &with_a_file, &[8]), 2);
    // What it became is no such part, or no part at all.
    for (number, body) in [
        (7, NEW_ADDRESS),
        (
            8,
            "<< /Type /XObject /Subtype /Form /BBox [0 0 9 9] /Length 3 >>\nstream\nq Q\nendstream",
        ),
        (10, "<< /Type /Page /S /URI >>"),
        (10, "[9 0 R]"),
    ] {
        let comparison = changed("", &[], &[(number, body)], &[]);
        for level in LEVELS {
            refused(&comparison, level);
        }
    }
    // The document opens with it as well, whether the signer or the update says so.
    let signed_so = changed("/OpenAction 10 0 R", &[], &[(10, NEW_ADDRESS)], &[]);
    for level in LEVELS {
        refused(&signed_so, level);
    }
    let since = "<< /Type /Annot /Subtype /Link /OC 10 0 R /A 10 0 R /Rect [2 2 3 3] >>";
    let since = changed("", &[], &[(9, since), (10, NEW_ADDRESS)], &[]);
    for level in LEVELS {
        refused(&since, level);
    }
    // An action a field runs for itself is the form's.
    let calculated = changed(
        "",
        &[
            "<< /Type /Annot /Subtype /Widget /FT /Tx /T (Sum) /AA << /C 18 0 R >> /Rect [0 0 1 1] >>",
            "<< /S /JavaScript /JS (1) >>",
        ],
        &[(18, "<< /S /JavaScript /JS (2) >>")],
        &[],
    );
    for level in LEVELS {
        refused(&calculated, level);
    }
}

#[test]
fn a_value_that_is_its_own_object_is_filled_in() {
    let drawn =
        "<< /Type /XObject /Subtype /Form /BBox [0 0 9 9] /Length 3 >>\nstream\nQ q\nendstream";
    permitted_from(&changed("", &[], &[(15, "(Bob)")], &[]), 1);
    permitted_from(&changed("", &[], &[(15, "(Bob)"), (16, drawn)], &[]), 1);
    permitted_from(&changed("", &[], &[], &[15]), 1);
    // The appearance alone, a value no field may have, and a value that is a title too.
    for (more, objects) in [
        ("", vec![(16, drawn)]),
        ("", vec![(15, "<< /Type /Sig >>")]),
        ("", vec![(15, "[<< >>]")]),
        ("/Unheard 15 0 R", vec![(15, "(Bob)")]),
    ] {
        let comparison = changed(more, &[], &objects, &[]);
        for level in LEVELS {
            refused(&comparison, level);
        }
    }
}

/// **What a list says of its value a second time is filled in with it** (Table 234's `/I` and `/TI`),
/// where each is an object of its own as where the field holds it, and never without it (§7.3.10, review
/// 3383 N01).
#[test]
fn the_items_chosen_that_are_an_object_of_their_own_are_filled_in() {
    let list = |value: &str| {
        format!(
            "<< /Type /Annot /Subtype /Widget /FT /Ch /T (Town) /Opt [(Ada) (Bob)] {value} \
             /I 18 0 R /TI 19 0 R /Rect [0 0 9 9] >>"
        )
    };
    let (ada, bob, own) = (list("/V (Ada)"), list("/V (Bob)"), list("/V 20 0 R"));
    let updated = |field: &str, objects: &[(u32, &str)], freed: &[u32]| {
        let catalog = "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> \
                       /AcroForm << /Fields [5 0 R 17 0 R] /SigFlags 3 >> >>";
        let extra: Vec<&str> = PARTS
            .iter()
            .copied()
            .chain([field, "[0]", "0", "(Ada)"])
            .collect();
        let mut bytes = signed_with_page(catalog, &page("5 0 R 17 0 R"), &extra);
        update(&mut bytes, objects, freed, 1);
        compared(bytes)
    };
    let bobs = (17, bob.as_str());
    for comparison in [
        updated(&ada, &[bobs, (18, "[1]")], &[]),
        updated(&ada, &[bobs, (18, "[1]"), (19, "1")], &[]),
        updated(&ada, &[bobs], &[18]),
        updated(&own, &[(20, "(Bob)"), (18, "[1]")], &[]),
    ] {
        permitted_from(&comparison, 1);
    }
    for comparison in [
        // Another item beside the value as it was, one the value does not name, and what is no index.
        updated(&ada, &[(18, "[1]")], &[]),
        updated(&ada, &[(19, "1")], &[]),
        updated(&ada, &[], &[18]),
        updated(&ada, &[bobs, (18, "[0 1]")], &[]),
        updated(&ada, &[bobs, (18, "[1]"), (19, "(1)")], &[]),
        updated(&ada, &[bobs, (18, "<< /S /URI >>")], &[]),
    ] {
        for level in LEVELS {
            refused(&comparison, level);
        }
    }
}

/// **An object is its number and its generation** (§7.3.10): an action or a value written again at the
/// next generation, word for word, is one the signed annotation or field has lost (review 3390 C07).
#[test]
fn a_part_or_a_value_at_another_generation_is_lost() {
    for (number, repeated) in [(12, PARTS[6]), (15, PARTS[9])] {
        for generation in [0, 1] {
            let catalog = "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> \
                           /AcroForm << /Fields [5 0 R 14 0 R] /SigFlags 3 >> >>";
            let mut bytes =
                signed_with_page(catalog, &page("5 0 R 6 0 R 9 0 R 11 0 R 14 0 R"), &PARTS);
            update(&mut bytes, &[(number, repeated)], &[], 1);
            let mut text = String::from_utf8(bytes).expect("ascii");
            let header = format!("{number} 0 obj\n");
            let at = text.rfind(&header).expect("the copy");
            let entry = text.rfind(" 00000 n ").expect("its entry");
            text.replace_range(entry..entry + 9, &format!(" 0000{generation} n "));
            let moved = format!("{number} {generation} obj\n");
            text.replace_range(at..at + header.len(), &moved);
            let comparison = compared(text.into_bytes());
            for level in LEVELS {
                if generation == 0 {
                    permitted(&comparison, level);
                } else {
                    refused(&comparison, level);
                }
            }
        }
    }
}

/// ISO 32000-2 §12.7.5.2.3: "The value of the V key shall also be the value of the AS key."
#[test]
fn a_check_box_whose_value_alone_is_written_is_said_to_show_another_state() {
    let field = "<< /Type /Annot /Subtype /Widget /FT /Btn /T (Agreed) /V 7 0 R /AS /Off \
                 /AP << /N << /Yes 8 0 R /Off 8 0 R >> >> /Rect [0 0 9 9] >>";
    let catalog = "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> \
                   /AcroForm << /Fields [5 0 R 6 0 R] /SigFlags 3 >> >>";
    let mut bytes = signed_with_page(catalog, &page("5 0 R 6 0 R"), &[field, "/Off", PARTS[10]]);
    update(&mut bytes, &[(7, "/Yes")], &[], 1);
    let comparison = compared(bytes);
    permitted_from(&comparison, 1);
    assert!(comparison.shows_another_state());
}

/// What one update writes, and what it frees.
type Update<'a> = (Vec<(u32, &'a str)>, Vec<u32>);

/// The certified file with a store (6) of one certificate (7), its catalog stating `more`, after
/// `updates` one after the other, each with what it frees.
fn stored(more: &str, updates: &[Update<'_>]) -> Comparison {
    let signed = |store: &str| {
        format!(
            "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> {more} /DSS {store} \
             /AcroForm << /Fields [5 0 R] /SigFlags 3 >> >>"
        )
    };
    let der = "<< /Length 4 >>\nstream\nDER.\nendstream";
    let store = "<< /Type /DSS /Certs [7 0 R] >>";
    let mut bytes = signed_with_page(&signed("6 0 R"), &page("5 0 R"), &[store, der]);
    for (objects, freed) in updates {
        // `CATALOG 20` is the catalog with the store at 20.
        let objects: Vec<(u32, String)> = objects
            .iter()
            .map(|&(number, body)| {
                let body = match body.strip_prefix("CATALOG ") {
                    Some(store) => signed(&format!("{store} 0 R")),
                    None => body.to_owned(),
                };
                (number, body)
            })
            .collect();
        let objects: Vec<(u32, &str)> = objects
            .iter()
            .map(|(number, body)| (*number, body.as_str()))
            .collect();
        update(&mut bytes, &objects, freed, 1);
    }
    compared(bytes)
}

#[test]
fn a_store_written_again_and_then_left_is_no_change_to_the_document() {
    let der = "<< /Length 4 >>\nstream\nDER,\nendstream";
    let extended = vec![(6, "<< /Type /DSS /Certs [7 0 R 10 0 R] >>"), (10, der)];
    let anew = vec![
        (1, "CATALOG 20"),
        (20, "<< /Type /DSS /Certs [7 0 R 10 0 R 21 0 R] >>"),
        (21, der),
    ];
    let twice = stored("", &[(extended, vec![]), (anew, vec![])]);
    permitted_from(&twice, 0);
    // A certificate written again is left likewise, and a store may be freed as it is left.
    let other = || {
        vec![
            (1, "CATALOG 20"),
            (20, "<< /Type /DSS /Certs [21 0 R] >>"),
            (21, der),
        ]
    };
    let certificate = || (vec![(7, der)], vec![]);
    permitted_from(&stored("", &[certificate(), (other(), vec![])]), 0);
    permitted_from(&stored("", &[(other(), vec![6, 7])]), 0);
    let content = "<< /Length 5 >>\nstream\n0 0 m\nendstream";
    let drawing = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [5 0 R] \
                   /Contents 7 0 R >>";
    let lost = "<< /Type /Page /MediaBox [0 0 9 9] >>";
    let cases: [(&str, Vec<Update<'_>>); 5] = [
        // One the catalog still names is the document's, and what it became is asked.
        ("", vec![(vec![(6, "null")], vec![])]),
        ("", vec![(vec![], vec![6])]),
        ("/Unheard 7 0 R", vec![certificate(), (other(), vec![])]),
        // Named by nothing, a page is found all the same (ADR 9957).
        ("", vec![(vec![(6, lost)], vec![]), (other(), vec![])]),
        // A page draws what the store let go.
        (
            "",
            vec![
                (vec![(7, content)], vec![]),
                (other(), vec![]),
                (vec![(3, drawing)], vec![]),
            ],
        ),
    ];
    for (more, updates) in cases {
        let comparison = stored(more, &updates);
        for level in LEVELS {
            refused(&comparison, level);
        }
    }
}
