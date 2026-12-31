//! The panels of one answer each, through the worker (ADR 5189): the panel's key asks for §12.3.3's
//! outline, §8.11.4.3's layers, §12.4.3's threads and §14.3.3's properties, each panel's rows are
//! the in-process viewer's rows for the same document (`viewer_host::panel::rows` read either side
//! of the pipe), and a press on an outline item turns both to its page; §12.3.4's rows are asked a
//! page at a time and are the in-process viewer's rows (ADR 5294).

use std::cell::RefCell;
use std::rc::Rc;

use gtk4::prelude::*;
use viewer_core::{Answer, Command, Query};
use viewer_host::panel::{self, RowAction, Tab};

use super::pointer::both_sides;
use super::{turn_until, written};
use crate::confined::ConfinedWindow;
use crate::confined::panels::SHOWN;

/// `objects` as a PDF file, numbered from 1 in order, with object 1 its catalog and `info` the
/// trailer's `/Info` where it is `Some`.
pub(super) fn a_document(objects: &[String], info: Option<usize>) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(
            format!("{} 0 obj\n{body}\nendobj\n", index.saturating_add(1)).as_bytes(),
        );
    }
    let xref = out.len();
    let size = objects.len().saturating_add(1);
    out.extend_from_slice(format!("xref\n0 {size}\n0000000000 65535 f \n").as_bytes());
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    let info = info.map_or_else(String::new, |info| format!(" /Info {info} 0 R"));
    out.extend_from_slice(
        format!("trailer\n<< /Size {size} /Root 1 0 R{info} >>\nstartxref\n{xref}\n%%EOF\n")
            .as_bytes(),
    );
    out
}

/// Two pages of 300 by 200 points, a §12.3.3 outline of two items — "Opening" at page one and
/// "Closing" at page two, each by a Table 151 `/Dest` — and a §14.3.3 `/Info` titled "Panels".
fn an_outlined_document() -> Vec<u8> {
    an_outlined_document_opening("")
}

/// [`an_outlined_document`] with `catalog` written into its catalog: Table 29's `/PageMode`.
fn an_outlined_document_opening(catalog: &str) -> Vec<u8> {
    let objects = [
        format!("<< /Type /Catalog /Pages 2 0 R /Outlines 5 0 R{catalog} >>"),
        "<< /Type /Pages /Count 2 /Kids [3 0 R 4 0 R] >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] >>".to_owned(),
        "<< /Type /Outlines /First 6 0 R /Last 7 0 R /Count 2 >>".to_owned(),
        "<< /Title (Opening) /Parent 5 0 R /Next 7 0 R /Dest [3 0 R /Fit] >>".to_owned(),
        "<< /Title (Closing) /Parent 5 0 R /Prev 6 0 R /Dest [4 0 R /Fit] >>".to_owned(),
        "<< /Title (Panels) >>".to_owned(),
    ];
    a_document(&objects, Some(8))
}

