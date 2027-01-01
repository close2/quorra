//! This window driven without a display: an [`App`] made by [`App::new`], the launch path's own
//! constructor, its document opened by the launch path's own `open_document` on the thread the
//! launch path uses and joined as `resumed` joins it, and every key and press handed to the
//! handlers winit's events reach. Nothing is mocked; what is absent is the window, which the
//! handlers already treat as not yet made (`App::redraw`, `App::window_now`).

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use viewer_core::{Answer, Command, Query, RestrictionLevel, RestrictionPolicy};
use winit::event::ElementState;
use winit::keyboard::{Key, ModifiersState, NamedKey};

use crate::app::{App, Launching, Pending};

#[path = "../../../../../../tools/conformance/test-support/signed_under_a_policy.rs"]
mod signed_under_a_policy;

#[path = "../../../../../../tools/conformance/test-support/scratch_dir.rs"]
mod scratch_dir;
#[path = "../../../../../../tools/conformance/test-support/showing.rs"]
mod showing;

#[path = "../../../../../../tools/conformance/test-support/typed_note.rs"]
#[expect(
    dead_code,
    reason = "this window states no language, so the fixture's `states_lang` is the other hosts'"
)]
mod typed_note;

#[path = "../../../../../../tools/conformance/test-support/keyed_on_no_id.rs"]
mod keyed_on_no_id;

#[path = "../../../../../pdf-media-worker/tests/support/pcm_stream.rs"]
#[expect(
    dead_code,
    reason = "the fixture's other streams are `pdf-media-worker`'s own tests'"
)]
mod pcm_stream;

#[path = "headless/a_note_and_its_box.rs"]
mod a_note_and_its_box;
#[path = "headless/held_annotation.rs"]
mod held_annotation;
#[path = "headless/replaced_file.rs"]
mod replaced_file;
#[path = "headless/saving.rs"]
mod saving;
#[path = "headless/searches.rs"]
mod searches;

#[path = "headless/a_box_and_a_question.rs"]
mod a_box_and_a_question;
#[path = "headless/about_the_document.rs"]
mod about_the_document;
#[path = "headless/blacking_out.rs"]
mod blacking_out;
#[path = "headless/certified.rs"]
mod certified;
#[path = "headless/closing.rs"]
mod closing;
#[path = "headless/context_menu.rs"]
mod context_menu;
#[path = "headless/kept_settings.rs"]
mod kept_settings;
#[path = "headless/keys_everybody_knows.rs"]
mod keys_everybody_knows;
#[path = "headless/left_unsaved.rs"]
mod left_unsaved;
#[path = "headless/message_line.rs"]
mod message_line;
#[path = "headless/places_told.rs"]
mod places_told;
#[path = "headless/remembered_files.rs"]
mod remembered_files;
#[path = "headless/signature_report.rs"]
mod signature_report;
#[path = "headless/signature_strip.rs"]
mod signature_strip;
#[path = "headless/the_panel_of_the_document_in_front.rs"]
mod the_panel_of_the_document_in_front;
#[path = "headless/tools.rs"]
mod tools;
#[path = "headless/two_questions.rs"]
mod two_questions;
#[path = "headless/typed_during_a_read.rs"]
mod typed_during_a_read;
#[path = "headless/typing_and_its_field.rs"]
mod typing_and_its_field;
#[path = "headless/what_i_changed.rs"]
mod what_i_changed;
#[path = "headless/what_waits.rs"]
mod what_waits;

/// The file `name` in a directory of this test's own, which goes when the test ends.
fn temporary(name: &str) -> PathBuf {
    scratch_dir::ScratchDir::until_the_test_ends("quorra-headless").join(name)
}

/// A one-revision file of `objects`, numbered from 1, with its exact cross-reference table.
fn file_of(objects: &[&str]) -> Vec<u8> {
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::with_capacity(objects.len());
    for (index, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{object}\nendobj\n", index.saturating_add(1));
    }
    let xref = out.len();
    let size = objects.len().saturating_add(1);
    let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
    );
    out.into_bytes()
}

/// The window on the document at `path`, with `reader`'s words, made as `main` makes it and given
/// an 800 by 1000 viewport, as `resumed` gives it the window's size.
fn window_on(path: &Path, reader: viewer_host::ReaderWords) -> App {
    window_at(path, reader, standing())
}

/// The levels [`window_on`] stands at, under which a document's links reach nothing.
fn standing() -> viewer_host::Restrictions {
    viewer_host::Restrictions::new(RestrictionPolicy::uniform(RestrictionLevel::Off))
        .with(viewer_host::ActLevel::Links(viewer_host::Links::Refuse))
        .with(viewer_host::ActLevel::RemoteDocuments(
            viewer_host::RemoteDocuments::Refuse,
        ))
}

/// [`window_on`] at the levels `standing` states.
fn window_at(
    path: &Path,
    reader: viewer_host::ReaderWords,
    standing: viewer_host::Restrictions,
) -> App {
    let trusting = reader.trusting();
    let opening = viewer_host::Loading::start({
        let path = path.to_path_buf();
        move || {
            let (viewer, events) = crate::open_document(
                &path,
                None,
                None,
                crate::Policies {
                    restrictions: RestrictionPolicy::uniform(RestrictionLevel::Off),
                    reader,
                    separations: false,
                    plays_here: true,
                },
            );
            // As the launch's when the helper is there: a sound is played as the window plays one
            // (ADRs 3301, 3417).
            (viewer, events, viewer_host::sound::Hearing::Here)
        }
    });
    let mut app = launched(path, trusting, opening);
    app.restrictions = standing;
    app.take_the_opening();
    app.dispatch(Command::Resize {
        width: 800,
        height: 1000,
        scale: 1.0,
    });
    app
}

/// The window as the launch path makes it, its document opening on `opening`.
fn launched(
    path: &Path,
    trusting: viewer_host::Trusting,
    opening: viewer_host::Loading<crate::Opened>,
) -> App {
    let launch = crate::timing::Launch::new();
    let trace = crate::trace::Trace::off(launch.began);
    App::new(Launching {
        path: path.to_path_buf(),
        also: Vec::new(),
        fragment: None,
        trace,
        processor: true,
        proxy_pages: 0,
        supersample: 1,
        coverage: crate::arguments::CoverageChoice::Auto,
        backend: None,
        backend_asked_for: false,
        standing: standing(),
        archive: None,
        trusting,
        reader: viewer_host::ReaderWords::default(),
        typing_language: viewer_host::typing::Typing::default(),
        preferences: viewer_host::Preferences::default(),
        separations: false,
        chrome: None,
        opening: Some(opening),
        ahead: None,
        instancing: None,
        launch,
        // Somebody who has said where saves go, which `saving` asks about.
        look: viewer_host::kept_settings::Look {
            save: viewer_host::saving::SaveTo::Beside,
            ..Default::default()
        },
        keeper: viewer_host::kept_settings::Keeper::default(),
    })
}

/// A panic on the thread opening the document is said, and the window stays up empty: the join
/// is a refusal the window handles as it handles a document the core refused (ADR 0564), never a
/// second panic.
#[test]
fn a_panic_opening_the_document_is_said_and_the_window_stays_up() {
    let opening =
        viewer_host::Loading::start(|| -> crate::Opened { panic!("the opening fell over") });
    let mut app = launched(
        &temporary("opening-panicked.pdf"),
        viewer_host::ReaderWords::default().trusting(),
        opening,
    );
    app.take_the_opening();
    assert!(app.opening.is_none(), "the thread is joined");
    assert!(app.refused.shown(), "the window says why it is empty");
    app.dispatch(Command::Resize {
        width: 800,
        height: 1000,
        scale: 1.0,
    });
}

/// **Where the window is, is asked of the display server only for somebody** (review 3303's P19,
/// ADR 10298): with the bridge up and no assistive technology attending, neither the frame that
/// brings the bridge up nor a move or a resize after it wants the answer, which is two round
/// trips; once one attends, each of them does.
#[cfg(target_os = "linux")]
#[test]
fn the_window_s_place_is_wanted_only_once_somebody_attends() {
    let opening =
        viewer_host::Loading::start(|| -> crate::Opened { panic!("no document is opened") });
    let mut app = launched(
        &temporary("nobody-attends.pdf"),
        viewer_host::ReaderWords::default().trusting(),
        opening,
    );
    assert!(!app.its_place_is_wanted(), "there is no bridge to tell");
    app.accessibility = Some(viewer_accessibility::Bridge::new(|| {}));
    assert!(!app.its_place_is_wanted(), "nobody attends");
    app.attended = true;
    assert!(app.its_place_is_wanted(), "somebody does");
}

