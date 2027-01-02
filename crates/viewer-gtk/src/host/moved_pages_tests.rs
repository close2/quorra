//! Pages moved, turned, doubled and taken out in the window over a worker, by its own commands, and what
//! follows them: the panel's lists, an undo, the three files that are saved, and a worker that dies. Built on
//! a display, under `Xvfb` in the gates.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use gtk4::prelude::*;
use viewer_core::{Answer, Command, PageTarget, Query};
use viewer_host::menu::Does;
use viewer_host::native_window::NativeWindow as _;
use viewer_host::panel::Tab;
use viewer_host::saving::SaveTo;
use viewer_host::{comment_list, find_list};

use super::Host;
use super::chrome_tests::{a_window_on, click, descendant, dialogue, turn_until};
use super::hearing::Later;
use super::print_losses_tests::written;
use super::worker_process;
use crate::scratch_dir::ScratchFile;

/// Three pages with a word of their own each, and a note on the last.
fn three_words() -> Vec<u8> {
    let words = ["first", "second", "third"].map(|word| {
        let line = format!("BT /F 20 Tf 20 200 Td ({word}) Tj ET");
        format!("<< /Length {} >>\nstream\n{line}\nendstream", line.len())
    });
    let page = |contents: u32, annotations: &str| {
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Contents {contents} 0 R {annotations} \
             /Resources << /Font << /F 9 0 R >> >> >>"
        )
    };
    written(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 >>",
        &page(6, ""),
        &page(7, ""),
        &page(8, "/Annots [10 0 R]"),
        &words[0],
        &words[1],
        &words[2],
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
        "<< /Type /Annot /Subtype /Text /P 5 0 R /F 28 /Rect [200 200 220 220] /Name /Note \
         /T (Ada) /Contents (Is this right?) >>",
    ])
}

/// Chooses the command of the menus that `is` it.
fn choose(host: &Rc<RefCell<Host>>, is: impl Fn(&Does) -> bool) {
    let index = viewer_host::menu::ENTRIES
        .iter()
        .position(|entry| is(&entry.does))
        .expect("the table has it");
    host.borrow_mut().choose_command(index);
}

fn named(host: &Rc<RefCell<Host>>, label: &str) {
    let index = viewer_host::menu::ENTRIES
        .iter()
        .position(|entry| entry.label == label)
        .expect("the table has it");
    host.borrow_mut().choose_command(index);
}

fn key(host: &Rc<RefCell<Host>>, letter: gtk4::gdk::Key) {
    host.borrow_mut().key(letter, viewer_host::Modifiers::CTRL);
}

/// The page in front and how many there are, as the window has heard.
fn stands(host: &Host) -> Option<(usize, usize)> {
    host.state.viewer.page_of(host.state.documents.focused())
}

/// The items of the list that `tab` shows.
fn listed(host: &Host, tab: Tab) -> Vec<gtk4::glib::Object> {
    let slot = &host.ui.slots[tab.index()];
    let model = if tab == Tab::Pages {
        descendant::<gtk4::GridView>(slot.upcast_ref(), &|_| true).and_then(|grid| grid.model())
    } else {
        descendant::<gtk4::ListView>(slot.upcast_ref(), &|_| true).and_then(|list| list.model())
    };
    let Some(model) = model else {
        return Vec::new();
    };
    (0..model.n_items())
        .filter_map(|at| model.item(at))
        .collect()
}

/// The names of the pages over the finds, or over the comments.
fn headings(host: &Host, tab: Tab) -> Vec<String> {
    listed(host, tab)
        .into_iter()
        .filter_map(|item| {
            let held = item.downcast::<gtk4::glib::BoxedAnyObject>().ok()?;
            if tab == Tab::Finds {
                match &*held.borrow::<find_list::Row>() {
                    find_list::Row::Heading(page) => Some(page.clone()),
                    find_list::Row::Find(_) => None,
                }
            } else {
                match &*held.borrow::<comment_list::Row>() {
                    comment_list::Row::Heading(page) => Some(page.clone()),
                    comment_list::Row::Comment(_) => None,
                }
            }
        })
        .collect()
}

