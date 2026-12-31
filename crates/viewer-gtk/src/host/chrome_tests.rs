//! The window's commands reached without knowing a key, with a keyboard that writes another
//! script, and its tool buttons named in words (review 2392-Q07, Q10 and Q11; ADRs 4139 to 4142).
//! Built on a display, under `Xvfb` in the gates.

use std::cell::RefCell;
use std::path::Path;
use std::rc::{Rc, Weak};
use std::time::{Duration, Instant};

use gtk4::gio;
use gtk4::glib;
use gtk4::prelude::*;
use pdf_model::view::WidgetAppearances;
use viewer_host::{ReaderWords, Scripts, Settings, trace::Trace};

use super::commands::{CommandMenus, accelerator, command_actions, document_menu, program_menu};
use super::{Host, Opening};

/// The XKB keycode of the key a United States board writes `o` on: `KEY_O`, 24, plus eight.
const XKB_O: u32 = 32;

/// **Each button of the tools says its name and is not there before page one** (review 2392-Q11,
/// ADRs 4142, 11164). GTK hands a test no reader of an accessible property's value, so the label is
/// checked present with GTK's own test function and the words are read from the tooltip they are
/// set beside.
#[gtk4::test]
fn the_tools_are_named_in_words_and_come_after_page_one() {
    let host = a_window();
    turn_until(&host, "put up its first frame", |host| host.state.presented);
    let buttons = host.borrow().ui.tools.buttons();
    let names: Vec<&str> = buttons.iter().map(|(name, _)| *name).collect();
    assert_eq!(
        names,
        [
            "Side Panel",
            "Open…",
            "Find…",
            "Large with Words",
            "Previous Page",
            "Next Page",
            "Undo",
            "Redo",
            "Text Box",
            "Find a Command…",
            "Zoom Out",
            "Zoom In"
        ]
    );
    for (name, button) in &buttons {
        assert!(
            gtk4::test_accessible_has_property(button, gtk4::AccessibleProperty::Label),
            "{name} has no accessible label"
        );
        let tip = button.tooltip_text().map_or_default(String::from);
        assert!(tip.starts_with(name), "{name} has the tooltip {tip}");
    }
    assert!(!super::tools::ToolWidgets::new().is_filled(), "built empty");
}

/// **A page that is not there is refused beside what was typed**, which stays, and one that is there
/// is turned to; a task brings its bar and Escape takes it away (ADRs 10752, 10757).
#[gtk4::test]
fn a_page_is_typed_and_a_task_brings_its_bar() {
    let host = a_window();
    turn_until(&host, "put up its first frame", |host| host.state.presented);
    let mut host = host.borrow_mut();
    let entry = host.ui.tools.page_entry().expect("the page's entry");
    assert_eq!(
        entry.text(),
        "Cover",
        "the name the document gives page one"
    );
    entry.set_text("999");
    host.take_typed(true, "999");
    assert_eq!(entry.text(), "999");
    assert!(entry.has_css_class("error"));
    assert!(host.ui.status.text().contains("no page “999”"));
    host.take_typed(true, "2");
    host.show_the_tools();
    assert_ne!(entry.text(), "999");
    assert!(!entry.has_css_class("error"));

    assert!(!host.ui.tools.bar.is_visible());
    host.state.tools.task = viewer_host::menu::Task::Comment;
    host.show_the_tools();
    assert!(host.ui.tools.bar.is_visible());
    let names: Vec<&str> = host
        .ui
        .tools
        .buttons()
        .iter()
        .map(|(name, _)| *name)
        .collect();
    assert!(names.contains(&"Highlight"), "{names:?}");
    host.key(gtk4::gdk::Key::Escape, viewer_host::Modifiers::NONE);
    host.show_the_tools();
    assert!(!host.ui.tools.bar.is_visible());
}

/// **The free text editor's text view and the remove-a-file list are named by their prompts**
/// for a screen reader, as the preferences dialogue's entries are (review 2473, W07). GTK hands a
/// test no reader of a relation's target, so the relation is checked present with GTK's own test
/// function.
#[gtk4::test]
fn the_annotation_dialogues_name_their_controls() {
    let parent = gtk4::Window::new();
    let opened = |parent: &gtk4::Window| {
        gtk4::Window::list_toplevels()
            .into_iter()
            .filter_map(|widget| widget.downcast::<gtk4::Window>().ok())
            .find(|window| window.transient_for().as_ref() == Some(parent))
            .unwrap_or_else(|| panic!("no dialogue over the parent"))
    };
    let labelled = |control: &gtk4::Widget| {
        gtk4::test_accessible_has_relation(control, gtk4::AccessibleRelation::LabelledBy)
    };

    super::annotating::free_text_editor(&parent, "what it says", |_| {});
    let editor = opened(&parent);
    let view = descendant::<gtk4::TextView>(editor.upcast_ref(), &|_| true)
        .unwrap_or_else(|| panic!("the editor holds no text view"));
    assert!(
        labelled(view.upcast_ref()),
        "the text view has no label relation"
    );
    editor.destroy();

    super::annotating::choose_a_file_to_remove(&parent, &["notes.txt".to_owned()], |_| {});
    let chooser = opened(&parent);
    let list = descendant::<gtk4::DropDown>(chooser.upcast_ref(), &|_| true)
        .unwrap_or_else(|| panic!("the dialogue holds no list"));
    assert!(
        labelled(list.upcast_ref()),
        "the list has no label relation"
    );
    chooser.destroy();
}

/// The labels in `menu`, in every section and submenu of it, each submenu's before its entries'.
fn labels(menu: &gio::MenuModel) -> Vec<String> {
    let mut found = Vec::new();
    for at in 0..menu.n_items() {
        if let Some(label) = menu.item_attribute_value(at, "label", None) {
            found.extend(label.str().map(str::to_owned));
        }
        for link in ["section", "submenu"] {
            if let Some(below) = menu.item_link(at, link) {
                found.extend(labels(&below));
            }
        }
    }
    found
}