/// **A card is said in place of the page while it is up** (finding 3442-C11, ADR 10705): the password's before
/// any document is open, a question's as it goes up, and the page again once neither is there.
#[test]
fn a_card_is_what_a_screen_reader_is_told_while_it_is_up() {
    let opening =
        viewer_host::Loading::start(|| -> crate::Opened { panic!("no document is opened") });
    let mut app = launched(
        &temporary("a-card-aloud.pdf"),
        viewer_host::ReaderWords::default().trusting(),
        opening,
    );
    let title = |app: &App| app.card_spoken.as_ref().map(|asked| asked.title.clone());
    assert!(!app.attend_to_the_card(true), "no card is up");
    app.password
        .ask(viewer_host::password::prompt("a.pdf", 1, 3));
    assert!(app.attend_to_the_card(true));
    assert_eq!(title(&app).as_deref(), Some("Password"));
    app.question.ask(&viewer_host::Question {
        reasons: "A form would be sent.".to_owned(),
        choice: "Go ahead sends it.".to_owned(),
    });
    assert!(app.attend_to_the_card(true));
    assert_ne!(
        title(&app).as_deref(),
        Some("Password"),
        "the question has the keys"
    );
    app.question.answered();
    let _ = app.password.take();
    assert!(!app.attend_to_the_card(true));
    assert_eq!(app.card_spoken, None);
}

/// **No frame goes up in front of page one for the row of tools** (ADR 11297): a document still
/// opening has nothing drawn over it, the ground comes with the page, and the tools after it.
#[test]
fn the_row_of_tools_puts_no_frame_in_front_of_page_one() {
    use crate::tools::Drawn;
    let opening =
        viewer_host::Loading::start(|| -> crate::Opened { panic!("no document is opened") });
    let mut app = launched(
        &temporary("a-row-and-no-page.pdf"),
        viewer_host::ReaderWords::default().trusting(),
        opening,
    );
    assert_eq!(app.tools_drawn(), Drawn::Nothing, "the document is opening");
    app.take_the_opening();
    assert_eq!(app.tools_drawn(), Drawn::Ground, "its answer is here");
    app.launched = true;
    assert_eq!(app.tools_drawn(), Drawn::Tools, "a frame has gone up");
}

/// **Who plays the window's sounds is the opening thread's answer**, taken in with its document
/// (review 2309's P07, ADR 9352): `main` no longer looks for the sound helper in front of the open,
/// so the window holds no answer until it joins that thread, and then holds the one it handed back
/// — here a helper found missing, which a window that looked again would not have been told.
#[test]
fn the_windows_hearing_is_the_one_the_opening_thread_handed_back() {
    let path = temporary("hearing-from-the-opening.pdf");
    std::fs::write(
        &path,
        file_of(&[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>",
        ]),
    )
    .expect("the temporary directory takes a test's document");
    let missing = viewer_host::sound::Hearing::WithoutHelper("no helper beside it".to_owned());
    let opening = viewer_host::Loading::start({
        let path = path.clone();
        let missing = missing.clone();
        move || {
            let (viewer, events) = crate::open_document(
                &path,
                None,
                None,
                crate::Policies {
                    restrictions: RestrictionPolicy::uniform(RestrictionLevel::Off),
                    reader: viewer_host::ReaderWords::default(),
                    separations: false,
                    plays_here: missing.plays_here(),
                },
            );
            (viewer, events, missing)
        }
    });
    let mut app = launched(
        &path,
        viewer_host::ReaderWords::default().trusting(),
        opening,
    );
    assert_eq!(app.hearing, None, "nothing is looked up before the join");
    app.take_the_opening();
    assert_eq!(app.hearing, Some(missing));
    let _ = std::fs::remove_file(&path);
}

/// A window as it is launched on a document of two pages, which is still being opened, and where the
/// document is.
fn launched_on_two_pages(name: &str) -> (App, PathBuf) {
    let path = temporary(name);
    std::fs::write(
        &path,
        file_of(&[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>",
        ]),
    )
    .expect("the temporary directory takes a test's document");
    let opening = viewer_host::Loading::start({
        let path = path.clone();
        move || {
            let (viewer, events) = crate::open_document(
                &path,
                None,
                None,
                crate::Policies {
                    restrictions: RestrictionPolicy::uniform(RestrictionLevel::Off),
                    reader: viewer_host::ReaderWords::default(),
                    separations: false,
                    plays_here: false,
                },
            );
            let missing = viewer_host::sound::Hearing::WithoutHelper("not asked".to_owned());
            (viewer, events, missing)
        }
    });
    let app = launched(
        &path,
        viewer_host::ReaderWords::default().trusting(),
        opening,
    );
    (app, path)
}

/// **A page turned while the document is still being opened is turned once it is there** (ADR 11574).
#[test]
fn a_page_turned_before_the_document_is_there_is_turned() {
    let (mut app, path) = launched_on_two_pages("turned-early.pdf");
    app.pressed(&Key::Named(NamedKey::PageDown));
    app.take_the_opening();
    app.dispatch(Command::Resize {
        width: 800,
        height: 1000,
        scale: 1.0,
    });
    // The window of a test has no size to give the document as it is taken in, which is what this is
    // carried out after.
    app.move_as_asked_before();
    let _ = std::fs::remove_file(&path);
    assert!(matches!(
        app.viewer.query(Query::CurrentPage),
        Answer::Page { index: 1, .. }
    ));
}

/// **The list of commands asked for while the document is still being opened stays up as it comes, with
/// what is typed in it** (ADR 11602): its letters would otherwise be the page's own keys.
#[test]
fn a_list_of_commands_asked_for_before_the_document_is_there_stays_up() {
    let (mut app, path) = launched_on_two_pages("searched-early.pdf");
    app.alt = true;
    app.pressed(&Key::Character("q"));
    app.alt = false;
    app.pressed(&Key::Character("m"));
    app.take_the_opening();
    app.pressed(&Key::Character("a"));
    assert!(app.commands.search.shown);
    assert_eq!(app.commands.search.typed(), "ma");
    let _ = std::fs::remove_file(&path);
}

/// **A reopen of the document in front stops the preparation the join started for it** (ADR
/// 6845): the core replaces what was open under the identity, so the outline and page tree being
/// read are of a document nobody will be shown, and the window drops the answer and raises its flag
/// before the core handles the open.
#[test]
fn a_reopen_stops_the_preparation_of_the_document_it_replaces() {
    let path = temporary("reopen-stops-the-preparation.pdf");
    std::fs::write(
        &path,
        file_of(&[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>",
        ]),
    )
    .expect("the temporary directory takes a test's document");
    let mut app = window_on(&path, viewer_host::ReaderWords::default());
    let stop = app
        .preparing
        .as_ref()
        .map(viewer_host::Preparing::stopper)
        .expect("the join starts the preparation, and nothing has taken its answer");
    app.dispatch(Command::Close(viewer_core::DocumentId(99)));
    assert!(
        !stop.raised(),
        "a close of another document leaves it running"
    );
    let bytes = pdf_syntax::FileBytes::on_disk(&path).expect("the document is still on disk");
    app.dispatch(Command::Open {
        id: crate::DOCUMENT,
        bytes,
        password: None,
        fragment: None,
    });
    let _ = std::fs::remove_file(&path);
    assert!(app.preparing.is_none(), "the answer is dropped");
    assert!(stop.raised(), "and the preparation is told");
}

/// The core's point for page point `(x, y)` on page one, as the window's pointer arrives there.
fn at(app: &App, x: f32, y: f32) -> (f32, f32) {
    let Answer::Geometry(geometry) = app.viewer.query(Query::PageGeometry(0)) else {
        panic!("page one has a geometry once the window has a size");
    };
    (
        geometry.origin.0 + x * geometry.scale,
        geometry.origin.1 + (geometry.page.height - y) * geometry.scale,
    )
}

/// ISO 32000-2 §12.7.5.3, Table 231 bit 21: a file-select control's file is read once, at the
/// Enter that commits the typed path, never per keystroke (ADR 1216, ADR 3041) — counted here at
/// the window, through the press that aims the keyboard and the keys that type and commit.
#[test]
fn a_typed_path_is_read_once_at_enter() {
    let document = temporary("file-select.pdf");
    std::fs::write(
        &document,
        file_of(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] \
             /DA (/Helv 12 Tf 0 g) /DR << /Font << /Helv 5 0 R >> >> >> >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [4 0 R] >>",
            "<< /Type /Annot /Subtype /Widget /P 3 0 R /FT /Tx /T (upload) /Ff 1048576 \
             /Rect [20 300 220 330] /DA (/Helv 12 Tf 0 g) >>",
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
        ]),
    )
    .expect("write the form");
    let chosen = temporary("file-select-chosen.txt");
    std::fs::write(&chosen, b"typed").expect("write the chosen file");
    let path = chosen.to_string_lossy().into_owned();

    let mut app = window_on(&document, viewer_host::ReaderWords::default());
    let field = at(&app, 120.0, 315.0);
    app.click_page(field, ElementState::Pressed);
    app.click_page(field, ElementState::Released);
    assert!(
        app.typing.is_some(),
        "the press gives the field the keyboard"
    );

    let before = viewer_host::chosen_reads();
    for character in path.chars() {
        let mut typed = [0; 4];
        app.pressed(&Key::Character(character.encode_utf8(&mut typed)));
    }
    assert_eq!(
        viewer_host::chosen_reads(),
        before,
        "no keystroke reads a file"
    );
    app.pressed(&Key::Named(NamedKey::Enter));
    assert_eq!(
        viewer_host::chosen_reads(),
        before.saturating_add(1),
        "one read for the typed path and its Enter"
    );
    assert!(app.typing.is_none(), "Enter gives the keyboard back");

    let Answer::Fields(fields) = app.viewer.query(Query::Fields) else {
        panic!("the window's core answers its fields");
    };
    let value = fields
        .into_iter()
        .find(|one| one.name.qualified == "upload")
        .and_then(|one| one.value)
        .map(|value| value.text);
    let _ = std::fs::remove_file(&document);
    let _ = std::fs::remove_file(&chosen);
    assert_eq!(
        value.as_deref(),
        Some(path.as_str()),
        "the path is the field's text"
    );
}

