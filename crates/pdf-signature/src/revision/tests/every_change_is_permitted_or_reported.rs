//! ISO 32000-2 Table 257 states what a certified document may have done to it, and "[o]ther changes
//! shall invalidate the signature". The rule of ADR 10378 is that a change nobody placed is
//! reported, so the cases here are made by a table and not chosen: each object of a small certified
//! document with a form, a template, a signature and a store, rewritten as each kind of object,
//! freed, emptied and changed by one entry; and an object of each kind added under each entry that
//! may name one, by a reference and written in place. Each is written alone and beside each thing
//! an honest program writes. What comes out permitted is held against a list written by hand from
//! the clauses, and everything else has to be reported.

use std::collections::BTreeMap;

use super::what_a_change_was::{LEVELS, SECOND_VALUE, TIMESTAMP};
use super::*;

/// The template page, and a page instantiated from it.
const FROM_THE_TEMPLATE: &str = "/MediaBox [0 0 10 10] /Contents 9 0 R";

/// The objects of the signed document, from 1 on.
fn objects() -> Vec<String> {
    let widget = |field: &str| {
        format!("<< /Type /Annot /Subtype /Widget /F 132 /P 3 0 R /Rect [0 0 0 0] {field} >>")
    };
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Contents 9 0 R \
                /Resources << /Font << /F 10 0 R >> >> /Annots [5 0 R 6 0 R 7 0 R 18 0 R] >>";
    vec![
        "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> /AcroForm 8 0 R /DSS 11 0 R \
         /Names << /Templates 13 0 R >> /Metadata 14 0 R >>"
            .to_owned(),
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>".to_owned(),
        page.to_owned(),
        SIGNATURE.to_owned(),
        widget("/FT /Sig /T (Signature1) /V 4 0 R"),
        widget("/FT /Tx /T (Name) /AP << /N 16 0 R >>"),
        "<< /Type /Annot /Subtype /Text /Contents (Note) /Rect [1 1 2 2] >>".to_owned(),
        "<< /Fields [5 0 R 6 0 R 18 0 R] /SigFlags 3 >>".to_owned(),
        "<< /Length 5 >>\nstream\n0 0 m\nendstream".to_owned(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        "<< /Type /DSS /Certs [12 0 R] >>".to_owned(),
        "<< /Length 4 >>\nstream\nDER.\nendstream".to_owned(),
        "<< /Names [(T) 17 0 R] >>".to_owned(),
        "<< /Type /Metadata /Subtype /XML /Length 4 >>\nstream\n<a/>\nendstream".to_owned(),
        "<< /Title (Order) /ModDate (D:2026) >>".to_owned(),
        "<< /Type /XObject /Subtype /Form /BBox [0 0 1 1] /Length 3 >>\nstream\nq Q\nendstream"
            .to_owned(),
        format!("<< /Type /Template {FROM_THE_TEMPLATE} >>"),
        widget("/FT /Sig /T (Second)"),
    ]
}

/// Object `number` of `held`, which are numbered from 1.
fn as_signed(held: &[String], number: u32) -> &str {
    let index = usize::try_from(number).expect("a small number");
    &held[index.saturating_sub(1)]
}

/// One of each kind of object a reader of this program shows or acts on.
fn kinds() -> Vec<(&'static str, &'static str)> {
    vec![
        ("nothing", "null"),
        ("empty", "<< >>"),
        (
            "a note",
            "<< /Type /Annot /Subtype /Text /Contents (Paid) /Rect [0 0 9 9] >>",
        ),
        (
            "a filled field",
            "<< /Type /Annot /Subtype /Widget /FT /Tx /T (Name) /V (Paid) /Rect [0 0 9 9] >>",
        ),
        (
            "a signature field",
            "<< /Type /Annot /Subtype /Widget /FT /Sig /T (Third) /V 4 0 R /Rect [0 0 9 9] >>",
        ),
        ("a signature", SECOND_VALUE),
        ("a timestamp", TIMESTAMP),
        ("a store", "<< /Type /DSS /Certs [12 0 R] >>"),
        (
            "a page",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 99 99] >>",
        ),
        ("content", "<< /Length 5 >>\nstream\n9 9 m\nendstream"),
        (
            "a form drawn",
            "<< /Type /XObject /Subtype /Form /BBox [0 0 9 9] /Length 3 >>\nstream\nQ q\nendstream",
        ),
        (
            "a table of its own",
            "<< /Type /XRef /Length 4 >>\nstream\nxref\nendstream",
        ),
        ("an action", "<< /S /URI /URI (https://example.org) >>"),
        ("a date", "<< /ModDate (D:2027) >>"),
        ("an array", "[7 0 R]"),
    ]
}

