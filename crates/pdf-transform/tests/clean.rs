//! A clean copy holds nothing of what the document said before (ADR 11329): ISO 32000-2 §7.5.6
//! keeps every earlier state in the file, and each test here makes a document with a past, has the
//! copy made, and looks for the past in every byte, every string and every decoded stream of it.

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "tests use complete self-contained fixtures and fail loudly on an invalid writer result"
)]

use std::collections::BTreeMap;
use std::fmt::Write as _;

use pdf_model::Pages;
use pdf_model::view::ViewState;
use pdf_syntax::write::{CopyEncryption, incremental_update, standing_copy};
use pdf_syntax::{
    Dictionary, Document, Limits, Object, ObjectId, Protection, Secret, SystemEntropy,
};
use pdf_transform::clean::{CleanPlan, Cleaned, Without};
use pdf_transform::{Budget, MemorySinks, Origin, Plan, Policy, Report, Source, apply};

/// What a document said before it was changed.
const OLD: &str = "Ada Lovelace";
/// What it says now.
const NEW: &str = "Grace Hopper";

/// Every tick.
const EVERYTHING: Without = Without {
    notes: true,
    notes_and_fields: true,
    who_and_when: true,
    hidden_layers: true,
    picture_dots: true,
};

/// `objects`, numbered from one, in a §7.5.4 cross-referenced file.
fn file(objects: &[String], trailer: &str) -> Vec<u8> {
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = writeln!(out, "{} 0 obj\n{object}\nendobj", index.saturating_add(1));
    }
    let at = out.len();
    let size = objects.len().saturating_add(1);
    let _ = writeln!(out, "xref\n0 {size}\n0000000000 65535 f ");
    for offset in offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R {trailer} >>\nstartxref\n{at}\n%%EOF\n"
    );
    out.into_bytes()
}

fn stream(dict: &str, data: &str) -> String {
    format!(
        "<< {dict} /Length {} >>\nstream\n{data}\nendstream",
        data.len()
    )
}

/// A letter of one page that says `name`: catalog, tree, page, content, font, information.
fn letter(name: &str, page: &str, more: &[String]) -> Vec<u8> {
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Contents 4 0 R /Resources << \
             /Font << /F 5 0 R >> >> {page} >>"
        ),
        stream("", &format!("BT /F 12 Tf 20 100 Td (Dear {name}) Tj ET")),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        format!("<< /Title (A letter) /Author ({name}) /CreationDate (D:20200102) >>"),
    ];
    objects.extend_from_slice(more);
    file(&objects, "/Info 6 0 R")
}

const fn id(number: u32) -> ObjectId {
    ObjectId::new(number, 0)
}

/// `bytes` with the objects of `file` numbered `changed` in place of its own, as one update.
fn updated(bytes: Vec<u8>, other: Vec<u8>, changed: &[u32]) -> Vec<u8> {
    let document = Document::open(bytes).expect("the first state opens");
    let other = Document::open(other).expect("the second state opens");
    let replacements: BTreeMap<ObjectId, Object> = changed
        .iter()
        .map(|number| (id(*number), other.get(id(*number))))
        .collect();
    incremental_update(&document, &replacements).expect("the update is written")
}

/// The clean copy of `source`, and what the run said.
fn cleaned(source: Source, without: Without) -> (Vec<u8>, Cleaned, Report) {
    let sinks = MemorySinks::new();
    let plan = Plan::Clean(CleanPlan {
        source: 0,
        names: "out.pdf".parse().expect("a name"),
        without,
    });
    let report = apply(
        &plan,
        &[source],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )
    .expect("the copy is made");
    let bytes = sinks.into_outputs().pop().expect("one file is written").1;
    let account = match report.outputs.as_slice() {
        [one] => match &one.origin {
            Origin::Cleaned { account, .. } => (**account).clone(),
            other => panic!("not a clean copy: {other:?}"),
        },
        other => panic!("one output, not {other:?}"),
    };
    (bytes, account, report)
}