/// §12.7.5.3's file is read when the keyboard leaves the field by Tab, as at Enter: Table 231 bit
/// 21's "pathname of a file whose contents shall be submitted as the field's value" is committed at
/// the `/Bl` the Tab raises, and a pathname committed with no file read behind it submits nothing
/// (ADR 7939).
#[test]
fn a_typed_path_is_read_when_tab_leaves_the_field() {
    let document = temporary("file-select-tab.pdf");
    std::fs::write(
        &document,
        file_of(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] \
             /DA (/Helv 12 Tf 0 g) /DR << /Font << /Helv 5 0 R >> >> >> >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [4 0 R] >>",
            "<< /Type /Annot /Subtype /Widget /P 3 0 R /FT /Tx /T (upload) /Ff 1048576 \
             /Rect [20 300 220 330] /DA (/Helv 12 Tf 0 g) >>",
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
        ]),
    )
    .expect("write the form");
    let chosen = temporary("file-select-tab-chosen.txt");
    std::fs::write(&chosen, b"typed").expect("write the chosen file");
    let path = chosen.to_string_lossy().into_owned();

    let mut app = window_on(&document, viewer_host::ReaderWords::default());
    let field = at(&app, 120.0, 315.0);
    app.click_page(field, ElementState::Pressed);
    app.click_page(field, ElementState::Released);
    for character in path.chars() {
        let mut typed = [0; 4];
        app.pressed(&Key::Character(character.encode_utf8(&mut typed)));
    }
    let before = viewer_host::chosen_reads();
    app.pressed(&Key::Named(NamedKey::Tab));
    let _ = std::fs::remove_file(&document);
    let _ = std::fs::remove_file(&chosen);
    assert_eq!(
        viewer_host::chosen_reads(),
        before.saturating_add(1),
        "the Tab out of the field reads the file it names"
    );
}

/// A list box of the three options `1`, `5` and `9`, `flags` its `/Ff`, and a total that Table
/// 224's `/CO` calculates from it: the commit's witness, since a calculation follows a commit and
/// never a selection alone (ADR 7654).
fn listed_with_a_total(name: &str, flags: u32) -> PathBuf {
    let document = temporary(name);
    let list = format!(
        "<< /Type /Annot /Subtype /Widget /P 3 0 R /FT /Ch /T (pick) /Ff {flags} \
         /Opt [(1) (5) (9)] /Rect [20 300 220 360] /DA (/Helv 12 Tf 0 g) >>"
    );
    std::fs::write(
        &document,
        file_of(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R 6 0 R] /CO [6 0 R] \
             /DA (/Helv 12 Tf 0 g) /DR << /Font << /Helv 5 0 R >> >> >> >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [4 0 R 6 0 R] >>",
            &list,
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
            "<< /Type /Annot /Subtype /Widget /P 3 0 R /FT /Tx /T (total) /Ff 1 \
             /Rect [20 200 220 230] /DA (/Helv 12 Tf 0 g) \
             /AA << /C << /S /JavaScript /JS (AFSimple_Calculate\\(\"SUM\", [\"pick\"]\\);) >> >> >>",
        ]),
    )
    .expect("write the form");
    document
}

/// A field's value as the window's core answers it.
fn value_of(app: &App, field: &str) -> Option<String> {
    let Answer::Fields(fields) = app.viewer.query(Query::Fields) else {
        return None;
    };
    fields
        .into_iter()
        .find(|one| one.name.qualified == field)
        .and_then(|one| one.value)
        .map(|value| value.text)
}

/// The list open on `pick`, as a press on it opens it.
fn choosing_pick(app: &mut App) {
    app.choosing = Some(crate::typing::Choosing {
        field: "pick".into(),
        annotation: pdf_syntax::ObjectId {
            number: 4,
            generation: 0,
        },
        first: None,
        cursor: None,
    });
}

/// Table 233 bit 27, `CommitOnSelChange`: "the new value shall be committed as soon as a selection
/// is made", so the total `/CO` calculates moves at the arrow's selection; with the bit clear it
/// waits for the field to be left (ADR 7937).
#[test]
fn a_selection_commits_at_once_where_commit_on_sel_change_is_set() {
    for (flags, name, moves) in [
        (1 << 26, "commit-on-selection.pdf", true),
        (0, "commit-on-leaving.pdf", false),
    ] {
        let document = listed_with_a_total(name, flags);
        let mut app = window_on(&document, viewer_host::ReaderWords::default());
        let _ = std::fs::remove_file(&document);
        choosing_pick(&mut app);
        assert!(app.arrow_on_choices(true), "the open list takes the arrow");
        let total = value_of(&app, "total").unwrap_or_default();
        assert_eq!(total == "1", moves, "{name}: the total reads {total:?}");
    }
}

/// Table 233 bit 22: "more than one of the field's option items may be selected simultaneously".
/// An arrow on such a list moves its cursor and keeps the selection; Shift and an arrow adds the
/// option reached; Space toggles the option the cursor is on (ADR 7938).
#[test]
fn an_arrow_on_a_multiple_selection_list_keeps_the_selection() {
    let document = listed_with_a_total("multiple-selection.pdf", 1 << 21);
    let mut app = window_on(&document, viewer_host::ReaderWords::default());
    let _ = std::fs::remove_file(&document);
    let chosen = |app: &App| match viewer_host::form::control_kind(
        &match app.viewer.query(Query::Fields) {
            Answer::Fields(fields) => fields,
            _ => Vec::new(),
        }
        .into_iter()
        .find(|one| one.name.qualified == "pick")
        .map(|one| one.control)
        .expect("the list is a field"),
    ) {
        viewer_host::form::ControlKind::List { selected, .. } => selected,
        _ => Vec::new(),
    };
    app.viewer
        .handle(Command::Edit(viewer_core::Edit::SetField {
            field: "pick".into(),
            value: viewer_core::Entered::Chosen(vec![0, 2]),
        }))
        .into_iter()
        .for_each(drop);
    choosing_pick(&mut app);
    assert!(app.arrow_on_choices(true));
    assert_eq!(chosen(&app), [0, 2], "a plain arrow keeps the selection");
    assert!(app.arrow_on_choices(false));
    assert!(
        app.space_on_choices(),
        "Space toggles the option the cursor is on"
    );
    assert_eq!(chosen(&app), [0, 1, 2], "the option under the cursor joins");
    assert!(app.arrow_on_choices(false));
    assert!(app.space_on_choices());
    assert_eq!(chosen(&app), [1, 2], "and leaves");
    assert!(app.arrow_on_choices(true));
    assert!(app.space_on_choices());
    assert_eq!(chosen(&app), [2]);
    app.modifiers_changed(ModifiersState::SHIFT);
    assert!(app.arrow_on_choices(false));
    app.modifiers_changed(ModifiersState::empty());
    assert_eq!(
        chosen(&app),
        [0, 2],
        "Shift and an arrow adds the option reached"
    );
}

