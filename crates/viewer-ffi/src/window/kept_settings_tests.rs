//! A C caller's window that keeps how the person had it (ADR 11275). The file and its rules are
//! `viewer_host::kept_settings`'s and tested there; here is that a handle carries them into a window and
//! what the person changes carries back.

use std::path::{Path, PathBuf};

use pdf_model::viewer_preferences::PageLayout;

use super::Window;
use crate::{Stated, Status};

const DELIVERED: (u32, u32) = (1000, 1100);

/// A file of settings of this test's own, holding `text`, or none yet for nothing.
fn file(name: &str, text: &str) -> PathBuf {
    let directory = std::env::temp_dir().join(format!("quorra-kept-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("a directory");
    let path = directory.join("settings.txt");
    if !text.is_empty() {
        std::fs::write(&path, text).expect("the settings");
    }
    path
}

fn window(settings: &Stated) -> Window {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/PDF20_AN001-BPC.pdf");
    Window::open_under(&fixture, None, settings).expect("open")
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_default() // not a repair: no file is no line.
}

/// What the file says is what the window begins with, and a word typed for the same thing is nearer.
#[test]
fn a_window_begins_as_the_person_left_it() {
    let path = file("begins", "window-size = 900x700\ntools = row\n");
    let mut settings = Stated::kept_in(path, DELIVERED);
    assert_eq!(settings.window_size(), Some((900, 700)));
    assert_eq!(settings.ribbon().form, 0);
    assert_eq!(window(&settings).ribbon().form, 0);
    assert_eq!(settings.take("--tools=ribbon", None), Ok(1));
    assert_eq!(settings.ribbon().form, 1);
    assert_eq!(window(&settings).ribbon().form, 1);
    let list = settings.list().expect("the list");
    assert!(
        list.contains("the command line") && list.contains("the file"),
        "{list}"
    );
    assert_eq!(Stated::default().list(), Err(Status::NoAnswer));
}

/// What the person changes is in the file at once, and the size at the closing where they gave it one.
#[test]
fn what_the_person_changes_is_kept() {
    let path = file("changes", "");
    let mut settings = Stated::kept_in(path.clone(), DELIVERED);
    settings.sized(DELIVERED);
    let mut window = window(&settings);
    window.takes_size(DELIVERED);
    assert_eq!(window.closes_at(DELIVERED), None);
    assert_eq!(read(&path), "", "nothing was changed");

    window.lay_out(PageLayout::TwoColumnLeft);
    let links = window
        .restriction_rows()
        .iter()
        .position(|row| matches!(row, viewer_host::Row::ActLevel(_)))
        .expect("a level of an act");
    window.choose_restriction(links).expect("a level");
    assert_eq!(window.closes_at((640, 480)), None);
    let kept = read(&path);
    for line in ["page-layout", "640x480"] {
        assert!(kept.contains(line), "{line} is not in {kept:?}");
    }
    // A window without a document keeps its size by the handle.
    assert_eq!(settings.closes_at((700, 500)), None);
    assert!(read(&path).contains("700x500"));
}

/// Under a handle that reads no file, nothing is kept and nothing said.
#[test]
fn a_window_of_any_other_handle_keeps_nothing() {
    let mut window = window(&Stated::default());
    window.takes_size(DELIVERED);
    window.lay_out(PageLayout::OneColumn);
    assert_eq!(window.closes_at((640, 480)), None);
    assert!(Stated::kept(true, DELIVERED).window_size().is_none());
}

/// Where a save goes is a word for a handle that keeps its settings.
#[test]
fn a_handle_that_keeps_takes_the_word_for_saves() {
    let mut kept = Stated::kept(true, DELIVERED);
    assert_eq!(kept.take("--save=beside", None), Ok(1));
}