/// Every string and every stream of `document`, decoded where it can be and as it stands besides.
fn everything_said(document: &Document) -> Vec<Vec<u8>> {
    fn strings(value: &Object, found: &mut Vec<Vec<u8>>) {
        match value {
            Object::String(bytes) => {
                found.push(bytes.to_vec());
                found.push(pdf_syntax::text_string::text_string(bytes).into_bytes());
            }
            Object::Array(items) => items.iter().for_each(|item| strings(item, found)),
            Object::Dictionary(dict) => dict.iter().for_each(|(_, item)| strings(item, found)),
            Object::Stream(stream) => stream
                .dict
                .iter()
                .for_each(|(_, item)| strings(item, found)),
            _ => {}
        }
    }
    let mut found = vec![document.bytes().whole().expect("in memory").to_vec()];
    strings(&Object::Dictionary(document.trailer().clone()), &mut found);
    for number in document.xref().object_numbers() {
        let object = document.get(id(number));
        strings(&object, &mut found);
        if let Object::Stream(stream) = &object {
            found.push(stream.data.to_vec());
            if let Some(decoded) = document.decoded_stream_data(stream) {
                found.push(decoded.to_vec());
            }
        }
    }
    found
}

/// Whether `document` says `words` anywhere at all.
fn says(document: &Document, words: &str) -> bool {
    everything_said(document).iter().any(|said| {
        said.windows(words.len())
            .any(|window| window == words.as_bytes())
    })
}

fn opened(bytes: Vec<u8>) -> Document {
    Document::open(bytes).expect("the copy opens")
}

/// A name changed in a letter, in its painting and in its information, is not in the copy, and the
/// name that stands there now is. The instrument is read first: the changed file does say the old
/// name, which is the fault the copy is for.
#[test]
fn a_changed_name_is_not_in_the_copy() {
    let changed = updated(letter(OLD, "", &[]), letter(NEW, "", &[]), &[4, 6]);
    assert!(says(&opened(changed.clone()), OLD), "the update keeps it");
    let before = changed.len();
    let (bytes, account, _) = cleaned(Source::new(changed), Without::default());
    let copy = opened(bytes.clone());
    assert!(!says(&copy, OLD), "the copy still says it");
    assert!(says(&copy, NEW), "and says what the letter says now");
    assert_eq!(account.left, []);
    assert_eq!(account.before, u64::try_from(before).expect("small"));
    assert_eq!(account.after, u64::try_from(bytes.len()).expect("small"));
    let ends = bytes.windows(5).filter(|window| window == b"%%EOF").count();
    assert_eq!(ends, 1, "one end");
    assert_eq!(Pages::new(&copy).len(), 1);
}

/// What no reader shows goes whether a tick is set or not: §14.5's private data and §12.3.4's
/// picture of the page as it once was. A page's font that a producer called `PieceInfo` is no such
/// thing and stays.
#[test]
fn what_no_reader_shows_goes_unasked() {
    let page = "/PieceInfo << /Program << /Private (Ada Lovelace) >> >> /LastModified (D:2020) \
                /Thumb 7 0 R";
    let thumb = stream(
        "/Width 1 /Height 1 /ColorSpace /DeviceGray /BitsPerComponent 8",
        "T",
    );
    let bytes = letter(NEW, page, &[thumb]);
    let bytes = String::from_utf8(bytes)
        .expect("text")
        .replace("/F 5 0 R", "/F 5 0 R /PieceInfo 5 0 R")
        .into_bytes();
    let (bytes, account, _) = cleaned(Source::new(bytes), Without::default());
    let copy = opened(bytes);
    assert!(!says(&copy, OLD));
    let page = &Pages::new(&copy).get(0).expect("a page").dict;
    assert!(page.get("Thumb").is_none() && page.get("PieceInfo").is_none());
    let resources = copy.get_key(page, "Resources");
    let fonts = copy.get_key(resources.as_dict().expect("resources"), "Font");
    assert!(fonts.as_dict().expect("fonts").get("PieceInfo").is_some());
    assert_eq!(account.left, []);
}

/// The page's note says `text` and is by `name`; one answer to it, and one note written directly in
/// the list. The structure tree names the note.
fn with_notes(text: &str, name: &str) -> Vec<u8> {
    let note = |body: &str, more: &str| {
        format!(
            "<< /Type /Annot /Subtype /Text /Rect [10 10 30 30] /Contents ({body}) /T ({name}) \
             /M (D:20210304) /P 3 0 R {more} >>"
        )
    };
    let page = format!(
        "/StructParents 0 /Annots [7 0 R 8 0 R 9 0 R {} 13 0 R]",
        note("written in the list", "")
    );
    letter(
        NEW,
        &page,
        &[
            note(text, "/Popup 9 0 R /StructParent 1"),
            note("an answer", "/IRT 7 0 R"),
            "<< /Type /Annot /Subtype /Popup /Rect [40 10 90 60] /Parent 7 0 R >>".to_owned(),
            "<< /Type /StructTreeRoot /K 11 0 R /ParentTree 12 0 R >>".to_owned(),
            "<< /Type /StructElem /S /Annot /P 10 0 R /Pg 3 0 R /K << /Type /OBJR /Obj 7 0 R >> >>"
                .to_owned(),
            "<< /Nums [0 [null] 1 11 0 R] >>".to_owned(),
            "<< /Type /Annot /Subtype /Link /Rect [0 0 9 9] /M (D:20210304) /A << /S /URI /URI \
             (https://example.org/) >> >>"
                .to_owned(),
        ],
    )
    .into_iter()
    .collect::<Vec<u8>>()
    .replace_catalog()
}