/// A field being typed into takes every key, `?` and Escape included (ADR 0201): `?` is a
/// character of the value rather than the notices card, and Escape abandons the typing
/// (ADR 2756) — the field shows what it held before — rather than reaching the key table.
#[test]
fn question_mark_and_escape_go_to_the_field_being_typed_into() {
    let document = temporary("question-and-escape.pdf");
    std::fs::write(
        &document,
        file_of(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] \
             /DA (/Helv 12 Tf 0 g) /DR << /Font << /Helv 5 0 R >> >> >> >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [4 0 R] >>",
            "<< /Type /Annot /Subtype /Widget /P 3 0 R /FT /Tx /T (note) /V (kept) \
             /Rect [20 300 220 330] /DA (/Helv 12 Tf 0 g) >>",
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
        ]),
    )
    .expect("write the form");
    let mut app = window_on(&document, viewer_host::ReaderWords::default());
    let value = |app: &App| {
        let Answer::Fields(fields) = app.viewer.query(Query::Fields) else {
            panic!("the window's core answers its fields");
        };
        fields
            .into_iter()
            .find(|one| one.name.qualified == "note")
            .and_then(|one| one.value)
            .map(|value| value.text)
    };
    let field = at(&app, 120.0, 315.0);
    app.click_page(field, ElementState::Pressed);
    app.click_page(field, ElementState::Released);
    assert!(
        app.typing.is_some(),
        "the press gives the field the keyboard"
    );

    app.pressed(&Key::Character("?"));
    assert!(!app.about.shown, "`?` is typed, not the notices card");
    assert!(app.typing.is_some(), "and the field keeps the keyboard");
    assert!(
        value(&app).is_some_and(|text| text.contains('?')),
        "the `?` is in the value: {:?}",
        value(&app)
    );

    app.pressed(&Key::Named(NamedKey::Escape));
    let _ = std::fs::remove_file(&document);
    assert!(app.typing.is_none(), "Escape gives the keyboard back");
    assert!(!app.about.shown);
    assert_eq!(
        value(&app).as_deref(),
        Some("kept"),
        "Escape abandons the typing: the field shows what it held before"
    );
}

/// What Shift + T leaves waiting for the person's answer: the references it will hand the
/// refresh, or `None` where it put no question.
fn shift_t(app: &mut App) -> Option<Vec<String>> {
    app.modifiers_changed(ModifiersState::SHIFT);
    app.pressed(&Key::Character("T"));
    app.modifiers_changed(ModifiersState::empty());
    match &app.asked {
        Some(Pending::TrustedLists { references }) => Some(references.clone()),
        _ => None,
    }
}

/// **A signed document's policy reference reaches the refresh through Shift + T** (ADR 2936,
/// ETSI TS 119 172-2 clause 4.22.2.1 b)): with the policy's copy bound, the question at `ask`
/// holds the list the policy references, which is what its yes hands the refresh, and the yes
/// starts it. The calibration is the same document before the copy is bound, whose question holds
/// none: only a bound policy is anybody's agreement.
#[test]
fn a_bound_policy_s_reference_goes_with_shift_t_to_the_refresh() {
    let directory = temporary("trusted-lists");
    // A directory left by an earlier run is the one thing to clear; its absence is the usual case.
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("a temporary directory");
    std::fs::write(directory.join("OJEU-LOTL-Certs-Set.der"), [0x30, 0x00])
        .expect("the certificate file");
    std::fs::write(
        directory.join(pdf_signature::trusted_list::authentication::OJEU_LOTL_LOC),
        "http://127.0.0.1:9/never-answered.xml",
    )
    .expect("the location file");
    let document = temporary("signed.pdf");
    std::fs::write(&document, signed_under_a_policy::document()).expect("write the document");

    let mut app = window_on(
        &document,
        viewer_host::ReaderWords {
            trusted_lists: Some(directory.clone()),
            ..viewer_host::ReaderWords::default()
        },
    );
    app.restrictions = app.restrictions.with(viewer_host::ActLevel::Submissions(
        viewer_host::Submissions::Ask,
    ));

    assert_eq!(
        shift_t(&mut app),
        Some(Vec::new()),
        "an unbound policy is nobody's agreement"
    );
    app.pressed(&Key::Named(NamedKey::Escape));
    assert!(app.asked.is_none(), "Escape answers the question");

    let focused = app.documents.focused();
    assert_eq!(
        signed_under_a_policy::bind(|command| app.viewer.handle(command), focused),
        1,
        "the signature publishes its policy"
    );
    assert_eq!(
        shift_t(&mut app),
        Some(vec![signed_under_a_policy::REFERENCE.to_owned()]),
        "the question holds the referenced list"
    );
    assert!(app.refresher.interval().is_none(), "nothing fetched yet");
    app.pressed(&Key::Named(NamedKey::Enter));
    assert!(
        app.refresher.interval().is_some(),
        "the yes starts the refresh"
    );
    let _ = std::fs::remove_file(&document);
    let _ = std::fs::remove_dir_all(&directory);
}

/// Turns the window's loop as `about_to_wait` does — the picture that is due put up — until
/// `done` holds, two minutes at most.
fn show_until(app: &mut App, what: &str, mut done: impl FnMut(&App) -> bool) {
    let began = std::time::Instant::now();
    while !done(app) {
        assert!(
            began.elapsed() < std::time::Duration::from_mins(2),
            "the window never {what} (the worker must be built: `cargo build -p pdf-media-worker \
             --bins`)"
        );
        let next = app.show_the_pictures();
        let now = std::time::Instant::now();
        let rest = next
            .map_or(std::time::Duration::from_millis(5), |at| {
                at.saturating_duration_since(now)
            })
            .min(std::time::Duration::from_millis(40));
        std::thread::sleep(rest);
    }
}

/// Which of `pictures` the processor's picture `raster` is: the one whose samples, converted by
/// the oracle, are its pixels.
fn which(
    raster: &pdf_render::Raster,
    pictures: &[pdf_media_worker::video::Picture],
) -> Option<usize> {
    let conversion =
        pdf_render::video::Conversion::for_signal(pdf_render::video::Signal::default(), 16)
            .expect("the default signal converts");
    pictures.iter().position(|samples| {
        let planes = pdf_render::video::Planes {
            width: 16,
            height: 16,
            y: &samples.y,
            cb: &samples.u,
            cr: &samples.v,
        };
        render_cpu::video::convert_picture(&planes, &conversion).is_ok_and(|ours| ours == *raster)
    })
}

/// The processor's picture composed over a white 800 by 1000 window: drawn at the centre of the
/// screen annotation's quadrilateral, and not just past its far corner.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "pixel offsets inside an 800 by 1000 window"
)]
fn drawn_only_in_its_rectangle(app: &App) {
    let quad = app
        .picture_quad()
        .expect("the screen annotation is on the window");
    let list = app.picture_list(800, 1000).expect("a picture to draw");
    let page = pdf_render::Raster {
        width: 800,
        height: 1000,
        format: pdf_render::RasterFormat::Rgba8,
        data: [255, 255, 255, 255].repeat(800 * 1000),
    };
    let composed = viewer_ui::software::compose(&page, &[&list]).expect("compose");
    let pixel = |x: f32, y: f32| {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a point inside an 800 by 1000 window"
        )]
        let at = (y as usize * 800 + x as usize) * 4;
        composed.data[at..at + 3].to_vec()
    };
    let (centre_x, centre_y) = (
        f32::midpoint(quad[0], quad[4]),
        f32::midpoint(quad[1], quad[5]),
    );
    assert_ne!(
        pixel(centre_x, centre_y),
        [255, 255, 255],
        "drawn in the rectangle"
    );
    assert_eq!(
        pixel(quad[4] + 4.0, quad[5] + 4.0),
        [255, 255, 255],
        "and only there"
    );
}

/// ISO 32000-2 §13.2.6.1's Table 294 `/W` 3 on this window drawn by the processor, end to end: the
/// screen annotation activated, the clip judged for this window's own player (`ShowsVideoHere`),
/// the confined worker decoding `pdf-media-worker`'s `I_PCM` clip, and each picture put up as its
/// samples converted, over the annotation's rectangle and nowhere else, in order, until the clip
/// ends and the rectangle is the page's again; then a second play paused by Table 218's `/OP` 2,
/// held still, resumed by Space and stopped by Escape before its end (ADR 3545).
#[test]
fn a_clip_plays_in_its_screen_annotation_and_stops_and_pauses() {
    super::worker_programs::require(&super::worker_programs::MEDIA);
    let (sets, units, pictures) = pcm_stream::stream(8, 16, 16, pcm_stream::Coding::Progressive);
    let clip = pcm_stream::mp4(&sets, &units, 16, 16);
    let document = temporary("video.pdf");
    std::fs::write(&document, showing::a_video_document(&clip)).expect("write the document");
    let mut app = window_on(&document, viewer_host::ReaderWords::default());
    // The reader's level for a clip played here, `open`: the clip is shown without a question.
    app.restrictions = app.restrictions.with(viewer_host::ActLevel::MediaFiles(
        viewer_host::MediaFiles::Open,
    ));

    app.dispatch(Command::Activate(showing::SCREEN));
    let mut seen: Vec<usize> = Vec::new();
    let mut placed = false;
    show_until(&mut app, "ended the clip", |app| {
        if let Some(raster) = &app.picture {
            let index = which(raster, &pictures);
            assert!(index.is_some(), "the picture up is one of the clip's own");
            if seen.last() != index.as_ref() {
                seen.extend(index);
            }
            if !placed {
                placed = true;
                drawn_only_in_its_rectangle(app);
            }
        }
        app.video.as_ref().is_some_and(|video| !video.in_hand()) && !seen.is_empty()
    });
    assert!(
        seen.windows(2).all(|pair| pair[0] < pair[1]),
        "in order: {seen:?}"
    );
    assert!(
        app.picture.is_none(),
        "the rectangle is the page's again at the end"
    );

    app.dispatch(Command::Activate(showing::SCREEN));
    show_until(&mut app, "put a picture up again", |app| {
        app.picture.is_some()
    });
    app.dispatch(Command::Activate(showing::PAUSE));
    let still = app.picture.clone();
    std::thread::sleep(std::time::Duration::from_millis(200));
    assert!(
        app.show_the_pictures().is_none(),
        "a paused clip waits for nothing"
    );
    assert_eq!(app.picture, still, "a paused clip holds its picture, still");
    app.dispatch(Command::Activate(showing::RESUME));
    show_until(&mut app, "showed a new picture after the resume", |app| {
        app.picture.is_some() && app.picture != still
    });
    app.dispatch(Command::Activate(showing::PAUSE));
    assert!(app.resume_the_pictures(), "Space shows a paused clip again");
    assert!(
        !app.resume_the_pictures(),
        "and has nothing to resume once it shows"
    );
    app.dispatch(Command::Activate(showing::STOP));
    show_until(&mut app, "took the stopped clip's picture down", |app| {
        app.picture.is_none()
    });
    assert!(
        !app.stop_the_pictures(),
        "with none in hand, Escape is the key table's"
    );
    app.dispatch(Command::Activate(showing::SCREEN));
    show_until(&mut app, "put a picture up a third time", |app| {
        app.picture.is_some()
    });
    app.pressed(&Key::Named(NamedKey::Escape));
    assert!(
        app.picture.is_none(),
        "Escape stops a clip that shows and takes its picture down"
    );
    let _ = std::fs::remove_file(&document);
}