/// **Every entry of the key table's menus is an action**, and every one stands in one of the two
/// menus, the program's own in the second; and an entry shows the chord the table states for it in
/// GTK's own words (review 2392-Q10, ADRs 4140, 10750).
#[gtk4::test]
fn every_command_entry_is_an_action_with_its_chord() {
    let actions = command_actions(&Weak::new());
    assert_eq!(
        actions.list_actions().len(),
        viewer_host::menu::ENTRIES.len()
    );
    let document = labels(document_menu().upcast_ref());
    let program = labels(program_menu().upcast_ref());
    assert_eq!(document[..3], ["Save", "Print…", "Details…"]);
    assert_eq!(program, ["Settings…", "Notices", "Third-Party Notices"]);
    assert_eq!(document.last().map(String::as_str), Some("Find a Command…"));
    for entry in viewer_host::menu::ENTRIES {
        let label = entry.label.to_owned();
        assert_eq!(
            document.contains(&label),
            !program.contains(&label),
            "{label} stands in one of the two menus"
        );
        if let Some(submenu) = entry.within {
            assert!(document.iter().any(|label| label == submenu.label));
        }
    }
    let find = viewer_host::menu::ENTRIES
        .iter()
        .find(|entry| entry.label == "Find…")
        .expect("a Find entry");
    assert_eq!(accelerator(find).as_deref(), Some("<Control>f"));
    let toggle = viewer_host::menu::ENTRIES
        .iter()
        .find(|entry| matches!(entry.does, viewer_host::menu::Does::NullFontSubstitute))
        .expect("the null font toggle");
    assert_eq!(accelerator(toggle), None, "no key states the toggle");
    let back = viewer_host::menu::ENTRIES
        .iter()
        .find(|entry| entry.label == "Back")
        .expect("a Back entry");
    assert_eq!(accelerator(back).as_deref(), Some("<Alt>Left"));
}

/// **The command menus wait for page one** (review 2473-W06, ADR 8632): the window is built with
/// two buttons that open nothing, and the first frame on the screen furnishes both.
#[gtk4::test]
fn the_command_menus_are_furnished_once_page_one_is_up() {
    let host = a_window();
    turn_until(&host, "put up its first frame", |host| host.state.presented);
    let host = host.borrow();
    assert!(host.ui.commands.is_furnished());
    assert!(host.ui.commands.program.menu_model().is_some());
    assert!(host.ui.commands.program.is_primary(), "F10 opens it");
    assert!(!CommandMenus::new().is_furnished(), "built empty");
}

