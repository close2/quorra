//! What [`super::earlier_signatures`] finds behind a file's cross-reference chain, and what it takes
//! for no revision of the file (ADRs 10439, 10466 and 10467).

use std::fmt::Write as _;

use pdf_syntax::Document;

use super::{
    EarlierSignatures, MAX_ENDS, MAX_UNLINKED, earlier_signatures, signatures,
    states_an_earlier_revision, unlinked, usage_rights_signatures,
};

/// A catalog that names a certification, and the one an update writes over it.
const CERTIFIED: &str = "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> \
                         /AcroForm << /Fields [5 0 R] /SigFlags 3 >> >>";
const PLAIN: &str = "<< /Type /Catalog /Pages 2 0 R >>";
const SIGNATURE: &str = "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
                         /ByteRange [0 1 2 3] /Contents <00> >>";
const FIELD: &str = "<< /FT /Sig /T (One) /V 4 0 R /Subtype /Widget >>";
const PAGES: &str = "<< /Type /Pages /Count 1 /Kids [3 0 R] >>";
const PAGE: &str = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>";

/// Appends a revision that writes `objects`, numbered from 1, and names no other.
fn write(file: &mut String, objects: &[&str]) {
    let mut table = String::from("0000000000 65535 f \n");
    for (number, body) in (1_u32..).zip(objects) {
        let _ = writeln!(table, "{:010} 00000 n ", file.len());
        let _ = write!(file, "{number} 0 obj\n{body}\nendobj\n");
    }
    let at = file.len();
    let size = objects.len().saturating_add(1);
    let _ = write!(
        file,
        "xref\n0 {size}\n{table}trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{at}\n%%EOF\n"
    );
}

/// A file of one certified revision.
fn certified() -> String {
    let mut file = String::from("%PDF-1.7\n");
    write(&mut file, &[CERTIFIED, PAGES, PAGE, SIGNATURE, FIELD]);
    file
}

fn read(file: impl Into<Vec<u8>>) -> Document {
    let document = Document::open(file.into()).expect("a valid file");
    assert!(!document.was_recovered(), "read by its own table");
    document
}

/// **Sixty-four revisions outside the chain are opened, and one more is said to be missing.**
#[test]
fn revisions_past_the_bound_are_a_cut() {
    for (updates, found, cut) in [(MAX_UNLINKED, 1, false), (MAX_UNLINKED + 1, 0, true)] {
        let mut file = certified();
        for _ in 0..updates {
            write(&mut file, &[PLAIN, PAGES, PAGE]);
        }
        let earlier = earlier_signatures(&read(file));
        assert_eq!((earlier.signatures.len(), earlier.cut), (found, cut));
    }
}

/// The ends that are kept to ask are the last of the file, and that there were more is known.
#[test]
fn ends_past_the_bound_are_a_cut() {
    for (planted, ends, cut) in [(MAX_ENDS - 2, 1, false), (MAX_ENDS, 0, true)] {
        let mut file = certified();
        // One octet into the file stands no section.
        file.push_str(&"startxref\n1\n%%EOF\n".repeat(planted));
        write(&mut file, &[PLAIN, PAGES, PAGE]);
        let hidden = unlinked(&read(file));
        assert_eq!((hidden.ends.len(), hidden.cut), (ends, cut));
    }
}

/// **A signed file that this one only holds is another file's** (§7.11.4): its ends state offsets of
/// its own.
#[test]
fn a_signed_file_embedded_without_a_filter_is_no_revision() {
    let inner = certified();
    let held = format!(
        "<< /Type /EmbeddedFile /Length {} >>\nstream\n{inner}\nendstream",
        inner.len()
    );
    // At the front, where its offsets are its own by nine octets, and far behind.
    for before in [0, 5000] {
        let page = format!(
            "<< /Type /Page /Parent 2 0 R /Name ({}) >>",
            " ".repeat(before)
        );
        let mut file = String::from("%PDF-1.7\n");
        write(&mut file, &[PLAIN, PAGES, &page, &held]);
        let document = read(file);
        assert_eq!(earlier_signatures(&document), EarlierSignatures::default());
        assert_eq!(unlinked(&document).ends, Vec::<usize>::new());
    }
}

