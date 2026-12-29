//! Which objects an object stream holds, asked of a place in the file and not of the table (ISO 32000-2
//! §7.5.7, ADR 10499).

#![expect(
    clippy::expect_used,
    reason = "test code: a fixture that cannot be built must fail loudly"
)]

use std::collections::BTreeSet;
use std::fmt::Write as _;

use pdf_syntax::{Document, Packed};

/// What a file whose object 4 is `body`, in no table, is answered for the place it stands at.
fn packed(body: &str, most: usize) -> Packed {
    let mut file = "%PDF-1.7\n".to_owned();
    let mut table = "xref\n0 4\n0000000000 65535 f \n".to_owned();
    for object in [
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n",
        "2 0 obj\n<< /Type /Pages /Count 1 /Kids [3 0 R] >>\nendobj\n",
        "3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 9 9] >>\nendobj\n",
    ] {
        let _ = writeln!(table, "{:010} 00000 n ", file.len());
        file += object;
    }
    let at = file.len();
    let _ = writeln!(file, "4 0 obj\n{body}\nendobj");
    let section = file.len();
    let _ = write!(
        file,
        "{table}trailer\n<< /Size 4 /Root 1 0 R >>\nstartxref\n{section}\n%%EOF\n"
    );
    let document = Document::open(file.into_bytes()).expect("a valid file");
    document.packed_at(at, most)
}

/// The numbers a sound object stream names are answered, and one that is damaged, or whose reading rests on
/// another object, is said to be unread and never to hold nothing.
#[test]
fn an_object_stream_no_table_names_says_which_objects_it_holds() {
    let stream = |entries: &str, data: &str| {
        let length = data.len();
        format!("<< {entries} /Length {length} >>\nstream\n{data}\nendstream")
    };
    let sound = "/Type /ObjStm /N 2 /First 9";
    let data = "7 0 12 2 1 (a)";
    let numbers = BTreeSet::from([7, 12]);
    let read = 2 * data.len();
    let holding = Packed::Holding { numbers, read };
    assert_eq!(packed(&stream(sound, data), 100), holding);
    let extends = format!("{sound} /Extends 9 0 R");
    assert_eq!(packed(&stream(&extends, data), 100), holding);
    // The entries of Table 16 make it one, whatever its type is written as.
    for kind in ["", "/Type /X", "/Type 9 0 R"] {
        let entries = sound.replace("/Type /ObjStm", kind);
        let expected = if kind.contains('R') {
            Packed::Unread
        } else {
            holding.clone()
        };
        assert_eq!(packed(&stream(&entries, data), 100), expected, "{kind}");
    }
    for entries in [
        "/Type /ObjStm /N 2",
        "/Type /ObjStm /First 9",
        "/Type /ObjStm /N 3 /First 9",
        "/Type /ObjStm /N 1 /N 2 /First 9",
        "/Type /ObjStm /N 2 /First 9 /First 5",
        "/Type /ObjStm /N 2 /First -9",
        "/Type /ObjStm /N 9 0 R /First 9",
        "/Type /ObjStm /N 2 /First 9 /Filter /FlateDecode",
    ] {
        assert_eq!(
            packed(&stream(entries, data), 100),
            Packed::Unread,
            "{entries}"
        );
    }
    // The clause lets the length be another object's.
    let referred = stream(sound, data).replace(&format!("/Length {}", data.len()), "/Length 9 0 R");
    assert_eq!(packed(&referred, 100), holding);
    // Data with no end of its own may have been cut, and one that has it holds the two.
    let digits: String = data.bytes().fold(String::new(), |mut digits, byte| {
        let _ = write!(digits, "{byte:02x}");
        digits
    });
    let filtered = format!("{sound} /Filter /ASCIIHexDecode");
    let whole = packed(&stream(&filtered, &format!("{digits}>")), 100);
    assert!(matches!(whole, Packed::Holding { .. }), "{whole:?}");
    assert_eq!(packed(&stream(&filtered, &digits), 100), Packed::Unread);
    assert_eq!(
        packed(&stream(sound, data), 3),
        Packed::Unread,
        "past the bound"
    );
    for body in ["true", "<< /Type /ObjStm /N 1 /First 4 >>", "[ >> ]"] {
        assert_eq!(packed(body, 100), Packed::NotAnObjectStream, "{body}");
    }
    assert_eq!(
        packed(&stream("/N 3", data), 100),
        Packed::NotAnObjectStream
    );
}