/// ISO 32000-2 Table 294's `/W` 0 on this window, as far as a window with no event loop reaches
/// (ADR 3587): told what a window of its own can be here (`OpensMediaWindows`), the core chooses
/// the rendition asking for a floating window of `/D` 48 by 32 pixels; the clip in hand names it;
/// its pictures are the processor's — the clip's own samples converted — and nothing is drawn over
/// the page's rectangle; and what the window of its own shows is Table 294's `/B` beside the
/// picture met into it (Table 291's default fit).
///
/// **Not exercised here**: the winit window itself, its place and its monitor, which need a
/// running event loop (`viewer_host::video::screens`' tests hold the placement and the monitor
/// choice over two stand-in monitors), and a person watching it.
#[test]
fn a_clip_that_asks_for_a_floating_window_is_shown_in_one_of_its_own() {
    super::worker_programs::require(&super::worker_programs::MEDIA);
    let (sets, units, pictures) = pcm_stream::stream(8, 16, 16, pcm_stream::Coding::Progressive);
    let clip = pcm_stream::mp4(&sets, &units, 16, 16);
    let document = temporary("floating.pdf");
    std::fs::write(
        &document,
        showing::a_video_document_in(
            &clip,
            "/MH << /W 0 /F << /D [48 32] /P 0 /RT 2 >> >> /BE << /B [0 0 1] >>",
        ),
    )
    .expect("write the document");
    let mut app = window_on(&document, viewer_host::ReaderWords::default());
    app.restrictions = app.restrictions.with(viewer_host::ActLevel::MediaFiles(
        viewer_host::MediaFiles::Open,
    ));
    app.media_screens = pdf_model::media::Screens {
        windows: true,
        placed: true,
        monitors: [true; 7],
    };
    drop(
        app.viewer
            .handle(Command::OpensMediaWindows(app.media_screens)),
    );
    app.dispatch(Command::Activate(showing::SCREEN));
    show_until(&mut app, "put a picture up", |app| app.picture.is_some());
    let raster = app.picture.clone().expect("a picture");
    assert!(
        which(&raster, &pictures).is_some(),
        "the clip's own picture"
    );
    let video = app.video.as_ref().expect("a player");
    let (_, _, window) = video.window().expect("a window of its own");
    let pdf_model::media::WindowKind::Floating(floating) = &window.kind else {
        panic!("a floating window: {window:?}");
    };
    assert_eq!(floating.size, (48, 32));
    assert_eq!(floating.relative, pdf_model::media::Relative::Desktop);
    assert!(app.picture_quad().is_none(), "nothing over the page");
    let shown = video
        .window_picture(Some(&raster), (48, 32))
        .expect("a window clip")
        .expect("drawn");
    let at = |x: usize, y: usize| {
        &shown.data[y.saturating_mul(48).saturating_add(x).saturating_mul(4)..][..4]
    };
    assert_eq!(
        at(46, 16),
        &[0, 0, 255, 255],
        "Table 294's /B beside the picture"
    );
    assert_ne!(at(8, 16), &[0, 0, 255, 255], "the picture at the left");
    assert!(app.stop_the_pictures());
    let _ = std::fs::remove_file(&document);
}

/// The floating window of Table 294's `/W` 0 under winit's own running loop, on X11 (`xvfb-run`
/// gives one): the window this program opens for a clip that asks for one (ADR 3587) is a real
/// window of the clip's Table 295 `/D` size — 48 by 32 pixels — titled with the clip's label, the
/// clip's own pictures are drawn into it through its software surface, and it closes when the clip
/// ends, with nothing asked of it (ADR 3612).
///
/// The loop is pumped rather than run, so the test reads the window between turns; everything a
/// turn does is the launch's own — `resumed` makes the document window, `about_to_wait` takes the
/// picture that is due and keeps the clip's window.
///
/// **Run in a child process of its own, tried up to three times where the display refused the
/// connection.** winit admits one event loop per process and keeps the claim when the display
/// refuses it, and an `Xvfb` serving a whole suite's GTK and Qt windows has refused one under load;
/// any other failure of the child fails at once.
///
/// **Linux's alone**, because the loop is asked for on X11 by name (`with_x11`, which winit admits
/// on the test's own thread) and winit builds its X11 platform nowhere else; the floating window
/// on the other platforms is the hosts' own drives' to show.
#[cfg(target_os = "linux")]
#[test]
fn a_floating_window_opens_shows_its_clip_and_closes_with_it_under_a_running_loop() {
    const CHILD: &str = "QUORRA_RUNNING_LOOP_TEST";
    super::worker_programs::require(&super::worker_programs::MEDIA);
    if std::env::var_os(CHILD).is_some() {
        the_floating_window_under_a_running_loop();
        return;
    }
    let program = std::env::current_exe().expect("this test binary");
    let mut said = String::new();
    for _ in 0..3 {
        let output = std::process::Command::new(&program)
            .args([
                "window::headless::a_floating_window_opens_shows_its_clip_and_closes_with_it_under_a_running_loop",
                "--exact",
                "--nocapture",
            ])
            .env(CHILD, "1")
            .output()
            .expect("the test binary runs");
        if output.status.success() {
            return;
        }
        said = String::from_utf8_lossy(&output.stderr).into_owned();
        if !said.contains("XOpenDisplayFailed") {
            break;
        }
    }
    panic!("the running loop's test failed: {said}");
}