/// **Every panel this window shows says what the in-process window's says** (ADR 5189): the
/// panel's key shows the notebook and asks for the answers, each of the four panels' rows read
/// from what the worker answered equal the rows read from the in-process viewer, a slot holds a
/// tree, and the "Closing" item's press turns both viewers to page two.
#[gtk4::test]
fn the_panels_through_the_worker_are_the_in_process_panels() {
    let path = written("panels", &an_outlined_document());
    let (window, mut viewer) = both_sides(&path);
    assert!(
        window.borrow().side.built.is_none(),
        "nothing of the panels is asked before they are shown"
    );
    let _ = window
        .borrow_mut()
        .pressed(gtk4::gdk::Key::o, gtk4::gdk::ModifierType::empty());
    turn_until(&window, "built the panels", |window| {
        window.side.built.is_some()
    });
    // The answers the panels were built from, not the last exchange's: an exchange after the one
    // that carried them, such as the display's own crossing, carries none (ADR 5381).
    let built = window
        .borrow()
        .side
        .built
        .clone()
        .expect("the panels were built");
    for tab in SHOWN {
        assert_eq!(
            panel::rows(*tab, &*built),
            panel::rows(*tab, &viewer),
            "the {} panel",
            tab.label()
        );
    }
    {
        let window = window.borrow();
        assert!(
            window.side.notebook.is_visible(),
            "the key shows the panels"
        );
        assert!(
            window
                .side
                .slots
                .iter()
                .all(|slot| slot.first_child().is_some()),
            "every panel is built"
        );
        for (tab, slot) in SHOWN.iter().zip(&window.side.slots) {
            let name = window
                .side
                .notebook
                .tab_label(slot)
                .expect("a list has a name");
            let empty = matches!(
                tab,
                Tab::Comments | Tab::Finds | Tab::Layers | Tab::Files | Tab::Articles
            );
            assert_eq!(name.has_css_class("dim-label"), empty, "{}", tab.label());
            assert_eq!(name.tooltip_text().is_some(), empty, "{}", tab.label());
        }
    }
    let rows = panel::rows(Tab::Contents, &viewer).expect("the contents panel is one answer");
    let closing = rows
        .iter()
        .find(|row| row.label == "Closing")
        .expect("the outline's second item is a row");
    let RowAction::Activate(object) = closing.action.clone() else {
        panic!("an outline item's row activates its item");
    };
    let _ = viewer.handle(Command::Activate(object)).count();
    assert!(
        matches!(
            viewer.query(Query::CurrentPage),
            Answer::Page { index: 1, .. }
        ),
        "the in-process viewer followed the item"
    );
    let press = window.borrow().row_sink();
    press(&closing.action);
    turn_until(&window, "followed the outline item to page two", |window| {
        window.at.as_ref().is_some_and(|at| at.0 == 1)
    });
    let _ = std::fs::remove_file(&path);
}

/// The first widget of `within` that `is` one, a row of a list among them.
fn first_of(within: &gtk4::Widget, is: &dyn Fn(&gtk4::Widget) -> bool) -> Option<gtk4::Widget> {
    if is(within) {
        return Some(within.clone());
    }
    let mut child = within.first_child();
    while let Some(widget) = child {
        if let Some(found) = first_of(&widget, is) {
            return Some(found);
        }
        child = widget.next_sibling();
    }
    None
}

/// What *About* in the confined window says of `label`, by the answers it was built from.
fn said_of(window: &ConfinedWindow, label: &str) -> Option<String> {
    let (heard, _) = window.side.about.as_ref()?;
    panel::rows(Tab::Document, heard.as_ref())?
        .into_iter()
        .find(|row| row.label == label)?
        .detail
}

/// Types `words` into the row of *About* that is called `name` and says `before`, as a person does by a
/// press on it and Enter, and waits until the worker's document says them.
fn typed_into(
    window: &Rc<RefCell<ConfinedWindow>>,
    slot: &gtk4::Box,
    name: &str,
    before: &str,
    words: &str,
) {
    let found = RefCell::new(None);
    turn_until(window, "put the row on the screen", |_| {
        *found.borrow_mut() = first_of(slot.upcast_ref(), &|widget| {
            widget.has_css_class("quorra-typed-here")
                && first_of(widget, &|within| {
                    within
                        .downcast_ref::<gtk4::Label>()
                        .is_some_and(|label| label.text() == format!("{name}:"))
                })
                .is_some()
        });
        found.borrow().is_some()
    });
    let row = found.into_inner().expect("a row to type in");
    // What a press on the row and Enter on it both do.
    row.set_widget_name("typing");
    let line = first_of(&row, &|widget| widget.is::<gtk4::Entry>())
        .and_downcast::<gtk4::Entry>()
        .expect("the row's text is a line");
    assert_eq!(line.text(), before);
    line.set_text(words);
    line.emit_activate();
    turn_until(window, "said what was typed", |window| {
        said_of(window, &format!("{name}:")).as_deref() == Some(words)
    });
}

