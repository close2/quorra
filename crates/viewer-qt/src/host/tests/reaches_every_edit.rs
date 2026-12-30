//! Every edit the core offers, reached from the window's menu, and a file dropped on the window
//! (review 2392-Q08 and Q12; ADRs 4147 to 4149). Drives the Qt host's Rust callbacks without a
//! `QApplication`, as a menu entry's `triggered`, a dialogue's answer and `dropEvent` call them.

use viewer_core::{Answer, Query};
use viewer_host::Files;
use viewer_host::menu::{Does, ENTRIES};
use viewer_host::native_window::NativeWindow as _;

use super::super::Host;
use super::{committed, opened, untitled};

/// The menu entry that asks for `files`' dialogue.
fn files_entry(files: Files) -> usize {
    ENTRIES
        .iter()
        .position(|entry| entry.does == Does::Files(files))
        .unwrap_or_else(|| panic!("the menus carry no entry for {files:?}"))
}

/// The menu entry whose label is `label`.
fn labelled(label: &str) -> usize {
    ENTRIES
        .iter()
        .position(|entry| entry.label == label)
        .unwrap_or_else(|| panic!("the menus carry no {label:?} entry"))
}

/// The names `Query::Attachments` lists now.
fn attached(host: &Host) -> Vec<String> {
    match host.state.viewer.query(Query::Attachments) {
        Answer::Attachments(files) => files.into_iter().map(|file| file.name).collect(),
        other => panic!("Query::Attachments answered {other:?}"),
    }
}

/// Whether the document has an edit the save would write (`Query::Dirty`).
fn edited(host: &Host) -> bool {
    matches!(host.state.viewer.query(Query::Dirty), Answer::Dirty(true))
}

