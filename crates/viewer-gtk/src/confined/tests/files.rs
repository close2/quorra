//! A file the document names, through the worker (ADR 5190): §12.6.4.3's remote go-to asks both
//! viewers for the same file, and the confined window answers at the reader's level as the
//! in-process window does — the file read on this side and its bytes supplied, so the worker's
//! viewer shows the second document at the action's page, or refused out loud.

use gtk4::prelude::*;
use viewer_core::{Event, PointerAction, Purpose};

use super::panels::a_document;
use super::pointer::{both_sides, hover, on_page_one, point};
use super::shown_of_the_worker;
use super::{a_window_confined, nothing_restricted, turn_until, written};

/// One page of 300 by 200 points whose §12.5.6.5 link over [20 20 120 50] is a Table 203 remote
/// go-to to `name`'s page two (`/D [1 /Fit]`, the integer form a remote destination takes).
fn a_link_to(name: &str) -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Annots [4 0 R] >>".to_owned(),
        format!(
            "<< /Type /Annot /Subtype /Link /Rect [20 20 120 50] /Border [0 0 0] /A << /S /GoToR \
             /F ({name}) /D [1 /Fit] >> >>"
        ),
    ];
    a_document(&objects, None)
}

/// Three empty pages of 300 by 200 points.
fn three_pages() -> Vec<u8> {
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] >>".to_owned();
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Count 3 /Kids [3 0 R 4 0 R 5 0 R] >>".to_owned(),
        page.clone(),
        page.clone(),
        page,
    ];
    a_document(&objects, None)
}

/// The file the remote go-to names, written beside the document, and that document.
fn a_pair(
    stem: &str,
) -> (
    crate::scratch_dir::ScratchFile,
    crate::scratch_dir::ScratchFile,
    String,
) {
    let target = written(&format!("{stem}-target"), &three_pages());
    let name = target
        .file_name()
        .expect("a written file has a name")
        .to_string_lossy()
        .into_owned();
    let from = target.beside(&format!("{stem}.pdf"), a_link_to(&name));
    (from, target, name)
}

/// Clicks the link on both sides and returns the in-process viewer's file requests.
fn click_the_link(
    window: &std::rc::Rc<std::cell::RefCell<crate::confined::ConfinedWindow>>,
    viewer: &mut viewer_core::Viewer,
) -> Vec<(Purpose, String)> {
    let on_the_link = on_page_one(viewer, (70.0, 35.0));
    hover(window, viewer, on_the_link);
    let _ = point(window, viewer, on_the_link, PointerAction::Pressed);
    point(window, viewer, on_the_link, PointerAction::Released)
        .into_iter()
        .filter_map(|event| match event {
            Event::NeedsFile { purpose, name, .. } => Some((purpose, name)),
            _ => None,
        })
        .collect()
}

/// **At `open`, the remote go-to opens its file through this side** (ADR 5190): the in-process
/// viewer asks for the file the action names, the confined window reads it here and supplies its
/// bytes, and the worker's viewer shows it at the destination's page — page two of three — while
/// the tab names the file it now shows.
#[gtk4::test]
fn a_remote_go_to_opens_the_named_file_through_this_side() {
    let (from, target, name) = a_pair("remote-open");
    let (window, mut viewer) = both_sides(&from);
    // The window `both_sides` opened is at the tests' levels; this one is at `open`.
    window.borrow().window.close();
    let window = a_window_confined(
        &from,
        None,
        crate::confined::Confining {
            remote_documents: viewer_host::RemoteDocuments::Open,
            ..nothing_restricted()
        },
    );
    turn_until(&window, "showed page one", |window| {
        window.viewport.is_some() && window.at.is_some()
    });
    assert_eq!(
        click_the_link(&window, &mut viewer),
        [(Purpose::RemoteDocument, name)],
        "the in-process viewer asks for the file the action names"
    );
    turn_until(&window, "showed the named file at its page two", |window| {
        window.at.as_ref().is_some_and(|at| at.0 == 1 && at.2 == 3)
    });
    assert_eq!(
        window.borrow().file.path(),
        &*target,
        "the tab names the file it shows"
    );
    let _ = std::fs::remove_file(&from);
    let _ = std::fs::remove_file(&target);
}