/// The catalog of [`with_notes`] names its structure tree.
trait ReplaceCatalog {
    fn replace_catalog(self) -> Self;
}

impl ReplaceCatalog for Vec<u8> {
    fn replace_catalog(self) -> Self {
        let document = Document::open(self).expect("it opens");
        let mut catalog = document.get(id(1)).as_dict().expect("the catalog").clone();
        catalog.insert(
            pdf_syntax::Name::new(&b"StructTreeRoot"[..]),
            Object::Reference(id(10)),
        );
        incremental_update(
            &document,
            &BTreeMap::from([(id(1), Object::Dictionary(catalog))]),
        )
        .expect("written")
    }
}

/// A note a person deleted and saved over is still in the file and not in the copy.
#[test]
fn a_deleted_note_is_not_in_the_copy() {
    let document = opened(with_notes(OLD, NEW));
    let mut view = ViewState::of(&document);
    view.remove_annotation(&document, id(7))
        .expect("the note can be deleted");
    let saved = view.save(&document).expect("saved").bytes;
    assert!(says(&opened(saved.clone()), OLD), "the update keeps it");
    let (bytes, account, _) = cleaned(Source::new(saved), Without::default());
    let copy = opened(bytes);
    assert!(!says(&copy, OLD));
    assert!(says(&copy, "written in the list"), "the others stay");
    assert_eq!(account.left, []);
}

/// *Without notes* takes them all, the one written directly in the list and the one the structure
/// tree names too, and leaves the link.
#[test]
fn without_notes_leaves_the_link() {
    let without = Without {
        notes: true,
        ..Without::default()
    };
    let (bytes, account, _) = cleaned(Source::new(with_notes(OLD, NEW)), without);
    let copy = opened(bytes);
    for gone in [OLD, "an answer", "written in the list"] {
        assert!(!says(&copy, gone), "{gone}");
    }
    assert!(says(&copy, "https://example.org/"));
    assert_eq!((account.notes, account.left), (3, Vec::new()));
}

/// *Without who and when* on a document that keeps its notes: their words stay and their names and
/// days go, the author and the dates of the document go and its title stays, and so does a name that
/// is no annotation's.
#[test]
fn without_who_and_when_keeps_the_words() {
    let bytes = String::from_utf8(with_notes("the words", OLD))
        .expect("text")
        .replace(
            "/A << /S /URI /URI (https://example.org/) >>",
            "/AA << /T (kept) >>                          ",
        )
        .into_bytes();
    let without = Without {
        who_and_when: true,
        ..Without::default()
    };
    let (bytes, account, _) = cleaned(Source::new(bytes), without);
    let copy = opened(bytes);
    for gone in [OLD, "D:20210304", "D:20200102"] {
        assert!(!says(&copy, gone), "{gone}");
    }
    for kept in ["the words", "A letter", "kept"] {
        assert!(says(&copy, kept), "{kept}");
    }
    assert_eq!(account.left, []);
}

