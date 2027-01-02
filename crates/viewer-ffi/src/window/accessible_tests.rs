//! What a caller's window hands an assistive technology, on a tagged document made here: its words are the
//! ones the document's own structure states, in the order of its `/K` entries (ISO 32000-2 §14.8.2.5).

use std::fmt::Write as _;
use std::time::{Duration, Instant};

use viewer_accessibility::told::Kind;

use super::{Accessible, AccessibleActKind, AccessibleTextKind, AccessibleUnitKind, Window};
use crate::Status;

/// Two tagged pages of 700 by 300 points. The first has a heading, a paragraph with a link to the second in
/// its midst, and a field for text that holds *Ada*; the second has a heading. Untagged, it is the same
/// pages with no structure.
fn written(tagged: bool) -> tempfile::NamedTempFile {
    let first = "/H1 <</MCID 0>> BDC BT /F0 24 Tf 60 240 Td (Harbour lights) Tj ET EMC \
                 /P <</MCID 1>> BDC BT /F0 12 Tf 60 200 Td (They burn, as ) Tj ET EMC \
                 /Link <</MCID 2>> BDC BT /F0 12 Tf 160 200 Td (the list) Tj ET EMC \
                 /P <</MCID 3>> BDC BT /F0 12 Tf 220 200 Td ( says.) Tj ET EMC";
    let second = "/H1 <</MCID 0>> BDC BT /F0 24 Tf 60 240 Td (The list) Tj ET EMC";
    let stream = |text: &str| format!("<< /Length {} >>\nstream\n{text}\nendstream", text.len());
    let objects = [
        format!(
            "<< /Type /Catalog /Pages 2 0 R /Lang (en-GB) {} /AcroForm << /Fields [9 0 R] \
             /DA (/F0 12 Tf 0 g) /DR << /Font << /F0 7 0 R >> >> >> >>",
            if tagged {
                "/MarkInfo << /Marked true >> /StructTreeRoot 10 0 R"
            } else {
                ""
            }
        ),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 700 300] /Contents 5 0 R /StructParents 0 /Tabs /S \
         /Resources << /Font << /F0 7 0 R >> >> /Annots [8 0 R 9 0 R] >>"
            .to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 700 300] /Contents 6 0 R /StructParents 1 \
         /Resources << /Font << /F0 7 0 R >> >> >>"
            .to_owned(),
        stream(first),
        stream(second),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [160 196 210 212] /StructParent 2 /Dest [4 0 R /Fit] >>"
            .to_owned(),
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /TU (Your name) /V (Ada) /F 4 \
         /Rect [60 80 260 110] /P 3 0 R /StructParent 3 >>"
            .to_owned(),
        "<< /Type /StructTreeRoot /K 11 0 R /ParentTreeNextKey 4 /ParentTree << /Nums \
         [0 [12 0 R 13 0 R 14 0 R 13 0 R] 1 [16 0 R] 2 14 0 R 3 15 0 R] >> >>"
            .to_owned(),
        "<< /Type /StructElem /S /Document /P 10 0 R /K [12 0 R 13 0 R 15 0 R 16 0 R] >>".to_owned(),
        "<< /Type /StructElem /S /H1 /P 11 0 R /Pg 3 0 R /K 0 >>".to_owned(),
        "<< /Type /StructElem /S /P /P 11 0 R /Pg 3 0 R /K [1 14 0 R 3] >>".to_owned(),
        "<< /Type /StructElem /S /Link /P 13 0 R /Pg 3 0 R /K [2 << /Type /OBJR /Obj 8 0 R >>] >>"
            .to_owned(),
        "<< /Type /StructElem /S /Form /P 11 0 R /Pg 3 0 R /K << /Type /OBJR /Obj 9 0 R >> >>".to_owned(),
        "<< /Type /StructElem /S /H1 /P 11 0 R /Pg 4 0 R /K 0 >>".to_owned(),
    ];
    let mut pdf = String::from("%PDF-1.7\n");
    let mut table = format!(
        "xref\n0 {}\n0000000000 65535 f \n",
        objects.len().saturating_add(1)
    );
    for (at, object) in objects.iter().enumerate() {
        writeln!(table, "{:010} 00000 n ", pdf.len()).expect("write");
        write!(pdf, "{} 0 obj\n{object}\nendobj\n", at.saturating_add(1)).expect("write");
    }
    let start = pdf.len();
    write!(
        pdf,
        "{table}trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n",
        objects.len().saturating_add(1)
    )
    .expect("write");
    let file = tempfile::Builder::new()
        .suffix(".pdf")
        .tempfile()
        .expect("a file");
    std::fs::write(file.path(), pdf).expect("write");
    file
}

fn opened(file: &tempfile::NamedTempFile) -> Window {
    let mut window =
        Window::open(file.path(), None, viewer_host::policy::Words::default()).expect("open");
    window.resize(1400, 700, 1.0).expect("resize");
    window
}

