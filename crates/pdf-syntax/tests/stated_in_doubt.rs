//! Which numbers a section of the cross-reference chain states so that two programs may take them
//! otherwise: ISO 32000-2 §7.5.4 has one entry for a number in a section, and `n` or `f` in it.
#![expect(clippy::expect_used, reason = "exact fixture invariants")]

use std::fmt::Write as _;

use pdf_syntax::Document;

/// A file of the objects 1 to 5 with an update whose table is `table`, in which `{n}` stands for where the
/// update writes object `n` again, and the ranges in doubt in the update and in the whole file.
fn in_doubt(table: &str) -> [Vec<(u32, u32)>; 2] {
    let bodies = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 9 9] >>",
        "(four)",
        "(five)",
    ];
    let mut file = String::from("%PDF-1.7\n");
    let mut first = String::from("xref\n0 6\n0000000000 65535 f \n");
    let write = |file: &mut String, number: usize, body: &str| {
        let at = file.len();
        let _ = write!(file, "{number} 0 obj\n{body}\nendobj\n");
        at
    };
    for (number, body) in (1..).zip(bodies) {
        let at = write(&mut file, number, body);
        let _ = writeln!(first, "{at:010} 00000 n ");
    }
    let previous = file.len();
    let _ = write!(
        file,
        "{first}trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{previous}\n%%EOF\n"
    );
    let end = file.len();
    let mut table = table.to_owned();
    for (number, body) in (1..).zip(bodies) {
        let at = write(&mut file, number, body);
        table = table.replace(&format!("{{{number}}}"), &format!("{at:010} 00000"));
    }
    let section = file.len();
    let _ = write!(
        file,
        "xref\n{table}trailer\n<< /Size 6 /Root 1 0 R /Prev {previous} >>\nstartxref\n{section}\n%%EOF\n"
    );
    let document = Document::open(file.into_bytes()).expect("a valid file");
    [end, 0].map(|from| document.xref().stated_in_doubt_from(from))
}

/// Each way a section leaves a number in doubt, and beside it the honest one.
#[test]
fn a_number_stated_so_that_two_programs_may_read_it_otherwise_is_in_doubt() {
    for (table, expected) in [
        ("4 2\n{4} n \n{5} n \n", vec![]),
        // Neither keyword, so an older section's entry is what this reader has left.
        ("4 2\n{4} n \n{5} x \n", vec![(5, 5)]),
        ("4 1\n{4} x \n5 1\n{5} x \n", vec![(4, 5)]),
        // Twice, with two entries and with one.
        ("4 2\n{4} n \n{5} n \n4 1\n{3} n \n", vec![(4, 4)]),
        ("4 1\n{4} n \n4 1\n0000000000 00001 f \n", vec![(4, 4)]),
        ("4 1\n{4} n \n4 1\n{4} n \n", vec![]),
        // The entries lead to objects 3 and 4, and the header says 4 and 5.
        ("4 2\n{3} n \n{4} n \n", vec![(4, 5)]),
    ] {
        let both = [expected.clone(), expected];
        assert_eq!(in_doubt(table), both, "{table}");
    }
}
