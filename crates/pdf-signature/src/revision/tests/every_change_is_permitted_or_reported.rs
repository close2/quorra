//! ISO 32000-2 Table 257 states what a certified document may have done to it, and "[o]ther changes
//! shall invalidate the signature". The rule of ADR 10378 is that a change nobody placed is
//! reported, so the cases here are made by a table and not chosen: each object of a small certified
//! document with a form, a template, a signature and a store, rewritten as each kind of object,
//! freed, emptied and changed by one entry; and an object of each kind added under each entry that
//! may name one, by a reference and written in place. Each is written alone and beside each thing
//! an honest program writes. The first level that permits each is held against a list written by hand
//! from the clauses, in both directions: a change the list does not have is reported, and one it has is
//! permitted, or stands in a second list of refusals that are too strict, each with its reason.

use std::collections::{BTreeMap, BTreeSet};

use super::what_a_change_was::{LEVELS, SECOND_VALUE, TIMESTAMP};
use super::what_reads_otherwise::{packed, under_a_table_stream};
use super::*;

/// The template page, and a page instantiated from it.
const FROM_THE_TEMPLATE: &str = "/MediaBox [0 0 10 10] /Contents 9 0 R";

/// The objects of the signed document, from 1 on.
fn objects() -> Vec<String> {
    let widget = |field: &str| {
        format!("<< /Type /Annot /Subtype /Widget /F 132 /P 3 0 R /Rect [0 0 0 0] {field} >>")
    };
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Contents 9 0 R \
                /Resources << /Font << /F 10 0 R >> >> /Annots [5 0 R 6 0 R 7 0 R 19 0 R 20 0 R 21 0 R 24 0 R 26 0 R 18 0 R] >>";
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
        "<< /Fields [5 0 R 6 0 R 19 0 R 20 0 R 26 0 R 18 0 R] /SigFlags 3 >>".to_owned(),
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
        widget("/FT /Ch /T (Choice) /Ff 2097152 /Opt [(a) (b) (c)]"),
        widget("/FT /Btn /T (Go) /Ff 65536 /MK << /CA (Go) >>"),
        "<< /Type /Annot /Subtype /FileAttachment /FS 22 0 R /Rect [3 3 4 4] >>".to_owned(),
        "<< /Type /Filespec /F (b.txt) /EF << /F 23 0 R >> >>".to_owned(),
        "<< /Type /EmbeddedFile /Length 4 >>\nstream\ntext\nendstream".to_owned(),
        "<< /Type /Annot /Subtype /Link /A 25 0 R /Rect [4 4 5 5] >>".to_owned(),
        "<< /S /URI /URI (https://example.org/old) >>".to_owned(),
        widget("/FT /Tx /T (Town) /V 27 0 R"),
        "(Ada)".to_owned(),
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
        ("words", "(Paid)"),
        ("a lock", "<< /Type /SigFieldLock /Action /All >>"),
        ("a seed value", "<< /Type /SV /Ff 0 >>"),
        ("a file", "<< /Type /Filespec /F (a.txt) >>"),
        (
            "a sound",
            "<< /Type /Sound /R 8000 /Length 4 >>\nstream\nbeep\nendstream",
        ),
    ]
}

