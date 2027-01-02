//! The panel the window opens a document on (ADR 5333): `viewer_host::panel::Tab::at_opening`'s
//! rule (ADR 5317). Built on a display, under `Xvfb` in the gates.

use crate::scratch_dir::ScratchFile;

use gtk4::prelude::*;
use viewer_host::panel::Tab;

use super::chrome_tests::{a_window_on, turn_until};
use super::panels::notebook_page;
use super::print_losses_tests::written;

/// One page of 300 by 200 points, a §12.3.3 outline of one item, and `catalog` written into the
/// catalog — Table 29's `/PageMode`, §12.3.5's `/Collection`, or nothing.
fn a_document(name: &str, catalog: &str) -> ScratchFile {
    let catalog = format!("<< /Type /Catalog /Pages 2 0 R /Outlines 4 0 R{catalog} >>");
    let bytes = written(&[
        &catalog,
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] >>",
        "<< /Type /Outlines /First 5 0 R /Last 5 0 R /Count 1 >>",
        "<< /Title (Opening) /Parent 4 0 R /Dest [3 0 R /Fit] >>",
    ]);
    ScratchFile::holding("viewer-gtk-opening-panel", &format!("{name}.pdf"), bytes)
}

/// The panel the window is showing on `document` once it has opened, where it shows one.
fn opens_on(document: &std::path::Path) -> Option<Tab> {
    let host = a_window_on(document);
    let host = host.borrow();
    shown(&host)
}

/// The panel `host` is showing, where it shows one.
fn shown(host: &super::Host) -> Option<Tab> {
    host.ui.split.start_child()?;
    let page = host.ui.tabs.current_page()?;
    Tab::ALL
        .iter()
        .copied()
        .find(|tab| notebook_page(*tab) == page)
}

/// `catalog`'s document, opened, shows `expected`.
fn opens(name: &str, catalog: &str, expected: Option<Tab>) {
    let document = a_document(name, catalog);
    let shown = opens_on(&document);
    let _ = std::fs::remove_file(&document);
    assert_eq!(shown, expected, "the {name} document opens on {expected:?}");
}

/// Table 29's default `UseNone`: "\[n]either document outline nor thumbnail images visible" — and
/// no other panel, since the document names none.
#[gtk4::test]
fn a_document_that_asks_for_no_panel_opens_with_none() {
    opens("none", "", None);
}

/// Table 29's `UseOutlines`: "\[d]ocument outline visible".
#[gtk4::test]
fn use_outlines_opens_on_the_contents_panel() {
    opens("outlines", " /PageMode /UseOutlines", Some(Tab::Contents));
}

/// Table 29's `UseThumbs`: "\[t]humbnail images visible".
#[gtk4::test]
fn use_thumbs_opens_on_the_pages_panel() {
    opens("thumbs", " /PageMode /UseThumbs", Some(Tab::Pages));
}

/// §12.3.5's collection under Table 153's default `/View` `D` opens on the files panel.
#[gtk4::test]
fn a_collection_opens_on_the_files_panel() {
    opens(
        "collection",
        " /Collection << /Type /Collection >>",
        Some(Tab::Files),
    );
}

/// Table 153's `H`: "the collection view shall be initially hidden".
#[gtk4::test]
fn a_collection_whose_view_is_h_opens_with_no_panel() {
    opens(
        "collection-hidden",
        " /Collection << /Type /Collection /View /H >>",
        None,
    );
}

/// A `/PageMode` that names a panel is taken before the collection's files — the choice ADR 5317
/// states, since the standard ranks neither.
#[gtk4::test]
fn a_page_mode_naming_a_panel_comes_before_the_collection() {
    opens(
        "collection-outlines",
        " /PageMode /UseOutlines /Collection << /Type /Collection >>",
        Some(Tab::Contents),
    );
}

/// **A reopen of the document in front stops the preparation started for it** (ADR 6845): the
/// core replaces what was open under the identity, so the window drops the answer it was waiting
/// for and raises the preparation's flag before the core handles the open. The preparation is
/// started here rather than read from the join's, which the main loop the window was turned on may
/// already have taken.
#[gtk4::test]
fn a_reopen_stops_the_preparation_of_the_document_it_replaces() {
    if super::hearing::is_only_here("the worker prepares its own document") {
        return;
    }
    let document = a_document("reopen", "");
    let host = a_window_on(&document);
    let mut host = host.borrow_mut();
    let reopen = || viewer_core::Command::Open {
        id: viewer_host::native_window::DOCUMENT,
        bytes: pdf_syntax::FileBytes::on_disk(&document).expect("the document is on disk"),
        password: None,
        fragment: None,
    };
    host.dispatch(reopen());
    host.prepare();
    let stop = host
        .state
        .preparing
        .as_ref()
        .map(viewer_host::Preparing::stopper)
        .expect("a document just opened has its outline and page tree to read");
    host.dispatch(viewer_core::Command::Close(viewer_core::DocumentId(99)));
    assert!(
        !stop.raised(),
        "a close of another document leaves it running"
    );
    host.dispatch(reopen());
    let _ = std::fs::remove_file(&document);
    assert!(host.state.preparing.is_none(), "the answer is dropped");
    assert!(stop.raised(), "and the preparation is told");
}