/// **A title and an author are typed in *About* where they are read, behind the pipe as in the open window** (ADR 11314):
/// a press on the row makes its text a line, Enter says what stands in it of the worker's document, the
/// row then says it in the list that stood there before, and Undo takes it back.
#[gtk4::test]
fn a_title_is_typed_in_about_through_the_worker() {
    let path = written("about", &an_outlined_document());
    let (window, _) = both_sides(&path);
    let _ = window
        .borrow_mut()
        .pressed(gtk4::gdk::Key::o, gtk4::gdk::ModifierType::empty());
    turn_until(&window, "built About", |window| {
        said_of(window, "Title:").is_some()
    });
    let at = SHOWN.iter().position(|tab| *tab == Tab::Document);
    let slot = {
        let window = window.borrow();
        let at = at.expect("About is a panel of this window");
        let shown = u32::try_from(at).expect("a handful of panels");
        window.side.notebook.set_current_page(Some(shown));
        window.side.slots[at].clone()
    };
    typed_into(&window, &slot, "Title", "Panels", "What the Panels Say");
    let list = slot.first_child().expect("the panel is built");
    typed_into(&window, &slot, "Author", "", "One Person");
    assert_eq!(slot.first_child(), Some(list), "the list is the one it was");
    assert!(window.borrow().edits.unsaved(), "the document is changed");

    window.borrow_mut().dispatch(Command::Undo);
    turn_until(&window, "took the author back", |window| {
        said_of(window, "Author:").as_deref() == Some(viewer_host::about::SAYS_NOTHING)
    });
    window.borrow_mut().dispatch(Command::Undo);
    turn_until(&window, "took the title back", |window| {
        said_of(window, "Title:").as_deref() == Some("Panels")
    });
    let _ = std::fs::remove_file(&path);
}

/// Two pages of 300 by 200 points labelled by §12.4.2's lower-case roman style, page one stating a
/// §12.3.4 `/Thumb` of two by two samples — red, green, blue and white — and page two none.
fn a_thumbnailed_document() -> Vec<u8> {
    let samples = "FF000000FF000000FFFFFFFF>";
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /PageLabels << /Nums [0 << /S /r >>] >> >>".to_owned(),
        "<< /Type /Pages /Count 2 /Kids [3 0 R 4 0 R] >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Thumb 5 0 R >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] >>".to_owned(),
        format!(
            "<< /Width 2 /Height 2 /ColorSpace /DeviceRGB /BitsPerComponent 8 \
             /Filter /ASCIIHexDecode /Length {} >>\nstream\n{samples}\nendstream",
            samples.len()
        ),
    ];
    a_document(&objects, None)
}

/// A texture's samples, row by row, in the texture's own format.
fn samples_of(texture: &gtk4::gdk::MemoryTexture) -> (i32, i32, Vec<u8>) {
    let (width, height) = (texture.width(), texture.height());
    let stride = usize::try_from(width)
        .ok()
        .and_then(|width| width.checked_mul(4))
        .expect("a test miniature's row of four-byte samples fits");
    let length = usize::try_from(height)
        .ok()
        .and_then(|height| height.checked_mul(stride))
        .expect("a test miniature's samples fit");
    let mut samples = vec![0; length];
    texture.download(&mut samples, stride);
    (width, height, samples)
}

/// **A page's row through the worker is the in-process row** (ADR 5294): nothing is asked of the
/// pages before the panel is shown; a row the list asks for is `Busy` until the worker has
/// answered its page, and then carries `viewer_host::page_entry`'s label and miniature read from
/// what the worker answered, equal to the in-process viewer's for both pages — page one's `/Thumb`
/// sample for sample, and page two's absence; a row activated turns the worker's viewer to its
/// page.
#[gtk4::test]
fn a_page_s_row_through_the_worker_is_the_in_process_row() {
    let path = written("miniatures", &a_thumbnailed_document());
    let (window, viewer) = both_sides(&path);
    assert!(
        window.borrow().side.wanted_pages.is_empty()
            && window.borrow().side.miniatures.borrow().is_empty(),
        "no page's row is asked for before the panel is shown"
    );
    let _ = window
        .borrow_mut()
        .pressed(gtk4::gdk::Key::o, gtk4::gdk::ModifierType::empty());
    turn_until(&window, "built the panels", |window| {
        window.side.built.is_some()
    });
    let row = window.borrow().page_sink();
    for page in 0..2 {
        // Asked here as the list asks when GTK binds the row, which it may already have done.
        let _ = row(page);
        turn_until(&window, "held the worker's answer for the row", |window| {
            window.side.miniatures.borrow().shared(page).is_some()
        });
        let crate::pages::Answer::Row(held) = row(page) else {
            panic!("page {page}'s row is answered once the worker has answered for it");
        };
        let entry = viewer_host::page_entry(&viewer, page);
        assert_eq!(held.label, entry.label, "page {page}'s label");
        let in_process = entry.thumbnail.as_ref().map(|image| {
            samples_of(&crate::page::thumbnail(image).expect("the in-process miniature converts"))
        });
        assert_eq!(
            held.picture.as_ref().map(samples_of),
            in_process,
            "page {page}'s miniature"
        );
    }
    assert!(
        window
            .borrow()
            .side
            .miniatures
            .borrow()
            .shared(0)
            .is_some_and(|held| held.picture.is_some()),
        "page one states a /Thumb, so its row has a picture"
    );
    let show = window.borrow().show_page_sink();
    show(1);
    turn_until(&window, "turned to page two from its row", |window| {
        window.at.as_ref().is_some_and(|at| at.0 == 1)
    });
    let _ = std::fs::remove_file(&path);
}

