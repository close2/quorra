//! A file this reader read in part is said to be, once a document for each bound (ADR 9717).
//!
//! ISO 32000-2 sets no limit on what each fixture here states too much of, so none of them breaks
//! a clause: the bound is the reader's, and the sentence names it, says what lies past it was not
//! read, and does not say the file departs from anything.
#![expect(
    clippy::arithmetic_side_effects,
    reason = "small fixed fixtures and exact cross-reference offsets"
)]
use std::fmt::Write as _;

use viewer_core::{Command, DocumentId, Event, PageTarget, Viewer};

/// A file of `bodies`, numbered from 1, the first its catalog.
fn file(bodies: &[String]) -> Vec<u8> {
    let mut bytes = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, body) in bodies.iter().enumerate() {
        offsets.push(bytes.len());
        let _ = write!(bytes, "{} 0 obj\n{body}\nendobj\n", index + 1);
    }
    let xref_at = bytes.len();
    let size = offsets.len() + 1;
    let _ = write!(bytes, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in offsets {
        let _ = writeln!(bytes, "{offset:010} 00000 n ");
    }
    let _ = write!(
        bytes,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    bytes.into_bytes()
}

/// A stream object's body.
fn stream(entries: &str, data: &str) -> String {
    format!(
        "<< {entries} /Length {} >>\nstream\n{data}\nendstream",
        data.len()
    )
}

/// A document of one page: its content stream is object 4, `resources` fill the page's
/// `/Resources`, and `more` are the objects from number 5 on.
fn one_page(content: String, resources: &str, more: Vec<String>) -> Vec<u8> {
    let mut bodies = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 90 90] /Resources << {resources} >> \
             /Contents 4 0 R >>"
        ),
        content,
    ];
    bodies.extend(more);
    file(&bodies)
}

/// Every sentence said opening `bytes` and carrying out `then`, in order.
fn said(bytes: Vec<u8>, then: Vec<Command>) -> Vec<String> {
    let mut viewer = Viewer::new(800, 600, 1.0);
    let open = Command::Open {
        id: DocumentId(1),
        bytes: bytes.into(),
        password: None,
        fragment: None,
    };
    let mut notes = Vec::new();
    for command in std::iter::once(open).chain(then) {
        for event in viewer.handle(command) {
            if let Event::Reported { notes: said, .. } = event {
                notes.extend(said);
            }
        }
    }
    notes
}

/// Asserts that of `notes` exactly one names `bound`, that it says something was not read, and
/// that it does not blame the file.
fn said_once(notes: &[String], bound: &str) {
    let named: Vec<&String> = notes.iter().filter(|note| note.contains(bound)).collect();
    assert_eq!(named.len(), 1, "{bound}: {notes:#?}");
    assert!(
        named
            .iter()
            .all(|note| note.contains("not read") && !note.contains("departs from")),
        "{named:?}"
    );
}

/// Two pages at the root and a third 1 100 levels below it: the third is not reached, and the
/// person is told so once, not again at the second page.
#[test]
fn a_page_tree_deeper_than_the_bound_is_said_once() {
    const LEVELS: usize = 1100;
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 90 90] >>";
    let mut bodies = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 >>".to_owned(),
        page.to_owned(),
        page.to_owned(),
    ];
    for level in 0..LEVELS {
        let parent = if level == 0 { 2 } else { level + 4 };
        bodies.push(format!(
            "<< /Type /Pages /Parent {parent} 0 R /Kids [{} 0 R] /Count 1 >>",
            level + 6
        ));
    }
    bodies.push(format!(
        "<< /Type /Page /Parent {} 0 R /MediaBox [0 0 90 90] >>",
        LEVELS + 4
    ));
    let notes = said(file(&bodies), vec![Command::GoTo(PageTarget::Next)]);
    said_once(&notes, "model/page-tree-depth");
}

/// A page whose `/Contents` stands behind 75 references draws nothing, and the person is told why.
#[test]
fn a_reference_chain_past_the_bound_is_said() {
    let chain = (6..80_u32).map(|next| format!("{next} 0 R"));
    let more = chain.chain([stream("", "0 0 9 9 re f")]).collect();
    let notes = said(one_page("5 0 R".to_owned(), "", more), Vec::new());
    said_once(&notes, "syntax/reference-chain-depth");
}

