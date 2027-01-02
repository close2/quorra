//! ADR 4337 point 5 on the C ABI's window route: a granted print is held on its losses before its
//! `PRINT` record is owed, by the decision every print route takes, at the reader's level (ADRs
//! 4797, 4829).

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use viewer_core::{Command, Printing, Query, Sheet};
use viewer_host::native_window::NativeWindow as _;
use viewer_host::policy::{Level, Policy};
use viewer_host::printing::{PRINT_LOSSES_TITLE, PrintLosses};

use super::{OwedKind, Window};

/// A file of `objects`, numbered from 1, with a cross-reference table and the first as root.
pub(super) fn written(path: &Path, objects: &[&str]) {
    let mut pdf = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        writeln!(pdf, "{} 0 obj\n{object}\nendobj", index.saturating_add(1)).expect("write");
    }
    let start = pdf.len();
    let size = objects.len().saturating_add(1);
    write!(pdf, "xref\n0 {size}\n0000000000 65535 f \n").expect("write");
    for offset in offsets {
        writeln!(pdf, "{offset:010} 00000 n ").expect("write");
    }
    write!(
        pdf,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n"
    )
    .expect("write");
    std::fs::write(path, pdf).expect("fixture");
}

/// ISO 32000-2 §12.5.5: a `Stamp` with no `/AP`, which no construction here draws (ADR 4337 point
/// 4), as object 4 with Table 167's Print flag (`/F 4`) set.
pub(super) const STAMPED: &[&str] = &[
    "<< /Type /Catalog /Pages 2 0 R >>",
    "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [4 0 R] >>",
    "<< /Type /Annot /Subtype /Stamp /F 4 /Rect [20 20 120 60] /Name /Draft >>",
];

/// The control: the same page with nothing on it to lose.
const PLAIN: &[&str] = &[
    "<< /Type /Catalog /Pages 2 0 R >>",
    "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>",
];

/// A window on `objects`, opened with the print-loss act at `level` where one is given and at the
/// default otherwise, the document taken in and the records it owed so far taken away.
pub(super) fn opened(label: &str, objects: &[&str], level: Option<Level>) -> (Window, PathBuf) {
    let path = std::env::temp_dir().join(format!(
        "quorra-window-print-losses-{}-{label}.pdf",
        std::process::id()
    ));
    written(&path, objects);
    let mut words = viewer_host::policy::Words::default();
    if let Some(level) = level {
        words
            .set(Policy::PrintLosses, level)
            .expect("a four-level act");
    }
    let mut window = Window::open(&path, None, words).expect("open");
    window.resize(400, 400, 1.0).expect("resize");
    let until = Instant::now()
        .checked_add(Duration::from_secs(60))
        .expect("bounded deadline");
    while window.state.anticipated.is_some() && Instant::now() < until {
        window.tick();
    }
    assert!(
        window.state.anticipated.is_none(),
        "the window took the document"
    );
    drop(window.take_owed());
    (window, path)
}

/// The print operation granted, as a caller's print key has the core grant it.
pub(super) fn print(window: &mut Window) {
    window.dispatch(Command::Print(Printing::Start(Sheet {
        media: None,
        scale: 1.0,
        page_scale: 1.0,
    })));
}

/// Every record the window owes since it was last asked, as kind and text.
fn owed(window: &mut Window) -> Vec<(OwedKind, String)> {
    let owed = window.take_owed();
    (0..owed.len())
        .filter_map(|index| {
            let kind = owed.kind(index)?;
            Some((kind, owed.text(index).unwrap_or_default().to_owned()))
        })
        .collect()
}

/// Whether `records` say that nothing was printed, naming the stamp: the window's last word on a
/// held print, which the page's own report of its loss may follow on the status line.
fn not_printed(records: &[(OwedKind, String)]) -> bool {
    records.iter().any(|(kind, text)| {
        *kind == OwedKind::Said
            && text.starts_with("nothing was printed")
            && text.contains("object 4")
    })
}

/// Whether `records` hold a `PRINT`, which is what lets the caller print.
fn printed(records: &[(OwedKind, String)]) -> bool {
    records.iter().any(|(kind, _)| *kind == OwedKind::Print)
}