/// [`a_floating_window_opens_shows_its_clip_and_closes_with_it_under_a_running_loop`]'s body, and
/// Linux's alone for the same reason.
#[cfg(target_os = "linux")]
fn the_floating_window_under_a_running_loop() {
    use winit::event_loop::EventLoop;
    use winit::platform::pump_events::EventLoopExtPumpEvents as _;
    use winit::platform::x11::EventLoopBuilderExtX11 as _;

    let (sets, units, pictures) = pcm_stream::stream(8, 16, 16, pcm_stream::Coding::Progressive);
    let clip = pcm_stream::mp4(&sets, &units, 16, 16);
    let document = temporary("floating-loop.pdf");
    std::fs::write(
        &document,
        showing::a_video_document_in(
            &clip,
            "/MH << /W 0 /F << /D [48 32] /P 0 /RT 2 >> >> /BE << /B [0 0 1] >>",
        ),
    )
    .expect("write the document");
    let mut app = window_on(&document, viewer_host::ReaderWords::default());
    app.restrictions = app.restrictions.with(viewer_host::ActLevel::MediaFiles(
        viewer_host::MediaFiles::Open,
    ));
    // The test's own thread, which winit admits on X11 when asked; a display is required, and its
    // absence is a failure rather than a skip.
    let mut event_loop = EventLoop::builder()
        .with_x11()
        .with_any_thread(true)
        .build()
        .expect("an X11 display: run this test under `xvfb-run -a`");
    app.waker = Some(event_loop.create_proxy());
    let began = std::time::Instant::now();
    let mut turn_until = |app: &mut App, what: &str, done: &dyn Fn(&App) -> bool| {
        while !done(app) {
            assert!(
                began.elapsed() < std::time::Duration::from_mins(2),
                "the loop never {what} (the worker must be built: `cargo build -p \
                 pdf-media-worker --bins`)"
            );
            let _ = event_loop.pump_app_events(Some(std::time::Duration::from_millis(5)), app);
        }
    };
    turn_until(&mut app, "made the document window", &|app| {
        app.state.is_some()
    });
    assert!(
        app.media_screens.windows,
        "a window of its own can be opened on this display"
    );
    // What the display allows, which the launch tells the core when it takes the document in;
    // here that was before the loop ran.
    drop(
        app.viewer
            .handle(Command::OpensMediaWindows(app.media_screens)),
    );
    app.dispatch(Command::Activate(showing::SCREEN));
    turn_until(&mut app, "opened the clip's window", &|app| {
        app.media_window.is_some()
    });
    let window = app.media_window.as_ref().expect("the clip's window");
    let size = window.window().inner_size();
    assert_eq!((size.width, size.height), (48, 32), "Table 295's /D");
    // winit reads no title back from an X11 window, so the one it was made with is asserted.
    let title = window.title();
    assert!(title.contains("clip"), "titled with the clip: {title:?}");
    turn_until(&mut app, "drew a picture", &|app| app.picture.is_some());
    let raster = app.picture.clone().expect("a picture");
    assert!(
        which(&raster, &pictures).is_some(),
        "the clip's own picture"
    );
    let video = app.video.as_ref().expect("a player");
    let shown = video
        .window_picture(Some(&raster), (48, 32))
        .expect("a clip in a window")
        .expect("drawn");
    let at = |x: usize, y: usize| {
        &shown.data[y.saturating_mul(48).saturating_add(x).saturating_mul(4)..][..4]
    };
    assert_ne!(
        at(8, 16),
        &[0, 0, 255, 255],
        "the picture, not Table 294's /B alone"
    );
    turn_until(
        &mut app,
        "closed the clip's window when the clip ended",
        &|app| app.media_window.is_none(),
    );
    assert!(
        !app.video
            .as_ref()
            .is_some_and(viewer_host::video::VideoPlayer::in_hand),
        "the clip is over"
    );
    let _ = std::fs::remove_file(&document);
}

/// ISO 32000-2 §13.4's Table 306 `/Poster` `true` — "the poster image shall be retrieved from the
/// movie file" — in this window: the page placed raises the poster, the posters' own worker decodes
/// the movie's first picture, and it is drawn over the movie annotation's rectangle as the clip's
/// own samples converted (ADR 3609). Activated, the movie plays in its place and the poster is not
/// drawn; Table 307's `/ShowControls` bar takes a press on its button, which pauses the movie and
/// a second resumes it, and the page never sees either (ADR 3610); stopped, the poster is drawn
/// again.
#[test]
fn a_movie_s_poster_stands_until_it_plays_and_its_bar_takes_a_press() {
    super::worker_programs::require(&super::worker_programs::MEDIA);
    let (sets, units, pictures) = pcm_stream::stream(8, 16, 16, pcm_stream::Coding::Progressive);
    let clip = pcm_stream::mp4(&sets, &units, 16, 16);
    let document = temporary("poster.pdf");
    std::fs::write(
        &document,
        showing::a_movie_document(
            &clip,
            "/Poster true",
            "<< /ShowControls true /Mode /Open >>",
        ),
    )
    .expect("write the document");
    let mut app = window_on(&document, viewer_host::ReaderWords::default());
    app.restrictions = app.restrictions.with(viewer_host::ActLevel::MediaFiles(
        viewer_host::MediaFiles::Open,
    ));
    show_until(&mut app, "put a poster up", |app| {
        app.posters.shown().next().is_some()
    });
    let poster = app.posters.shown().next().expect("a poster");
    assert_eq!(poster.annotation, showing::MOVIE);
    assert_eq!(
        which(poster.raster, &pictures),
        Some(0),
        "the movie's first picture"
    );
    assert!(app.poster_list(800, 1000).is_some(), "drawn over the page");
    app.dispatch(Command::Activate(showing::MOVIE));
    show_until(&mut app, "played the movie", |app| app.picture.is_some());
    assert!(
        app.poster_list(800, 1000).is_none(),
        "a playing movie's pictures stand in its poster's place"
    );
    let quad = app.picture_quad().expect("the movie's rectangle");
    let left = quad
        .iter()
        .step_by(2)
        .copied()
        .fold(f32::INFINITY, f32::min);
    let bottom = quad
        .iter()
        .skip(1)
        .step_by(2)
        .copied()
        .fold(f32::NEG_INFINITY, f32::max);
    let button = (left + 5.0, bottom - 5.0);
    let playing = |app: &App| {
        app.video
            .as_ref()
            .and_then(|video| video.controller(std::time::Instant::now()))
            .expect("Table 307's bar")
            .playing
    };
    assert!(playing(&app));
    assert!(app.press_the_bar(button), "the press is the bar's");
    assert!(!playing(&app), "its button paused the movie");
    assert!(app.press_the_bar(button));
    assert!(playing(&app), "and resumed it");
    assert!(
        !app.press_the_bar((left + 5.0, bottom - 40.0)),
        "a press above the bar is the page's"
    );
    assert!(app.stop_the_pictures());
    assert!(app.poster_list(800, 1000).is_some(), "the poster again");
    let _ = std::fs::remove_file(&document);
}

/// Whether the page the core last interpreted reports Table 344's snapshot drawn in place of the
/// rich media annotation's appearance.
fn snapshot_drawn(app: &App) -> bool {
    let Answer::Reports(reports) = app.viewer.query(Query::Reports) else {
        return false;
    };
    reports
        .iter()
        .flat_map(|page| page.notes.iter())
        .any(|note| note.contains(showing::SNAPSHOT_SHOWN))
}

/// ISO 32000-2 §13.7.2.3.5's snapshot in this window (ADR 3889): a rich media annotation's `Video`
/// configuration activated plays in its rectangle, the window tells the core its player holds the
/// clip, and the page is drawn with Table 344's image in place of the appearance until the clip
/// has ended, when the window tells the core the clip has left its player; and the same for a clip
/// Escape stops before its end. While the image stands "in place of the current artwork", no
/// picture of the clip is put up over it, and the controller bar is (ADR 4080).
#[test]
fn a_rich_media_snapshot_stands_while_the_clip_plays() {
    super::worker_programs::require(&super::worker_programs::MEDIA);
    let (sets, units, _) = pcm_stream::stream(12, 16, 16, pcm_stream::Coding::Progressive);
    let clip = pcm_stream::mp4(&sets, &units, 16, 16);
    let document = temporary("snapshot.pdf");
    std::fs::write(&document, showing::a_rich_media_document(&clip)).expect("write the document");
    let mut app = window_on(&document, viewer_host::ReaderWords::default());
    app.restrictions = app.restrictions.with(viewer_host::ActLevel::MediaFiles(
        viewer_host::MediaFiles::Open,
    ));
    assert!(!snapshot_drawn(&app), "the appearance before");

    app.dispatch(Command::Activate(showing::RICH_MEDIA));
    let pictured = std::cell::Cell::new(false);
    show_until(&mut app, "drawn the snapshot under the bar", |app| {
        pictured.set(pictured.get() || app.picture.is_some());
        snapshot_drawn(app) && app.controller_list(64, 64).is_some()
    });
    show_until(&mut app, "ended the clip", |app| {
        pictured.set(pictured.get() || app.picture.is_some());
        app.video.as_ref().is_some_and(|video| !video.in_hand())
    });
    assert!(
        !pictured.get(),
        "no picture of the clip was put up over the snapshot"
    );
    assert!(!snapshot_drawn(&app), "the appearance after the clip's end");

    app.dispatch(Command::Activate(showing::RICH_MEDIA));
    show_until(&mut app, "drawn the snapshot again", snapshot_drawn);
    assert!(app.stop_the_pictures(), "Escape stops the clip in hand");
    assert!(!snapshot_drawn(&app), "the appearance after Escape's stop");
    let _ = std::fs::remove_file(&document);
}

