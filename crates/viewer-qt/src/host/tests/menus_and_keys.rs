//! The window's commands reached without knowing a key, and with a keyboard that writes another
//! script (review 2392-Q10 and Q07; ADRs 4139 to 4141). Drives the Qt host's Rust callbacks
//! without a `QApplication`, as `keyPressEvent` and a menu entry's `triggered` call them.

use super::super::Host;
use super::{opened, written};

/// `Qt::Key_Cyrillic_SHCHA`, which Qt reports for the key a United States board writes `O` on
/// when the layout is Russian.
const SHCHA: u32 = 0x0429;
/// The XKB keycode of that key: the Linux input layer's `KEY_O`, 24, plus eight.
const XKB_O: u32 = 32;

/// A page whose text is shown under a `/Font` entry that refers to an object the file never wrote:
/// §7.3.10 makes it the null object, so the text has no font unless the reader asks for A738's
/// substitute. (A direct `null` value is §7.3.7's absent entry, a different fault.)
fn null_font_page() -> Vec<u8> {
    let content = "BT /F1 48 Tf 20 80 Td (HELLO) Tj ET";
    let stream = format!(
        "<< /Length {} >>\nstream\n{content}\nendstream",
        content.len()
    );
    written(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] \
         /Resources << /Font << /F1 9 0 R >> >> /Contents 4 0 R >>",
        &stream,
    ])
}

/// The page's pixels that are not white, in the frame the host holds now.
fn marked(host: &mut Host) -> usize {
    super::drawn(host);
    let views = host.frame_views();
    let view = views.first().expect("a page has been rasterised");
    view.pixels
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|pixel| pixel[..3].iter().any(|channel| *channel < 200))
        .count()
}

/// The index of the menu entry that is A738's toggle.
fn null_font_entry() -> usize {
    viewer_host::menu::ENTRIES
        .iter()
        .position(|entry| matches!(entry.does, viewer_host::menu::Does::NullFontSubstitute))
        .expect("the menus carry the toggle")
}

/// **The Cyrillic `Щ` toggles the pages panel**, as `o` does, where the key's place is given; and
/// without its place, which is what the window sent before, it did nothing (review 2392-Q10).
#[test]
fn a_russian_layouts_o_key_toggles_the_panel() {
    let mut host = opened(&super::committed());
    let before = host.panel_shown;
    host.key(SHCHA, false, false, false);
    assert_eq!(
        host.panel_shown, before,
        "Qt's own name for the key states nothing"
    );
    host.key_at(SHCHA, false, false, false, 1, XKB_O);
    assert_eq!(
        host.panel_shown, !before,
        "the key at O's place is the panel's key"
    );
}

/// Every heading's entries cross with the chord the key table states for them, and the panel's
/// entry, chosen, does what its key does.
#[test]
fn a_menu_entry_does_what_its_chord_does() {
    let mut host = opened(&super::committed());
    let view = viewer_host::menu::Heading::shown()
        .position(|heading| heading == viewer_host::menu::Heading::View)
        .expect("a View heading");
    let entries = host.command_menu(view);
    let panel = entries
        .iter()
        .find(|entry| entry.label == "Side Panel")
        .expect("the panel has an entry");
    assert_eq!(
        (panel.key, panel.shift, panel.ctrl, panel.alt),
        (0x0100_0036, false, false, false),
        "F7 is the key KDE's programs have their side panel on"
    );
    let total: usize = (0..viewer_host::menu::Heading::shown().count())
        .map(|heading| host.command_menu(heading).len())
        .sum();
    assert_eq!(
        total,
        viewer_host::menu::ENTRIES.len(),
        "every entry is under a heading"
    );
    let before = host.panel_shown;
    host.choose_command(panel.index);
    assert_eq!(host.panel_shown, !before);
}

