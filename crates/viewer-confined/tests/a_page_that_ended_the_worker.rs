//! A page read ahead that ends the confined worker costs one worker, and costs the person nothing
//! (review 3367's C05, ADR 10406).
//!
//! What a host does about a death is done here as `quorra-confined` does it: another worker, the same
//! document, the view the last frame was for. No clause decides any of it; the expectations are ADR
//! 0734's, that a dead worker is one page's breach and not the document's end.
//!
//! **The page does not end the worker by itself**: the test kills the worker, by its process id, while
//! that page is being read, so that nothing here depends on which bound a page runs into or on how
//! much memory a machine has. One test runs at a time, because the worker is found as this process's
//! one child of that name.

#![cfg(target_os = "linux")]
#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly"
)]

use std::fmt::Write as _;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use pdf_model::progress::Progress;
use viewer_confined::{Ahead, Confined, ConfinedError, Reopen, Reply, Resume, Resuming};
use viewer_core::{Command, DocumentId, PageTarget, Query, Viewing, Zoom};

const DOCUMENT: DocumentId = DocumentId(1);

/// One test at a time: see the module's comment.
static ALONE: Mutex<()> = Mutex::new(());

/// Three pages the window's size, of which the second takes long enough to read that a worker is
/// killed inside it.
fn a_long_second_page() -> Vec<u8> {
    let content = |fills: usize| "1 1 2 2 re f ".repeat(fills);
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Count 3 /Kids [3 0 R 5 0 R 7 0 R] >>".to_owned(),
    ];
    for (page, fills) in [10, 1_500_000, 10].into_iter().enumerate() {
        let content = content(fills);
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 800] /Contents {} 0 R >>",
            page.saturating_mul(2).saturating_add(4)
        ));
        objects.push(format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ));
    }
    let mut out = String::from("%PDF-2.0\n");
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
    }
    let (xref, size) = (out.len(), objects.len().saturating_add(1));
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

/// The process id of this process's worker.
fn the_worker() -> u32 {
    let me = std::process::id();
    std::fs::read_dir("/proc")
        .expect("/proc lists the processes")
        .filter_map(|entry| entry.ok()?.file_name().to_str()?.parse::<u32>().ok())
        .find(|pid| {
            // `pid (name) state parent …`.
            std::fs::read_to_string(format!("/proc/{pid}/stat")).is_ok_and(|stat| {
                let mut after = stat.rsplit(')').next().unwrap_or_default().split(' ');
                stat.contains("(pdf-view-worker)")
                    && !matches!(after.nth(1), Some("Z"))
                    && after.next() == Some(&me.to_string())
            })
        })
        .expect("a worker is running")
}

/// Ends it as a ceiling or a panic would: with no answer.
fn kill(pid: u32) {
    let killed = std::process::Command::new("kill")
        .args(["-9", &pid.to_string()])
        .status()
        .expect("kill runs");
    assert!(killed.success());
}

/// A worker started for the document as a host starts one, remembered where `resuming` says so.
fn started(remembered: Option<&Resuming>) -> Confined {
    let mut confined = Confined::start().expect("a confined viewer starts");
    if let Some(resuming) = remembered {
        confined.remember_in(resuming.memory());
    }
    for command in [
        Command::Resize {
            width: 600,
            height: 800,
            scale: 1.0,
        },
        Command::Open {
            id: DOCUMENT,
            bytes: a_long_second_page().into(),
            password: None,
            fragment: None,
        },
    ] {
        confined.handle(&command).expect("the command crosses");
    }
    confined
}

fn view(confined: &mut Confined) -> Viewing {
    match confined.query(Query::View).expect("the question crosses") {
        Reply::View(view) => view,
        other => panic!("a view, not {other:?}"),
    }
}

/// `command` performed, and the frame it leaves seen by the person.
fn does(confined: &mut Confined, resuming: &mut Resuming, command: &Command) {
    confined.handle(command).expect("the command crosses");
    confined.query(Query::Frame).expect("a frame crosses");
    let view = view(confined);
    resuming.showing(view);
}