#[test]
fn a_mark_the_page_cannot_draw_is_asked_about_before_the_print_record_and_a_no_prints_nothing() {
    let (mut window, path) = opened("ask-no", STAMPED, Some(Level::Ask));
    print(&mut window);
    let asked = owed(&mut window);
    assert!(
        !printed(&asked),
        "nothing to print before the answer: {asked:?}"
    );
    let question = asked
        .iter()
        .find(|(kind, _)| *kind == OwedKind::Question)
        .map(|(_, text)| text.as_str())
        .expect("ask puts a question");
    assert!(!question.contains(PRINT_LOSSES_TITLE), "{question}");
    assert!(
        question.contains("page 1") && question.contains("object 4"),
        "{question}"
    );
    let each = window.print_losses().expect("the list waits with it");
    assert!(
        each.contains("page 1") && each.contains("object 4"),
        "{each}"
    );
    window.answer_what_waits(false).expect("the question waits");
    assert_eq!(window.print_losses(), None, "and goes with it");
    let after = owed(&mut window);
    assert!(!printed(&after), "a no prints nothing: {after:?}");
    assert!(window.state.printing.is_none(), "and the print is over");
    assert!(not_printed(&after), "{after:?}");
    assert_eq!(
        window.answer_what_waits(true),
        Err(crate::Status::NoAnswer),
        "answered once"
    );
    drop(window);
    std::fs::remove_file(path).expect("remove fixture");

    let (mut window, path) = opened("ask-yes", STAMPED, None);
    assert_eq!(
        window.state.restrictions.print_losses(),
        PrintLosses::Ask,
        "ask is the default"
    );
    print(&mut window);
    assert!(!printed(&owed(&mut window)));
    window.answer_what_waits(true).expect("the question waits");
    assert!(printed(&owed(&mut window)), "a yes prints the job as it is");
    assert!(window.state.printing.is_some(), "and the print stands");
    drop(window);
    std::fs::remove_file(path).expect("remove fixture");
}

#[test]
fn a_mark_the_page_cannot_draw_refuses_the_print_at_refuse_and_is_said_at_warn() {
    let (mut window, path) = opened("refuse", STAMPED, Some(Level::Refuse));
    print(&mut window);
    let refused = owed(&mut window);
    assert!(!printed(&refused), "refuse owes no print: {refused:?}");
    assert!(
        !refused.iter().any(|(kind, _)| *kind == OwedKind::Question),
        "and asks nothing"
    );
    assert!(window.state.printing.is_none());
    assert!(not_printed(&refused), "{refused:?}");
    drop(window);
    std::fs::remove_file(path).expect("remove fixture");

    let (mut window, path) = opened("warn", STAMPED, Some(Level::Warn));
    print(&mut window);
    let warned = owed(&mut window);
    assert!(printed(&warned), "warn prints: {warned:?}");
    assert!(
        warned
            .iter()
            .any(|(kind, text)| *kind == OwedKind::Said && text.contains("object 4")),
        "and says what it leaves out: {warned:?}"
    );
    drop(window);
    std::fs::remove_file(path).expect("remove fixture");

    let (mut window, path) = opened("print", STAMPED, Some(Level::Proceed));
    print(&mut window);
    assert!(printed(&owed(&mut window)), "print prints");
    drop(window);
    std::fs::remove_file(path).expect("remove fixture");
}

#[test]
fn a_page_with_nothing_to_lose_prints_without_a_question() {
    let (mut window, path) = opened("plain", PLAIN, Some(Level::Refuse));
    print(&mut window);
    let records = owed(&mut window);
    assert!(printed(&records), "{records:?}");
    assert!(!records.iter().any(|(kind, _)| *kind == OwedKind::Question));
    drop(window);
    std::fs::remove_file(path).expect("remove fixture");
}

/// The level is a row of the window's shared restrictions menu, and the one a person picks there
/// is the one the print is held at (ADR 4829).
#[test]
fn the_level_picked_in_the_restrictions_menu_is_the_one_the_print_is_held_at() {
    let (mut window, path) = opened("menu", STAMPED, None);
    let rows = window.restriction_rows();
    let wanted = viewer_host::ActLevel::PrintLosses(PrintLosses::Refuse);
    let index = rows
        .iter()
        .position(|row| matches!(row, viewer_host::Row::ActLevel(entry) if entry.level == wanted))
        .expect("every level of the act is a row");
    assert!(
        rows[..index].iter().any(|row| matches!(
            row,
            viewer_host::Row::Act { label, .. }
                if *label == viewer_host::Act::PrintingWithLosses.label()
        )),
        "under the act's own heading"
    );
    window.choose_restriction(index).expect("a level");
    assert!(
        matches!(window.restriction_rows()[index], viewer_host::Row::ActLevel(entry) if entry.chosen)
    );
    print(&mut window);
    let refused = owed(&mut window);
    assert!(!printed(&refused), "the level chosen refuses");
    assert!(not_printed(&refused), "{refused:?}");
    drop(window);
    std::fs::remove_file(path).expect("remove fixture");
}