/// **A738's setting is reachable, and it draws**: the text under the null entry is not drawn
/// until the reader chooses the menu entry, is drawn after, and the entry crosses ticked (review
/// 2392-Q07, ADR 4141).
#[test]
fn the_null_font_toggle_draws_the_text_in_the_substitute() {
    let path = std::env::temp_dir().join(format!(
        "pdf-viewer-qt-null-font-{}.pdf",
        std::process::id()
    ));
    std::fs::write(&path, null_font_page()).expect("write the document");
    let mut host = opened(&path);
    let without = marked(&mut host);
    let entry = null_font_entry();
    host.choose_command(entry);
    assert!(host.state.null_font_substitute);
    assert!(
        host.status().contains("shown in another font"),
        "the window says what changed: {}",
        host.status()
    );
    let with = marked(&mut host);
    let ticked = (0..viewer_host::menu::Heading::shown().count())
        .flat_map(|heading| host.command_menu(heading))
        .find(|crossed| crossed.index == entry)
        .expect("the toggle crosses");
    assert!(ticked.checkable && ticked.checked);
    host.choose_command(entry);
    assert!(!host.state.null_font_substitute);
    let _ = std::fs::remove_file(&path);
    assert_eq!(without, 0, "§7.3.9: no font, so nothing is shown");
    assert!(with > 0, "A738: the substitute draws the text");
}

/// The menu's entry asks for the dialogue of settings, what is done in a row of it holds in the window at
/// once, and what is no value of the row is answered with why and changes nothing (ADR 11346).
#[test]
fn a_row_of_the_settings_is_done_at_once() {
    let mut host = opened(&super::committed());
    let entry = viewer_host::menu::ENTRIES
        .iter()
        .position(|entry| entry.label == "Settings…")
        .expect("the File menu carries the settings");
    host.take_update();
    host.choose_command(entry);
    assert!(
        host.take_update().settings,
        "the entry asks for the dialogue"
    );
    let place = |host: &mut Host, title: &str| {
        let pages = host.settings_dialogue(false).pages;
        pages
            .iter()
            .enumerate()
            .find_map(|(page, of)| {
                let row = of.rows.iter().position(|row| row.title == title)?;
                Some((page, row))
            })
            .expect("the row")
    };
    let (page, author) = place(&mut host, "Name on your comments");
    assert_eq!(host.setting_done(false, page, author, 0, "Ada Reader"), "");
    let (memory_page, memory) = place(&mut host, "Memory for pictures");
    assert_eq!(host.setting_done(false, memory_page, memory, 0, "8"), "");
    assert_ne!(host.setting_done(false, memory_page, memory, 0, "lots"), "");
    let shown = host.settings_dialogue(false);
    assert_eq!(shown.pages[page].rows[author].text, "Ada Reader");
    assert_eq!(shown.pages[memory_page].rows[memory].text, "8");
    assert_eq!(host.state.preferences.author_text(), "Ada Reader");
    assert_eq!(host.state.preferences.memo_text(), "8");
    host.settings_as_delivered(false, page);
    assert_eq!(host.state.preferences.author_text(), "");
    assert_eq!(host.state.preferences.memo_text(), "8", "another page's");
}

/// The levels of the document in front are its own dialogue, whose first word is the setting's; what is
/// chosen there is chosen for this document, and the way on leads to the settings (ADRs 1145, 11346).
#[test]
fn what_this_document_may_do_is_a_dialogue_of_its_own() {
    let mut host = opened(&super::committed());
    host.take_update();
    host.key(0x52, false, false, false);
    assert!(host.take_update().menu, "the key asks for it");
    host.settings_go_up(true);
    let shown = host.settings_dialogue(true);
    assert_eq!(shown.pages.len(), 1);
    let row = &shown.pages[0].rows[0];
    assert_eq!((row.chosen, row.words.len()), (0, 5), "{row:?}");
    assert_ne!(shown.leads, "");
    assert_eq!(host.setting_done(true, 0, 0, 2, ""), "");
    assert_eq!(host.settings_dialogue(true).pages[0].rows[0].chosen, 2);
    let general = host.settings_dialogue(false);
    let of_every_one = &general.pages[shown.leads_to].rows[0];
    assert_eq!(
        of_every_one.value, "Allow Anyway",
        "the setting stands as it was"
    );
}