/// What is told once it satisfies `like`.
fn told(window: &mut Window, like: impl Fn(&Accessible) -> bool) -> Accessible {
    let began = Instant::now();
    loop {
        let read = window.accessible();
        if like(&read) {
            return read;
        }
        assert!(
            began.elapsed() < Duration::from_mins(1),
            "it says {:?}",
            named(&read)
        );
        window.tick();
        let _ = window.take_owed();
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn named(read: &Accessible) -> Vec<(Kind, String)> {
    read.told()
        .elements()
        .iter()
        .map(|element| (element.kind, element.name.clone()))
        .collect()
}

fn of(read: &Accessible, kind: Kind, name: &str) -> usize {
    read.told()
        .elements()
        .iter()
        .position(|element| element.kind == kind && element.name == name)
        .unwrap_or_else(|| unreachable!("no {kind:?} {name:?} in {:?}", named(read)))
}

fn has(read: &Accessible, name: &str) -> bool {
    read.told()
        .elements()
        .iter()
        .any(|element| element.name == name)
}

/// A tagged page is told in the order of its structure, each element by what it says, with the field by
/// its `/TU` (§14.9.3) and its value.
#[test]
fn a_tagged_page_is_told_as_its_structure_states_it() {
    let file = written(true);
    let mut window = opened(&file);
    let read = told(&mut window, |read| has(read, "Harbour lights"));
    assert_eq!(
        named(&read),
        [
            (Kind::Page, "page 1 of 2"),
            (Kind::Group, ""),
            (Kind::Heading, "Harbour lights"),
            (Kind::Paragraph, "They burn, as the list says."),
            (Kind::Link, "the list"),
            (Kind::TextField, "Your name"),
        ]
        .map(|(kind, name)| (kind, name.to_owned()))
    );
    let heading = read.numbers(2).expect("the heading");
    assert_eq!((heading.level, heading.parent), (1, 1));
    assert_ne!(heading.flags & Accessible::PLACED, 0);
    let text = read.text(0, AccessibleTextKind::Text).expect("the page's");
    assert_eq!(text, "Harbour lights\nThey burn, as the list says.\nAda");
    assert_eq!(
        read.starts(0, AccessibleUnitKind::Paragraph),
        Ok(vec![0, 15, 44])
    );
    assert_eq!((heading.text_from, heading.text_to), (0, 14));
    assert_eq!(read.text(5, AccessibleTextKind::Value), Ok("Ada"));
    let link = read.numbers(4).expect("the link");
    assert_ne!(link.flags & Accessible::PRESSES, 0);
    assert_eq!(link.flags & Accessible::REPEATED, 0);
    assert_eq!(
        read.text(4, AccessibleTextKind::Description),
        Ok("leads to page 2")
    );
    assert_eq!(
        read.text(2, AccessibleTextKind::Value),
        Err(Status::NoAnswer)
    );
    assert_eq!(
        read.text(6, AccessibleTextKind::Name),
        Err(Status::OutOfRange)
    );
}

/// A press on the link turns the page, after which what was read stands no longer and the second page is
/// told.
#[test]
fn a_pressed_link_turns_the_page_and_the_new_page_is_told() {
    let file = written(true);
    let mut window = opened(&file);
    let read = told(&mut window, |read| has(read, "Harbour lights"));
    assert!(window.still_tells(&read));
    let heading = of(&read, Kind::Heading, "Harbour lights");
    assert_eq!(
        window.accessible_act(&read, heading, AccessibleActKind::Press),
        Err(Status::NoAnswer),
        "a heading does nothing"
    );
    let link = of(&read, Kind::Link, "the list");
    window
        .accessible_act(&read, link, AccessibleActKind::Press)
        .expect("the press");
    assert!(!window.still_tells(&read));
    let second = told(&mut window, |read| has(read, "The list"));
    assert_eq!(named(&second)[0], (Kind::Page, "page 2 of 2".to_owned()));
    assert!(!has(&second, "Harbour lights"));
    // What was told of the first page is not done on the second.
    assert_eq!(
        window.accessible_act(&read, heading, AccessibleActKind::Show),
        Err(Status::NoAnswer)
    );
}

/// A page without a structure says so first, in the sentence every window says, and then its text and its
/// field.
#[test]
fn an_untagged_page_says_that_it_is_one() {
    let file = written(false);
    let mut window = opened(&file);
    let read = told(&mut window, |read| {
        read.text(0, AccessibleTextKind::Text)
            .is_ok_and(|text| text.contains("Harbour"))
    });
    let elements = named(&read);
    assert_eq!(elements[1].0, Kind::Words);
    assert!(
        elements[1]
            .1
            .starts_with("this document states no logical structure"),
        "{elements:?}"
    );
    assert!(has(&read, "Your name"));
}
