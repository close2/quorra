//! The C++ half checked from inside a window on Qt's offscreen platform (review 2392).
//!
//! The rest of this suite drives `Host` with no `QApplication`; these four findings live in
//! `window.cpp`, so the window is built for real and `window_checks` reports what it found there.

use super::{committed, opened, opened_beside, opened_with_scripts, written};
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::OnceLock;
use std::sync::mpsc::{Sender, channel};

/// Runs `work`, which builds a real window, on the one thread of this process that Qt is used on, and
/// answers with what it found.
///
/// Qt holds the first thread that uses it for the main one for as long as the process runs, and hands an
/// event to the application's own filters only there. The harness gives each test a thread of its own, so
/// under `cargo test` every window after the first would stand on a thread whose filters are never asked. The
/// program cannot come to that: [`crate::run`] is its only call into Qt, made from `main`.
///
/// One thread is also one window at a time, and Qt admits one `QApplication` in a process. `work` opens
/// its own host, which stays on the thread it was made on.
pub(super) fn on_the_window_thread<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> T {
    type Work = Box<dyn FnOnce() + Send>;
    static WINDOWS: OnceLock<Sender<Work>> = OnceLock::new();
    let windows = WINDOWS.get_or_init(|| {
        let (sender, asked) = channel::<Work>();
        std::thread::Builder::new()
            .name("windows".to_owned())
            .spawn(move || asked.into_iter().for_each(|work| work()))
            .expect("a thread for the windows");
        sender
    });
    let (answer, answered) = channel();
    windows
        .send(Box::new(move || {
            // Carried to the test that asked: the thread stays for the others.
            let found = catch_unwind(AssertUnwindSafe(work));
            answer.send(found).expect("the test waits for its answer");
        }))
        .expect("the windows' thread runs as long as the process");
    match answered.recv().expect("every work is answered") {
        Ok(found) => found,
        Err(panic) => resume_unwind(panic),
    }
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
    let failed = on_the_window_thread(move || {
        crate::bridge::ffi::window_checks(
            Box::new(opened(&document)),
            document
                .to_str()
                .expect("the committed document's path is UTF-8"),
        )
    });
    assert!(failed.is_empty(), "{failed:#?}");
}

/// A page of §12.7.5.3's and §12.7.5.4's fields, in the order `form_checks` numbers them: three
/// combo boxes (Table 233 bit 18) — `country` over `/Opt [(a) (b)]` with no value; `city`, with bit
/// 19's text box, over the same options and holding `z`, which is neither; `title`, whose first
/// option has an empty label — then a multi-line text field (Table 231 bit 13), a drop-down and a
/// list box, each holding 5 under a Table 199 `/V` that refuses a value outside 5 to 10; a
/// multi-line field whose lines end with carriage returns; and a one-line and a multi-line field
/// whose value is past their `/MaxLen`; and a drop-down holding `z`, which is none of its
/// options.
fn choices_form() -> Vec<u8> {
    let widget = "/Type /Annot /Subtype /Widget /P 3 0 R /DA (/Helv 12 Tf 0 g)";
    let refuses = "/V (5) /AA << /V << /S /JavaScript /JS \
                   (AFRange_Validate\\(true, 5, true, 10\\)) >> >>";
    let field = |stated: &str, bottom: u32| {
        format!(
            "<< {widget} {stated} /Rect [20 {bottom} 220 {}] >>",
            bottom.saturating_add(40)
        )
    };
    written(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R 6 0 R 7 0 R 8 0 R 9 0 R 10 0 R \
         11 0 R 12 0 R 13 0 R 14 0 R 16 0 R] /DA (/Helv 12 Tf 0 g) /DR << /Font << /Helv 4 0 R >> >> >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] \
         /Annots [5 0 R 6 0 R 7 0 R 8 0 R 9 0 R 10 0 R 11 0 R 12 0 R 13 0 R 14 0 R 15 0 R 16 0 R 17 0 R] >>",
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
        &field("/FT /Ch /Ff 131072 /T (country) /Opt [(a) (b)]", 350),
        &field("/FT /Ch /Ff 393216 /T (city) /Opt [(a) (b)] /V (z)", 300),
        &field("/FT /Ch /Ff 131072 /T (title) /Opt [() (Dr)]", 250),
        &field(&format!("/FT /Tx /Ff 4096 /T (memo) {refuses}"), 200),
        &field(
            &format!("/FT /Ch /Ff 131072 /T (level) /Opt [(5) (7) (1)] {refuses}"),
            150,
        ),
        &field(
            &format!("/FT /Ch /T (grade) /Opt [(5) (7) (1)] {refuses}"),
            100,
        ),
        &field("/FT /Tx /Ff 4096 /T (lines) /V (one\\rtwo\\rthree)", 50),
        &field("/FT /Tx /T (code) /MaxLen 4 /V (abcdefgh)", 5),
        &format!(
            "<< {widget} /FT /Tx /Ff 4096 /T (note) /MaxLen 4 /V (abc\\rdefg) \
                  /Rect [230 5 390 90] >>"
        ),
        &format!(
            "<< {widget} /FT /Ch /Ff 131072 /T (size) /Opt [(a) (b)] /V (z) \
             /Rect [230 100 390 140] >>"
        ),
        // `a`, a no-break space, `b`, a carriage return, `c`.
        "<< /Type /Annot /Subtype /Text /P 3 0 R /Rect [300 360 320 380] /Open true \
         /Contents <FEFF006100A00062000D0063> >>",
        // `a`, U+2028, `b`, U+2029, `c`, and in the field one U+2028 more at the end.
        &format!(
            "<< {widget} /FT /Tx /Ff 4096 /T (breaks) /V <FEFF006120280062202900632028> \
             /Rect [230 150 390 190] >>"
        ),
        "<< /Type /Annot /Subtype /Text /P 3 0 R /Rect [260 360 280 380] /Open true \
         /Contents <FEFF00612028006220290063> >>",
    ])
}