/// A print asked for again while its question stands takes the first question with it: the answer
/// a person then gives to the withdrawn one prints nothing.
#[test]
fn a_question_a_second_print_withdraws_has_no_answer() {
    let (mut window, path) = opened("again", STAMPED, Some(Level::Ask));
    let held = viewer_host::Modifiers::CTRL;
    window.press(viewer_host::Key::P, held);
    let first = owed(&mut window);
    assert!(first.iter().any(|(kind, _)| *kind == OwedKind::Question));
    window.press(viewer_host::Key::P, held);
    assert_eq!(
        window.answer_what_waits(true),
        Err(crate::Status::NoAnswer),
        "the question that stood is withdrawn"
    );
    assert!(!printed(&owed(&mut window)));
    drop(window);
    std::fs::remove_file(path).expect("remove fixture");
}

/// A document changed after it was signed goes to paper only on a person's word, asked once in the line
/// over the page; the answer makes the print that waited, and the next print is not asked about (ADR 11491).
#[test]
fn a_print_of_what_is_not_what_was_signed_waits_for_a_word_and_is_asked_about_once() {
    use viewer_host::message_line::{ActDoes, Reply, Subject};

    let path = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../pdf-signature/tests/fixtures/signed/05-valid-then-page-text-replaced.pdf"
    ));
    let mut window = Window::open(path, None, viewer_host::policy::Words::default()).expect("open");
    window.message_measured(48);
    window.resize(400, 400, 1.0).expect("resize");
    window.dispatch(Command::Report);
    let front = window.state.documents.focused();
    let began = Instant::now();
    while window
        .state
        .viewer
        .facts(front)
        .is_none_or(|facts| facts.signatures.is_none())
        || window.state.anticipated.is_some()
        || window.interval().is_some()
    {
        assert!(began.elapsed().as_secs() < 120, "nothing was checked");
        window.tick();
        std::thread::sleep(Duration::from_millis(5));
    }
    window.presented();
    drop(window.take_owed());

    print(&mut window);
    assert!(!printed(&owed(&mut window)), "it waits");
    let (number, act) = window
        .messages()
        .iter()
        .find(|message| message.saying.subject == Subject::OnPaper)
        .and_then(|message| {
            let as_it_is = |act: &Option<viewer_host::message_line::Act>| {
                act.is_some_and(|act| act.does == ActDoes::Reply(Reply::PrintAsItIs))
            };
            let at = message.saying.acts.iter().position(as_it_is)?;
            Some((message.number, at))
        })
        .expect("the question and its answer");
    let _ = window.message_act(number, act);
    assert!(printed(&owed(&mut window)), "the print that waited");

    window.dispatch(Command::Print(Printing::Finish));
    drop(window.take_owed());
    print(&mut window);
    assert!(printed(&owed(&mut window)), "asked once");
}

/// Every question a job's pages are counted by.
fn of_a_printed_page(asked: viewer_seat::unheard::Asked<'_>) -> bool {
    matches!(
        asked,
        viewer_seat::unheard::Asked::Query(Query::PrintSize(_) | Query::PrintPage(_))
    )
}

/// While the viewer has not answered for a page the caller is owed no `PRINT` and the wait is said once;
/// the window asks to be ticked for it, and the tick after the answer puts the question. A print ended
/// meanwhile owes nothing later (ADRs 10459, 11567).
#[test]
fn a_print_waits_for_a_tick_until_its_pages_are_answered_for() {
    let waits = |records: &[(OwedKind, String)]| {
        records
            .iter()
            .filter(|(_, text)| text == viewer_host::printing::NOT_COUNTED_YET)
            .count()
    };
    let asked = |records: &[(OwedKind, String)]| {
        records.iter().any(|(kind, _)| *kind == OwedKind::Question)
    };
    let (mut window, path) = opened("waits", STAMPED, Some(Level::Ask));
    let silence = viewer_seat::unheard::for_the_next(3, of_a_printed_page);
    print(&mut window);
    let records = owed(&mut window);
    assert_eq!(waits(&records), 1, "{records:?}");
    assert!(!printed(&records) && !asked(&records), "{records:?}");
    assert!(
        window
            .interval()
            .is_some_and(|interval| u128::from(interval) <= viewer_host::printing::POLL.as_millis()),
        "the caller is told to come back"
    );
    window.tick();
    window.tick();
    let records = owed(&mut window);
    assert_eq!(waits(&records), 0, "said once: {records:?}");
    assert!(!printed(&records) && !asked(&records), "{records:?}");
    assert_eq!(silence.left(), 0);
    window.tick();
    let records = owed(&mut window);
    assert!(asked(&records) && !printed(&records), "{records:?}");
    drop(silence);
    let _ = std::fs::remove_file(path);

    let (mut window, path) = opened("ended", STAMPED, Some(Level::Ask));
    let silence = viewer_seat::unheard::for_the_next(usize::MAX, of_a_printed_page);
    print(&mut window);
    window.print_finish().expect("the print ends");
    drop(silence);
    window.tick();
    let records = owed(&mut window);
    assert!(!printed(&records) && !asked(&records), "{records:?}");
    let _ = std::fs::remove_file(path);
}