/// [`a_link_to`]'s page in a document that has the file `kept.txt` attached (§7.7.4).
fn a_link_beside_an_attached_file(name: &str) -> Vec<u8> {
    a_document(
        &[
            "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles << /Names [(kept.txt) 5 0 R] >> \
             >> >>"
                .to_owned(),
            "<< /Type /Pages /Count 1 /Kids [3 0 R] >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Annots [4 0 R] >>".to_owned(),
            format!(
                "<< /Type /Annot /Subtype /Link /Rect [20 20 120 50] /Border [0 0 0] /A << /S \
                 /GoToR /F ({name}) /D [1 /Fit] >> >>"
            ),
            "<< /Type /Filespec /F (kept.txt) /UF (kept.txt) /EF << /F 6 0 R >> >>".to_owned(),
            "<< /Type /EmbeddedFile /Length 4 >>\nstream\nkept\nendstream".to_owned(),
        ],
        None,
    )
}

/// **What was asked over one document is not answered for the next** (ADR 9993): with a link's file
/// open in its place, a fresh copy agreed to, the save that waited for the language and a file
/// chosen to be removed are none of them done, and the window says so of each.
#[gtk4::test]
fn an_answer_given_over_a_document_that_has_gone_is_no_answer_about_the_next() {
    let (_, target, name) = a_pair("asked-over");
    let from = target.beside("asked-over.pdf", a_link_beside_an_attached_file(&name));
    let (window, mut viewer) = both_sides(&from);
    window.borrow().window.close();
    let window = a_window_confined(
        &from,
        None,
        crate::confined::Confining {
            remote_documents: viewer_host::RemoteDocuments::Open,
            ..nothing_restricted()
        },
    );
    turn_until(&window, "showed page one", |window| {
        window.viewport.is_some() && window.at.is_some()
    });
    let (asker, standing) = {
        let window = window.borrow();
        (window.asker(), window.kept.standing())
    };
    let asks = window
        .borrow()
        .strip
        .typing
        .borrow_mut()
        .ahead(&viewer_core::Command::Save, || true);
    assert!(
        matches!(asks, viewer_host::typing::Step::Ask(_)),
        "control: the save waits"
    );
    window
        .borrow_mut()
        .ask_for_files(viewer_host::Files::Detach);
    let removal = super::annotating::dialogue(&window, viewer_host::Files::Detach.title());
    let _ = click_the_link(&window, &mut viewer);
    turn_until(&window, "showed the named file at its page two", |window| {
        window.at.as_ref().is_some_and(|at| at.0 == 1 && at.2 == 3)
    });

    let said = || window.borrow().said.clone().unwrap_or_default();
    window.borrow_mut().fresh_copy_chosen(
        crate::confined::DOCUMENT,
        viewer_core::CopyProtection::Carried,
        asker,
    );
    assert_eq!(said(), viewer_host::asker::ASKER_GONE, "the copy");
    window.borrow_mut().say("between the two");
    window.borrow_mut().typing_language_answered("en", standing);
    assert_eq!(said(), viewer_host::asker::ASKER_GONE, "the save");
    super::annotating::descendant::<gtk4::Button>(removal.upcast_ref(), &|button| {
        button.label().as_deref() == Some("Remove")
    })
    .expect("the dialogue's Remove")
    .emit_clicked();
    turn_until(&window, "said that nothing was removed", |window| {
        window.said.as_deref() == Some(viewer_host::attaching::OFFERED_BY_ANOTHER)
    });
    assert!(
        window.borrow().held.is_empty(),
        "nothing went to the worker"
    );
    assert!(!window.borrow().edits.unsaved());
    let _ = std::fs::remove_file(&from);
    let _ = std::fs::remove_file(&target);
}