/// The window's loop, turned until `done` holds or two minutes pass.
pub(super) fn turn_until(host: &Rc<RefCell<Host>>, what: &str, done: impl Fn(&Host) -> bool) {
    let began = Instant::now();
    let context = glib::MainContext::default();
    while !done(&host.borrow()) {
        assert!(
            began.elapsed() < Duration::from_mins(2),
            "the window never {what}"
        );
        if !context.iteration(false) {
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}

/// The GTK window over the committed document, taken in.
pub(super) fn a_window() -> Rc<RefCell<Host>> {
    a_window_on(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/PDF20_AN001-BPC.pdf"))
}

/// The GTK window over `document`, taken in.
pub(super) fn a_window_on(document: &Path) -> Rc<RefCell<Host>> {
    let host = a_window_opening(document);
    host.borrow_mut().resized(400, 400);
    taken_in(&host);
    host
}

/// Waits until the window has taken its document in.
pub(super) fn taken_in(host: &Rc<RefCell<Host>>) {
    turn_until(host, "took the opened document", |host| {
        host.state.anticipated.is_none() && host.state.awaiting.is_none()
    });
}

/// The GTK window over `document` while it is still being opened, told no size but its own.
pub(super) fn a_window_opening(document: &Path) -> Rc<RefCell<Host>> {
    a_window_opening_beside(viewer_host::Ahead::page_sized(), document)
}

/// The same, with the drawing beside page one's read handed in.
pub(super) fn a_window_opening_beside(
    ahead: viewer_host::Ahead,
    document: &Path,
) -> Rc<RefCell<Host>> {
    let opening = Opening::start_hearing(
        ahead,
        document,
        None,
        WidgetAppearances::Delegated,
        Settings {
            restrictions: viewer_core::RestrictionPolicy::uniform(
                viewer_core::RestrictionLevel::Off,
            ),
            links: viewer_host::Links::Refuse,
            remote_documents: viewer_host::RemoteDocuments::Refuse,
            embedded_documents: viewer_host::EmbeddedDocuments::Refuse,
            submissions: viewer_host::Submissions::Refuse,
            separations: false,
            scripts: Scripts::Off,
            launched_documents: viewer_host::LaunchedDocuments::Refuse,
            media_files: viewer_host::MediaFiles::Refuse,
            import_data: viewer_host::ImportedData::Ask,
            full_screen: viewer_host::FullScreen::Ask,
            print_losses: viewer_host::printing::PrintLosses::Ask,
        },
        ReaderWords::default(),
        viewer_host::sound::Hearing::of_a_window_opening_windows(super::media_window::SCREENS),
    )
    .expect("the committed document is on disk");
    let app = super::test_application::registered();
    let host = Host::open(&app, opening, Trace::off(Instant::now()));
    // Somebody who has said where saves go: the question is the tests' that are about it.
    host.borrow_mut().state.look.save = viewer_host::saving::SaveTo::Beside;
    host
}

/// **The Cyrillic `щ` and the panel's menu entry each move the panel**, as `o` does; without its
/// keycode, which is what the window's controller dropped before, the key moved nothing; and A738's
/// toggle is moved by its entry and said (review 2392-Q07 and Q10).
#[gtk4::test]
fn a_russian_o_key_and_the_menu_reach_what_the_keys_reach() {
    let host = a_window();
    let mut host = host.borrow_mut();
    let before = host.panel_wanted;
    host.key(gtk4::gdk::Key::Cyrillic_shcha, viewer_host::Modifiers::NONE);
    assert_eq!(host.panel_wanted, before, "GDK's own keyval states nothing");
    host.key_at(
        gtk4::gdk::Key::Cyrillic_shcha,
        Some(XKB_O),
        viewer_host::Modifiers::NONE,
    );
    assert_eq!(
        host.panel_wanted, !before,
        "the key at O's place is the panel's key"
    );
    let panel = viewer_host::menu::ENTRIES
        .iter()
        .position(|entry| entry.label == "Side Panel")
        .expect("a panel entry");
    host.choose_command(panel);
    assert_eq!(
        host.panel_wanted, before,
        "the entry does what its key does"
    );
    let toggle = viewer_host::menu::ENTRIES
        .iter()
        .position(|entry| matches!(entry.does, viewer_host::menu::Does::NullFontSubstitute))
        .expect("the null font toggle");
    host.choose_command(toggle);
    assert!(host.state.null_font_substitute);
    let layers = viewer_host::menu::ENTRIES
        .iter()
        .position(|entry| entry.label == "Layers")
        .expect("the panel's tabs have entries");
    let said = host.ui.status.text();
    assert!(said.contains("shown in another font"), "{said}");
    host.choose_command(layers);
    assert!(host.panel_wanted, "the entry shows the panel");
    let shown = host.ui.tabs.current_page();
    assert_eq!(
        shown,
        Some(super::panels::notebook_page(viewer_host::Tab::Layers))
    );
    // This toolkit's menus have no tips, so a command that waits for a selection says so.
    let highlight = viewer_host::menu::ENTRIES
        .iter()
        .position(|entry| entry.label == "Highlight")
        .expect("a highlight entry");
    host.choose_command(highlight);
    let said = host.ui.status.text();
    assert_eq!(said, viewer_host::keys::SELECT_FIRST);
}

/// The toplevel dialogue titled `title`, once the loop has put it up.
pub(super) fn dialogue(host: &Rc<RefCell<Host>>, title: &str) -> gtk4::Window {
    let found = RefCell::new(None);
    turn_until(host, &format!("put up {title:?}"), |_| {
        let window = gtk4::Window::list_toplevels()
            .into_iter()
            .filter_map(|widget| widget.downcast::<gtk4::Window>().ok())
            .find(|window| window.title().as_deref() == Some(title) && window.is_visible());
        let up = window.is_some();
        *found.borrow_mut() = window;
        up
    });
    found
        .into_inner()
        .unwrap_or_else(|| panic!("no {title:?} dialogue"))
}

/// The first widget of type `W` under `root`, depth first, that `wanted` accepts.
pub(super) fn descendant<W: IsA<gtk4::Widget>>(
    root: &gtk4::Widget,
    wanted: &impl Fn(&W) -> bool,
) -> Option<W> {
    let mut child = root.first_child();
    while let Some(widget) = child {
        if let Some(found) = widget.downcast_ref::<W>().filter(|found| wanted(found)) {
            return Some(found.clone());
        }
        if let Some(found) = descendant(&widget, wanted) {
            return Some(found);
        }
        child = widget.next_sibling();
    }
    None
}

/// The button labelled `label` in `dialog`, clicked.
pub(super) fn click(dialog: &gtk4::Window, label: &str) {
    descendant::<gtk4::Button>(dialog.upcast_ref(), &|button| {
        button.label().as_deref() == Some(label)
    })
    .unwrap_or_else(|| panic!("no {label:?} button"))
    .emit_clicked();
}

/// The names `Query::Attachments` lists now.
fn attached(host: &Host) -> Vec<String> {
    viewer_host::attaching::detachable(&host.state.viewer).expect("a viewer here knows")
}

/// **§7.11.4's file goes into the document and comes out again from the menus**, and a file
/// carried to a page is placed by the next press (review 2392-Q08, ADR 4147).
#[gtk4::test]
fn a_file_is_attached_and_removed_from_the_menu() {
    let host = a_window();
    let folder = std::env::temp_dir().join(format!("gtk-reaches-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a temporary folder");
    let path = folder.join("notes.txt");
    std::fs::write(&path, b"what the reader attached").expect("the file is written");
    let dirty = |host: &Host| {
        matches!(
            host.state.viewer.query(viewer_core::Query::Dirty),
            viewer_core::Answer::Dirty(true)
        )
    };
    let page = folder.join("page.txt");
    std::fs::write(&page, b"on the page").expect("the file is written");
    host.borrow_mut().attach_chosen(&page, true);
    assert!(!dirty(&host.borrow()), "nothing is placed before the press");
    host.borrow_mut()
        .pointer(200.0, 200.0, viewer_core::PointerAction::Pressed);
    host.borrow_mut()
        .pointer(200.0, 200.0, viewer_core::PointerAction::Released);
    // §12.5.6.15's file is the annotation's rather than the tree's, so the press is seen in the
    // edit log rather than in `Query::Attachments`' list.
    assert!(dirty(&host.borrow()), "the press placed the file");
    host.borrow_mut().attach_chosen(&path, false);
    assert!(attached(&host.borrow()).contains(&"notes.txt".to_owned()));

    let detach = viewer_host::menu::ENTRIES
        .iter()
        .position(|entry| entry.does == viewer_host::menu::Does::Files(viewer_host::Files::Detach))
        .expect("a removal entry");
    host.borrow_mut().choose_command(detach);
    let dialog = dialogue(&host, viewer_host::Files::Detach.title());
    click(&dialog, "Remove");
    assert!(!attached(&host.borrow()).contains(&"notes.txt".to_owned()));
    std::fs::remove_dir_all(&folder).expect("the folder is removed");
}

/// The text of the editor that lies over the text box.
fn typing_into(host: &Rc<RefCell<Host>>) -> gtk4::TextBuffer {
    host.borrow()
        .text_box_editor
        .as_ref()
        .expect("an editor over the box")
        .buffer()
}

/// **Enter with the tool in the hand puts a box in the middle of the page**, and Escape out of it loses
/// no letter: every one is in the document as it is typed (ADR 11313). An undo of the words is shown in
/// the editor, and an undo of the box takes the editor away.
#[gtk4::test]
fn a_text_box_is_made_and_typed_into_by_key_and_escape_keeps_its_words() {
    use viewer_core::{Answer, Query};
    let host = a_window();
    let says = || match host.borrow().state.viewer.query(Query::Dirty) {
        Answer::Dirty(true) => {
            let host = host.borrow();
            let (from, to) =
                viewer_host::annotating::box_in_the_middle(&host.state.viewer, host.state.viewport)
                    .expect("a page is shown");
            // A box in the middle sends the next one below it, by a tenth of its height more.
            let middle = (
                f32::midpoint(from.0, to.0),
                f32::midpoint(from.1, to.1) - (to.1 - from.1) * 1.1,
            );
            viewer_host::annotating::free_text_at(&host.state.viewer, middle).map(|(_, text)| text)
        }
        _ => None,
    };
    let enter = || {
        host.borrow_mut()
            .key(gtk4::gdk::Key::Return, viewer_host::Modifiers::NONE)
    };
    enter();
    assert!(host.borrow().text_box_editor.is_none(), "no tool, no box");
    let free_text = viewer_host::menu::ENTRIES
        .iter()
        .position(|entry| entry.label == "Text Box")
        .expect("a free text entry");
    host.borrow_mut().choose_command(free_text);
    assert!(enter(), "the tool takes the key");
    let typed = typing_into(&host);
    typed.insert(&mut typed.end_iter(), "kept");
    assert_eq!(says().as_deref(), Some("kept"));
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a colour's part is from nought to one"
    )]
    let red = viewer_host::annotating::FREE_TEXT_INK.map(|part| (part * 255.0).round() as u8);
    assert_eq!(
        host.borrow()
            .text_box_editor
            .as_ref()
            .and_then(super::text_box::TextBoxEditor::colours)
            .map(|colours| (colours.paper, colours.ink, colours.mark)),
        Some(([255; 3], red, red)),
        "the editor is the page's paper and the box's ink"
    );
    host.borrow_mut().end_the_text_box();
    assert_eq!(
        says().as_deref(),
        Some("kept"),
        "Escape lost what was typed"
    );
    host.borrow_mut().dispatch(viewer_core::Command::Undo);
    turn_until(&host, "took back the words", |_| {
        says().is_some_and(|said| said.is_empty())
    });
    host.borrow_mut().dispatch(viewer_core::Command::Undo);
    turn_until(&host, "took back the box", |_| says().is_none());
}

/// **§12.5.6.6's annotation is drawn as a rectangle and typed into** in this window, where `t`
/// answered before that it could not draw one (review 2392-Q08, ADR 4148).
#[gtk4::test]
fn a_free_text_annotation_is_drawn_and_typed_into() {
    let host = a_window();
    let free_text = viewer_host::menu::ENTRIES
        .iter()
        .position(|entry| entry.label == "Text Box")
        .expect("a free text entry");
    host.borrow_mut().choose_command(free_text);
    for (x, y, action) in [
        (120.0, 120.0, viewer_core::PointerAction::Pressed),
        (200.0, 160.0, viewer_core::PointerAction::Dragged),
        (260.0, 200.0, viewer_core::PointerAction::Released),
    ] {
        host.borrow_mut().pointer(x, y, action);
    }
    let typed = typing_into(&host);
    typed.set_text("what the reader wrote");
    let scale = host.borrow().scale;
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a test's window scale, far inside f32's range"
    )]
    let at = ((190.0 * scale) as f32, (160.0 * scale) as f32);
    let said = viewer_host::annotating::free_text_at(&host.borrow().state.viewer, at);
    assert_eq!(
        said.map(|(_, text)| text).as_deref(),
        Some("what the reader wrote")
    );
}