/// §12.3.5.1's Table 158 gives a collection's files the whole window under `/Direction` `N`, and a
/// window that shows neither the files nor the page shows nothing: put away, they leave the page
/// (ADR 9772).
#[gtk4::test]
fn files_that_have_the_whole_window_give_the_page_back_when_put_away() {
    let document = a_document(
        "whole-window",
        " /Collection << /Type /Collection /Split << /Type /CollectionSplit /Direction /N >> >>",
    );
    let host = a_window_on(&document);
    let _ = std::fs::remove_file(&document);
    let mut host = host.borrow_mut();
    let halves = |host: &super::Host| {
        (
            host.ui.split.start_child().is_some(),
            host.ui.split.end_child().is_some(),
        )
    };
    assert_eq!(halves(&host), (true, false), "the files have the window");
    host.panel_wanted = false;
    host.apply_chrome();
    assert_eq!(halves(&host), (false, true), "and now the page");
    host.panel_wanted = true;
    host.apply_chrome();
    assert_eq!(halves(&host), (true, false));
}

/// Table 147's `/NonFullScreenPageMode`, "how to display the document on exiting full-screen
/// mode": the panel it names is shown when full screen ends, and none where it names none.
#[gtk4::test]
fn leaving_full_screen_shows_the_panel_the_document_asks_for_then() {
    for (mode, expected) in [("UseOutlines", Some(Tab::Contents)), ("UseNone", None)] {
        let document = a_document(
            &format!("leaves-{mode}"),
            &format!(
                " /PageMode /FullScreen /ViewerPreferences << /NonFullScreenPageMode /{mode} >>"
            ),
        );
        let host = a_window_on(&document);
        let _ = std::fs::remove_file(&document);
        let mut host = host.borrow_mut();
        if !host.state.presenting.full_screen() {
            host.present_or_stop();
        }
        assert!(host.state.presenting.full_screen());
        assert_eq!(shown(&host), None, "no other window in full screen");
        // What the reader had open before does not stand in the way of what the document states.
        host.panel_wanted = mode == "UseNone";
        host.present_or_stop();
        assert_eq!(shown(&host), expected, "{mode}");
    }
}

/// A list with nothing in it keeps its place, dimmed, and its tip says why; one with something in it is
/// neither (ADR 11250).
#[gtk4::test]
fn an_empty_list_is_dimmed_and_its_tip_says_why() {
    let document = a_document("dimmed", " /PageMode /UseOutlines");
    let host = a_window_on(&document);
    let _ = std::fs::remove_file(&document);
    turn_until(&host, "listed the outline", |host| {
        said_of(host, Tab::Contents).is_none()
    });
    let host = host.borrow();
    assert_eq!(said_of(&host, Tab::Pages), None);
    assert_eq!(said_of(&host, Tab::Document), None);
    assert_eq!(
        said_of(&host, Tab::Layers).as_deref(),
        Some("No layers in this document.")
    );
}

/// Why the name of `tab`'s list is dimmed, where it is.
fn said_of(host: &super::Host, tab: Tab) -> Option<String> {
    let slot = host.ui.slots.get(tab.index())?;
    let name = host.ui.tabs.tab_label(slot)?;
    let tip = name.tooltip_text().map(String::from);
    assert_eq!(name.has_css_class("dim-label"), tip.is_some());
    tip
}

#[path = "../../../../tools/conformance/test-support/files_everywhere.rs"]
mod files_everywhere;

/// Every file the document carries is listed once the list of files is in sight, and the document is not
/// gone through before (ADR 11687). A document in a worker keeps the shorter list: nothing asks the worker to
/// go through it (`NativeWindow::look_for_every_file`).
#[gtk4::test]
fn every_file_is_listed_once_the_list_of_files_is_in_sight() {
    let document = ScratchFile::holding(
        "viewer-gtk-opening-panel",
        "every-file.pdf",
        files_everywhere::bytes(),
    );
    let host = a_window_on(&document);
    turn_until(&host, "showed the first page", |host| {
        host.state.presented && host.state.preparing.is_none()
    });
    assert_eq!(listed(&host.borrow()), 1, "nobody saw the list");
    host.borrow_mut()
        .window_act(viewer_host::WindowAct::ShowPanel(Tab::Files));
    let all = if matches!(host.borrow().state.viewer, viewer_seat::Seat::Here(_)) {
        files_everywhere::EVERY_NAME.len()
    } else {
        1
    };
    turn_until(&host, "found every file", |host| listed(host) == all);
}

/// How many files the document in front is said to carry.
fn listed(host: &super::Host) -> usize {
    match host.state.viewer.query(viewer_core::Query::Attachments) {
        viewer_core::Answer::Attachments(files) => files.len(),
        _ => 0,
    }
}