/// **A refused save asks Qt for the save chooser** with the refusal and both copies (ADRs 4219
/// and 4331): the default answer's label names the document's cipher and calls it weak, the
/// other is the copy at revision 6, enabled once its passwords are typed twice. Neither answer is
/// given here.
#[test]
fn a_refused_save_asks_for_the_fresh_copy_chooser_with_both_copies() {
    use viewer_host::native_window::NativeWindow;
    let mut host = opened(&super::committed());
    host.take_update();
    host.offer_fresh_copy(&viewer_host::saving::fresh_copy_question(
        "no update keys this file the same way",
        Some(viewer_core::HandlerCipher::Aes128),
    ));
    assert!(host.take_update().fresh_copy, "the chooser is asked for");
    let question = host.fresh_copy_question();
    assert!(
        question.contains("no update keys this file the same way")
            && question.contains("fresh-copy.pdf"),
        "{question}"
    );
    let carried = host.fresh_copy_carried_label();
    assert!(
        carried.contains("AES-128") && carried.contains("weak"),
        "{carried}"
    );
    assert_eq!(
        host.fresh_copy_revision6_label(),
        "Save a copy with new passwords (AES-256)"
    );
    assert_eq!(
        host.fresh_copy_revision6_refusal("", "", "", ""),
        "type an owner password for the copy"
    );
    assert_eq!(
        host.fresh_copy_revision6_refusal("reader", "reader", "keeper", "keeper"),
        ""
    );
}

/// *Find a Command…* puts its list up by its key, says there why a command can do nothing now, and
/// remembers what was done from it (ADR 11166).
#[test]
fn a_command_found_by_its_word_is_done_and_remembered() {
    let mut host = opened(&super::committed());
    host.key(0x51, false, false, true);
    assert!(host.update.find_command, "Alt and Q");
    let lines = host.command_lines("bookmarks");
    assert_eq!(
        lines.first().map(|line| line.name.as_str()),
        Some("Contents")
    );
    let copy = host.command_lines("copy");
    assert!(copy.iter().any(|line| line.name == "Copy"
        && !line.enabled
        && line.beneath == "Select some text on the page first."));
    let before = host.panel_shown;
    let panel = host.command_lines("side panel")[0].index;
    host.choose_found_command(panel);
    assert_eq!(host.panel_shown, !before);
    assert_eq!(host.command_lines("")[0].index, panel);
}

/// *What I Changed* is told to the panel only while the panel is on the screen at it, and its command
/// brings it there; a line goes back from inside itself (ADR 11280).
#[test]
fn what_was_changed_is_listed_while_it_is_looked_at() {
    let mut host = opened(&super::committed());
    let about = u8::try_from(viewer_host::Tab::Document.index()).expect("seven panels");
    let listed = |host: &Host| -> Vec<(String, u32, String)> {
        host.rows(about)
            .into_iter()
            .skip_while(|row| row.label != "What I Changed")
            .map(|row| (row.label, row.depth, row.detail))
            .collect()
    };
    let note = |text: &str| {
        viewer_core::Command::Edit(viewer_core::Edit::Note {
            at: (100.0, 100.0),
            text: text.to_owned(),
        })
    };
    host.dispatch(note("one"));
    assert!(listed(&host).is_empty(), "nobody looks");
    let found = host.command_lines("what i changed")[0].index;
    host.choose_found_command(found);
    assert!(host.panel_shown && host.update.changes);
    host.dispatch(note("two"));
    let lines = listed(&host);
    assert_eq!(
        lines
            .iter()
            .filter(|(_, depth, _)| *depth == 0)
            .map(|(label, _, detail)| format!("{label}|{detail}"))
            .collect::<Vec<_>>(),
        [
            "What I Changed|",
            "Copy the List|",
            "Note \"two\"|Page Cover",
            "Note \"one\"|Page Cover",
            "The Document as Opened|"
        ]
    );
    let back = host
        .rows(about)
        .iter()
        .rposition(|row| row.label == "Back to Here")
        .expect("the document as opened has it");
    host.activate_row(about, back);
    assert!(
        host.rows(about)
            .iter()
            .filter(|row| row.label.starts_with("Note"))
            .all(|row| row.stands == 1 && row.beneath),
        "both are pale"
    );
    // Turned away from, the list is not told of what is done.
    host.panel_turned_to(0);
    host.dispatch(note("three"));
    assert!(
        !listed(&host)
            .iter()
            .any(|(label, _, _)| label.contains("three"))
    );
    host.panel_turned_to(usize::from(about));
    assert!(
        listed(&host)
            .iter()
            .any(|(label, _, _)| label.contains("three"))
    );
}