/// **The free text editor answers into the document it was put up for** (review 2473's W02): a
/// file dropped while the editor is up opens and takes the front, and the text accepted after
/// that is refused by name rather than written, under the first document's object number, into
/// the second.
#[gtk4::test]
fn a_free_text_accepted_after_the_focus_moved_is_refused_and_edits_neither() {
    use viewer_core::{Answer, Query};
    let host = a_window();
    let free_text = viewer_host::menu::ENTRIES
        .iter()
        .position(|entry| entry.label == "Text Box")
        .expect("a free text entry");
    host.borrow_mut().choose_command(free_text);
    for (x, y, action) in [
        (120.0, 120.0, viewer_core::PointerAction::Pressed),
        (200.0, 160.0, viewer_core::PointerAction::Dragged),
        (260.0, 200.0, viewer_core::PointerAction::Released),
    ] {
        host.borrow_mut().pointer(x, y, action);
    }
    let typed = typing_into(&host);
    let first = host.borrow().state.documents.focused();
    let document = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../doc/PDF20_AN001-BPC.pdf")
        .canonicalize()
        .expect("the committed document exists");
    host.borrow_mut()
        .dropped(&gio::File::for_path(&document).uri());
    turn_until(&host, "opened the dropped file", |host| {
        host.state.documents.len() == 2 && host.state.documents.focused() != first
    });
    typed.set_text("what the reader wrote");
    let said = host.borrow().ui.status.text();
    assert!(said.contains("no longer in front"), "{said}");
    assert!(
        matches!(
            host.borrow().state.viewer.query(Query::Dirty),
            Answer::Dirty(false)
        ),
        "the document in front took no edit"
    );
}

/// The same where a script or a link put another file in the document's place, in the same tab: the
/// tab is in front as it was, and the file the editor was put up over is not (ADR 10348).
#[gtk4::test]
fn a_free_text_accepted_after_the_file_was_replaced_is_refused() {
    let path = std::env::temp_dir().join(format!("viewer-gtk-replaced-{}.pdf", std::process::id()));
    let page = super::print_losses_tests::written(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 600] >>",
    ]);
    std::fs::write(&path, page).expect("the temporary directory takes a document");
    let host = a_window_on(&path);
    let free_text = viewer_host::menu::ENTRIES
        .iter()
        .position(|entry| entry.label == "Text Box")
        .expect("a free text entry");
    host.borrow_mut().choose_command(free_text);
    for (x, y, action) in [
        (120.0, 120.0, viewer_core::PointerAction::Pressed),
        (260.0, 200.0, viewer_core::PointerAction::Released),
    ] {
        host.borrow_mut().pointer(x, y, action);
    }
    let typed = typing_into(&host);
    host.borrow_mut().state.showing.replaced_in_place();
    typed.set_text("what the reader wrote");
    let host = host.borrow();
    assert_eq!(
        host.ui.status.text(),
        viewer_host::annotating::TYPED_FOR_ANOTHER
    );
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a test's window scale, far inside f32's range"
    )]
    let at = ((190.0 * host.scale) as f32, (160.0 * host.scale) as f32);
    let said = viewer_host::annotating::free_text_at(&host.state.viewer, at);
    assert_eq!(said.map(|(_, text)| text).as_deref(), Some(""));
    let _ = std::fs::remove_file(&path);
}