/// **A linearised file is one revision in two sections** (§F.3.4): the one its last `startxref` names
/// stands first in the file, and its own `startxref` says 0.
#[test]
fn a_linearised_file_has_no_earlier_revision() {
    let mut file = String::from("%PDF-1.7\n");
    let mut placed = Vec::new();
    for (number, body) in [(4, SIGNATURE), (5, FIELD), (1, CERTIFIED)] {
        placed.push(file.len());
        let _ = write!(file, "{number} 0 obj\n{body}\nendobj\n");
    }
    let first = file.len();
    let section = |main: usize| {
        format!(
            "xref\n1 1\n{:010} 00000 n \n4 2\n{:010} 00000 n \n{:010} 00000 n \ntrailer\n\
             << /Size 6 /Root 1 0 R /Prev {main:010} >>\nstartxref\n0\n%%EOF\n",
            placed[2], placed[0], placed[1]
        )
    };
    let mut rest = String::new();
    let from = first.saturating_add(section(0).len());
    let pages = from;
    let _ = write!(rest, "2 0 obj\n{PAGES}\nendobj\n");
    let page = from.saturating_add(rest.len());
    let _ = write!(rest, "3 0 obj\n{PAGE}\nendobj\n");
    let main = from.saturating_add(rest.len());
    let _ = write!(
        rest,
        "xref\n0 1\n0000000000 65535 f \n2 2\n{pages:010} 00000 n \n{page:010} 00000 n \ntrailer\n\
         << /Size 4 >>\nstartxref\n{first}\n%%EOF\n"
    );
    file.push_str(&section(main));
    file.push_str(&rest);
    let document = read(file.clone());
    assert_eq!(document.xref().section_offsets(), [first, main]);
    assert_eq!(signatures(&document).len(), 1);
    assert!(!states_an_earlier_revision(&document));
    assert_eq!(unlinked(&document).ends, Vec::<usize>::new());

    // What is appended to it is an update as any other, and hides it as any other.
    write(&mut file, &[PLAIN, PAGES, PAGE]);
    let document = read(file);
    assert!(states_an_earlier_revision(&document));
    assert_eq!(earlier_signatures(&document).signatures.len(), 1);
}

/// **A revision whose section is a stream (§7.5.8) ends as any other**, and a usage rights signature
/// is found in one as well.
#[test]
fn a_revision_under_a_cross_reference_stream_is_found() {
    let rights = "<< /Type /Catalog /Pages 2 0 R /Perms << /UR3 4 0 R >> >>";
    let mut file = b"%PDF-1.7\n".to_vec();
    let mut entries = vec![0, 0, 0, 0, 0, 255];
    let mut place = |at: usize| {
        entries.push(1);
        entries.extend(u32::try_from(at).expect("a short file").to_be_bytes());
        entries.push(0);
    };
    for (number, body) in (1_u32..).zip([rights, PAGES, PAGE, SIGNATURE]) {
        place(file.len());
        file.extend(format!("{number} 0 obj\n{body}\nendobj\n").bytes());
    }
    let at = file.len();
    place(at);
    file.extend(
        format!(
            "5 0 obj\n<< /Type /XRef /Size 6 /W [1 4 1] /Root 1 0 R /Length {} >>\nstream\n",
            entries.len()
        )
        .bytes(),
    );
    file.extend(entries);
    file.extend(format!("\nendstream\nendobj\nstartxref\n{at}\n%%EOF\n").bytes());
    assert!(
        !states_an_earlier_revision(&read(file.clone())),
        "it is one revision"
    );

    let mut table = String::from("0000000000 65535 f \n");
    for (number, body) in (1_u32..).zip([PLAIN, PAGES, PAGE]) {
        let _ = writeln!(table, "{:010} 00000 n ", file.len());
        file.extend(format!("{number} 0 obj\n{body}\nendobj\n").bytes());
    }
    let at = file.len();
    // The update ends with nothing but its offset.
    file.extend(
        format!("xref\n0 4\n{table}trailer\n<< /Size 4 /Root 1 0 R >>\nstartxref\n{at}").bytes(),
    );
    let earlier = earlier_signatures(&read(file));
    assert_eq!(earlier.usage_rights.len(), 1);
    assert!(!earlier.cut);
}

/// **A revision of the chain ends at its `startxref` as one outside it does** (review 3387 C05, ADR
/// 10467), so one without its own end-of-file marker is not read as the revision after it.
#[test]
fn a_revision_without_its_marker_is_read_as_it_ended() {
    let rights = "<< /Type /Catalog /Pages 2 0 R /Perms << /UR3 4 0 R >> >>";
    for marker in ["%%EOF\n", ""] {
        let mut file = String::from("%PDF-1.7\n");
        write(&mut file, &[rights, PAGES, PAGE, SIGNATURE]);
        let first = file.rfind("xref\n0 ").expect("its section");
        file.truncate(file.len().saturating_sub("%%EOF\n".len()));
        file.push_str(marker);
        let catalog = file.len();
        let _ = write!(file, "1 0 obj\n{PLAIN}\nendobj\n");
        let at = file.len();
        let _ = write!(
            file,
            "xref\n1 1\n{catalog:010} 00000 n \ntrailer\n<< /Size 5 /Root 1 0 R /Prev {first} >>\n\
             startxref\n{at}\n%%EOF\n"
        );
        assert_eq!(usage_rights_signatures(&read(file)).len(), 1, "{marker:?}");
    }
}