/// The entries that may name an object: which object holds it, its words, and those with `{}`
/// where the object goes.
const PLACES: [(&str, u32, &str, &str); 38] = [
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
    (
        "the second signature's seed value",
        18,
        "/T (Second)",
        "/T (Second) /SV {}",
    ),
    ("the choice's value", 19, "/T (Choice)", "/T (Choice) /V {}"),
    ("the choice's items", 19, "/T (Choice)", "/T (Choice) /I {}"),
    ("the button's icon", 20, "/MK << ", "/MK << /I {} "),
    (
        "the note's file",
        7,
        "/Contents (Note)",
        "/Contents (Note) /FS {}",
    ),
    (
        "the note's sound",
        7,
        "/Contents (Note)",
        "/Contents (Note) /Sound {}",
    ),
    (
        "the page tree's inherited resources",
        2,
        "/Count",
        "/Resources {} /Count",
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
    /// Whether the entry names it by its number, where it is an entry.
    is_named: bool,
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

/// How the updates of one entry are written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Written {
    /// Under a cross-reference table.
    Plainly,
    /// Under a cross-reference stream, what is no stream itself in an object stream (§7.5.7, §7.5.8).
    InStreams,
}

/// Appends `update` to `bytes`.
fn append(bytes: &mut Vec<u8>, update: &Update, written: Written) {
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
    if written == Written::Plainly {
        return update_under(bytes, &objects, &update.freed, 1, &trailer);
    }
    let (streams, members): (Vec<_>, Vec<_>) = objects
        .iter()
        .copied()
        .partition(|(_, body)| body.contains("stream"));
    let mut records: Vec<(u32, u8, usize, u32)> = (0_u32..)
        .zip(&members)
        .map(|(index, &(number, _))| (number, 2, 98, index))
        .collect();
    records.extend(update.freed.iter().map(|&number| (number, 0, 0, 1)));
    let carrier = packed(&members, "");
    let mut whole = streams;
    if !members.is_empty() {
        whole.push((98, &carrier));
    }
    under_a_table_stream(bytes, &whole, &records, &trailer);
}

/// The first level, counted from 0, at which `updates`, one after the other, are permitted, and
/// `None` where none does.
fn permitted_from(
    signed: &[u8],
    certification: &Signature,
    updates: &[&Update],
    written: Written,
) -> Option<usize> {
    let mut bytes = signed.to_vec();
    for update in updates {
        append(&mut bytes, update, written);
    }
    let document = Document::open(bytes).ok()?;
    let comparison = Comparison::of(certification, &document).ok()?;
    LEVELS.iter().position(|&level| {
        matches!(
            comparison.against(level),
            Judgement::WithinWhatIsPermitted { .. } | Judgement::NoChangeToRank
        )
    })
}

/// The entries of the dictionary `body` as it is written, each with its key.
fn entries(body: &str) -> Vec<String> {
    let inner = body
        .strip_prefix("<< ")
        .and_then(|rest| rest.strip_suffix(" >>"))
        .expect("a dictionary");
    let mut found: Vec<String> = Vec::new();
    let (mut depth, mut is_a_value) = (0_usize, true);
    for word in inner.split(' ') {
        let is_a_key = depth == 0 && word.starts_with('/') && is_a_value;
        if is_a_key {
            found.push(word.to_owned());
            is_a_value = false;
        } else {
            let last = found.last_mut().expect("a key comes first");
            last.push(' ');
            last.push_str(word);
            is_a_value = true;
        }
        for (open, close) in [("<<", ">>"), ("[", "]"), ("(", ")")] {
            depth = depth
                .saturating_add(word.matches(open).count())
                .saturating_sub(word.matches(close).count());
        }
    }
    found
}

/// The table.
fn changes() -> Vec<Change> {
    let held = objects();
    let mut found = Vec::new();
    let mut one = |place: &str, kind, written: Vec<(u32, String)>, freed: Vec<u32>| {
        found.push(Change {
            place: place.to_owned(),
            kind,
            is_named: written.iter().any(|(number, _)| *number == 50),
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
        if body.starts_with("<<") && !body.contains("stream") {
            let stated = entries(body);
            for entry in &stated {
                let rest: Vec<&str> = stated
                    .iter()
                    .filter(|other| *other != entry)
                    .map(String::as_str)
                    .collect();
                let less = format!("<< {} >>", rest.join(" "));
                let key = entry.split(' ').next().expect("a key");
                let place = format!("{place} without {key}");
                one(&place, "less", vec![(number, less)], Vec::new());
            }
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
            is_named: true,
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
                is_named: false,
                update: Update {
                    information: body.to_owned(),
                    ..Update::default()
                },
            });
        }
    }
    found
}

/// One entry of [`shapes`].
type Shape = (&'static str, Vec<(u32, String)>, Option<usize>);

/// What is written for more than one object at once: its name, the objects, and the first level that
/// permits it, counted from 0.
#[expect(
    clippy::too_many_lines,
    reason = "one table, read beside the clauses it is written from"
)]
fn shapes() -> Vec<Shape> {
    let held = objects();
    let as_signed = |number: u32| as_signed(&held, number).to_owned();
    let with = |number: u32, from: &str, to: &str| {
        let body = as_signed(number);
        assert!(body.contains(from), "{number}: {from}");
        (number, body.replace(from, to))
    };
    let added = |number: u32, body: &str| (number, body.to_owned());
    let page = |more: &str| with(3, "18 0 R]", &format!("18 0 R {more}]"));
    let form = |more: &str| with(8, "18 0 R]", &format!("18 0 R {more}]"));
    let applied = "<< /Type /Annot /Subtype /Widget /FT /Sig /T (Third) /V 51 0 R /F 132 /P 3 0 R \
                   /Rect [0 0 5 5] /AP << /N 52 0 R >>";
    let seal = as_signed(16);
    let signs = |more: &str, others: Vec<(u32, String)>| {
        let mut all = vec![
            page("50 0 R"),
            form("50 0 R"),
            added(50, &format!("{applied} {more} >>")),
            added(51, SECOND_VALUE),
            added(52, &seal),
        ];
        all.extend(others);
        all
    };
    let kids = |second: &str| {
        let widget = "<< /Type /Annot /Subtype /Widget /Parent 50 0 R /P 3 0 R /F 132 \
                      /Rect [0 0 5 5] /AP << /N 52 0 R >> >>";
        vec![
            page("53 0 R 54 0 R"),
            form("50 0 R"),
            added(
                50,
                "<< /FT /Sig /T (Third) /V 51 0 R /Kids [53 0 R 54 0 R] >>",
            ),
            added(51, SECOND_VALUE),
            added(52, &seal),
            added(53, widget),
            added(54, second),
        ]
    };
    let note = |more: &str, others: Vec<(u32, String)>| {
        let mut all = vec![
            page("50 0 R"),
            added(50, &format!("<< /Type /Annot /Rect [0 0 5 5] {more} >>")),
        ];
        all.extend(others);
        all
    };
    let lock = "<< /Type /SigFieldLock /Action /All >>";
    let uri = "<< /S /URI /URI (https://example.org) >>";
    let signed = with(18, "/T (Second)", "/T (Second) /V 51 0 R");
    vec![
        // "signing" (Table 257, level 2), with what Table 235 has a signature field name.
        ("a signature in a new field", signs("", vec![]), Some(1)),
        (
            "with a lock",
            signs("/Lock 53 0 R", vec![added(53, lock)]),
            Some(1),
        ),
        (
            "with a lock written there",
            signs(&format!("/Lock {lock}"), vec![]),
            Some(1),
        ),
        (
            "with a seed value",
            signs("/SV 53 0 R", vec![added(53, "<< /Type /SV /Ff 0 >>")]),
            Some(1),
        ),
        (
            "with an action as its lock",
            signs("/Lock 53 0 R", vec![added(53, uri)]),
            None,
        ),
        (
            "with an action",
            signs("/A 53 0 R", vec![added(53, uri)]),
            None,
        ),
        // "signature fields shall never refer to more than one annotation" (§12.7.5.5).
        (
            "with a widget that shows nowhere",
            kids("<< /Type /Annot /Subtype /Widget /Parent 50 0 R /P 3 0 R /Rect [0 0 0 0] >>"),
            Some(1),
        ),
        (
            "with a second seal",
            kids("<< /Type /Annot /Subtype /Widget /Parent 50 0 R /Rect [0 0 5 5] >>"),
            None,
        ),
        (
            "with a second seal on paper",
            kids("<< /Subtype /Widget /Parent 50 0 R /F 36 /Rect [0 0 5 5] /AP << /N 52 0 R >> >>"),
            None,
        ),
        (
            "with a second seal of no subtype",
            kids("<< /Parent 50 0 R /F 4 /Rect [0 0 5 5] /AP << /N 52 0 R >> >>"),
            None,
        ),
        (
            "with a second seal of no rectangle",
            kids("<< /Subtype /Widget /Parent 50 0 R /F 4 /AP << /N 52 0 R >> >>"),
            None,
        ),
        // The form's flags (Table 225) follow a signature and lose nothing.
        (
            "flags alone",
            vec![with(8, "/SigFlags 3", "/SigFlags 0")],
            None,
        ),
        (
            "flags lost beside a signature",
            vec![
                with(8, "/SigFlags 3", "/SigFlags 1"),
                signed.clone(),
                added(51, SECOND_VALUE),
            ],
            None,
        ),
        // "filling in forms": two items of a list, whose `/I` Table 234 asks for then.
        (
            "two items chosen",
            vec![with(19, "/T (Choice)", "/T (Choice) /V [(a) (c)] /I [0 2]")],
            Some(1),
        ),
        (
            "other items named than chosen",
            vec![with(19, "/T (Choice)", "/T (Choice) /V [(a) (c)] /I [0 1]")],
            None,
        ),
        // "annotation creation, deletion, and modification" (level 3), with what each names.
        (
            "a button's icon and its appearance",
            vec![
                with(20, "/MK <<", "/AP << /N 50 0 R >> /MK << /I 51 0 R"),
                added(
                    50,
                    "<< /Type /XObject /Subtype /Form /BBox [0 0 9 9] /Resources << /XObject \
                     << /I 51 0 R >> >> /Length 5 >>\nstream\n/I Do\nendstream",
                ),
                added(51, &seal),
            ],
            Some(2),
        ),
        (
            "a note",
            note("/Subtype /Text /Contents (Paid)", vec![]),
            Some(2),
        ),
        (
            "a file attached",
            note(
                "/Subtype /FileAttachment /FS 51 0 R",
                vec![
                    added(51, "<< /Type /Filespec /F (a.txt) /EF << /F 52 0 R >> >>"),
                    added(
                        52,
                        "<< /Type /EmbeddedFile /Length 4 >>\nstream\ntext\nendstream",
                    ),
                ],
            ),
            Some(2),
        ),
        (
            "a sound",
            note(
                "/Subtype /Sound /Sound 51 0 R",
                vec![added(
                    51,
                    "<< /Type /Sound /R 8000 /Length 4 >>\nstream\nbeep\nendstream",
                )],
            ),
            Some(2),
        ),
        (
            "a link with its action",
            note("/Subtype /Link /A 51 0 R", vec![added(51, uri)]),
            Some(2),
        ),
        (
            "a link whose action opens the document too",
            note(
                "/Subtype /Link /A 51 0 R",
                vec![
                    added(51, uri),
                    with(1, "/Pages", "/OpenAction 51 0 R /Pages"),
                ],
            ),
            None,
        ),
        (
            "a file of a note that is a layer",
            note("/Subtype /Text /OC 51 0 R", vec![added(51, lock)]),
            None,
        ),
        // A page takes its resources from the node above it (Table 31, §7.7.3.4).
        (
            "a font of the page tree's",
            vec![
                with(2, "/Count", "/Resources << /Font << /F 50 0 R >> >> /Count"),
                added(50, "<< /Type /Font /Subtype /Type1 /BaseFont /Symbol >>"),
            ],
            None,
        ),
    ]
}