/// The entries that may name an object: which object holds it, its words, and those with `{}`
/// where the object goes.
const PLACES: [(&str, u32, &str, &str); 31] = [
    ("the page's annotations", 3, "18 0 R]", "18 0 R {}]"),
    (
        "the page's content",
        3,
        "/Contents 9 0 R",
        "/Contents [9 0 R {}]",
    ),
    ("the page's fonts", 3, "/F 10 0 R", "/F 10 0 R /G {}"),
    (
        "the page's actions",
        3,
        "/Contents 9",
        "/AA << /O {} >> /Contents 9",
    ),
    ("the page tree", 2, "[3 0 R]", "[3 0 R {}]"),
    ("the form's fields", 8, "18 0 R]", "18 0 R {}]"),
    (
        "the form's resources",
        8,
        "/SigFlags 3",
        "/SigFlags 3 /DR {}",
    ),
    ("the form's XFA", 8, "/SigFlags 3", "/SigFlags 3 /XFA {}"),
    (
        "the catalog's opening",
        1,
        "/Pages",
        "/OpenAction {} /Pages",
    ),
    ("the catalog's store", 1, "/DSS 11 0 R", "/DSS {}"),
    (
        "the catalog's names",
        1,
        "/Templates 13 0 R",
        "/Templates 13 0 R /JavaScript {}",
    ),
    (
        "the catalog's metadata",
        1,
        "/Metadata 14 0 R",
        "/Metadata {}",
    ),
    ("the catalog's form", 1, "/AcroForm 8 0 R", "/AcroForm {}"),
    (
        "the catalog's permissions",
        1,
        "/DocMDP 4 0 R",
        "/DocMDP 4 0 R /UR3 {}",
    ),
    (
        "the catalog's extensions",
        1,
        "/Pages",
        "/Extensions << /ESIC {} >> /Pages",
    ),
    ("the field's value", 6, "/T (Name)", "/T (Name) /V {}"),
    ("the field's appearance", 6, "/N 16 0 R", "/N {}"),
    ("the field's action", 6, "/T (Name)", "/T (Name) /A {}"),
    ("the field's kids", 6, "/T (Name)", "/T (Name) /Kids [{}]"),
    (
        "the field's actions",
        6,
        "/T (Name)",
        "/T (Name) /AA << /K {} >>",
    ),
    (
        "the note's action",
        7,
        "/Contents (Note)",
        "/Contents (Note) /A {}",
    ),
    (
        "the note's popup",
        7,
        "/Contents (Note)",
        "/Contents (Note) /Popup {}",
    ),
    (
        "the second signature's value",
        18,
        "/T (Second)",
        "/T (Second) /V {}",
    ),
    (
        "the second signature's lock",
        18,
        "/T (Second)",
        "/T (Second) /Lock {}",
    ),
    (
        "the second signature's action",
        18,
        "/T (Second)",
        "/T (Second) /AA << /E {} >>",
    ),
    ("the store's certificates", 11, "[12 0 R]", "[12 0 R {}]"),
    ("the store's lists", 11, "/Certs", "/CRLs [{}] /Certs"),
    (
        "the store's signatures",
        11,
        "/Certs",
        "/VRI << /AA {} >> /Certs",
    ),
    ("the templates", 13, "17 0 R]", "17 0 R (U) {}]"),
    (
        "the document's information",
        15,
        "/Title (Order)",
        "/Title {}",
    ),
    (
        "the first signature",
        4,
        "/Filter",
        "/Prop_Build {} /Filter",
    ),
];

/// An update: what it writes and frees, and what its trailer names.
#[derive(Clone, Default)]
struct Update {
    /// The objects, by number.
    written: BTreeMap<u32, String>,
    /// The numbers freed.
    freed: Vec<u32>,
    /// The trailer's `/Info` where it is not the signed one's, and nothing where it is.
    information: String,
}

/// One entry of the table.
struct Change {
    /// The object rewritten, or the entry that names an added one.
    place: String,
    /// What is there now.
    kind: &'static str,
    /// The update.
    update: Update,
}

