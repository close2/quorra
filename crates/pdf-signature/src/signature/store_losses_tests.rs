//! What a later save took out of a signed document's security store ([`super::StoreLosses`], ISO 32000-2
//! §12.8.4.3, ADR 10710).

use std::fmt::Write as _;

use pdf_syntax::Document;

use super::{MAX_STORE_REFERENCES, StoreLosses, earlier_signatures};

/// A catalog that names a certification and the store, object 6.
const SIGNED: &str = "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> \
                      /AcroForm << /Fields [5 0 R] /SigFlags 3 >> /DSS 6 0 R >>";
/// The same with no signature, and the signed one with no store.
const UNSIGNED: &str = "<< /Type /Catalog /Pages 2 0 R /DSS 6 0 R >>";
const EMPTIED: &str = "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> \
                       /AcroForm << /Fields [5 0 R] /SigFlags 3 >> >>";
/// A store of two certificates, a list, an answer and a record of one signature.
const FULL: &str = "<< /Certs [7 0 R 8 0 R] /CRLs [9 0 R] /OCSPs [10 0 R] /VRI << /AB << \
                    /Cert [7 0 R] /CRL [9 0 R] /TU (D:20260101) >> >> >>";

/// A stream of `data`.
fn stream(data: &str) -> String {
    format!("<< /Length {} >>\nstream\n{data}\nendstream", data.len())
}

/// Appends a revision that writes `objects`, its trailer naming the section before it, if any.
fn save(file: &mut String, objects: &[(u32, String)]) {
    let previous = file
        .rfind("startxref\n")
        .and_then(|at| file[at..].lines().nth(1))
        .map_or_else(String::new, |section| format!("/Prev {section}"));
    let mut table = String::from("0 1\n0000000000 65535 f \n");
    for (number, body) in objects {
        let _ = write!(table, "{number} 1\n{:010} 00000 n \n", file.len());
        let _ = write!(file, "{number} 0 obj\n{body}\nendobj\n");
    }
    let at = file.len();
    let _ = write!(
        file,
        "xref\n{table}trailer\n<< /Size 40 /Root 1 0 R {previous} >>\nstartxref\n{at}\n%%EOF\n"
    );
}

/// A file whose first revision has `catalog` and the full store, its four streams saying what they are.
fn stored(catalog: &str) -> String {
    let mut file = String::from("%PDF-1.7\n");
    let objects = [
        (1, catalog.to_owned()),
        (2, "<< /Type /Pages /Count 1 /Kids [3 0 R] >>".to_owned()),
        (
            3,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 9 9] >>".to_owned(),
        ),
        (
            4,
            "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
             /ByteRange [0 1 2 3] /Contents <00> >>"
                .to_owned(),
        ),
        (
            5,
            "<< /FT /Sig /T (One) /V 4 0 R /Subtype /Widget >>".to_owned(),
        ),
        (6, FULL.to_owned()),
        (7, stream("one")),
        (8, stream("two")),
        (9, stream("list")),
        (10, stream("answer")),
    ];
    save(&mut file, &objects);
    file
}

fn losses(file: String) -> StoreLosses {
    let document = Document::open(file.into_bytes()).expect("a valid file");
    assert!(!document.was_recovered(), "read by its own table");
    earlier_signatures(&document).store
}

/// The four counts, in the order the type has them.
fn lost(certificates: usize, lists: usize, answers: usize, records: usize) -> StoreLosses {
    StoreLosses {
        certificates,
        revocation_lists: lists,
        ocsp_responses: answers,
        validation_information: records,
        ..StoreLosses::default()
    }
}

/// `objects` written by one save after the signed revision with the full store.
fn after(objects: &[(u32, &str)]) -> StoreLosses {
    let mut file = stored(SIGNED);
    let objects: Vec<(u32, String)> = objects
        .iter()
        .map(|&(number, body)| (number, body.to_owned()))
        .collect();
    save(&mut file, &objects);
    losses(file)
}

#[test]
fn what_is_gone_is_counted_by_what_it_was() {
    let nothing = lost(0, 0, 0, 0);
    assert_eq!(losses(stored(SIGNED)), nothing);
    // More material is no loss, and neither is the same written at other numbers.
    let more = FULL.replace("8 0 R]", "8 0 R 9 0 R]");
    assert_eq!(after(&[(6, &more)]), nothing);
    let moved = FULL.replace("/Certs [7 0 R 8 0 R]", "/Certs [20 0 R 21 0 R]");
    let copies = [stream("two"), stream("one")];
    let twice = after(&[(6, &moved), (20, &copies[0]), (21, &copies[1])]);
    assert_eq!(twice, nothing);

    assert_eq!(after(&[(1, EMPTIED)]), lost(2, 1, 1, 1));
    assert_eq!(after(&[(6, "<< /Type /DSS >>")]), lost(2, 1, 1, 1));
    assert_eq!(
        after(&[(6, &FULL.replace("7 0 R 8 0 R", "7 0 R"))]),
        lost(1, 0, 0, 0)
    );
    // Its object stands under its number and is another list.
    assert_eq!(after(&[(9, &stream("newer"))]), lost(0, 1, 0, 0));
    assert_eq!(
        after(&[(6, &FULL.replace("/OCSPs [10 0 R]", ""))]),
        lost(0, 0, 1, 0)
    );
}