/// **The list written by hand**: the first level, counted from 0, that permits `kind` at `place`
/// beside `honest`, and `None` for a change no level permits. `is_named` says whether the entry gives
/// its number or holds it.
#[expect(
    clippy::match_same_arms,
    reason = "each arm is a clause and says which; two that come to one level have two reasons"
)]
fn may_be_permitted(place: &str, kind: &str, is_named: bool, honest: &str) -> Option<usize> {
    match (place, kind) {
        // §7.7.1: what the catalog leads to by no way is in the file and not in the document. A page
        // is the exception, since a reader that finds no page in the tree looks for one (ADR 9957).
        ("nowhere", "a page") => None,
        ("nowhere", _) => Some(0),
        // The widget's characteristics written again, though the icon they name is null.
        ("the button's icon", "nothing") if is_named => Some(2),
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
            | "the note's file"
            | "the note's sound"
            | "the choice's value"
            | "the choice's items"
            | "the button's icon"
            | "the page tree's inherited resources"
            | "the second signature's value"
            | "the second signature's lock"
            | "the second signature's seed value",
            "nothing",
        ) => Some(0),
        // A trailer that states no information dictionary waits for Q2855.
        ("the trailer itself", "nothing") => Some(0),
        ("the catalog's extensions", "nothing") if honest == "a store" => Some(0),
        // A store taken away waits for Q2855 too, as one that is emptied does.
        ("the catalog's store", "nothing") => None,
        // §12.8.2.2.2 sets an update of the store apart at every level. What the store holds decides
        // how signatures are checked and nothing else, and one that is emptied waits for Q2855.
        ("object 11" | "object 12", "freed" | "nothing") => None,
        (
            "object 11"
            | "object 12"
            | "object 11 without /Type"
            | "object 11 without /Certs"
            | "the catalog's store"
            | "the store's certificates"
            | "the store's lists"
            | "the store's signatures",
            _,
        ) => Some(0),
        // The same clause, of a document timestamp; and Table 257's level 2, "signing".
        ("the second signature's value", "a timestamp") => Some(0),
        ("the second signature's value", "a signature") => Some(1),
        // Level 2, "filling in forms". A value is a name, a string, a stream of text or an array of
        // strings (§12.7.5.2 to §12.7.5.4), and a dictionary is a signature field's alone.
        ("the field's value" | "the choice's value", "words" | "content") => Some(1),
        // The same value where it is an object of its own, or gone.
        ("object 27", "words" | "content" | "nothing" | "freed") | ("object 26 without /V", _) => {
            Some(1)
        }
        // The appearance is what a program draws of the value: a form XObject, or a dictionary of them
        // by state (§12.5.5). What it shows is not compared with the value, and the report says so
        // (ADR 10385).
        ("the field's appearance", "nothing" | "empty" | "content" | "a form drawn")
        | ("object 6 without /AP", _) => Some(1),
        // Beside the level, what is written in the entry is the widget's own.
        ("the field's appearance", _) if !is_named => Some(2),
        ("object 16", "nothing" | "empty" | "content" | "a form drawn" | "freed" | "more")
            if honest == "a fill" =>
        {
            Some(1)
        }
        // Table 31's `/Annots` holds "indirect references to all annotations associated with the page".
        ("the page's annotations", "a note") if is_named => Some(2),
        _ => may_come_with_an_annotation(place, kind, is_named),
    }
}