/// **At `refuse`, nothing is read and the refusal is said** (ADR 5190): the same click, the
/// in-process window's sentence, and the worker's viewer still on the document it was reading.
#[gtk4::test]
fn a_remote_go_to_refused_is_said_and_opens_nothing() {
    let (from, target, name) = a_pair("remote-refuse");
    let (window, mut viewer) = both_sides(&from);
    assert_eq!(
        click_the_link(&window, &mut viewer),
        [(Purpose::RemoteDocument, name.clone())],
    );
    let viewer_host::Remote::Refuse(why) = viewer_host::remote(
        from.parent(),
        &name,
        viewer_host::RemoteDocuments::Refuse,
        Purpose::RemoteDocument,
        false,
    ) else {
        panic!("the refuse level refuses");
    };
    let why = shown_of_the_worker(why);
    turn_until(&window, "said the refusal", |window| {
        window.said.as_deref() == Some(why.as_str())
    });
    let window = window.borrow();
    assert_eq!(
        window.file.path(),
        &*from,
        "the tab still names its own file"
    );
    assert!(
        window.at.as_ref().is_some_and(|at| at.0 == 0 && at.2 == 1),
        "the worker's viewer is still on the document it was reading"
    );
    let _ = std::fs::remove_file(&from);
    let _ = std::fs::remove_file(&target);
}

/// One page of 300 by 200 points whose §12.5.6.5 link over [20 20 120 50] is §12.6.4.6's launch
/// action naming `name`.
fn a_launch_of(name: &str) -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Annots [4 0 R] >>".to_owned(),
        format!(
            "<< /Type /Annot /Subtype /Link /Rect [20 20 120 50] /Border [0 0 0] /A << /S /Launch \
             /F ({name}) >> >>"
        ),
    ];
    a_document(&objects, None)
}

/// Clicks a launch of a file holding `bytes` in a window at the remote-documents level `open` and
/// the launched-documents level `level`, and returns what the in-process decision says of it.
fn launch(stem: &str, bytes: &[u8], level: viewer_host::LaunchedDocuments) -> String {
    let target = written(&format!("{stem}-target"), bytes);
    let name = target
        .file_name()
        .expect("a written file has a name")
        .to_string_lossy()
        .into_owned();
    let from = target.beside(&format!("{stem}.pdf"), a_launch_of(&name));
    let (window, mut viewer) = both_sides(&from);
    window.borrow().window.close();
    let window = a_window_confined(
        &from,
        None,
        crate::confined::Confining {
            remote_documents: viewer_host::RemoteDocuments::Open,
            launched_documents: level,
            ..nothing_restricted()
        },
    );
    turn_until(&window, "showed page one", |window| {
        window.viewport.is_some() && window.at.is_some()
    });
    assert_eq!(
        click_the_link(&window, &mut viewer),
        [(Purpose::LaunchDocument, name.clone())],
        "the in-process viewer asks for the file the launch names"
    );
    let Some(viewer_host::Launched::Program(said) | viewer_host::Launched::Refuse(said)) =
        viewer_host::policy::launched(&target, &name, bytes, level, viewer_host::URI_HANDLER)
    else {
        panic!("the file is one the level does not hand over");
    };
    let said = shown_of_the_worker(said);
    turn_until(&window, "said what became of the launched file", |window| {
        window.said.as_deref() == Some(said.as_str())
    });
    {
        let window = window.borrow();
        assert_eq!(
            window.file.path(),
            &*from,
            "a launched file that is not a PDF replaces nothing"
        );
    }
    let _ = std::fs::remove_file(&from);
    let _ = std::fs::remove_file(&target);
    said
}

/// **A launched document is decided at the reader's launched-documents level on this side**
/// (ADR 5302): at `refuse`, the in-process window's refusal is said and nothing is handed over.
#[gtk4::test]
fn a_launched_document_refused_is_said_on_this_side() {
    let said = launch(
        "launch-refuse",
        b"plain text, which is a document and not a program\n",
        viewer_host::LaunchedDocuments::Refuse,
    );
    assert!(!said.is_empty(), "the refusal says something");
}

/// **A launched program is started at no level** (ADR 5302): at `open`, the level that hands a
/// document over, a file that says it is a program is refused by name.
#[gtk4::test]
fn a_launched_program_is_never_handed_over() {
    let said = launch(
        "launch-program",
        b"#!/bin/sh\necho launched\n",
        viewer_host::LaunchedDocuments::Open,
    );
    assert!(!said.is_empty(), "the refusal says something");
}