/// **Table 291's `/F 3` scrolls in this window** (ADR 3901): a clip whose `MH` must honour `/F 3`
/// plays here, and its sixteen-sample picture, unscaled over a rectangle two points square,
/// overflows it; the wheel with the pointer over the rectangle moves the part shown — the part the
/// device layer and the processor's overlay are both handed — and leaves the page where it was.
/// The wrong answers excluded: the clip handed off as non-viable, and the wheel scrolling the page
/// under the picture.
#[test]
fn an_overflowing_scroll_clip_is_scrolled_by_the_wheel() {
    super::worker_programs::require(&super::worker_programs::MEDIA);
    let (sets, units, _) = pcm_stream::stream(200, 16, 16, pcm_stream::Coding::Progressive);
    let clip = pcm_stream::mp4(&sets, &units, 16, 16);
    let document = temporary("scrolls.pdf");
    std::fs::write(&document, showing::a_scrolling_video_document(&clip))
        .expect("write the document");
    let mut app = window_on(&document, viewer_host::ReaderWords::default());
    app.restrictions = app.restrictions.with(viewer_host::ActLevel::MediaFiles(
        viewer_host::MediaFiles::Open,
    ));
    app.dispatch(Command::Activate(showing::SCREEN));
    show_until(&mut app, "played the clip", |app| app.picture.is_some());
    let quad = app.picture_quad().expect("the clip's rectangle");
    let before = app.picture_placed().expect("placed");
    assert_eq!((before.left, before.top), (0, 0));
    assert!(
        before.right < 16 && before.bottom < 16,
        "unscaled and cut: {before:?}"
    );
    app.cursor = (
        f64::from(f32::midpoint(quad[0], quad[4])),
        f64::from(f32::midpoint(quad[1], quad[5])),
    );
    app.wheel(winit::event::MouseScrollDelta::PixelDelta(
        winit::dpi::PhysicalPosition::new(-3.0, -2.0),
    ));
    let after = app.picture_placed().expect("placed");
    assert!(after.left > 0 && after.top > 0, "the part moved: {after:?}");
    assert_eq!(app.picture_quad(), Some(quad), "the page did not scroll");
    let _ = std::fs::remove_file(&document);
}

/// **Shift + A converts in `quorra-transform-worker` and the file beside the document reads back**
/// (ADRs 4441 and 4555, `doc/questions/A1751`): the grant, the conversion in a process that is
/// not this window's, its end taken where the window's loop takes a server's answer, and the file
/// written beside the document opening as a document.
#[test]
fn shift_a_converts_in_the_worker_and_the_file_beside_the_document_reads_back() {
    super::worker_programs::require(&super::worker_programs::TRANSFORM);
    let directory = temporary("archive");
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("a directory");
    let document = directory.join("note.pdf");
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/PDF20_AN001-BPC.pdf"),
        &document,
    )
    .expect("the application note is copied");
    let asked = viewer_host::archiving::chosen("2b:at-least-a-scan").expect("a shipped profile");
    let mut app = window_on(&document, viewer_host::ReaderWords::default());
    app.archive = Some(asked.clone());
    app.modifiers_changed(ModifiersState::SHIFT);
    app.pressed(&Key::Character("A"));
    app.modifiers_changed(ModifiersState::empty());
    // Running, rather than a question on the card: a missing worker is asked about and starts
    // nothing (ADR 4443), so a conversion running is one in the worker.
    assert!(app.converter.is_running(), "the grant started a conversion");
    assert!(app.asked.is_none(), "no question was put");
    let began = std::time::Instant::now();
    while app.converter.is_running() {
        assert!(
            began.elapsed() < std::time::Duration::from_mins(5),
            "the conversion did not end"
        );
        app.take_the_answers();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let beside = viewer_host::archiving::beside(&document, asked.target);
    let written = std::fs::read(&beside).expect("the converted file is beside the document");
    assert!(written.starts_with(b"%PDF-"));
    pdf_syntax::Document::open(written).expect("the converted file opens as a document");
    let _ = std::fs::remove_dir_all(&directory);
}

/// ADR 5125: this window has no text entry to put the language question in, so the first save
/// that would state the language states none and says so — the typing language is `Stated(None)`
/// afterwards, never the platform's reading — and the save is made, with no `/Lang` written.
#[test]
fn a_window_that_cannot_ask_the_language_states_none_and_saves() {
    let path = temporary("typing-language.pdf");
    std::fs::write(&path, typed_note::part_1_file("")).expect("the fixture is written");
    let mut app = window_on(&path, viewer_host::ReaderWords::default());
    app.dispatch(Command::Edit(viewer_core::Edit::FreeText {
        from: at(&app, 40.0, 160.0),
        to: at(&app, 120.0, 120.0),
        colour: [0.0; 3],
    }));
    let Answer::FreeText { annotation, .. } = app.viewer.query(Query::FreeTextAt {
        at: at(&app, 80.0, 140.0),
    }) else {
        panic!("the free text is where it was drawn");
    };
    app.dispatch(Command::Edit(viewer_core::Edit::SetFreeText {
        annotation,
        text: "Ein Hinweis".to_owned(),
    }));
    assert!(matches!(
        app.viewer.query(Query::SaveReadsTypingLanguage),
        Answer::SaveReadsTypingLanguage(true)
    ));
    app.dispatch(Command::Save);
    assert_eq!(
        app.typing_language,
        viewer_host::typing::Typing::Stated(None),
        "none is stated, and the platform's reading is not"
    );
    assert!(
        matches!(app.viewer.query(Query::Dirty), Answer::Dirty(false)),
        "the save is made"
    );
    let saved = std::fs::read(path.with_extension("edited.pdf")).expect("the update is written");
    assert!(
        !typed_note::holds(&saved, b"/Lang"),
        "no language is stated"
    );
    let _ = std::fs::remove_file(path.with_extension("edited.pdf"));
    let _ = std::fs::remove_file(&path);
}

/// Review 2473's W03: a save of a file keyed on no identifier (ADR 4172) is refused, and the whole
/// copy encrypted afresh it offers (ADR 4219) is put on this window's question card — naming the
/// document's own cipher — rather than said on the terminal as a copy this window cannot make.
/// The card's "go ahead" writes `<stem>.fresh-copy.pdf` beside the document, and the mark comes
/// off once it is on disk.
#[test]
fn a_refused_update_offers_the_fresh_copy_on_the_card_and_its_yes_writes_it() {
    let path = temporary("keyed-on-no-id.pdf");
    std::fs::write(&path, keyed_on_no_id::document()).expect("the fixture is written");
    let copy = path.with_extension("fresh-copy.pdf");
    let _ = std::fs::remove_file(&copy);
    let mut app = window_on(&path, viewer_host::ReaderWords::default());
    app.dispatch(Command::Edit(viewer_core::Edit::FreeText {
        from: at(&app, 40.0, 160.0),
        to: at(&app, 120.0, 120.0),
        colour: [0.0; 3],
    }));
    app.dispatch(Command::Save);
    assert!(
        matches!(app.asked, Some(Pending::FreshCopy { document }) if document == app.documents.focused()),
        "the offer is a question on the card"
    );
    assert!(!copy.exists(), "nothing is written before the answer");
    app.question_answered(true);
    let written = std::fs::read(&copy).expect("the go-ahead writes the copy beside the document");
    assert!(written.starts_with(b"%PDF-"), "a PDF file");
    assert!(
        matches!(app.viewer.query(Query::Dirty), Answer::Dirty(false)),
        "the copy on disk takes the mark off"
    );
    let _ = std::fs::remove_file(&copy);
    let _ = std::fs::remove_file(&path);
}

/// The core's grant of a print opens the print panel over RFC 0004's preview, whatever this
/// machine's CUPS answers; the panel takes every key while it is up — the arrow that would turn
/// the page moves its choice instead — and Escape takes it down with the preview left standing
/// until the print key ends it (ADR 8998). Nothing is sent: no queue is chosen.
#[test]
fn the_grant_opens_the_print_panel_which_takes_the_keys_until_escape() {
    let document = temporary("print-panel.pdf");
    std::fs::write(
        &document,
        file_of(&[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>",
        ]),
    )
    .expect("write the document");
    let mut app = window_on(&document, viewer_host::ReaderWords::default());
    let page = |app: &App| match app.viewer.query(Query::CurrentPage) {
        Answer::Page { index, .. } => index,
        _ => usize::MAX,
    };
    app.dispatch(Command::Print(viewer_core::Printing::Start(
        viewer_host::printing::unknown_sheet(None),
    )));
    let _ = std::fs::remove_file(&document);
    assert!(app.printing, "the grant stands");
    let panel = app.print_panel.as_ref().expect("the grant opens the panel");
    assert!(
        panel
            .lines()
            .iter()
            .any(|line| line.text.starts_with("every page (2)")),
        "the job is the document's: {:?}",
        panel.lines()
    );
    app.pressed(&Key::Named(NamedKey::ArrowDown));
    assert_eq!(page(&app), 0, "the arrow is the panel's, not the page's");
    app.pressed(&Key::Named(NamedKey::Escape));
    assert!(app.print_panel.is_none(), "Escape takes the panel down");
    assert!(app.press_print.is_none(), "and nothing was sent");
    assert!(
        app.printing,
        "the preview stands until the print key ends it"
    );
    app.dispatch(Command::Print(viewer_core::Printing::Finish));
}

/// A window on a form of one password field named `pin`, stated by `entries`, and a button that
/// submits it as §12.7.6.2's HTML form (Table 239, `/Flags` 4).
fn password_form(name: &str, entries: &str) -> App {
    let document = password_file(name, entries);
    let app = window_on(&document, viewer_host::ReaderWords::default());
    let _ = std::fs::remove_file(&document);
    app
}