/// The part of [`may_be_permitted`] that is level 3: an annotation, what it names, and where a widget
/// stands.
#[expect(
    clippy::match_same_arms,
    reason = "each arm is a clause and says which; two that come to one level have two reasons"
)]
fn may_come_with_an_annotation(place: &str, kind: &str, is_named: bool) -> Option<usize> {
    match (place, kind) {
        // Level 3, "annotation creation, deletion, and modification": the note as another note, gone,
        // or saying more or less; and a note added to the page.
        ("object 7" | "object 21" | "object 24", "freed" | "a note" | "more")
        // What the annotation names goes with it, or says something else of its own kind (ADR 10470);
        // and one that is null is an entry that is not there.
        | ("object 22" | "object 23" | "object 25", "freed" | "nothing")
        | ("object 22", "a file" | "words")
        | ("object 23", "content")
        | ("object 25", "an action" | "more")
        | (
            "object 7 without /Type"
            | "object 7 without /Subtype"
            | "object 7 without /Contents"
            | "object 7 without /Rect"
            | "object 21 without /Type"
            | "object 21 without /Subtype"
            | "object 21 without /FS"
            | "object 21 without /Rect"
            | "object 22 without /Type"
            | "object 22 without /EF"
            | "object 24 without /Type"
            | "object 24 without /Subtype"
            | "object 24 without /A"
            | "object 24 without /Rect"
            | "object 25 without /URI",
            _,
        ) => Some(2),
        // The array names the note itself, which is no action, file or sound.
        ("the note's action" | "the note's file" | "the note's sound", "an array") => None,
        // What it names is what its entry holds (Tables 176, 183, 187, 188 and 192), and what is
        // written in it is its own.
        ("the field's action" | "the note's action", "an action")
        | ("the note's popup", "a note")
        | ("the note's file", "a file" | "words")
        | ("the note's sound", "a sound")
        | ("the button's icon", "a form drawn" | "content") => Some(2),
        (
            "the field's action" | "the note's action" | "the note's popup" | "the note's file"
            | "the note's sound" | "the button's icon",
            _,
        ) if !is_named => Some(2),
        // Where a widget is, whose page it says it is on, and how it is shown (Table 166).
        (
            "object 5 without /Rect"
            | "object 6 without /Rect"
            | "object 18 without /Rect"
            | "object 19 without /Rect"
            | "object 20 without /Rect"
            | "object 5 without /F"
            | "object 5 without /P"
            | "object 6 without /F"
            | "object 6 without /P"
            | "object 18 without /F"
            | "object 18 without /P"
            | "object 19 without /F"
            | "object 19 without /P"
            | "object 20 without /F"
            | "object 20 without /P"
            | "object 26 without /Rect"
            | "object 26 without /F"
            | "object 26 without /P"
            | "object 20 without /MK",
            _,
        ) => Some(2),
        // The widget moved and filled in at once.
        ("object 6", "a filled field") => Some(2),
        _ => None,
    }
}