/// A form of one page with a password field and a file-select field.
fn two_field_form() -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R 5 0 R] \
         /DA (/Helv 12 Tf 0 g) /DR << /Font << /Helv 6 0 R >> >> >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [4 0 R 5 0 R] >>",
        "<< /Type /Annot /Subtype /Widget /P 3 0 R /FT /Tx /T (pin) /Ff 8192 \
         /Rect [20 300 220 330] >>",
        "<< /Type /Annot /Subtype /Widget /P 3 0 R /FT /Tx /T (upload) /Ff 1048576 \
         /Rect [20 200 220 230] >>",
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
    ];
    let mut bytes = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::with_capacity(objects.len());
    for (number, object) in (1..).zip(objects) {
        offsets.push(bytes.len());
        bytes.extend(format!("{number} 0 obj\n{object}\nendobj\n").bytes());
    }
    let xref = bytes.len();
    let size = 7;
    bytes.extend(format!("xref\n0 {size}\n0000000000 65535 f \n").bytes());
    for offset in offsets {
        bytes.extend(format!("{offset:010} 00000 n \n").bytes());
    }
    bytes.extend(
        format!("trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").bytes(),
    );
    bytes
}

/// §12.7's controls are placed as the document opens and the page's picture is made with its first
/// frame, so the picture goes under the controls: over them it would hide what each field holds and
/// take every press meant for one (ADR 9749).
#[gtk4::test]
fn a_page_s_picture_lies_under_the_controls_of_its_form() {
    let path = std::env::temp_dir().join(format!(
        "quorra-gtk-under-controls-{}.pdf",
        std::process::id()
    ));
    std::fs::write(&path, two_field_form()).expect("a form is written");
    let host = a_window_on(&path);
    turn_until(&host, "drew the page and placed its controls", |host| {
        !host.placed.is_empty() && !host.ui.pictures.is_empty()
    });
    // Which came first here is the display's to decide, so the picture is made once more.
    let mut host = host.borrow_mut();
    for picture in std::mem::take(&mut host.ui.pictures) {
        host.ui.fixed.remove(&picture);
    }
    host.refresh();
    let picture = host.ui.pictures[0].clone().upcast::<gtk4::Widget>();
    let above = std::iter::successors(picture.next_sibling(), WidgetExt::next_sibling);
    let controls = above
        .filter(|child| host.placed.iter().any(|placed| placed.widget == *child))
        .count();
    assert_eq!(
        controls,
        host.placed.len(),
        "every control is over the page"
    );
    let _ = std::fs::remove_file(&path);
}

