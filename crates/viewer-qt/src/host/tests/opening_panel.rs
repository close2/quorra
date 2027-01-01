//! The panel the Qt window opens a document on, by the rule of every window
//! (`viewer_host::panel::Tab::at_opening`), and whose choice it is afterwards (ADR 9772).

use viewer_host::Tab;

use super::super::Host;
use super::{opened, written};

/// A window on one page whose catalog states `catalog` besides.
fn window_on(name: &str, catalog: &str) -> Host {
    let catalog = format!("<< /Type /Catalog /Pages 2 0 R {catalog} >>");
    let path = std::env::temp_dir().join(format!(
        "viewer-qt-opening-panel-{}-{name}.pdf",
        std::process::id()
    ));
    let bytes = written(&[
        &catalog,
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] >>",
    ]);
    std::fs::write(&path, bytes).expect("the temporary directory takes a test's document");
    let host = opened(&path);
    let _ = std::fs::remove_file(&path);
    host
}

/// Table 29's modes, and §12.3.5's collection where the mode names no panel.
#[test]
fn a_document_opens_on_the_panel_it_asks_for_and_on_none_where_it_asks_for_none() {
    for (name, catalog, asked) in [
        ("none", "", None),
        ("outlines", "/PageMode /UseOutlines", Some(Tab::Contents)),
        (
            "collection",
            "/Collection << /Type /Collection >>",
            Some(Tab::Files),
        ),
        (
            "hidden",
            "/Collection << /Type /Collection /View /H >>",
            None,
        ),
    ] {
        let mut host = window_on(name, catalog);
        assert_eq!(host.chrome().other_windows, asked.is_some(), "{name}");
        let place = asked.map_or(-1, |tab| {
            i32::try_from(tab.index()).expect("one of eight panels")
        });
        assert_eq!(host.panel_wanted(), place, "{name}");
    }
}

/// A document's request is answered once, so the panel put away and brought back is the one the
/// reader had.
#[test]
fn a_panel_put_away_and_brought_back_is_the_readers() {
    let mut host = window_on("asked-once", "/PageMode /UseOutlines");
    assert_eq!(host.panel_wanted(), 0, "the outline, as it opens");
    for shown in [false, true] {
        host.key(0x4f, false, false, false);
        assert_eq!(host.chrome().other_windows, shown);
        assert_eq!(host.panel_wanted(), -1, "nothing asks for another tab");
    }
}

/// Table 147's `/NonFullScreenPageMode`, "how to display the document on exiting full-screen
/// mode": the panel it names is shown when full screen ends, and none where it names none.
#[test]
fn leaving_full_screen_shows_the_panel_the_document_asks_for_then() {
    for (mode, asked) in [("UseOutlines", Some(Tab::Contents)), ("UseNone", None)] {
        let mut host = window_on(
            &format!("leaves-{mode}"),
            &format!(
                "/PageMode /FullScreen /ViewerPreferences << /NonFullScreenPageMode /{mode} >>"
            ),
        );
        if !host.chrome().full_screen {
            host.present_or_stop();
        }
        assert!(host.chrome().full_screen);
        assert!(
            !host.chrome().other_windows,
            "no other window in full screen"
        );
        // What the reader had open before does not stand in the way of what the document states.
        host.panel_shown = asked.is_none();
        host.present_or_stop();
        assert_eq!(host.chrome().other_windows, asked.is_some(), "{mode}");
        let place = asked.map_or(-1, |tab| {
            i32::try_from(tab.index()).expect("one of eight panels")
        });
        assert_eq!(host.panel_wanted(), place, "{mode}");
    }
}

/// The outline is read beside page one, and its list is judged when it is there: dimmed, with the reason,
/// where the document has none (ADR 11250).
#[test]
fn an_outline_read_beside_page_one_is_judged_when_it_is_there() {
    let mut host = window_on("judged", "");
    let place = u8::try_from(Tab::Contents.index()).expect("one of eight panels");
    while host.state.preparing.is_some() {
        std::thread::yield_now();
        host.take_the_preparation();
    }
    assert_ne!(host.panel_empty(place), "");
}

#[path = "../../../../../tools/conformance/test-support/files_everywhere.rs"]
mod files_everywhere;

/// Every file the document carries is listed once the list of files is in sight, and the document is not
/// gone through before (ADR 11687).
#[test]
fn every_file_is_listed_once_the_list_of_files_is_in_sight() {
    let path =
        std::env::temp_dir().join(format!("viewer-qt-every-file-{}.pdf", std::process::id()));
    std::fs::write(&path, files_everywhere::bytes()).expect("the document is written");
    let mut host = opened(&path);
    let _ = std::fs::remove_file(&path);
    super::drawn(&mut host);
    host.painted(0, 0);
    super::drawn(&mut host);
    assert!(!host.state.viewer.wants_a_preparation());
    assert_eq!(listed(&host), 1, "nobody saw the list");
    host.show_panel(Tab::Files);
    host.panel_turned_to(Tab::Files.index());
    super::drawn(&mut host);
    assert_eq!(listed(&host), files_everywhere::EVERY_NAME.len());
}

/// How many files the document in front is said to carry.
fn listed(host: &Host) -> usize {
    match host.state.viewer.query(viewer_core::Query::Attachments) {
        viewer_core::Answer::Attachments(files) => files.len(),
        _ => 0,
    }
}
