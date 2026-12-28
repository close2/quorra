//! An entry a later save's trailer leaves out, which ISO 32000-2 §7.5.6 has it state again: named
//! beside the levels, and ranked by none of them (`doc/questions/A2855`, ADR 10709).

use super::what_a_change_was::{LEVELS, compared, signed_with_page};
use super::what_reads_otherwise::under_a_table_stream;
use super::*;

const INFO: &str = "/Info 6 0 R";
const PAGE: &str = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>";

/// The signed fixture under a trailer stating `trailer` too, object 6 its information dictionary.
fn signed(trailer: &str) -> Vec<u8> {
    let objects = [
        CATALOG,
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
        PAGE,
        SIGNATURE,
        "<< /FT /Sig /T (Signature1) /V 4 0 R /Subtype /Widget >>",
        "<< /Title (one) >>",
    ];
    signed_objects(&objects, trailer)
}

/// `bytes` after updates that write nothing, one under each of `trailers`.
fn after(mut bytes: Vec<u8>, trailers: &[&str]) -> Vec<u8> {
    for trailer in trailers {
        update_under(&mut bytes, &[], &[], 1, trailer);
    }
    bytes
}

/// What each level says of a comparison in which nothing changed.
fn nothing_is_ranked(comparison: &Comparison) {
    assert!(comparison.changes().is_empty());
    for level in LEVELS {
        assert_eq!(comparison.against(level), Judgement::NoChangeToRank);
    }
}

/// The omission counts where a program that goes by the last trailer sees it, and where a save after
/// the signature made it.
#[test]
fn an_information_dictionary_the_last_trailer_does_not_name_is_left_out() {
    let cases: [(&str, &[&str], bool); 8] = [
        (INFO, &[], false),
        (INFO, &[INFO], false),
        (INFO, &[""], true),
        (INFO, &["", ""], true),
        (INFO, &[INFO, ""], true),
        // Put back by a later save.
        (INFO, &["", INFO], false),
        // Never there, and so lost by nobody.
        ("", &[""], false),
        // No reader shows a person an entry of no table, or the identifier of a file in the clear.
        ("/ID [<AA> <AA>] /Unheard 6 0 R", &[""], false),
    ];
    for (trailer, updates, is_left_out) in cases {
        let comparison = compared(after(signed(trailer), updates));
        let expected: &[&str] = if is_left_out { &["Info"] } else { &[] };
        assert_eq!(
            comparison.left_out_of_the_trailer(),
            expected,
            "{trailer}, {updates:?}"
        );
        nothing_is_ranked(&comparison);
    }
}

/// An entry the revision that was signed already lacked was lost before anybody signed.
#[test]
fn what_was_left_out_before_the_signature_is_not_a_later_saves() {
    // A first revision with the entry and no signature, and the signed one after it without.
    let mut bytes = Vec::from(&b"%PDF-1.7\n"[..]);
    let first = bytes.len();
    bytes.extend_from_slice(b"6 0 obj\n<< /Title (one) >>\nendobj\n");
    let table = bytes.len();
    bytes.extend_from_slice(
        format!(
            "xref\n0 1\n0000000000 65535 f \n6 1\n{first:010} 00000 n \ntrailer\n<< /Size 7 /Root 1 0 R \
             {INFO} >>\nstartxref\n{table}\n%%EOF\n"
        )
        .as_bytes(),
    );
    let objects = [
        (1, CATALOG),
        (2, "<< /Type /Pages /Count 1 /Kids [3 0 R] >>"),
        (3, PAGE),
        (4, SIGNATURE),
        (
            5,
            "<< /FT /Sig /T (Signature1) /V 4 0 R /Subtype /Widget >>",
        ),
    ];
    update(&mut bytes, &objects, &[], 1);
    fill_in_the_range(&mut bytes);
    let comparison = compared(after(bytes, &[""]));
    assert_eq!(comparison.left_out_of_the_trailer(), [""; 0]);
}