/// One page, and a §12.3.5 collection of two §7.11.4 files laid out by §12.3.6's `Linear`
/// navigator, opening on the text file (`/D`), with Table 155's `CompressedSize` as a column — the
/// row `Linear` previews shows the schema's fields: `extracted`, five bytes of text whose
/// Table 45 `/CheckSum` is sixteen zero bytes, which is not their MD5; and `inner.pdf`, the
/// thumbnailed document above, whose first page's `/Thumb` is §12.3.6's preview of it.
pub(super) fn a_collection(extracted: &str) -> Vec<u8> {
    let inner = String::from_utf8(a_thumbnailed_document()).expect("the inner document is text");
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles << /Names [(inner.pdf) 6 0 R \
         (notes) 4 0 R] >> >> /Collection << /Type /Collection /D (notes) /View /C /Navigator << \
         /Layout /Linear >> /Schema << /packed << /Subtype /CompressedSize /N (Packed) >> >> >> >>"
            .to_owned(),
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] >>".to_owned(),
        format!("<< /Type /Filespec /F ({extracted}) /UF ({extracted}) /EF << /F 5 0 R >> >>"),
        "<< /Type /EmbeddedFile /Subtype /text#2Fplain /Params << /Size 5 /CheckSum \
         <00000000000000000000000000000000> >> /Length 5 >>\nstream\nhello\nendstream"
            .to_owned(),
        "<< /Type /Filespec /F (inner.pdf) /UF (inner.pdf) /EF << /F 7 0 R >> >>".to_owned(),
        format!(
            "<< /Type /EmbeddedFile /Subtype /application#2Fpdf /Length {} >>\nstream\n{inner}\
             \nendstream",
            inner.len()
        ),
    ];
    a_document(&objects, None)
}