/// **What a person typed into one copy of a form stays out of the other** (ADR 9603): the two
/// have the same fields under the same objects, and a password's characters are nowhere but in
/// the control, so the second document's control is another control and holds none of them; a
/// path typed there is read and committed there as the second takes the front (ADR 9752).
#[gtk4::test]
fn a_second_copy_of_a_form_gets_controls_of_its_own() {
    let directory =
        std::env::temp_dir().join(format!("quorra-gtk-two-forms-{}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("a temporary directory");
    let paths = [directory.join("first.pdf"), directory.join("second.pdf")];
    for path in &paths {
        std::fs::write(path, two_field_form()).expect("a form is written");
    }
    let host = a_window_on(&paths[0]);
    turn_until(&host, "placed the first form's controls", |host| {
        !host.placed.is_empty()
    });
    let password = |host: &Rc<RefCell<Host>>| {
        let fixed = host.borrow().ui.fixed.clone();
        descendant::<gtk4::PasswordEntry>(fixed.upcast_ref(), &|_| true).expect("a password entry")
    };
    let typed = password(&host);
    typed.set_text("abcd");
    let upload = {
        let fixed = host.borrow().ui.fixed.clone();
        descendant::<gtk4::Entry>(fixed.upcast_ref(), &|_| true).expect("a file-select entry")
    };
    let chosen = directory.join("chosen.txt");
    std::fs::write(&chosen, "typed").expect("the chosen file is written");
    upload.set_text(&chosen.to_string_lossy());
    let before = viewer_host::chosen_reads();
    let first = host.borrow().state.documents.focused();
    host.borrow_mut()
        .dropped(&gio::File::for_path(&paths[1]).uri());
    turn_until(&host, "opened the second form", |host| {
        host.state.documents.len() == 2
            && host.state.documents.focused() != first
            && host.placed_in == Some(host.state.showing.sitting())
    });
    let second = password(&host);
    assert!(second != typed, "the second form has a control of its own");
    assert_eq!(second.text(), "", "which holds nothing of the first's");
    assert_eq!(viewer_host::chosen_reads(), before.saturating_add(1));
    let held = |host: &Host| {
        viewer_host::form::fields(&host.state.viewer)
            .into_iter()
            .find(|field| field.name.qualified == "upload")
            .and_then(|field| field.value)
            .map(|value| value.text)
            .filter(|text| !text.is_empty())
    };
    assert_eq!(held(&host.borrow()), None);
    host.borrow_mut().go_to_document(first);
    assert_eq!(
        held(&host.borrow()),
        Some(chosen.to_string_lossy().into_owned())
    );
    let _ = std::fs::remove_dir_all(&directory);
}

/// **A dropped file opens beside the document; a dropped address is refused by name** (review
/// 2392-Q12, ADR 4149).
#[gtk4::test]
fn a_dropped_file_opens_and_a_dropped_address_is_refused() {
    let host = a_window();
    host.borrow_mut().dropped("https://example.com/a.pdf");
    let said = host.borrow().ui.status.text();
    assert!(said.contains("fetches nothing"), "{said}");
    let document = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../doc/PDF20_AN001-BPC.pdf")
        .canonicalize()
        .expect("the committed document exists");
    let uri = gio::File::for_path(&document).uri();
    host.borrow_mut().dropped(&uri);
    turn_until(&host, "opened the dropped file", |host| {
        host.state.documents.len() == 2
    });
}

/// *Find a Command…* does what its first line says, and has it at its head the next time (ADR 11166).
#[gtk4::test]
fn a_command_typed_in_the_list_is_done() {
    let host = a_window();
    let place = |label: &str| {
        viewer_host::menu::ENTRIES
            .iter()
            .position(|entry| entry.label == label)
            .expect("the entry is in the table")
    };
    host.borrow_mut().choose_command(place("Find a Command…"));
    let dialog = dialogue(&host, "Find a Command");
    let entry = descendant::<gtk4::SearchEntry>(dialog.upcast_ref(), &|_| true).expect("a field");
    entry.set_text("two pages");
    let before = host.borrow().state.showing.layout;
    entry.emit_activate();
    turn_until(&host, "laid the pages out", |host| {
        host.state.showing.layout != before
    });
    let first = host.borrow().command_lines("").first().cloned();
    assert_eq!(first.map(|line| line.entry), Some(place("Two Pages")));
}

/// While words are marked, *Highlight* stands at the foot, and not otherwise (ADR 11167).
#[gtk4::test]
fn highlight_comes_with_the_marking() {
    let host = a_window();
    host.borrow_mut().furnish_the_tools();
    let foot = host.borrow().ui.tools.foot_start.clone();
    let shown = || {
        let mut child = foot.first_child();
        let mut last = None;
        while let Some(widget) = child {
            child = widget.next_sibling();
            last = Some(widget);
        }
        last.is_some_and(|button| button.get_visible())
    };
    assert!(!shown());
    host.borrow_mut()
        .dispatch(viewer_core::Command::Select(viewer_core::Selection::All));
    host.borrow_mut().show_the_tools();
    assert!(shown());
    host.borrow_mut()
        .dispatch(viewer_core::Command::Select(viewer_core::Selection::None));
    host.borrow_mut().show_the_tools();
    assert!(!shown());
}

/// The menu's entry puts the dialogue of settings up, what is done in a control of it holds in the
/// window at once, and what is no value stays in its entry with the reason under it and changes nothing
/// (ADR 11346).
#[gtk4::test]
fn a_row_of_the_settings_is_done_at_once() {
    use viewer_host::kept_settings::{Name, Value};
    use viewer_host::native_window::NativeWindow as _;
    let host = a_window();
    let entry = viewer_host::menu::ENTRIES
        .iter()
        .position(|entry| entry.label == "Settings…")
        .expect("an entry for them");
    host.borrow_mut().choose_command(entry);
    let dialog = dialogue(&host, "Settings");
    let entries = |text: &str| {
        let text = text.to_owned();
        descendant::<gtk4::Entry>(dialog.upcast_ref(), &move |entry| entry.text() == text)
    };
    let memory = entries("64").expect("the memory's entry, at the default");
    memory.set_text("lots");
    memory.emit_activate();
    assert!(memory.has_css_class("error"));
    assert_eq!(host.borrow().state.preferences.memo_text(), "64");
    memory.set_text("8");
    memory.emit_activate();
    assert!(!memory.has_css_class("error"));
    assert_eq!(host.borrow().state.preferences.memo_text(), "8");
    let save = descendant::<gtk4::DropDown>(dialog.upcast_ref(), &|list| {
        list.model().is_some_and(|words| words.n_items() == 3)
    })
    .expect("where a save goes");
    save.set_selected(2);
    assert_eq!(
        host.borrow().state.look.save,
        viewer_host::saving::SaveTo::Beside
    );
    let switch = descendant::<gtk4::Switch>(dialog.upcast_ref(), &|switch| !switch.is_active())
        .expect("a switch that is off");
    switch.set_active(true);
    assert!(host.borrow().state.null_font_substitute);

    // What another window changes is shown in the dialogue that is up, and read as nobody's doing here.
    let mut keeper = host.borrow().state.keeper.clone();
    let _ = keeper.keep_or_say(Value::Memory(32));
    host.borrow_mut().state_mut().keeper = keeper;
    host.borrow_mut().settings_moved();
    assert_eq!(memory.text(), "32");
    assert_eq!(
        host.borrow().state.keeper.value(Name::Memory),
        Value::Memory(32)
    );
}

/// The key for the document's own levels puts their dialogue up over the window, and its way on leads
/// to the settings (ADRs 1145, 11346).
#[gtk4::test]
fn what_this_document_may_do_is_a_dialogue_of_its_own() {
    use pdf_model::restriction::Operation;
    let host = a_window();
    host.borrow_mut()
        .key(gtk4::gdk::Key::r, viewer_host::Modifiers::NONE);
    let dialog = dialogue(&host, "What This Document May Do");
    let first = descendant::<gtk4::DropDown>(dialog.upcast_ref(), &|_| true).expect("a level");
    first.set_selected(2);
    let restrictions = host.borrow().state.restrictions;
    assert_ne!(
        restrictions.window(),
        restrictions
            .window()
            .with(Operation::FillInForm, viewer_core::RestrictionLevel::On),
        "the setting stands as it was"
    );
    assert_ne!(
        restrictions.document(),
        viewer_core::RestrictionOverride::NONE
    );
    click(&dialog, "For Every Document…");
    let _ = dialogue(&host, "Settings");
}

/// ADRs 4219 and 4331: a save the update refused puts the chooser up with the refusal and both
/// copies — the one under the document's own handler, its label naming the document's cipher and
/// calling it weak, and the one at revision 6, enabled only once the passwords are typed twice —
/// and Cancel leaves the document unsaved and nothing written beside it.
#[gtk4::test]
fn a_refused_save_puts_up_the_fresh_copy_chooser_with_both_copies_and_cancel_writes_nothing() {
    let host = a_window();
    let question = viewer_host::saving::fresh_copy_question(
        "no update keys this file the same way",
        Some(viewer_core::HandlerCipher::Rc4 { key_bits: 40 }),
    );
    host.borrow_mut().put_up_the_fresh_copy_chooser(&question);
    let dialog = dialogue(&host, "This file cannot take an update");
    let words = descendant::<gtk4::Label>(dialog.upcast_ref(), &|label| {
        label
            .text()
            .contains("no update keys this file the same way")
    })
    .expect("the refusal is in the chooser");
    assert!(words.text().contains("fresh-copy.pdf"), "{}", words.text());
    let carried = descendant::<gtk4::Button>(dialog.upcast_ref(), &|button| {
        button.label().as_deref() == Some(question.carried.as_str())
    })
    .expect("the copy under the document's own handler is offered");
    let label = carried.label().unwrap_or_default();
    assert!(
        label.contains("RC4 with a 40-bit key") && label.contains("weak"),
        "{label}"
    );
    assert!(
        carried.has_css_class("suggested-action"),
        "the default copy is the suggested answer"
    );
    let revision6 = descendant::<gtk4::Button>(dialog.upcast_ref(), &|button| {
        button.label().as_deref() == Some("Save a copy with new passwords (AES-256)")
    })
    .expect("the copy at revision 6 is offered beside it");
    assert!(!revision6.is_sensitive(), "no passwords are typed yet");
    let mut entries = Vec::new();
    let mut child = dialog.first_child();
    while let Some(widget) = child {
        collect_password_entries(&widget, &mut entries);
        child = widget.next_sibling();
    }
    assert_eq!(entries.len(), 4, "two passwords, each typed twice");
    for (entry, typed) in entries.iter().zip(["reader", "reader", "keeper", "keeper"]) {
        entry.set_text(typed);
    }
    assert!(revision6.is_sensitive(), "both passwords typed twice");
    entries[3].set_text("keepr");
    assert!(!revision6.is_sensitive(), "a repetition that differs");
    click(&dialog, "Cancel");
    let beside =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/PDF20_AN001-BPC.fresh-copy.pdf");
    assert!(!beside.exists(), "nothing was written");
}

/// Every `GtkPasswordEntry` under `widget`, in the order they are laid out.
fn collect_password_entries(widget: &gtk4::Widget, into: &mut Vec<gtk4::PasswordEntry>) {
    if let Some(entry) = widget.downcast_ref::<gtk4::PasswordEntry>() {
        into.push(entry.clone());
        return;
    }
    let mut child = widget.first_child();
    while let Some(inner) = child {
        collect_password_entries(&inner, into);
        child = inner.next_sibling();
    }
}

/// **A print job holds the reader's hands off the document it prints** (review 2473-W01, ADR
/// 4127's hold made whole): while a page draws for the printer the window's loop turns, and a
/// dropped file, a press on the page and a tool button would each act on the core that is under
/// the print operation's intent. Each is held and said; the dropped file waits, and opens once
/// the job has ended.
#[gtk4::test]
fn a_print_job_holds_a_drop_a_press_and_a_tool_button_until_it_ends() {
    use viewer_core::{Answer, Command, PointerAction, Printing, Query, Sheet};
    let host = a_window();
    let begun: Vec<_> = host
        .borrow_mut()
        .state
        .viewer
        .handle(Command::Print(Printing::Start(Sheet {
            media: None,
            scale: 1.0,
            page_scale: 1.0,
        })))
        .collect();
    drop(begun);
    let Answer::PrintPage(printed) = host.borrow().state.viewer.query(Query::PrintPage(0)) else {
        panic!("the core granted the print operation");
    };
    // What the grant and `start_a_printed_page` leave while a page draws.
    let printed_document = host.borrow().state.documents.focused();
    host.borrow_mut().state.printing = Some(printed_document);
    host.borrow_mut().print_sheet = Some(viewer_host::printing::PrintingPage::start(printed));

    let document = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../doc/PDF20_AN001-BPC.pdf")
        .canonicalize()
        .expect("the committed document exists");
    host.borrow_mut()
        .dropped(&gio::File::for_path(&document).uri());
    let began = Instant::now();
    let context = glib::MainContext::default();
    while began.elapsed() < Duration::from_secs(3) && host.borrow().state.documents.len() == 1 {
        if !context.iteration(false) {
            std::thread::sleep(Duration::from_millis(2));
        }
    }
    assert_eq!(
        host.borrow().state.documents.len(),
        1,
        "a file dropped mid-job opened and took the focus"
    );
    let said = host.borrow().ui.status.text();
    assert!(said.contains("print"), "the drop is said as held: {said}");

    host.borrow_mut().say("");
    host.borrow_mut()
        .pointer(40.0, 40.0, PointerAction::Pressed);
    let said = host.borrow().ui.status.text();
    assert!(said.contains("print"), "the press is said as held: {said}");

    host.borrow_mut().say("");
    let buttons = host.borrow().ui.tools.buttons();
    assert_ne!(buttons.len(), 0, "the tools are there");
    for (_, button) in &buttons {
        button.emit_clicked();
    }
    let said = host.borrow().ui.status.text();
    assert!(
        said.contains("print"),
        "a tool button is said as held: {said}"
    );

    if let Some(drawing) = host.borrow_mut().print_sheet.take() {
        drawing.stop();
        drop(drawing.finish());
    }
    host.borrow_mut().end_the_print_job();
    // §8.11.4.5: the job's end reverts the printed document to the screen's reading, which it
    // can only do while that document is the one in front.
    assert!(
        !matches!(
            host.borrow().state.viewer.query(Query::PrintPage(0)),
            Answer::PrintPage(_)
        ),
        "the printed document is still under the print operation's intent"
    );
    turn_until(&host, "opened the file dropped mid-job", |host| {
        host.state.documents.len() == 2
    });
}

/// A sentence carrying a document's text — here an escape sequence and a right-to-left override,
/// as a `/URI` or a field name may hold them — reaches the status label through the hosts' one
/// escape, as it reaches the terminal (review 2501's I03, ADR 4392).
#[gtk4::test]
fn a_said_sentence_shows_no_escape_or_bidirectional_control() {
    let host = a_window();
    let host = host.borrow();
    host.say("link: https://a.example/\u{1b}]0;x\u{7}\u{202e}txt");
    let said = host.ui.status.text();
    assert!(
        !said.chars().any(viewer_host::untrusted::escaped),
        "{said:?}"
    );
    assert!(
        said.contains("\\u{1b}") && said.contains("\\u{202e}"),
        "{said:?}"
    );
}

/// Table 147's `/HideMenubar` hides the key table's command menus and leaves the reader's levels:
/// "\[a] flag specifying whether to hide the interactive PDF processor's menu bar when the
/// document is active" is obeyed over the commands, every one still on its key, and a
/// button for the restriction levels takes their place, which `CLAUDE.md` principle 3 decides (A2234, ADR 6189).
#[gtk4::test]
fn hide_menubar_takes_the_command_menus_and_leaves_the_levels() {
    let directory =
        std::env::temp_dir().join(format!("quorra-gtk-hide-menubar-{}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("a temporary directory");
    let path = directory.join("hidden.pdf");
    std::fs::write(
        &path,
        super::print_losses_tests::written(&[
            "<< /Type /Catalog /Pages 2 0 R /ViewerPreferences << /HideMenubar true >> >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] >>",
        ]),
    )
    .expect("the document is written");
    let host = a_window_on(&path);
    std::fs::remove_dir_all(&directory).expect("the temporary directory is removed");
    let host = host.borrow();
    assert!(
        !host.ui.commands.document.is_visible() && !host.ui.commands.program.is_visible(),
        "the command menus are hidden"
    );
    assert!(host.ui.levels.is_visible(), "the way to the levels stays");

    let plain = a_window();
    let plain = plain.borrow();
    assert!(
        plain.ui.commands.document.is_visible() && !plain.ui.levels.is_visible(),
        "a document that does not ask has them in the menu"
    );
}

/// **The unsaved mark is the document's it is about**: `Event::Dirty` for a document behind the one
/// in front — a submission's answer, a timer's script — marks the parked document and leaves the
/// title of the one in front alone (ADR 9527).
#[gtk4::test]
fn an_unsaved_mark_of_a_document_behind_is_kept_with_it() {
    use viewer_host::native_window::NativeWindow as _;
    let host = a_window();
    let first = host.borrow().state.documents.focused();
    let document = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../doc/PDF20_AN001-BPC.pdf")
        .canonicalize()
        .expect("the committed document exists");
    host.borrow_mut()
        .dropped(&gio::File::for_path(&document).uri());
    turn_until(&host, "opened the dropped file", |host| {
        host.state.documents.len() == 2 && host.state.documents.focused() != first
    });
    let marked = viewer_core::Event::Dirty {
        document: first,
        dirty: true,
    };
    host.borrow_mut()
        .react(marked, &mut std::collections::VecDeque::new());
    let mut host = host.borrow_mut();
    assert!(!host.state.showing.dirty, "the one in front holds no edit");
    let parked = host.state.documents.parked_mut(first).expect("parked");
    assert!(parked.dirty, "the one behind does");
}

/// The window's close button asks about work that is in no file, in the tab behind too, and the
/// answer that saves nothing closes the window (ADR 10054).
#[gtk4::test]
fn the_close_button_asks_about_unsaved_work() {
    use viewer_host::native_window::{Asked, NativeWindow as _};
    let host = a_window();
    let window = host.borrow().ui.window.clone();
    let document = host.borrow().state.documents.focused();
    host.borrow_mut().state.showing.dirty = true;
    window.close();
    assert!(window.is_visible(), "nothing closes unasked");
    assert!(host.borrow().state.close_asked, "and the question is up");
    let about = Asked::Close {
        closing: viewer_host::unsaved::Closing::Window,
        document,
    };
    host.borrow_mut().answer_the_question(about.clone(), false);
    assert!(window.is_visible() && !host.borrow().state.close_asked);
    window.close();
    host.borrow_mut().answer_the_question(about, true);
    assert!(!window.is_visible(), "a yes closes without saving");
}

/// The window comes up as the person left the last one, and what they change is the next one's:
/// the size, the form of the tools, the arrangement of a document that states none (ADR 11240).
#[gtk4::test]
fn the_window_is_as_the_person_left_it() {
    use viewer_host::kept_settings::AtLaunch;
    use viewer_host::native_window::NativeWindow as _;
    use viewer_host::tools::Form;
    let file = std::env::temp_dir().join(format!("quorra-gtk-kept-{}.txt", std::process::id()));
    std::fs::write(&file, "window-size = 640x480\ntools = ribbon\n").expect("the settings");
    let start = AtLaunch::of(file.clone(), crate::DELIVERED);
    let (settings, reader) = start.words().into_parts();
    let document = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/PDF20_AN001-BPC.pdf");
    let opening = Opening::start(
        &document,
        None,
        WidgetAppearances::Delegated,
        settings,
        reader,
    )
    .expect("the committed document is on disk");
    let app = super::test_application::registered();
    let host = Host::open(&app, opening, Trace::off(Instant::now()));
    host.borrow_mut().state_mut().keeper = start.keeper();
    let window = host.borrow().ui.window.clone();
    assert_eq!(window.default_size(), (640, 480));
    assert_eq!(host.borrow().state.tools.form, Form::Large);
    host.borrow_mut().resized(400, 400);
    turn_until(&host, "took the opened document", |host| {
        host.state.anticipated.is_none() && host.state.awaiting.is_none()
    });
    host.borrow_mut().state.presented = true;

    let row = viewer_host::menu::ENTRIES
        .iter()
        .position(|entry| entry.does == viewer_host::menu::Does::Tools(Form::Small))
        .expect("the entry");
    host.borrow_mut().choose_command(row);
    window.set_default_size(700, 500);
    window.close();
    assert_eq!(
        std::fs::read_to_string(&file).expect("the settings"),
        "window-size = 700x500\n",
        "the row of small tools is what this program is delivered with"
    );
    drop(std::fs::remove_file(file));
}
