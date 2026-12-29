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

/// **The preferences entry puts Qt's dialogue up**, and what the dialogue hands back sets the
/// annotation author, the memo budget and the language the reader types in, saying so without
/// repeating the name; a budget that is no number or a language that is no tag is said and changes
/// none (ADRs 4191, 4991). Before, none was reachable from the window.
#[test]
fn the_preferences_entry_asks_for_the_dialogue_and_its_answer_sets_both() {
    let mut host = opened(&super::committed());
    let entry = viewer_host::menu::ENTRIES
        .iter()
        .position(|entry| entry.label == "Preferences…")
        .expect("the File menu carries the preferences");
    host.take_update();
    host.choose_command(entry);
    assert!(
        host.take_update().preferences,
        "the entry asks for the dialogue"
    );
    assert_eq!(host.preference_author(), "");
    assert_eq!(host.preference_memo(), "64");
    assert_eq!(
        host.preference_typing(),
        host.state.preferences.typing_text(),
        "the language's entry starts on what a save would state"
    );
    host.preferences_set("Ada Reader", "8", "de-AT");
    assert_eq!(host.preference_author(), "Ada Reader");
    assert_eq!(host.preference_memo(), "8");
    assert_eq!(host.preference_typing(), "de-AT");
    assert!(host.status().contains("8 MiB"), "{}", host.status());
    assert!(host.status().contains("de-AT"), "{}", host.status());
    assert!(!host.status().contains("Ada"), "{}", host.status());
    host.preferences_set("Grace", "lots", "en-GB");
    assert_eq!(host.preference_author(), "Ada Reader");
    assert_eq!(
        host.preference_typing(),
        "de-AT",
        "a refused dialogue changes none"
    );
    assert!(host.status().contains("not a budget"), "{}", host.status());
    host.preferences_set("Grace", "8", "not a tag");
    assert_eq!(host.preference_author(), "Ada Reader");
    assert!(
        host.status().contains("--typing-language"),
        "{}",
        host.status()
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
    let about = u8::try_from(viewer_host::Tab::Document.index()).expect("six panels");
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