/// **§7.11.4's files through the worker are the in-process files** (ADR 5301): the panel's rows,
/// read from the worker's stream-less list by `viewer_host::panel::files_panel`, equal the rows
/// read from the in-process viewer — Table 155's `CompressedSize` column included, which is the one
/// fact about a stream that crosses — and are shown as a tree; `inner.pdf`'s preview
/// is asked when its row is bound and is the in-process preview; and a press on the text file's
/// row brings its bytes back and writes them beside the document as the in-process window would.
#[gtk4::test]
fn the_files_panel_through_the_worker_is_the_in_process_panel() {
    let extracted = format!("viewer-gtk-confined-{}-extracted.txt", std::process::id());
    let path = written("files", &a_collection(&extracted));
    let (window, viewer) = both_sides(&path);
    // Nothing pressed: Table 153's `/View C` is not `H`, so the collection is presented when the
    // document opens (ADR 5317).
    // The panel the window built rather than the answers it was built from: an exchange a row's
    // preview asks for can replace those within the same look, before a turn sees them.
    turn_until(&window, "built the files panel", |window| {
        window.side.files.is_some()
    });

    let files = match viewer.query(Query::Attachments) {
        Answer::Attachments(files) => files,
        _ => Vec::new(),
    };
    let external = match viewer.query(Query::ExternalFiles) {
        Answer::ExternalFiles(external) => external,
        _ => Vec::new(),
    };
    let Answer::Collection {
        collection,
        initial,
        order,
    } = viewer.query(Query::Collection)
    else {
        panic!("the document states a collection");
    };
    let in_process = panel::files_panel(
        &files,
        &external,
        Some((&collection, &initial, order.as_slice())),
    );
    assert!(
        in_process
            .iter()
            .any(|row| row.cells.iter().any(|cell| cell.value == "5")),
        "the text file's row shows its five packed bytes, so the column is exercised: \
         {in_process:?}"
    );
    assert!(
        window
            .borrow()
            .side
            .files
            .as_ref()
            .is_some_and(|(rows, scattered)| *rows == in_process && !*scattered),
        "the panel shows those rows, as a tree: `Linear` is not §12.3.6's FreeForm scatter"
    );

    // §12.3.6's preview: asked as GTK asks when it binds the row, which it may already have done.
    let preview = window.borrow().preview_sink();
    let _ = preview("inner.pdf");
    turn_until(&window, "held the worker's preview", |window| {
        window.side.previews.borrow().get("inner.pdf").is_some()
    });
    let in_process = panel::attachment_preview(&viewer, "inner.pdf")
        .expect("a viewer here knows")
        .map(|image| {
            samples_of(&crate::page::thumbnail(&image).expect("the in-process preview converts"))
        });
    assert!(
        in_process.is_some(),
        "inner.pdf's first page states a /Thumb"
    );
    assert_eq!(
        match preview("inner.pdf") {
            crate::tree::Preview::Drawn(picture) => picture.as_ref().map(samples_of),
            crate::tree::Preview::Busy => None,
        },
        in_process,
        "inner.pdf's preview"
    );

    // §7.11.4's bytes, by the action of the row the panel shows: the exchange that brought the
    // preview carried no panels' answers, and the panel was built again from the rows it held.
    let row = window
        .borrow()
        .side
        .files
        .as_ref()
        .and_then(|(rows, _)| rows.iter().find(|row| row.label == extracted).cloned())
        .expect("the text file is a row");
    let press = window.borrow().row_sink();
    press(&row.action);
    let target = path.with_file_name(&extracted);
    turn_until(&window, "wrote the extracted file", |window| {
        window
            .said
            .as_deref()
            .is_some_and(|said| said.starts_with("wrote 5 bytes to "))
    });
    let written_bytes = std::fs::read(&target).expect("the file was written beside the document");
    let _ = std::fs::remove_file(&target);
    assert_eq!(
        written_bytes, b"hello",
        "the extracted bytes are the stream's"
    );
    let _ = std::fs::remove_file(&path);
}

/// The tab of [`SHOWN`] the notebook is on, where it is shown.
fn shown_on(window: &ConfinedWindow) -> Option<Tab> {
    let notebook = &window.side.notebook;
    if !notebook.is_visible() {
        return None;
    }
    let at = notebook.current_page()?;
    SHOWN.get(usize::try_from(at).ok()?).copied()
}

/// **A document opens on the panel it asks for** (ADR 5317): §12.3.5's collection on the files
/// panel, since Table 153's `/View` is not `H`, and Table 29's `/PageMode /UseOutlines` on the
/// contents panel — each with nothing pressed, its answers asked behind page one — while a document
/// that asks for neither leaves the panels hidden and unasked.
#[gtk4::test]
fn a_document_opens_on_the_panel_it_asks_for() {
    let extracted = format!("viewer-gtk-confined-{}-presented.txt", std::process::id());
    let collection = written("presented-collection", &a_collection(&extracted));
    let window = super::a_window(&collection);
    turn_until(&window, "showed the collection's files", |window| {
        window.side.files.is_some()
    });
    assert_eq!(shown_on(&window.borrow()), Some(Tab::Files));

    let outlined = written(
        "presented-outlines",
        &an_outlined_document_opening(" /PageMode /UseOutlines"),
    );
    let window = super::a_window(&outlined);
    turn_until(&window, "built the panels", |window| {
        window.side.built.is_some()
    });
    assert_eq!(shown_on(&window.borrow()), Some(Tab::Contents));

    let plain = written("presented-none", &an_outlined_document());
    let window = super::a_window(&plain);
    turn_until(&window, "heard which panel it opens on", |window| {
        window.side.opening == crate::confined::panels::AtOpening::Answered
    });
    // One more exchange, which would carry the panels' answers had the presentation asked for them.
    window.borrow_mut().reask = true;
    window.borrow_mut().send_held();
    turn_until(&window, "answered the exchange after", |window| {
        window
            .worker
            .as_ref()
            .is_some_and(|worker| worker.waits_since().is_none())
    });
    assert_eq!(shown_on(&window.borrow()), None);
    assert!(
        window.borrow().side.built.is_none(),
        "a document that asks for no panel has none asked"
    );
    for path in [collection, outlined, plain] {
        let _ = std::fs::remove_file(&path);
    }
}