/// Another worker with the view put back, as `quorra-confined` restarts one.
fn restarted(resuming: &mut Resuming, death: &ConfinedError, remembered: bool) -> Confined {
    let Resume::Reopen(Reopen { view, .. }) = resuming.after(death) else {
        panic!("a death is worth another worker: {death}");
    };
    let mut confined = started(remembered.then_some(&*resuming));
    confined
        .handle(&Command::View(view))
        .expect("the view crosses");
    for command in resuming.again() {
        confined.handle(&command).expect("the command crosses");
    }
    confined
}

/// The worker dies while page two is read ahead of somebody who looks at page one, and the scroll and
/// the zoom they make next find it dead. They get both, and page two is not read ahead again; it is
/// read when they go to it, and the page after it is read ahead then.
///
/// The control is a host that does not remember: its next worker reads page two ahead again.
#[test]
fn a_page_read_ahead_ends_one_worker_and_loses_no_scroll() {
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    for remembered in [true, false] {
        let mut resuming = Resuming::new();
        let mut confined = started(remembered.then_some(&resuming));
        let zoom = Zoom::Scale(2.0);
        does(
            &mut confined,
            &mut resuming,
            &Command::Zoom { zoom, at: None },
        );
        let before = view(&mut confined);
        assert_eq!(
            confined.read_ahead().expect("a read ahead crosses"),
            Ahead::Started
        );
        kill(the_worker());
        let death = confined
            .handle(&Command::Scroll { dx: 0.0, dy: 40.0 })
            .expect_err("the worker is dead");
        drop(confined);

        let mut confined = restarted(&mut resuming, &death, remembered);
        let after = view(&mut confined);
        assert_eq!((after.page, after.zoom), (0, before.zoom));
        let kept = after.scroll.1 - before.scroll.1;
        let ahead = confined.read_ahead().expect("a read ahead crosses");
        if !remembered {
            assert_eq!((kept, ahead), (0.0, Ahead::Started), "the control");
            continue;
        }
        assert_eq!(kept, 40.0, "the scroll was lost");
        assert_eq!(ahead, Ahead::Nothing, "page two is read ahead again");

        does(
            &mut confined,
            &mut resuming,
            &Command::GoTo(PageTarget::Next),
        );
        assert_eq!(view(&mut confined).page, 1, "page two is gone to");
        assert_eq!(
            confined.read_ahead().expect("a read ahead crosses"),
            Ahead::Started,
            "page three"
        );
    }
}

/// The worker dies while it reads page two for somebody who turned to it. The turn is not made again,
/// since it may be what ended the worker; and page two is not read ahead of them either, back on page
/// one, though it never had been.
#[test]
fn a_page_gone_to_that_ended_the_worker_is_not_read_ahead_after_it() {
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let mut resuming = Resuming::new();
    let mut confined = started(Some(&resuming));
    does(
        &mut confined,
        &mut resuming,
        &Command::Scroll { dx: 0.0, dy: 0.0 },
    );
    let progress = Progress::new();
    confined.report_progress_to(progress.clone());
    let worker = the_worker();
    let killer = std::thread::spawn(move || {
        let began = Instant::now();
        while progress.read().operators == 0 && began.elapsed() < Duration::from_secs(120) {
            std::thread::sleep(Duration::from_millis(1));
        }
        kill(worker);
    });
    let death = confined
        .handle(&Command::GoTo(PageTarget::Next))
        .expect_err("the worker is dead");
    killer.join().expect("the worker was killed");
    drop(confined);

    let mut confined = restarted(&mut resuming, &death, true);
    assert_eq!(view(&mut confined).page, 0, "the turn was made again");
    assert_eq!(
        confined.read_ahead().expect("a read ahead crosses"),
        Ahead::Nothing,
        "page two is read ahead"
    );
}