/// Whether `kind` at `place` is an update of the store or a document timestamp, and `None` where it is
/// no change to the document at all.
///
/// Table 257 sets apart, at every level, updates "which include only the data necessary to add DSS's"
/// or document timestamps. One that writes something else as well is not one, and is ranked by no
/// level, whichever permits the rest.
fn is_set_apart(place: &str, kind: &str, is_named: bool) -> Option<bool> {
    match may_be_permitted(place, kind, is_named, "alone") {
        Some(0) if place == "nowhere" => None,
        None | Some(0) if kind == "nothing" && !place.starts_with("the store's") => None,
        may => Some(may == Some(0)),
    }
}

/// Why a change that [`may_be_permitted`] names is refused all the same: a comparison more careful than
/// the clause asks, each with its reason.
fn is_refused_with_care(place: &str, kind: &str, is_named: bool) -> Option<&'static str> {
    match (place, kind) {
        (
            "nowhere"
            | "the button's icon"
            | "the field's appearance"
            | "the trailer's information",
            _,
        ) => None,
        // §7.3.10 has a reference to a null object be null, so nothing was said. The object is new and
        // named all the same, and no program that saves a permitted change writes one.
        (_, "nothing") if is_named => Some("a new entry names a new null object"),
        _ => None,
    }
}