/// A password stays, both of it: the copy opens by the one and by the other, asks for one, and does
/// not say the old name.
#[test]
fn the_password_stays_on_the_copy() {
    let plain = opened(updated(letter(OLD, "", &[]), letter(NEW, "", &[]), &[4, 6]));
    let protection = Protection {
        user_password: "reader",
        owner_password: "owner",
        access: pdf_syntax::Access::ALL,
        encrypt_metadata: true,
    };
    let locked = standing_copy(
        &plain,
        &Dictionary::new(),
        pdf_syntax::serialize::Options::new(pdf_syntax::serialize::Form::of(&plain)),
        CopyEncryption::Revision6(protection),
        &mut SystemEntropy,
    )
    .expect("locked")
    .bytes;
    let with = |bytes: &[u8], password: &str| {
        Document::open_with_password(bytes.to_vec(), Limits::DEFAULT, password)
    };
    // The locked file is given a past of its own.
    let first = with(&locked, "reader").expect("opens");
    let page = Pages::new(&first).get(0).expect("a page").dict;
    let content = page
        .get("Contents")
        .and_then(Object::as_reference)
        .expect("a stream");
    let old = opened(letter(OLD, "", &[])).get(id(4));
    let past = incremental_update(&first, &BTreeMap::from([(content, old)])).expect("written");
    let past = with(&past, "reader").expect("opens");
    let now = first.get(content);
    let twice = incremental_update(&past, &BTreeMap::from([(content, now)])).expect("written");
    assert!(says(&with(&twice, "reader").expect("opens"), NEW));

    let source = Source::with_password(twice, Secret::from("reader".to_owned()));
    let (bytes, account, _) = cleaned(source, EVERYTHING);
    assert_eq!(account.left, []);
    assert!(with(&bytes, "").is_err(), "it asks for a password");
    for password in ["reader", "owner"] {
        let copy = with(&bytes, password).expect("the same passwords open it");
        assert!(says(&copy, NEW) && !says(&copy, OLD));
        assert_eq!(copy.xref().section_offsets().len(), 1);
    }
}

/// A file taken out is not in the copy; one that is still attached goes along whole, is counted, and
/// loses its dates with the tick and nothing else.
#[test]
fn an_attached_file_goes_along_and_a_detached_one_does_not() {
    let attached = |name: &str| {
        let more = [
            format!(
                "<< /Type /Filespec /F (a.txt) /UF (a.txt) /EF << /F 8 0 R >> /Desc ({name}) >>"
            ),
            stream(
                "/Type /EmbeddedFile /Params << /ModDate (D:20210304) /Size 12 >>",
                name,
            ),
        ];
        let bytes = letter(NEW, "", &more);
        let document = opened(bytes);
        let mut catalog = document.get(id(1)).as_dict().expect("the catalog").clone();
        let names = opened(file(
            &["<< /EmbeddedFiles << /Names [(a.txt) 7 0 R] >> >>".to_owned()],
            "",
        ));
        catalog.insert(pdf_syntax::Name::new(&b"Names"[..]), names.get(id(1)));
        incremental_update(
            &document,
            &BTreeMap::from([(id(1), Object::Dictionary(catalog))]),
        )
        .expect("written")
    };
    let (bytes, account, _) = cleaned(Source::new(attached(OLD)), EVERYTHING);
    let copy = opened(bytes);
    assert!(says(&copy, OLD), "an attached file is not looked into");
    assert!(!says(&copy, "D:20210304"));
    assert_eq!((account.files, account.left), (1, Vec::new()));

    let taken_out = updated(attached(OLD), letter(NEW, "", &[]), &[1]);
    assert!(says(&opened(taken_out.clone()), OLD));
    let (bytes, account, _) = cleaned(Source::new(taken_out), Without::default());
    assert!(!says(&opened(bytes), OLD));
    assert_eq!((account.files, account.left), (0, Vec::new()));
}

/// §12.8.1: no signature covers a file written anew, so the copy has none, says so, and holds
/// neither the signer's name nor the store of what proved it.
#[test]
fn a_signature_does_not_go_along_and_is_said() {
    let more = [
        "<< /Fields [8 0 R] /SigFlags 3 >>".to_owned(),
        "<< /Type /Annot /Subtype /Widget /FT /Sig /T (signature) /Rect [0 0 0 0] /P 3 0 R /V 9 0 \
         R >>"
            .to_owned(),
        format!(
            "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached /Name ({OLD}) \
             /ByteRange [0 0 0 0] /Contents <00> >>"
        ),
    ];
    let document = opened(letter(NEW, "/Annots [8 0 R]", &more));
    let mut catalog = document.get(id(1)).as_dict().expect("the catalog").clone();
    catalog.insert(
        pdf_syntax::Name::new(&b"AcroForm"[..]),
        Object::Reference(id(7)),
    );
    let signed = incremental_update(
        &document,
        &BTreeMap::from([(id(1), Object::Dictionary(catalog))]),
    )
    .expect("written");
    assert!(says(&opened(signed.clone()), OLD));
    let (bytes, account, report) = cleaned(Source::new(signed), Without::default());
    let copy = opened(bytes);
    assert!(!says(&copy, OLD));
    assert!(!says(&copy, "signature"), "nor its field");
    assert_eq!((account.signatures, account.left), (1, Vec::new()));
    assert!(
        report
            .warnings
            .iter()
            .any(|warning| warning.detail.contains("signature"))
    );
}