/// Table 158's `/Direction` `N` takes the page out while the files are on the screen, and the
/// panel's key gives it back with them put away, in the confined window as in the other (ADR 9772).
#[gtk4::test]
fn files_that_have_the_whole_window_give_the_page_back_when_put_away() {
    let document = written(
        "whole-window",
        &an_outlined_document_opening(
            " /PageMode /UseOutlines /Collection << /Type /Collection /Split << /Direction /N >> >>",
        ),
    );
    let window = super::a_window(&document);
    turn_until(&window, "built the panels", |window| {
        window.side.built.is_some()
    });
    let page = |window: &ConfinedWindow| {
        window
            .side
            .page
            .as_ref()
            .is_some_and(WidgetExt::get_visible)
    };
    assert_eq!(shown_on(&window.borrow()), Some(Tab::Files));
    assert!(!page(&window.borrow()), "the files have the window");
    window.borrow_mut().toggle_panels();
    assert_eq!(shown_on(&window.borrow()), None);
    assert!(page(&window.borrow()), "and now the page");
    window.borrow_mut().toggle_panels();
    assert!(!page(&window.borrow()));
    let _ = std::fs::remove_file(&document);
}

/// A page turn that moves the files list builds that panel and leaves the outline the reader
/// scrolled and opened: the outline's list is the widget it was (ADR 9827).
#[gtk4::test]
fn a_page_turn_that_moves_the_files_leaves_the_outline_alone() {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /Outlines 5 0 R >>",
        "<< /Type /Pages /Count 2 /Kids [3 0 R 4 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Annots [7 0 R] >>",
        "<< /Type /Outlines /First 6 0 R /Last 6 0 R /Count 1 >>",
        "<< /Title (Closing) /Parent 5 0 R /Dest [4 0 R /Fit] >>",
        "<< /Type /Annot /Subtype /FileAttachment /Rect [20 20 40 40] /F 4 /FS 8 0 R >>",
        "<< /Type /Filespec /F (notes.txt) /UF (notes.txt) /EF << /F 9 0 R >> >>",
        "<< /Type /EmbeddedFile /Length 5 >>\nstream\nhello\nendstream",
    ]
    .map(str::to_owned);
    let path = written("panels-files", &a_document(&objects, None));
    let window = super::a_window(&path);
    window.borrow_mut().toggle_panels();
    turn_until(&window, "built the panels", |window| {
        window.side.built.is_some()
    });
    let lists = |window: &ConfinedWindow| {
        [Tab::Contents, Tab::Files].map(|tab| {
            let at = SHOWN.iter().position(|shown| *shown == tab);
            at.and_then(|at| window.side.slots.get(at))
                .and_then(WidgetExt::first_child)
                .expect("a built panel has its list")
        })
    };
    let before = lists(&window.borrow());

    window
        .borrow_mut()
        .dispatch(Command::GoTo(viewer_core::PageTarget::Next));
    turn_until(&window, "listed page two's file", |window| {
        window
            .side
            .files
            .as_ref()
            .is_some_and(|(rows, _)| rows.iter().any(|row| row.label.contains("notes.txt")))
    });
    let after = lists(&window.borrow());
    assert_eq!(after[0], before[0], "the outline is left as it was");
    assert_ne!(after[1], before[1], "the files list is another");
    let _ = std::fs::remove_file(&path);
}