/// The [`shapes`] that `from` says are permitted from another level than theirs.
fn wrong_shapes(from: &impl Fn(&[&Update], Written) -> Option<usize>) -> Vec<String> {
    let mut wrong = Vec::new();
    for (name, objects, level) in shapes() {
        let update = Update {
            written: objects.into_iter().collect(),
            ..Update::default()
        };
        for written in [Written::Plainly, Written::InStreams] {
            let found = from(&[&update], written);
            if found != level {
                wrong.push(format!("{name}, {written:?}: {found:?}, not {level:?}"));
            }
        }
    }
    wrong
}

/// The table held against the list. Every change is permitted from the level the list gives it and
/// from that of what is written beside it, no sooner and no later; a change it does not have is refused
/// at every level. The same holds where the honest change came in an update of its own before it, and
/// where both are written in streams.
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
    let from =
        |updates: &[&Update], written| permitted_from(&signed, &certification, updates, written);
    // The control: what an honest program writes is permitted, from the level Table 257 states.
    let honest: Vec<(&str, Update, usize)> = beside()
        .into_iter()
        .zip([0, 1, 0, 1, 1, 1])
        .map(|((case, update), level)| (case, update, level))
        .collect();
    for (case, update, level) in &honest {
        if *case != "alone" {
            for written in [Written::Plainly, Written::InStreams] {
                assert_eq!(from(&[update], written), Some(*level), "{case} {written:?}");
            }
        }
    }
    let mut wrong = wrong_shapes(&from);
    let mut asked = 0_usize;
    let mut permitted = BTreeMap::new();
    let mut held_with_care = BTreeSet::new();
    for Change {
        place,
        kind,
        is_named,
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
            let mut ways = vec![("together", from(&[&both], Written::Plainly))];
            match *case {
                "alone" => ways.push(("in streams", from(&[&both], Written::InStreams))),
                "a fill" | "a store" => {
                    ways.push(("after it", from(&[honest, &update], Written::Plainly)));
                }
                _ => {}
            }
            let care = is_refused_with_care(&place, kind, is_named);
            for (way, found) in ways {
                // What an earlier update's store declared for itself, it did not declare for this one.
                let beside = match (*case, way) {
                    ("a store", "after it") => "alone",
                    _ => *case,
                };
                let may =
                    may_be_permitted(&place, kind, is_named, beside).map(|may| may.max(*level));
                asked = asked.saturating_add(1);
                // An object freed is in no update's list of what it wrote, and is ranked for itself.
                let is_mixed = way != "after it"
                    && *case != "alone"
                    && kind != "freed"
                    && is_set_apart(&place, kind, is_named)
                        .is_some_and(|apart| apart != (*case == "a store"));
                let expected = if care.is_some() || is_mixed {
                    None
                } else {
                    may
                };
                if found != expected {
                    wrong.push(format!(
                        "{place}: {kind} (named: {is_named}), {case} {way}: {found:?}, not {expected:?}"
                    ));
                }
                *permitted.entry(found).or_insert(0_usize) += 1;
            }
            if may_be_permitted(&place, kind, is_named, case).is_some()
                && let Some(why) = care
            {
                held_with_care.insert(why);
            }
        }
    }
    // On one line, since there may be a thousand.
    assert!(wrong.is_empty(), "{}: {}", wrong.len(), wrong.join("; "));
    // The table has every place, and its list is met at each level.
    assert!(asked > 14_000, "{asked}");
    assert_eq!(permitted.len(), LEVELS.len() + 1, "{permitted:?}");
    // A reason that no change meets any more is taken off the second list.
    assert_eq!(held_with_care.len(), 1, "{held_with_care:?}");
}
