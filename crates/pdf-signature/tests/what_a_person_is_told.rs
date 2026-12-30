//! The answers a window's sentences rest on (ADR 11337), asked of the made files in
//! `fixtures/signed`: what an update brought, a range past the file's end, a certificate its own
//! holder made, and a place nobody has signed at.

#![expect(clippy::expect_used, reason = "made files, which must open")]

use pdf_signature::revision::{Brought, Comparison};
use pdf_signature::signature::{places_not_signed, signatures};
use pdf_signature::verdict::Binding;
use pdf_signature::verdict::binding::Unbound;
use pdf_syntax::Document;

/// A made file.
macro_rules! file {
    ($name:literal) => {
        include_bytes!(concat!("fixtures/signed/", $name, ".pdf")).as_slice()
    };
}

fn open(bytes: &[u8]) -> Document {
    Document::open(bytes.to_vec()).expect("the file opens")
}

fn brought(bytes: &[u8]) -> Vec<Brought> {
    let document = open(bytes);
    signatures(&document)
        .iter()
        .map(|signature| {
            Comparison::of(signature, &document)
                .expect("the two states are compared")
                .brought(&document)
        })
        .collect()
}

/// `bytes` with one more update after them (§7.5.6), which writes `object` as number `number`.
fn updated(bytes: &[u8], number: u32, object: &str) -> Vec<u8> {
    let document = open(bytes);
    let before = String::from_utf8_lossy(bytes)
        .rsplit("startxref")
        .next()
        .and_then(|after| after.split_whitespace().next()?.parse::<usize>().ok())
        .expect("the file ends as §7.5.5 has it");
    let size = document
        .trailer()
        .get("Size")
        .and_then(pdf_syntax::Object::as_integer)
        .expect("Table 15's /Size");
    let mut out = bytes.to_vec();
    if !out.ends_with(b"\n") {
        out.push(b'\n');
    }
    let at = out.len();
    out.extend_from_slice(format!("{number} 0 obj\n{object}\nendobj\n").as_bytes());
    let table = out.len();
    out.extend_from_slice(
        format!(
            "xref\n{number} 1\n{at:010} 00000 n \ntrailer\n<< /Size {size} /Root 1 0 R /Prev \
             {before} >>\nstartxref\n{table}\n%%EOF\n"
        )
        .as_bytes(),
    );
    out
}

/// What each update of a made file brought, by the way the file was made.
#[test]
fn an_update_is_told_by_the_most_it_brought() {
    use Brought::{FilledIn, Marks, More, Nothing, Signatures};
    // Three people signed one after another: a signature's own box is no field filled in.
    assert_eq!(
        brought(file!("01-three-valid")),
        [Signatures, Signatures, Nothing]
    );
    // §12.8.4's store, which Table 257 does not count.
    assert_eq!(
        brought(file!("10-revoked-certificate-crl-inside")),
        [Nothing]
    );
    // A text field was filled in, and a second person signed.
    assert_eq!(
        brought(file!("06-certified-form-filled-then-approved")),
        [FilledIn, Nothing]
    );
    assert_eq!(brought(file!("16-valid-then-comment-added")), [Marks]);
    assert_eq!(brought(file!("05-valid-then-page-text-replaced")), [More]);
    // The page was replaced behind all three.
    assert_eq!(
        brought(file!("15-valid-then-second-broken-then-text-replaced")),
        [More, More, More]
    );
}

/// The look of a text field drawn anew behind a signature is a field filled in, and never only a
/// signature: a person reads the look.
#[test]
fn a_field_drawn_anew_beside_a_signature_is_not_only_a_signature() {
    let bytes = file!("06-certified-form-filled-then-approved");
    let document = open(bytes);
    let field = pdf_syntax::ObjectId::new(6, 0);
    let look = document
        .get(field)
        .as_dict()
        .and_then(|field| {
            let looks = document.get_key(field, "AP");
            looks.as_dict()?.get("N")?.as_reference()
        })
        .expect("the filled field has a look");
    let words = "/Tx BMC q BT /F 12 Tf 2 8 Td (refused) Tj ET Q EMC";
    let object = format!(
        "<< /Type /XObject /Subtype /Form /BBox [0 0 340 25] /Resources << /Font << /F 4 0 R >> >> \
         /Length {} >>\nstream\n{words}\nendstream",
        words.len()
    );
    let after = brought(&updated(bytes, look.number, &object));
    assert!(
        after.iter().all(|after| *after >= Brought::FilledIn),
        "{after:?}"
    );
}

/// A file whose end is missing is told apart from a range that fits no file (§12.8.1): the range of
/// the last signature ran to the end of the whole file, so it says how much is gone.
#[test]
fn a_range_past_the_end_says_how_much_is_missing() {
    let whole = file!("01-three-valid");
    let document = open(whole);
    let last = signatures(&document).pop().expect("three signatures");
    assert!(Binding::of_range(&last, document.bytes()).range().is_none());

    let cut = open(&whole[..whole.len() - 40]);
    assert_eq!(
        Binding::of_range(&last, cut.bytes()).range(),
        Some(&Unbound::EndsPastTheFile { missing: 40 })
    );
    for range in [vec![], vec![(5, 1 << 40)], vec![(0, 9), (3, 1 << 40)]] {
        let mut stated = last.clone();
        stated.byte_range = range;
        assert_eq!(
            Binding::of_range(&stated, document.bytes()).range(),
            Some(&Unbound::NotThisFile),
            "{:?}",
            stated.byte_range
        );
    }
}

/// RFC 5280 section 3.2 calls a certificate self-signed where its own key verifies it. The made
/// signers were each issued by another; `self-made.pdf` was signed with a certificate that was not.
#[test]
fn a_certificate_its_holder_made_is_told() {
    for (bytes, own) in [(file!("01-three-valid"), false), (file!("self-made"), true)] {
        for signature in signatures(&open(bytes)) {
            assert_eq!(signature.signer_vouches_for_itself(), own);
        }
    }
}

/// §12.7.5.5's field with no signature is a place to sign, and one with a signature is none.
#[test]
fn a_field_without_a_signature_is_a_place_to_sign() {
    assert_eq!(
        places_not_signed(&open(file!("17-empty-signature-field"))),
        1
    );
    assert_eq!(places_not_signed(&open(file!("01-three-valid"))), 0);
}

/// ISO 32000-2 §7.5.6 ends every update with a `startxref`, its offset and an end-of-file marker. A file
/// cut inside its last one is read as the one before it, and the objects behind that one's end say so. A
/// whole file has none there, and neither has one whose last lines alone are lost.
#[test]
fn a_file_cut_inside_its_last_update_is_known() {
    use pdf_signature::signature::ends_in_an_unfinished_save;
    let whole = include_bytes!("fixtures/signed/13-time-stamped.pdf").as_slice();
    assert!(!ends_in_an_unfinished_save(&open(whole)));
    // The marker alone: the update is read, and its signature with it.
    assert!(!ends_in_an_unfinished_save(&open(
        &whole[..whole.len() - 3]
    )));
    for cut in [30, 400, 5_000] {
        let document = open(&whole[..whole.len() - cut]);
        assert!(ends_in_an_unfinished_save(&document), "cut by {cut}");
        assert!(signatures(&document).is_empty(), "nothing else tells of it");
    }
}
