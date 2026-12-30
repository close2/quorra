//! What the person changes in this window is in their file of settings, and the next window starts
//! with it (ADR 11240).

use pdf_model::restriction::Operation;
use pdf_model::viewer_preferences::PageLayout;
use viewer_core::RestrictionLevel;
use viewer_host::kept_settings::{AtLaunch, Keeper};
use viewer_host::settings_dialogue::Which;
use viewer_ui::window_size::DELIVERED;
use winit::keyboard::{Key, NamedKey};

use super::{file_of, temporary, window_on};

/// The file of settings of `name`'s test, and one document whose catalog is `catalog`.
fn room(name: &str, catalog: &str) -> (std::path::PathBuf, std::path::PathBuf) {
    let (settings, document) = (
        temporary(&format!("{name}.txt")),
        temporary(&format!("{name}.pdf")),
    );
    drop(std::fs::remove_file(&settings));
    std::fs::write(
        &document,
        file_of(&[
            catalog,
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>",
        ]),
    )
    .expect("write the document");
    (settings, document)
}

/// A layout, a restriction's level and an act's, each chosen the way a person chooses it, are the
/// next window's; and the document's own arrangement is nearer than the kept one.
#[test]
fn what_a_person_chooses_is_the_next_window_s() {
    let (settings, document) = room("choices", "<< /Type /Catalog /Pages 2 0 R >>");
    let start = || AtLaunch::of(settings.clone(), DELIVERED);
    let mut app = window_on(&document, viewer_host::ReaderWords::default());
    app.keeper = start().keeper();
    app.lay_out(PageLayout::TwoPageRight);
    app.put_up_the_settings(Which::Settings, 2);
    // The first row there is a restriction; the word before the first is the last.
    app.menu_key(&Key::Named(NamedKey::ArrowLeft));
    let changed = viewer_core::RestrictionPolicy::OPERATIONS[0];
    let level = app.restrictions.window().level(changed);
    assert_ne!(level, RestrictionLevel::Off);
    // And a level of this document alone, which is no setting.
    app.put_up_the_settings(Which::ThisDocument, 0);
    for key in [NamedKey::ArrowDown, NamedKey::ArrowRight] {
        app.menu_key(&Key::Named(key));
    }
    assert!(app.restrictions.document().departs());

    let words = start().words();
    assert_eq!(words.reader().look.layout, Some(PageLayout::TwoPageRight));
    assert_eq!(words.settings().restrictions.level(changed), level);
    let untouched = Operation::ALL
        .into_iter()
        .find(|operation| *operation != changed)
        .expect("more than one operation");
    assert_eq!(
        words.settings().restrictions.level(untouched),
        RestrictionLevel::Off
    );

    // What another window changes is this one's when it hears of it, and what this one keeps is not
    // news to it.
    let mut other = window_on(&document, viewer_host::ReaderWords::default());
    other.keeper = start().keeper();
    app.lay_out(PageLayout::OneColumn);
    other.settings_news = Some(std::sync::Arc::new(true.into()));
    other.hear_the_settings();
    assert_eq!(other.layout, PageLayout::OneColumn);
    app.lay_out(PageLayout::TwoPageRight);
    other.hear_the_settings();
    assert_eq!(other.layout, PageLayout::OneColumn, "nobody woke it");

    let next = window_on(&document, words.reader().clone());
    assert_eq!(next.layout, PageLayout::TwoPageRight);
    let (_, stating) = room(
        "choices-stated",
        "<< /Type /Catalog /Pages 2 0 R /PageLayout /SinglePage >>",
    );
    let stated = window_on(&stating, words.reader().clone());
    assert_eq!(stated.layout, PageLayout::SinglePage);
    for file in [settings, document, stating] {
        drop(std::fs::remove_file(file));
    }
}

/// A window nobody gave a file keeps nothing, which is a test's and a private start's.
#[test]
fn a_window_with_no_file_changes_all_the_same() {
    let (settings, document) = room("nowhere", "<< /Type /Catalog /Pages 2 0 R >>");
    let mut app = window_on(&document, viewer_host::ReaderWords::default());
    app.keeper = Keeper::default();
    app.lay_out(PageLayout::OneColumn);
    assert_eq!(app.layout, PageLayout::OneColumn);
    assert!(!settings.exists());
    drop(std::fs::remove_file(document));
}