/// What an honest program writes, by name.
fn beside() -> Vec<(&'static str, Update)> {
    let held = objects();
    let as_signed = |number: u32| as_signed(&held, number).to_owned();
    let writes = |objects: Vec<(u32, String)>| Update {
        written: objects.into_iter().collect(),
        ..Update::default()
    };
    vec![
        ("alone", Update::default()),
        (
            "a date",
            writes(vec![(15, as_signed(15).replace("D:2026", "D:2027"))]),
        ),
        (
            "a store",
            writes(vec![
                (11, "<< /Type /DSS /Certs [12 0 R 60 0 R] >>".to_owned()),
                (60, "<< /Length 4 >>\nstream\nDER,\nendstream".to_owned()),
            ]),
        ),
        (
            "a fill",
            writes(vec![(
                6,
                as_signed(6).replace("/T (Name)", "/T (Name) /V (Ada)"),
            )]),
        ),
        (
            "a signature",
            writes(vec![
                (
                    18,
                    as_signed(18).replace("/T (Second)", "/T (Second) /V 61 0 R"),
                ),
                (61, SECOND_VALUE.to_owned()),
            ]),
        ),
        (
            "a page",
            writes(vec![
                (
                    2,
                    "<< /Type /Pages /Count 2 /Kids [3 0 R 62 0 R] >>".to_owned(),
                ),
                (
                    62,
                    format!("<< /Type /Page /Parent 2 0 R {FROM_THE_TEMPLATE} >>"),
                ),
            ]),
        ),
    ]
}

/// The first level, counted from 0, at which `update` is permitted, and `None` where none does.
fn permitted_from(signed: &[u8], certification: &Signature, update: &Update) -> Option<usize> {
    let mut bytes = signed.to_vec();
    let objects: Vec<(u32, &str)> = update
        .written
        .iter()
        .map(|(number, body)| (*number, body.as_str()))
        .collect();
    let information = match update.information.as_str() {
        "" => "15 0 R",
        other => other,
    };
    let trailer = format!("/Info {information}");
    update_under(&mut bytes, &objects, &update.freed, 1, &trailer);
    let document = Document::open(bytes).ok()?;
    let comparison = Comparison::of(certification, &document).ok()?;
    LEVELS.iter().position(|&level| {
        matches!(
            comparison.against(level),
            Judgement::WithinWhatIsPermitted { .. }
        )
    })
}

/// The table.
fn changes() -> Vec<Change> {
    let held = objects();
    let mut found = Vec::new();
    let mut one = |place: &str, kind, written: Vec<(u32, String)>, freed: Vec<u32>| {
        found.push(Change {
            place: place.to_owned(),
            kind,
            update: Update {
                written: written.into_iter().collect(),
                freed,
                information: String::new(),
            },
        });
    };
    for (number, body) in (1_u32..).zip(&held) {
        let place = format!("object {number}");
        one(&place, "freed", Vec::new(), vec![number]);
        for (kind, other) in kinds() {
            one(&place, kind, vec![(number, other.to_owned())], Vec::new());
        }
        if let Some(rest) = body.strip_prefix("<< ") {
            let more = format!("<< /Unheard (of) {rest}");
            one(&place, "more", vec![(number, more)], Vec::new());
        }
    }
    for (kind, body) in kinds() {
        one("nowhere", kind, vec![(50, body.to_owned())], Vec::new());
        for (place, holder, from, to) in PLACES {
            let held = as_signed(&held, holder);
            assert!(held.contains(from), "{place}");
            let named = held.replace(from, &to.replace("{}", "50 0 R"));
            let written = vec![(holder, named), (50, body.to_owned())];
            one(place, kind, written, Vec::new());
            // A stream is an object of its own (§7.3.8).
            if !body.contains("stream") {
                let named = held.replace(from, &to.replace("{}", body));
                one(place, kind, vec![(holder, named)], Vec::new());
            }
        }
    }
    for (kind, body) in kinds() {
        found.push(Change {
            place: "the trailer's information".to_owned(),
            kind,
            update: Update {
                written: BTreeMap::from([(50, body.to_owned())]),
                information: "50 0 R".to_owned(),
                ..Update::default()
            },
        });
        if !body.contains("stream") {
            found.push(Change {
                place: "the trailer itself".to_owned(),
                kind,
                update: Update {
                    information: body.to_owned(),
                    ..Update::default()
                },
            });
        }
    }
    found
}

