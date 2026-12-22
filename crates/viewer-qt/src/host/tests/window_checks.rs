//! The C++ half checked from inside a window on Qt's offscreen platform (review 2392).
//!
//! The rest of this suite drives `Host` with no `QApplication`; these four findings live in
//! `window.cpp`, so the window is built for real and `window_checks` reports what it found there.

use super::{committed, opened, written};
use std::sync::{Mutex, MutexGuard, PoisonError};

/// Held while a test builds a real window. Each bridge call constructs its own `QApplication`,
/// and Qt admits one per process: two of this module's tests on the harness's parallel threads
/// construct two at once and deadlock; one after the other they finish in half a second.
static ONE_APPLICATION_AT_A_TIME: Mutex<()> = Mutex::new(());

/// The window lock, taken whole even after a test that held it failed: the lock guards no data,
/// only the order, so a poisoned guard is as good as a clean one.
fn one_application_at_a_time() -> MutexGuard<'static, ()> {
    ONE_APPLICATION_AT_A_TIME
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

/// 2392-Q01, Q02, Q05, Q11 and Q12, each a sentence when it fails: a field destroyed while its
/// chooser is open is not written to; a sentence quoting a document is shown as the characters it
/// is; a right or a middle button presses nothing; the toolbar's buttons have names (ADRs
/// 4043–4046); a dropped file opens and a dropped web address is refused by name (ADR 4149).
/// And a question or a password prompt whose turn comes while the host is in use goes up when it is
/// free, where a script's question withdrawn by then does not (ADR 9741).
#[test]
fn the_window_holds_no_dead_field_and_reads_no_document_as_markup() {
    // Canonical, because a file dialogue reads `..` in a selected name as a name of its own.
    let document = committed()
        .canonicalize()
        .expect("the committed document exists");
    let host = opened(&document);
    let _window = one_application_at_a_time();
    let failed = crate::bridge::ffi::window_checks(
        Box::new(host),
        document
            .to_str()
            .expect("the committed document's path is UTF-8"),
    );
    assert!(failed.is_empty(), "{failed:#?}");
}

/// Table 147's `/HideMenubar` hides the key table's command menus and leaves the reader's levels:
/// "\[a] flag specifying whether to hide the interactive PDF processor's menu bar when the
/// document is active" is obeyed over the commands, every one still on its key, and the menus
/// holding the restriction levels stay, which `CLAUDE.md` principle 3 decides (A2234, ADR 6189).
#[test]
fn hide_menubar_takes_the_command_menus_and_leaves_the_levels() {
    let directory =
        std::env::temp_dir().join(format!("quorra-qt-hide-menubar-{}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("a temporary directory");
    let path = directory.join("hidden.pdf");
    std::fs::write(
        &path,
        written(&[
            "<< /Type /Catalog /Pages 2 0 R /ViewerPreferences << /HideMenubar true >> >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] >>",
        ]),
    )
    .expect("the document is written");
    let host = opened(&path);
    std::fs::remove_dir_all(&directory).expect("the temporary directory is removed");
    assert!(
        !host.chrome().menu_bar,
        "the document's flag reaches the window"
    );
    let shown = {
        let _window = one_application_at_a_time();
        crate::bridge::ffi::menu_bar_shown(Box::new(host))
    };
    let shown: Vec<&str> = shown.iter().map(String::as_str).collect();
    let commands = viewer_host::menu::Heading::ALL.len();
    assert!(
        shown.len() > commands,
        "the levels' menus follow the commands: {shown:#?}"
    );
    let (hidden, kept) = shown.split_at(commands);
    assert!(
        hidden.iter().all(|line| line.ends_with(": hidden")),
        "every command menu is hidden: {shown:#?}"
    );
    assert!(
        kept.iter().all(|line| line.ends_with(": shown")),
        "every menu of the reader's levels stays: {shown:#?}"
    );
}

/// 2392-Q02 across the whole window: every label `window.cpp` makes is `plainLabel`'s but the
/// one rich reply thread, and every tooltip it sets is `plainTip`'s (ADR 4044). The offscreen
/// check above reads the status line; this holds the sinks no test can open a dialogue on.
#[test]
fn every_label_and_tooltip_in_the_window_is_plain_text() {
    let window = include_str!("../../../cpp/window.cpp");
    let helper = window
        .find("QLabel* plainLabel(")
        .expect("window.cpp defines plainLabel");
    let helper_end = helper
        + window[helper..]
            .find("\n}\n")
            .expect("plainLabel has a body");
    let mut stray = Vec::new();
    for (at, _) in window.match_indices("new QLabel") {
        let line = window[..at].lines().count();
        let rest = &window[at..];
        let rich_thread = rest.starts_with("new QLabel(text(richThread ? ");
        if !(helper..helper_end).contains(&at) && !rich_thread {
            stray.push(format!("line {line}: a QLabel made outside plainLabel"));
        }
    }
    for (at, _) in window.match_indices("setToolTip(") {
        let line = window[..at].lines().count();
        if !window[at..].starts_with("setToolTip(plainTip(") {
            stray.push(format!("line {line}: a tooltip set without plainTip"));
        }
    }
    assert!(stray.is_empty(), "{stray:#?}");
}

/// 2392-Q06 across the whole window: no entry counts Table 232's `/MaxLen` in UTF-16 units.
/// `QLineEdit::setMaxLength` is that count, and `capInCharacters` is the one cap a one-line or a
/// password entry has (ADR 4128); the offscreen check above holds what the cap does.
#[test]
fn no_entry_counts_max_len_in_utf16_units() {
    let window = include_str!("../../../cpp/window.cpp");
    assert!(
        !window.contains("->setMaxLength(") && !window.contains(".setMaxLength("),
        "window.cpp caps an entry with QLineEdit::setMaxLength, which counts UTF-16 units"
    );
}