/// A file of this test's own, in a folder of its own, to attach.
fn a_file(name: &str) -> std::path::PathBuf {
    let folder = std::env::temp_dir().join(format!("qt-reaches-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a temporary folder");
    let path = folder.join(name);
    std::fs::write(&path, b"what the reader attached").expect("the file is written");
    path
}

/// **§7.11.4's file goes into the document from the menus and comes out again**: the entry
/// asks for a chooser, the chooser's answer is attached, and the removal's list offers it and
/// removes it. Before ADR 4147 no method of `Host` could produce `Edit::Attach` or `Edit::Detach`.
#[test]
fn a_file_is_attached_to_the_document_and_removed_from_the_menu() {
    let mut host = opened(&committed());
    let path = a_file("notes.txt");
    host.choose_command(files_entry(Files::AttachToDocument));
    assert_eq!(host.take_update().files, 1, "the entry asks for a chooser");
    host.attach_chosen(path.to_str().expect("a UTF-8 path"), false);
    assert!(attached(&host).contains(&"notes.txt".to_owned()));

    host.choose_command(files_entry(Files::Detach));
    assert_eq!(host.take_update().files, 3, "the entry asks for the list");
    assert!(host.detach_names().contains(&"notes.txt".to_owned()));
    host.detach_chosen("notes.txt");
    assert!(!attached(&host).contains(&"notes.txt".to_owned()));
    std::fs::remove_dir_all(path.parent().expect("the folder")).expect("the folder is removed");
}

/// **A file goes into the document its dialogue was opened over**, and into no other whose tab came
/// to the front while the dialogue was up (ADR 9993): `QFileDialog` runs an event loop of its own.
#[test]
fn a_file_chosen_for_one_document_is_attached_to_no_other() {
    let path = a_file("meant-for-the-first.txt");
    let second = path.with_file_name("second.pdf");
    let first = path.with_file_name("first.pdf");
    for document in [&first, &second] {
        std::fs::write(document, untitled()).expect("the document is written");
    }
    let mut host = opened(&first);
    host.state
        .arrivals
        .wait(viewer_host::Named::file(second), true);
    host.open_the_next();
    super::drawn(&mut host);
    assert_eq!(host.documents().len(), 2, "control: two documents");
    for (files, to_page) in [
        (Files::AttachToDocument, false),
        (Files::AttachToPage, true),
    ] {
        host.choose_document(0);
        super::drawn(&mut host);
        host.choose_command(files_entry(files));
        host.choose_document(1);
        super::drawn(&mut host);
        host.attach_chosen(path.to_str().expect("a UTF-8 path"), to_page);
        assert!(!edited(&host), "the second was asked for nothing");
        assert_eq!(host.status(), viewer_host::attaching::ASKED_OF_ANOTHER);
    }
    std::fs::remove_dir_all(path.parent().expect("the folder")).expect("the folder is removed");
}

/// §12.5.6.15's file goes where the next press on the page is, and that press selects nothing.
#[test]
fn a_file_is_attached_to_the_page_where_the_next_press_is() {
    let mut host = opened(&committed());
    let path = a_file("page.txt");
    host.choose_command(files_entry(Files::AttachToPage));
    assert_eq!(host.take_update().files, 2, "the entry asks for a chooser");
    host.attach_chosen(path.to_str().expect("a UTF-8 path"), true);
    assert!(
        !edited(&host),
        "nothing is attached before the press places it"
    );
    host.pointer(400.0, 300.0, 1);
    host.pointer(400.0, 300.0, 3);
    // §12.5.6.15's file is the annotation's rather than the tree's, so it is in the edit log
    // rather than in `Query::Attachments`' list.
    assert!(
        edited(&host),
        "the press placed the file: {}",
        host.status()
    );
    std::fs::remove_dir_all(path.parent().expect("the folder")).expect("the folder is removed");
}

/// **§12.5.6.6's annotation is drawn as a rectangle and typed into**, and a press on it later goes
/// back into it. Before ADR 4148 `t` answered that this host could not draw one.
#[test]
fn a_free_text_annotation_is_drawn_typed_and_retyped() {
    let mut host = opened(&committed());
    host.choose_command(labelled("Text Box"));
    host.pointer(300.0, 200.0, 1);
    host.pointer(420.0, 260.0, 2);
    host.pointer(500.0, 320.0, 3);
    assert!(host.take_update().free_text, "the editor is asked for");
    assert_eq!(
        host.free_text().text,
        "",
        "a rectangle just drawn says nothing"
    );
    host.set_free_text("what the reader wrote");
    match host
        .state
        .viewer
        .query(Query::FreeTextAt { at: (400.0, 260.0) })
    {
        Answer::FreeText { text, .. } => assert_eq!(text, "what the reader wrote"),
        other => panic!("Query::FreeTextAt answered {other:?}"),
    }
    host.pointer(400.0, 260.0, 1);
    host.pointer(400.0, 260.0, 3);
    assert!(
        host.take_update().free_text,
        "a press on it opens the editor"
    );
    assert_eq!(host.free_text().text, "what the reader wrote");
    // Every change is the box's at once, and the end of the typing loses none of them (ADR 11313).
    host.set_free_text("what the reader wrote,");
    host.set_free_text("what the reader wrote, and more");
    host.end_free_text();
    assert!(!host.free_text().stands, "the editor is asked away");
    host.pointer(400.0, 260.0, 1);
    host.pointer(400.0, 260.0, 3);
    assert_eq!(host.free_text().text, "what the reader wrote, and more");
    // A press beside the box ends the typing too.
    host.pointer(100.0, 100.0, 1);
    host.pointer(100.0, 100.0, 3);
    assert!(
        !host.free_text().stands,
        "a press beside it ends the typing"
    );
}

/// Enter with the *Text Box* tool in the hand puts a box in the middle of the page, and a second goes
/// below the first (ADR 11313).
#[test]
fn a_text_box_is_made_by_key() {
    let mut host = opened(&committed());
    let enter = 0x0100_0004;
    host.key(enter, false, false, false);
    assert!(!host.take_update().free_text, "no tool, no box");
    let mut made = Vec::new();
    for _ in 0..2 {
        host.choose_command(labelled("Text Box"));
        host.key(enter, false, false, false);
        assert!(host.take_update().free_text, "the box is typed into");
        let placed = host.free_text();
        assert!(placed.stands, "{}", host.status());
        made.push((placed.x, placed.y, placed.height));
    }
    let [(x, y, height), (second_x, second_y, _)] = made[..] else {
        panic!("two boxes");
    };
    assert!((x - second_x).abs() < 0.5, "{x} {second_x}");
    assert!(second_y >= y + height, "the second hides the first");
}

/// **A dropped file opens beside the document; a dropped address is refused by name** (review
/// 2392-Q12, ADR 4149), and opening the next document is `open_chosen`'s, so both arrive the way a
/// chosen file does.
#[test]
fn a_dropped_file_opens_and_a_dropped_address_is_refused() {
    let mut host = opened(&committed());
    let document = committed()
        .canonicalize()
        .expect("the committed document exists");
    host.dropped("https://example.com/a.pdf");
    assert!(
        host.status().contains("fetches nothing"),
        "{}",
        host.status()
    );
    assert_eq!(host.documents().len(), 1, "nothing was opened");
    let uri = format!(
        "file://{}",
        document.to_str().expect("a UTF-8 path").replace(' ', "%20")
    );
    host.dropped(&uri);
    assert_eq!(host.documents().len(), 2, "{}", host.status());
}