/// **The list written by hand**: the first level, counted from 0, that may permit `kind` at `place`
/// beside `honest`, and `None` for a change no level may.
#[expect(
    clippy::match_same_arms,
    reason = "each arm is a clause and says which; two that come to one level have two reasons"
)]
fn may_be_permitted(place: &str, kind: &str, honest: &str) -> Option<usize> {
    match (place, kind) {
        // §7.7.1: what the catalog leads to by no way is in the file and not in the document. A page
        // is the exception, since a reader that finds no page in the tree looks for one (ADR 9957).
        ("nowhere", "a page") => None,
        ("nowhere", _) => Some(0),
        // §7.3.7: an entry whose value is null is an entry that is not there. In an array it is a
        // member, and a dictionary of null is an entry more, which only a store's update may write.
        (
            "the page's fonts"
            | "the catalog's opening"
            | "the catalog's names"
            | "the catalog's permissions"
            | "the form's resources"
            | "the form's XFA"
            | "the field's value"
            | "the field's action"
            | "the note's action"
            | "the note's popup"
            | "the second signature's value"
            | "the second signature's lock",
            "nothing",
        ) => Some(0),
        // A trailer that states no information dictionary waits for Q2855.
        ("the trailer itself", "nothing") => Some(0),
        ("the catalog's extensions", "nothing") if honest == "a store" => Some(0),
        // §12.8.2.2.2 sets an update of the store apart at every level. What the store holds decides
        // how signatures are checked and nothing else, and one that is emptied waits for Q2855.
        ("object 11" | "object 12", "freed" | "nothing") => None,
        (
            "object 11"
            | "object 12"
            | "the catalog's store"
            | "the store's certificates"
            | "the store's lists"
            | "the store's signatures",
            _,
        ) => Some(0),
        // The same clause, of a document timestamp; and Table 257's level 2, "signing".
        ("the second signature's value", "a timestamp") => Some(0),
        ("the second signature's value", "a signature") => Some(1),
        // Level 2, "filling in forms": the appearance is what a program draws of the value, by a new
        // stream or in the signed one's place where the value came with it. What it shows is not
        // compared with the value, and the report says so (ADR 10385).
        ("the field's appearance", _) => Some(1),
        ("object 16", _) if honest == "a fill" => Some(1),
        // Level 3, "annotation creation, deletion, and modification": the note as another note, gone,
        // or saying more; a note added to the page; and an annotation's own action and its popup.
        ("object 7", "freed" | "a note" | "more")
        | ("the page's annotations", "a note")
        | ("the field's action" | "the note's action" | "the note's popup", _) => Some(2),
        // The widget moved and filled in at once.
        ("object 6", "a filled field") => Some(2),
        _ => None,
    }
}

/// The table held against the list. A change on the list is permitted from its level on and from
/// that of what is written beside it, never sooner; every other one is refused at every level.
#[test]
fn every_change_is_permitted_or_reported() {
    let held = objects();
    let held: Vec<&str> = held.iter().map(String::as_str).collect();
    let signed = signed_objects(&held, "/Info 15 0 R");
    let document = Document::open(signed.clone()).expect("a valid file");
    let certification = signatures(&document)
        .into_iter()
        .next()
        .expect("the certification signature");
    // The control: what an honest program writes is permitted, from the level Table 257 states.
    let honest: Vec<(&str, Update, usize)> = beside()
        .into_iter()
        .zip([0, 1, 0, 1, 1, 1])
        .map(|((case, update), level)| (case, update, level))
        .collect();
    for (case, update, level) in &honest {
        if *case != "alone" {
            let from = permitted_from(&signed, &certification, update);
            assert_eq!(from, Some(*level), "{case}");
        }
    }
    let mut asked = 0_usize;
    let mut permitted = BTreeMap::new();
    let mut wrong = Vec::new();
    for Change {
        place,
        kind,
        update,
    } in changes()
    {
        for (case, honest, level) in &honest {
            let writes_the_same = update
                .written
                .keys()
                .chain(&update.freed)
                .any(|number| honest.written.contains_key(number));
            if writes_the_same {
                continue;
            }
            let mut both = update.clone();
            both.written.extend(honest.written.clone());
            asked = asked.saturating_add(1);
            let Some(from) = permitted_from(&signed, &certification, &both) else {
                continue;
            };
            let may = may_be_permitted(&place, kind, case);
            if may.is_none_or(|may| from < may.max(*level)) {
                wrong.push(format!("{place}: {kind}, {case}: {from}, not {may:?}"));
            }
            *permitted.entry(from).or_insert(0_usize) += 1;
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    // The table has every place, and its list is met at each level.
    assert!(asked > 6000, "{asked}");
    assert_eq!(permitted.len(), LEVELS.len(), "{permitted:?}");
}