/// §12.7.5.5: a signature's box shows a signer and a date, so it goes with the signature, wherever
/// something leads to it: the form's list and its order of calculation (§12.7.3), a parent that held
/// nothing else, the pages' lists, one box the form never named, and the structure tree's object
/// reference (§14.7.5.3). A field that waits for a signature is none, and stays with its box and with
/// Table 225's first bit alone.
#[test]
fn a_signatures_box_goes_with_it() {
    let drawn = |text: &str| {
        stream(
            "/Type /XObject /Subtype /Form /BBox [0 0 50 20]",
            &format!("BT /F 9 Tf ({text}) Tj ET"),
        )
    };
    let signature = format!("<< /Type /Sig /Filter /Adobe.PPKLite /Name ({OLD}) /Contents <00> >>");
    let widget = "/Type /Annot /Subtype /Widget /Rect [10 10 60 30] /P 3 0 R /AP << /N 15 0 R >>";
    let more = [
        "<< /Fields [8 0 R 9 0 R 12 0 R] /SigFlags 3 /CO [12 0 R 11 0 R] >>".to_owned(),
        // One box that is its field too, which the structure tree names.
        format!("<< {widget} /FT /Sig /T (One) /V 14 0 R /StructParent 0 >>"),
        // A parent that holds one signed field and nothing else, whose box is a kid of its own.
        "<< /T (Group) /Kids [10 0 R] >>".to_owned(),
        "<< /T (Two) /Parent 9 0 R /FT /Sig /V 14 0 R /Kids [11 0 R] >>".to_owned(),
        format!("<< {widget} /Parent 10 0 R >>"),
        "<< /Type /Annot /Subtype /Widget /Rect [10 50 60 70] /P 3 0 R /FT /Sig /T (Waiting) >>"
            .to_owned(),
        // A box that no form names.
        format!("<< {widget} /FT /Sig /T (Lost) /V 14 0 R >>"),
        signature,
        drawn("Signed by hand"),
        "<< /Type /StructTreeRoot /K 17 0 R /ParentTree << /Nums [0 17 0 R] >> >>".to_owned(),
        "<< /S /Form /P 16 0 R /K << /Type /OBJR /Obj 8 0 R /Pg 3 0 R >> >>".to_owned(),
    ];
    let page = "/Annots [8 0 R 11 0 R 12 0 R 13 0 R]";
    let document = opened(letter(NEW, page, &more));
    let mut catalog = document.get(id(1)).as_dict().expect("the catalog").clone();
    for (key, at) in [("AcroForm", 7), ("StructTreeRoot", 16)] {
        let key = pdf_syntax::Name::new(key.as_bytes());
        catalog.insert(key, Object::Reference(id(at)));
    }
    let changed = BTreeMap::from([(id(1), Object::Dictionary(catalog))]);
    let signed = incremental_update(&document, &changed).expect("written");
    assert!(says(&opened(signed.clone()), "Signed by hand"));

    let (bytes, account, _) = cleaned(Source::new(signed), Without::default());
    let copy = opened(bytes);
    assert_eq!((account.signatures, account.left), (2, Vec::new()));
    for gone in ["Signed by hand", OLD, "One", "Group", "Two", "Lost", "OBJR"] {
        assert!(!says(&copy, gone), "{gone} is still there");
    }
    let root = copy.trailer().get("Root").and_then(Object::as_reference);
    let form = copy.get_key_of(root.expect("a catalog"), "AcroForm");
    let form = form.expect("a form");
    let form = form.as_dict().expect("a dictionary");
    let long = |key: &str| copy.get_key(form, key).as_array().map(<[Object]>::len);
    assert_eq!((long("Fields"), long("CO")), (Some(1), Some(1)));
    assert_eq!(copy.get_key(form, "SigFlags").as_integer(), Some(1));
    assert!(says(&copy, "Waiting"));
    let pages = Pages::new(&copy);
    let page = pages.get(0).expect("the page");
    let boxes = copy.get_key(&page.dict, "Annots");
    assert_eq!(boxes.as_array().map(<[Object]>::len), Some(1));
}

/// A copy of a clean copy has nothing left to lose.
#[test]
fn a_clean_copy_is_clean() {
    let (once, _, _) = cleaned(Source::new(with_notes(OLD, OLD)), EVERYTHING);
    let (twice, account, _) = cleaned(Source::new(once.clone()), EVERYTHING);
    assert_eq!(account.notes, 0);
    assert_eq!(account.left, []);
    assert_eq!(once.len(), twice.len());
}