/// ISO 32000-2 §12.7.5.4: a combo box shows the option its field holds and none where it holds
/// none — "\[t]he default value of V is null , indicating that no item is currently selected" — and
/// every option of its list can be chosen, the first included (ADR 9749). A control left for the
/// window's own furniture commits its field (ADR 1592), Escape abandons what was typed in one (ADR
/// 2756), and an update moves no caret (ADR 9751).
#[test]
fn a_control_shows_what_its_field_holds_and_commits_when_it_is_left() {
    let failed = checked_over("controls", &choices_form());
    assert!(failed.is_empty(), "{failed:#?}");
}

/// What `form_checks` finds in a window over a document of these bytes.
fn checked_over(name: &str, document: &[u8]) -> Vec<String> {
    let path = std::env::temp_dir().join(format!("quorra-qt-{name}-{}.pdf", std::process::id()));
    std::fs::write(&path, document).expect("the document is written");
    let opening = path.clone();
    let failed = on_the_window_thread(move || {
        crate::bridge::ffi::form_checks(Box::new(opened_with_scripts(&opening)))
    });
    std::fs::remove_file(&path).expect("the document is removed");
    failed
}

/// The line above the page (ADR 11213) over a damaged file with a field to fill in: nothing before page
/// one, a row kept for it, F6, the other line behind one button, a page that keeps its place when the
/// line goes, and both in *Notices*.
#[test]
fn a_damaged_form_is_told_of_in_one_line_that_keeps_the_page_where_it_is() {
    let mut document = written(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 2000] >>",
        "<< /FT /Tx /T (name) >>",
    ]);
    let at = document
        .windows(9)
        .rposition(|window| window == b"startxref")
        .expect("the file has one");
    document.truncate(at);
    document.extend_from_slice(b"startxref\n999999\n%%EOF\n");
    let path = std::env::temp_dir().join(format!("quorra-qt-message-{}.pdf", std::process::id()));
    std::fs::write(&path, document).expect("the document is written");
    let opening = path.clone();
    let failed = on_the_window_thread(move || {
        crate::bridge::ffi::message_checks(Box::new(opened(&opening)))
    });
    std::fs::remove_file(&path).expect("the document is removed");
    assert!(failed.is_empty(), "{failed:#?}");
}

/// The strip beside the page (ADR 11427): beside the page in a wide window and in a narrow one, reached
/// with F6, and a plate that Enter opens.
#[test]
fn the_strip_stands_beside_the_page_and_f6_reaches_it() {
    let document = std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../viewer-core/tests/fixtures/signature_marks/one-signed-one-drawn.pdf"
    ));
    let failed =
        on_the_window_thread(move || crate::bridge::ffi::strip_checks(Box::new(opened(document))));
    assert!(failed.is_empty(), "{failed:#?}");
}

/// The first page of a form drawn while it is read is drawn for the window less the line's row, and its
/// first frame is finished from that drawing (ADR 11214). The read is held until the drawing begins, which
/// a slow page's is by its length, so no speed of a machine decides it.
#[test]
fn the_early_drawing_of_a_forms_first_page_is_used() {
    let document = written(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 800] /Contents 4 0 R >>",
        "<< /Length 16 >>\nstream\n40 40 90 90 re f\nendstream",
        "<< /FT /Tx /T (name) >>",
    ]);
    let path =
        std::env::temp_dir().join(format!("quorra-qt-early-form-{}.pdf", std::process::id()));
    std::fs::write(&path, document).expect("the fixture is written");
    let host = opened_beside(
        viewer_host::Ahead::page_sized().holding_the_read(),
        &path,
        viewer_core::RestrictionLevel::On,
        viewer_host::Scripts::Off,
    );
    std::fs::remove_file(&path).expect("the fixture is removed");
    assert!(host.message_row() > 0);
    assert_eq!(host.state.drawing.finished_ahead(), 1);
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
    let shown = on_the_window_thread(move || {
        let host = opened(&path);
        assert!(
            !host.chrome().menu_bar,
            "the document's flag reaches the window"
        );
        crate::bridge::ffi::menu_bar_shown(Box::new(host))
    });
    std::fs::remove_dir_all(&directory).expect("the temporary directory is removed");
    let shown: Vec<&str> = shown.iter().map(String::as_str).collect();
    let commands = viewer_host::menu::Heading::shown().count();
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

/// The C++ the window is written in.
const CPP: &str = concat!(
    include_str!("../../../cpp/parts.h"),
    include_str!("../../../cpp/window.cpp"),
    include_str!("../../../cpp/tools.cpp")
);

/// 2392-Q02 across the whole window: every label the C++ makes is `plainLabel`'s but the
/// one rich reply thread, and every tooltip it sets is `plainTip`'s (ADR 4044). The offscreen
/// check above reads the status line; this holds the sinks no test can open a dialogue on.
#[test]
fn every_label_and_tooltip_in_the_window_is_plain_text() {
    let window = CPP;
    let helper = window
        .find("QLabel* plainLabel(")
        .expect("parts.h defines plainLabel");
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
    let window = CPP;
    assert!(
        !window.contains("->setMaxLength(") && !window.contains(".setMaxLength("),
        "the window caps an entry with QLineEdit::setMaxLength, which counts UTF-16 units"
    );
}