/// **Annex O.4's import named by a URL is decided at the reader's submissions level on this side**
/// (ADR 5303): the fragment's `fdf` names a server, the worker's viewer asks for it, and at
/// `refuse` the in-process window's sentence is said and nothing is fetched.
#[gtk4::test]
fn an_import_named_by_a_url_refused_is_said_and_fetches_nothing() {
    let url = "https://example.invalid/answers.fdf";
    let path = written("fetch-refuse", &three_pages());
    let window = a_window_confined(
        &path,
        None,
        crate::confined::Confining {
            fragment: Some(format!("fdf={url}")),
            ..nothing_restricted()
        },
    );
    let viewer_host::Sending::Refuse(why) =
        viewer_host::may_fetch_import(url, viewer_host::Submissions::Refuse)
    else {
        panic!("the refuse level refuses");
    };
    let said = shown_of_the_worker(viewer_host::fetch_note(url, Some(&why)));
    turn_until(&window, "said the refusal", |window| {
        window.said.as_deref() == Some(said.as_str())
    });
    assert!(
        window.borrow().fetches.is_none(),
        "no fetch was started, so no thread was made for one"
    );
    let _ = std::fs::remove_file(&path);
}

/// A confined window on [`super::panels::a_collection`], opened with Annex O's `ef=inner.pdf` at
/// the embedded-documents `level`, turned until `done` holds.
fn opened_with_ef(
    stem: &str,
    level: viewer_host::EmbeddedDocuments,
    done: impl Fn(&crate::confined::ConfinedWindow) -> bool,
) -> (
    std::rc::Rc<std::cell::RefCell<crate::confined::ConfinedWindow>>,
    crate::scratch_dir::ScratchFile,
) {
    let extracted = format!("viewer-gtk-confined-{}-{stem}.txt", std::process::id());
    let path = written(stem, &super::panels::a_collection(&extracted));
    let window = a_window_confined(
        &path,
        None,
        crate::confined::Confining {
            fragment: Some("ef=inner.pdf".to_owned()),
            embedded_documents: level,
            ..nothing_restricted()
        },
    );
    turn_until(&window, "answered the fragment's ef", done);
    (window, path)
}

/// **§O.2.1's `ef` opens the embedded document in a tab of its own** (ADR 5318): at `open`, the
/// bytes the worker extracted for the fragment are opened by a second worker, in front, under the
/// name `viewer_host::Named::embedded` gives it beside its holder, and its two pages are shown —
/// and the holder keeps its own tab.
#[gtk4::test]
fn an_embedded_document_named_by_ef_opens_in_a_tab_of_its_own() {
    let (window, path) =
        opened_with_ef("ef-open", viewer_host::EmbeddedDocuments::Open, |window| {
            window.strip.len() == 2
        });
    let strip = std::rc::Rc::clone(&window.borrow().strip);
    let inner = strip.front().expect("the strip has a front tab");
    assert!(
        !std::rc::Rc::ptr_eq(&inner, &window),
        "the embedded document is in front"
    );
    {
        let inner = inner.borrow();
        assert_eq!(inner.file.name(), "inner.pdf");
        assert!(inner.file.is_embedded(), "its bytes are held, not read");
        assert_eq!(
            Some(inner.file.path()),
            path.parent()
                .map(|directory| directory.join("inner.pdf"))
                .as_deref(),
            "named beside its holder"
        );
    }
    turn_until(&inner, "showed the embedded document", |inner| {
        inner.at.as_ref().is_some_and(|at| at.2 == 2)
    });
    assert!(inner.borrow().stopped.is_none());
    window.borrow().window.close();
    let _ = std::fs::remove_file(&path);
}

/// **An embedded document refused is said and opens nothing** (ADR 5318): at `refuse`, the
/// in-process window's sentence is said and the holder stays the only tab.
#[gtk4::test]
fn an_embedded_document_refused_is_said_and_opens_nothing() {
    let viewer_host::Unpacking::Refuse(why) = viewer_host::may_open_extracted(
        viewer_core::Extraction::Fragment,
        "inner.pdf",
        viewer_host::EmbeddedDocuments::Refuse,
    ) else {
        panic!("the level refuses");
    };
    let said = shown_of_the_worker(why);
    let (window, path) = opened_with_ef(
        "ef-refuse",
        viewer_host::EmbeddedDocuments::Refuse,
        |window| window.said.as_deref() == Some(said.as_str()),
    );
    assert_eq!(window.borrow().strip.len(), 1, "nothing else opened");
    window.borrow().window.close();
    let _ = std::fs::remove_file(&path);
}