/// A record is what Table 262 has under a key: its key in the right case is the same record, one of its
/// kinds of thing gone is a record that says less, and an empty one says nothing that could be lost.
#[test]
fn a_record_of_a_signature_is_lost_whole_or_in_part() {
    let record = |now: &str| {
        let at = FULL.find("/VRI").expect("the records");
        after(&[(6, &format!("{} /VRI << {now} >> >>", &FULL[..at]))])
    };
    let whole = "<< /Cert [7 0 R] /CRL [9 0 R] /TS 10 0 R >>";
    assert_eq!(record(&format!("/ab {whole}")), lost(0, 0, 0, 0));
    assert_eq!(record(&format!("/CD {whole}")), lost(0, 0, 0, 1));
    for part in [
        "/AB << >>",
        "/AB << /Cert [] /CRL [9 0 R] /TU (D:20260101) >>",
        "/AB << /Cert [7 0 R] /CRL [9 0 R] >>",
    ] {
        assert_eq!(record(part), lost(0, 0, 0, 1), "{part}");
    }
    let mut file = stored(SIGNED);
    save(&mut file, &[(6, "<< /VRI << /AB << >> >> >>".to_owned())]);
    save(&mut file, &[(6, FULL.replace("/VRI", "/Vri"))]);
    assert_eq!(
        losses(file),
        lost(0, 0, 0, 1),
        "the full record alone counts"
    );
}

/// What a later save put back is not lost, whoever took it out; what stood in a store between two
/// others was there after the signature; and one emptied before anybody signed lost no signed material.
#[test]
fn the_stores_after_the_signature_are_asked_and_the_last_one_answers() {
    let put_back = {
        let mut file = stored(SIGNED);
        save(&mut file, &[(6, "<< >>".to_owned())]);
        save(&mut file, &[(6, FULL.to_owned())]);
        losses(file)
    };
    assert_eq!(put_back, lost(0, 0, 0, 0));

    let between = {
        let mut file = stored(SIGNED);
        let more = FULL.replace("8 0 R]", "8 0 R 20 0 R]");
        save(&mut file, &[(6, more), (20, stream("third"))]);
        save(&mut file, &[(6, FULL.to_owned())]);
        losses(file)
    };
    assert_eq!(between, lost(1, 0, 0, 0));

    let before = {
        let mut file = stored(UNSIGNED);
        save(&mut file, &[(6, "<< >>".to_owned())]);
        save(&mut file, &[(1, SIGNED.to_owned())]);
        save(&mut file, &[(20, "null".to_owned())]);
        losses(file)
    };
    assert_eq!(before, lost(0, 0, 0, 0));
}

/// A stream that no longer decodes the same though its object did not move is found by its place alone,
/// and one this reader never could decode is not material anybody lost.
#[test]
fn what_does_not_decode_is_not_counted() {
    let mut file = stored(SIGNED);
    let unread = "<< /Length 2 /Filter /Nonesuch >>\nstream\nxx\nendstream";
    save(
        &mut file,
        &[
            (6, FULL.replace("8 0 R]", "8 0 R 20 0 R]")),
            (20, unread.to_owned()),
        ],
    );
    save(&mut file, &[(6, FULL.to_owned())]);
    assert_eq!(losses(file), lost(0, 0, 0, 0));
}

/// **A store of more entries than are read is said to be that, and nothing in it is called lost**: the
/// certificate that was not met may be the last of them.
#[test]
fn a_store_past_the_bound_is_cut_and_not_emptied() {
    let filler = "7 0 R ".repeat(MAX_STORE_REFERENCES);
    let long = FULL.replace("7 0 R 8 0 R]", &format!("{filler} 8 0 R]"));
    let now = after(&[(6, &long)]);
    let unknown = StoreLosses {
        current_was_cut: true,
        ..StoreLosses::default()
    };
    assert_eq!(now, unknown);

    let mut file = stored(SIGNED);
    save(&mut file, &[(6, long)]);
    save(&mut file, &[(6, "<< >>".to_owned())]);
    let was = losses(file);
    assert!(was.cut && !was.current_was_cut, "{was:?}");
    assert_eq!(
        (was.certificates, was.count()),
        (2, 5),
        "the first store was read whole"
    );
}