/// The words of a file on the disk, page by page.
fn words_of(path: &Path) -> Vec<String> {
    let window = a_window_on(path);
    turn_until(&window, "knew its pages", |host| stands(host).is_some());
    let pages = stands(&window.borrow()).map_or(0, |(_, pages)| pages);
    let mut words = Vec::new();
    for page in 0..pages {
        window
            .borrow_mut()
            .dispatch(Command::GoTo(PageTarget::Index(page)));
        turn_until(&window, "read a page", |host| {
            matches!(host.state.viewer.ask(Query::Text), Ok(Answer::Text(_)))
        });
        let window = window.borrow();
        let Ok(Answer::Text(shown)) = window.state.viewer.ask(Query::Text) else {
            panic!("it was there a moment ago");
        };
        words.extend(shown.iter().map(|page| page.text.trim().to_owned()));
    }
    words
}

/// The lists of the panel name a page by where it stands now, after each thing done to the pages and after
/// what takes it back.
#[gtk4::test]
fn the_lists_follow_the_pages() {
    let _later = Later::from_now_on();
    let document = ScratchFile::holding("viewer-gtk-moved", "lists.pdf", three_words());
    let host = a_window_on(&document);
    turn_until(&host, "knew its pages", |host| stands(host) == Some((0, 3)));
    {
        let mut host = host.borrow_mut();
        host.state.needle = "third".to_owned();
        host.find(false);
    }
    turn_until(&host, "went to the find", |host| {
        stands(host) == Some((2, 3))
    });
    for (tab, name) in [(Tab::Finds, "finds"), (Tab::Comments, "comments")] {
        choose(
            &host,
            |does| matches!(does, Does::Panel(wanted) if *wanted == tab),
        );
        turn_until(&host, &format!("listed the {name}"), |host| {
            headings(host, tab) == ["Page 3"]
        });
        host.borrow_mut().dispatch(Command::GoTo(PageTarget::Last));
        turn_until(&host, "turned to the last page", |host| {
            stands(host) == Some((2, 3))
        });
        named(&host, "Move Page Up");
        turn_until(
            &host,
            &format!("listed the {name} where they went"),
            |host| headings(host, tab) == ["Page 2"],
        );
        key(&host, gtk4::gdk::Key::z);
        turn_until(
            &host,
            &format!("listed the {name} where they were"),
            |host| headings(host, tab) == ["Page 3"],
        );
    }
    choose(&host, |does| matches!(does, Does::Panel(Tab::Pages)));
    let rows = |host: &Host| listed(host, Tab::Pages).len();
    turn_until(&host, "listed the pages", |host| rows(host) == 3);
    named(&host, "Duplicate Page");
    turn_until(&host, "listed the second copy", |host| rows(host) == 4);
    named(&host, "Delete Pages");
    turn_until(&host, "listed a page fewer", |host| rows(host) == 3);
}

/// A save, a copy and a clean copy each have the pages in the order the person gave them.
#[gtk4::test]
fn every_file_that_is_saved_has_the_new_order() {
    let _later = Later::from_now_on();
    let document = ScratchFile::holding("viewer-gtk-moved", "saved.pdf", three_words());
    let host = a_window_on(&document);
    turn_until(&host, "knew its pages", |host| stands(host) == Some((0, 3)));
    host.borrow_mut().state.look.save = SaveTo::IntoTheFile;
    named(&host, "Move Page Down");
    named(&host, "Duplicate Page");
    turn_until(&host, "has four pages", |host| {
        stands(host).is_some_and(|(_, pages)| pages == 4)
    });
    let order = ["second", "first", "first", "third"];
    let copy = document.with_file_name("copy.pdf");
    host.borrow_mut().save_a_copy(copy.clone());
    turn_until(&host, "wrote the copy", |_| copy.exists());
    let clean = document.with_file_name("clean.pdf");
    let without = viewer_host::clean::Without::default();
    host.borrow_mut()
        .save_a_made_copy(clean.clone(), viewer_host::clean::Copying::Clean(without));
    turn_until(&host, "wrote the clean copy", |_| clean.exists());
    let before = std::fs::metadata(&document).expect("the document").len();
    key(&host, gtk4::gdk::Key::s);
    turn_until(&host, "saved into the file", |_| {
        std::fs::metadata(&document).is_ok_and(|now| now.len() > before)
    });
    turn_until(&host, "has nothing unsaved", |host| {
        matches!(
            host.state.viewer.ask(Query::Dirty),
            Ok(Answer::Dirty(false))
        )
    });
    for file in [&copy, &clean, &document.to_path_buf()] {
        assert_eq!(words_of(file), order, "{}", file.display());
    }
}