/// Table 15's catalog: a program that goes by the last trailer opens nothing.
#[test]
fn a_trailer_that_names_no_catalog_is_said_to_leave_it_out() {
    let mut bytes = after(signed(""), &[""]);
    let text = String::from_utf8(bytes.clone()).expect("ascii");
    let at = text.rfind("/Root 1 0 R").expect("the update's trailer");
    bytes.splice(at..at.saturating_add("/Root 1 0 R".len()), *b"           ");
    let comparison = compared(bytes);
    assert_eq!(comparison.left_out_of_the_trailer(), ["Root"]);
    nothing_is_ranked(&comparison);
}

/// §7.5.8.2 has a cross-reference stream's dictionary hold the trailer's entries, and §7.5.8.4 has a
/// hybrid file's own trailer hold them and not the stream beside it.
#[test]
fn a_table_that_is_a_stream_is_asked_as_a_trailer_is() {
    for (entries, left_out) in [(INFO, &[][..]), ("", &["Info"][..])] {
        let mut bytes = signed(INFO);
        under_a_table_stream(&mut bytes, &[], &[], entries);
        assert_eq!(compared(bytes).left_out_of_the_trailer(), left_out);

        let mut bytes = signed(INFO);
        let stream = bytes.len();
        // The stream states `/Info` and the trailer that names it need not.
        bytes.extend_from_slice(
            format!(
                "99 0 obj\n<< /Type /XRef /Size 100 /W [1 4 1] /Index [98 1] {INFO} /Filter \
                 /ASCIIHexDecode /Length 13 >>\nstream\n000000000000>\nendstream\nendobj\n"
            )
            .as_bytes(),
        );
        update_under(
            &mut bytes,
            &[],
            &[],
            1,
            &format!("/XRefStm {stream} {entries}"),
        );
        assert_eq!(compared(bytes).left_out_of_the_trailer(), left_out);
    }
}

/// The entry that says the file is encrypted, and Table 15's `/ID`, which its key is computed with.
#[test]
fn an_encrypted_file_whose_last_trailer_does_not_say_so() {
    // Table 21's `/O` and `/U` for the password `reader`, by §7.6.4.4's algorithms 3 and 5.
    const ENCRYPT: &str = "/Encrypt << /Filter /Standard /V 2 /R 3 /Length 128 /P -4 \
        /O <d92ff6ff09a94d6cda0243550bb3d9f2baa056376d82ade7ae574f6122ed296f> \
        /U <566d682e18dc0452ef5ac0c0adffb0e100000000000000000000000000000000> >>";
    const ID: &str = "/ID [(0123456789abcdef) (0123456789abcdef)]";
    let both = format!("{ID} {ENCRYPT}");
    let cases: [(&str, &[&str]); 4] = [
        (&both, &[]),
        (ID, &["Encrypt"]),
        (ENCRYPT, &["ID"]),
        ("", &["Encrypt", "ID"]),
    ];
    for (trailer, left_out) in cases {
        let bytes = after(signed(&both), &[trailer]);
        let limits = pdf_syntax::Limits::default();
        let document = Document::open_with_password(bytes, limits, "reader").expect("the key");
        let comparison = Comparison::of(&only_signature(&document), &document);
        let comparison = comparison.expect("two comparable states");
        assert_eq!(comparison.left_out_of_the_trailer(), left_out, "{trailer}");
        nothing_is_ranked(&comparison);
    }
}

/// An update that names another information dictionary is a change (ADR 9701); one after it that names
/// none is said beside that.
#[test]
fn an_entry_that_moved_and_was_then_left_out_is_both() {
    let mut bytes = signed_with_page(CATALOG, PAGE, &["<< /Title (one) >>", "<< /Title (two) >>"]);
    let text = String::from_utf8(bytes.clone()).expect("ascii");
    let at = text.rfind(">>\nstartxref").expect("the trailer's end");
    bytes.splice(at..at, INFO.bytes());
    fill_in_the_range(&mut bytes);
    let comparison = compared(after(bytes, &["/Info 7 0 R", ""]));
    assert_eq!(comparison.changes().trailer_moved, ["Info"]);
    assert_eq!(comparison.left_out_of_the_trailer(), ["Info"]);
}