/// A property list's array past the elements this reader keeps, and one nested past its depth.
#[test]
fn a_content_value_past_a_bound_is_said() {
    let wide = format!("/A << /K [{}] >> BDC EMC", "0 ".repeat(65_537));
    let notes = said(one_page(stream("", &wide), "", Vec::new()), Vec::new());
    said_once(&notes, "model/content-array-elements");

    let deep = format!("/A << /K {}{} >> BDC EMC", "[".repeat(12), "]".repeat(12));
    let notes = said(one_page(stream("", &deep), "", Vec::new()), Vec::new());
    said_once(&notes, "model/content-object-depth");
}

/// A font whose `/ToUnicode` builds on a chain of six `/UseCMap`s, and one whose map states more
/// ranges than this reader keeps: what is copied and searched is not all the file stated.
#[test]
fn a_to_unicode_past_a_bound_is_said() {
    let shown = || stream("", "BT /F 9 Tf 9 9 Td (a) Tj ET");
    let font = "/Font << /F << /Type /Font /Subtype /Type1 /BaseFont /Helvetica /ToUnicode 5 0 R \
                >> >>";
    let map = "1 begincodespacerange <00> <FF> endcodespacerange 1 beginbfchar <61> <0062> \
               endbfchar";
    let mut maps: Vec<String> = (6..12_u32)
        .map(|base| stream(&format!("/Type /CMap /UseCMap {base} 0 R"), map))
        .collect();
    maps.push(stream("/Type /CMap", map));
    let notes = said(one_page(shown(), font, maps), Vec::new());
    said_once(&notes, "font/cmap-chain-depth");

    let mut wide = String::from("1 begincodespacerange <000000> <FFFFFF> endcodespacerange\n");
    let _ = writeln!(wide, "16400 beginbfrange");
    for at in 0..16_400_u32 {
        let _ = writeln!(wide, "<{:06X}> <{:06X}> <0041>", at * 4, at * 4 + 1);
    }
    wide.push_str("endbfrange");
    let notes = said(one_page(shown(), font, vec![stream("", &wide)]), Vec::new());
    said_once(&notes, "font/to-unicode-ranges");
}

/// A bound the page's own report already says in its own words is not said a second time: an
/// inline image whose dictionary nests past the reader's depth is named by the page.
#[test]
fn a_bound_the_page_already_says_is_not_said_twice() {
    let image = format!(
        "BI /W 1 /H 1 /BPC 8 /CS /G /D {}{} ID x EI",
        "[".repeat(600),
        "]".repeat(600)
    );
    let notes = said(one_page(stream("", &image), "", Vec::new()), Vec::new());
    assert!(
        notes.iter().any(|note| note.contains("<inline>")),
        "{notes:#?}"
    );
    assert!(
        notes
            .iter()
            .all(|note| !note.contains("model/inline-image-value")),
        "{notes:#?}"
    );
}

/// A name dictionary of `entries` names in the tree under `key`, each leading to `value`.
fn named(key: &str, entries: usize, value: &str, more: Vec<String>) -> Vec<u8> {
    let mut names = String::new();
    for index in 0..entries {
        let _ = write!(names, "({index:05}) {value} ");
    }
    let mut bodies = vec![
        format!("<< /Type /Catalog /Pages 2 0 R /Names << /{key} << /Names [{names}] >> >> >>"),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 90 90] >>".to_owned(),
    ];
    bodies.extend(more);
    file(&bodies)
}

/// A list of embedded files, and the document-level scripts, that end at this program's bound: a
/// person who scrolls to the end of the files is otherwise shown part of them as all (ADR 10604).
#[test]
fn a_list_past_its_bound_is_said() {
    let specification = "<< /Type /Filespec /F (a) /EF << /F 5 0 R >> >>".to_owned();
    let files = |entries| {
        named(
            "EmbeddedFiles",
            entries,
            "4 0 R",
            vec![specification.clone(), stream("/Type /EmbeddedFile", "a")],
        )
    };
    said_once(
        &said(files(4097), vec![Command::Report]),
        "model/listed-files",
    );
    let whole = said(files(4096), vec![Command::Report]);
    assert!(
        !whole.iter().any(|note| note.contains("model/listed-files")),
        "the bound itself is listed whole"
    );

    let scripts = named(
        "JavaScript",
        1025,
        "4 0 R",
        vec!["<< /S /JavaScript /JS (go\\(\\);) >>".to_owned()],
    );
    said_once(
        &said(scripts, vec![Command::Presented]),
        "model/document-scripts",
    );
}