/// The worker dies behind pages that were moved: they stand as they did, and each step can be taken back.
#[gtk4::test]
fn moved_pages_outlive_their_worker() {
    let _later = Later::from_now_on();
    let document = ScratchFile::holding("viewer-gtk-moved", "dies.pdf", three_words());
    let others = worker_process::workers();
    let host = a_window_on(&document);
    turn_until(&host, "knew its pages", |host| stands(host) == Some((0, 3)));
    named(&host, "Delete Pages");
    named(&host, "Duplicate Page");
    named(&host, "Duplicate Page");
    turn_until(&host, "has four pages", |host| {
        stands(host).is_some_and(|(_, pages)| pages == 4) && !host.state.viewer.waits()
    });
    let stood = stands(&host.borrow());
    let order = host
        .borrow()
        .state
        .viewer
        .pages_put_in(host.borrow().state.documents.focused());
    for worker in worker_process::workers() {
        if !others.contains(&worker) {
            worker_process::kill(worker);
        }
    }
    turn_until(&host, "has another worker", |host| {
        worker_process::workers().len() > others.len() && !host.state.viewer.waits()
    });
    assert_eq!(stands(&host.borrow()), stood);
    turn_until(&host, "has the order the pages had", |host| {
        let front = host.state.documents.focused();
        host.state.viewer.pages_put_in(front) == order
    });
    for pages in [3, 2, 3] {
        key(&host, gtk4::gdk::Key::z);
        turn_until(&host, "took a step back", |host| {
            stands(host).is_some_and(|(_, now)| now == pages)
        });
    }
}

/// A range is typed by the names the document gives its pages (ISO 32000-2 §12.4.2), which a worker reads.
/// What was chosen is what is taken out, and what comes back is chosen.
#[gtk4::test]
fn pages_are_chosen_by_their_names_and_follow_the_document() {
    let _later = Later::from_now_on();
    let named_pages = String::from_utf8(three_words())
        .expect("it is written in letters")
        .replacen(
            "/Type /Catalog ",
            "/Type /Catalog /PageLabels << /Nums [0 << /S /r >> 1 << /S /D >>] >> ",
            1,
        );
    let document = ScratchFile::holding("viewer-gtk-moved", "named.pdf", named_pages);
    let host = a_window_on(&document);
    turn_until(&host, "knew its pages", |host| stands(host) == Some((0, 3)));
    let chosen = |host: &Host| host.state.showing.choice.chosen().collect::<Vec<_>>();
    named(&host, "Page Range…");
    let asks = dialogue(&host, "Choose a Page Range");
    let line = descendant::<gtk4::Entry>(asks.upcast_ref(), &|_| true).expect("a line");
    // The pages called 1 and 2 are the second and the third.
    line.set_text("1-2");
    click(&asks, "Choose");
    // Chosen pages are what a command is for once the list of them is in sight, and a worker's page count
    // brings the list up later than the names bring the dialogue.
    turn_until(&host, "chose them in sight", |host| {
        chosen(host) == [1, 2] && host.state.showing.choice.for_how_many() == 2
    });
    named(&host, "Delete Pages");
    turn_until(&host, "took them out", |host| stands(host) == Some((0, 1)));
    turn_until(&host, "chose the page that is left", |host| {
        chosen(host) == [0]
    });
    key(&host, gtk4::gdk::Key::z);
    turn_until(&host, "brought them back chosen", |host| {
        stands(host).is_some_and(|(_, pages)| pages == 3) && chosen(host) == [1, 2]
    });
}