/// The file [`password_form`] opens.
fn password_file(name: &str, entries: &str) -> PathBuf {
    let document = temporary(name);
    let field = format!(
        "<< /Type /Annot /Subtype /Widget /P 3 0 R /FT /Tx /T (pin) /DA (/Helv 12 Tf 0 g) \
         {entries} >>"
    );
    std::fs::write(
        &document,
        file_of(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R 6 0 R] \
             /DA (/Helv 12 Tf 0 g) /DR << /Font << /Helv 5 0 R >> >> >> >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [4 0 R 6 0 R] >>",
            &field,
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
            "<< /Type /Annot /Subtype /Widget /P 3 0 R /FT /Btn /T (send) /Ff 65536 \
             /Rect [20 200 120 230] /A << /S /SubmitForm /Flags 4 \
             /F << /FS /URL /F (https://example.invalid/cgi) >> >> >>",
        ]),
    )
    .expect("write the form");
    document
}

/// What the document answers the password field holds: its bullets.
fn shown_password(app: &App) -> Option<String> {
    let Answer::Fields(fields) = app.viewer.query(Query::Fields) else {
        panic!("the window's core answers its fields");
    };
    fields
        .into_iter()
        .find(|one| one.name.qualified == "pin")
        .and_then(|one| one.value)
        .map(|value| value.text)
}

/// The submission's body, the one answer of the document that carries the password's characters.
/// Asked of the core and not through the window, which would ask a person first.
fn sent_password(app: &mut App) -> String {
    let button = at(app, 70.0, 215.0);
    let mut events = Vec::new();
    for action in [
        viewer_core::PointerAction::Pressed,
        viewer_core::PointerAction::Released,
    ] {
        events.extend(app.viewer.handle(Command::Pointer { at: button, action }));
    }
    events
        .into_iter()
        .find_map(|event| match event {
            viewer_core::Event::Submit { submission, .. } => {
                Some(String::from_utf8_lossy(&submission.body).into_owned())
            }
            _ => None,
        })
        .expect("the button submits the form")
}

/// ISO 32000-2 §12.7.5.3, Table 231 bit 14: a password field is typed into, shows one bullet for
/// each character, and holds the characters. What it holds is read as §12.7.6.2's submission
/// would transmit it, the one answer of the document that carries them (ADR 9520).
#[test]
fn a_password_is_typed_and_edited_under_its_bullets_and_never_copied() {
    let mut app = password_form(
        "password.pdf",
        "/V (old) /Ff 8192 /MaxLen 5 /Rect [20 300 220 330]",
    );
    let field = at(&app, 120.0, 315.0);
    app.click_page(field, ElementState::Pressed);
    app.click_page(field, ElementState::Released);
    assert!(app.typing.is_some(), "the press aims the keyboard at it");

    // The file's password is not known here, so the first character replaces it whole.
    app.pressed(&Key::Character("a"));
    app.pressed(&Key::Character("é"));
    app.pressed(&Key::Character("c"));
    assert_eq!(shown_password(&app).as_deref(), Some("•••"));
    // Between the characters, by the arrows: a caret in the echo is a place in what was typed.
    app.pressed(&Key::Named(NamedKey::ArrowLeft));
    app.pressed(&Key::Named(NamedKey::Backspace));
    app.pressed(&Key::Character("b"));

    // Table 232's /MaxLen refuses what is typed past it rather than dropping the value's end.
    app.pressed(&Key::Named(NamedKey::Home));
    for character in ["1", "2", "3"] {
        app.pressed(&Key::Character(character));
    }
    assert_eq!(shown_password(&app).as_deref(), Some("•••••"));

    // Copy and cut read nothing out of it and take nothing from it.
    "before".clone_into(&mut app.clipboard);
    app.shift = true;
    app.pressed(&Key::Named(NamedKey::End));
    app.shift = false;
    app.control = true;
    app.pressed(&Key::Character("c"));
    app.pressed(&Key::Character("x"));
    app.control = false;
    assert_eq!(app.clipboard, "before", "nothing reaches the clipboard");
    assert_eq!(shown_password(&app).as_deref(), Some("•••••"));

    app.pressed(&Key::Named(NamedKey::Enter));
    assert!(app.typing.is_none(), "Enter gives the keyboard back");
    assert!(app.obscured.is_none(), "and the characters are let go");
    assert_eq!(sent_password(&mut app), "pin=12abc");

    // Aimed at again, the password is one selection: what is typed replaces it, and Backspace
    // empties the field.
    app.click_page(field, ElementState::Pressed);
    app.click_page(field, ElementState::Released);
    app.pressed(&Key::Named(NamedKey::ArrowLeft));
    app.pressed(&Key::Character("z"));
    assert_eq!(sent_password(&mut app), "pin=z");
    app.click_page(field, ElementState::Pressed);
    app.click_page(field, ElementState::Released);
    app.pressed(&Key::Named(NamedKey::Backspace));
    assert_eq!(shown_password(&app).as_deref(), Some(""));
}

/// ISO 32000-2 §12.7.5.3, Table 231 bit 24 beside bit 14: "\[o]nce the field is full, no further
/// text shall be accepted for interactive form filling", and the characters this window holds
/// stay the ones the field took, so that the next edit is of those (ADR 9520).
#[test]
fn a_full_password_field_keeps_what_it_took() {
    let mut app = password_form("full-password.pdf", "/Ff 8396800 /Rect [20 300 60 330]");
    let field = at(&app, 40.0, 315.0);
    app.click_page(field, ElementState::Pressed);
    app.click_page(field, ElementState::Released);
    let typed = "abcdefghijklmnopqrstuvwxyz";
    for character in typed.chars() {
        let mut key = [0; 4];
        app.pressed(&Key::Character(character.encode_utf8(&mut key)));
    }
    let took = shown_password(&app).map_or(0, |echo| echo.chars().count());
    assert!(
        (2..typed.len()).contains(&took),
        "the field filled at {took}"
    );
    app.pressed(&Key::Named(NamedKey::Backspace));
    let kept = typed.get(..took - 1).expect("ASCII");
    assert_eq!(sent_password(&mut app), format!("pin={kept}"));
}

/// The rectangle and flag of a password field the two tests below press at.
const PRESSED_PASSWORD: &str = "/Ff 8192 /Rect [20 300 220 330]";

/// Clicks the password field.
fn press_the_password(app: &mut App) {
    let field = at(app, 120.0, 315.0);
    app.click_page(field, ElementState::Pressed);
    app.click_page(field, ElementState::Released);
}

/// Opens `document` in this window beside what it shows, in front or `behind` it.
fn open_beside(app: &mut App, document: &Path, behind: bool) {
    app.arrivals
        .wait(viewer_host::Named::file(document.to_path_buf()), behind);
    app.open_the_next();
    let _ = std::fs::remove_file(document);
    assert_eq!(app.documents.len(), 2, "the second file has its tab");
}

/// ISO 32000-2 §12.7.5.3, Table 231 bit 14: what is typed into a password field is that field's,
/// and "pin" in another document is another field. A person who changes the tab while typing and
/// types on in the second copy of the form writes there only what they typed there (ADR 9603).
#[test]
fn a_password_typed_in_one_tab_stays_out_of_the_other() {
    let mut app = password_form("tab-one.pdf", PRESSED_PASSWORD);
    let second = password_file("tab-two.pdf", &format!("/V (wxyz) {PRESSED_PASSWORD}"));
    open_beside(&mut app, &second, true);
    let (first, second) = (
        app.documents.id_at(0).expect("the first tab"),
        app.documents.id_at(1).expect("the second tab"),
    );
    app.show_document(first);
    press_the_password(&mut app);
    for character in ["a", "b", "c", "d"] {
        app.pressed(&Key::Character(character));
    }

    app.show_document(second);
    assert!(app.typing.is_none(), "the keyboard is back on the page");
    press_the_password(&mut app);
    app.pressed(&Key::Named(NamedKey::ArrowLeft));
    app.pressed(&Key::Character("z"));
    assert_eq!(sent_password(&mut app), "pin=z");

    app.show_document(first);
    assert!(app.obscured.is_none(), "and nothing typed comes back");
    assert_eq!(sent_password(&mut app), "pin=abcd");
}

/// A document that opens *behind* the one being typed in takes the front for a moment and gives
/// it back: the keyboard stays where the person has it (ADR 9603).
#[test]
fn a_document_opening_behind_leaves_the_typing_alone() {
    let mut app = password_form("typed-in-front.pdf", PRESSED_PASSWORD);
    press_the_password(&mut app);
    app.pressed(&Key::Character("a"));
    app.pressed(&Key::Character("b"));
    open_beside(
        &mut app,
        &password_file("opened-behind.pdf", PRESSED_PASSWORD),
        true,
    );
    app.pressed(&Key::Character("c"));
    app.pressed(&Key::Character("d"));
    assert_eq!(sent_password(&mut app), "pin=abcd");
}
