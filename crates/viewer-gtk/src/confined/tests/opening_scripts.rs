//! What a document's first frame on the screen starts: its opening scripts and what it says of
//! itself, once a document, and once more in a worker that replaces a dead one for the scripts alone
//! (review 3263's C12, ADRs 9939, 9942).

use crate::scratch_dir::ScratchFile;
use std::cell::RefCell;
use std::fmt::Write as _;
use std::rc::Rc;

use gtk4::prelude::*;
use viewer_host::Scripts;

use super::archiving::{button, put_up};
use super::filling::settled;
use super::losing::{edit, kill_the_worker, name_holds};
use super::{a_window_confined, nothing_restricted, shown, turn_until, written};
use crate::confined::{ConfinedWindow, Confining};
use crate::worker_programs;

/// One page whose field `name` holds `Ada`, to which the document's own script (Table 32's
/// `/JavaScript` name tree) adds an `x` as it opens.
fn a_form_that_opens_with_a_script() -> Vec<u8> {
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (number, object) in (1..).zip([
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] /DR << /Font << /F1 5 0 R \
         >> >> /DA (/F1 12 Tf 0 g) >> /Names << /JavaScript << /Names [(open) 6 0 R] >> >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /V (Ada) /F 4 /P 3 0 R \
         /DA (/F1 12 Tf 0 g) /Rect [10 10 210 40] >>",
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
        "<< /S /JavaScript /JS (var f = this.getField\\(\"name\"\\); f.value = f.value + \"x\";) >>",
    ]) {
        offsets.push(out.len());
        let _ = writeln!(out, "{number} 0 obj\n{object}\nendobj");
    }
    let xref = out.len();
    out.push_str("xref\n0 7\n0000000000 65535 f \n");
    for offset in offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size 7 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
    );
    out.into_bytes()
}

/// A window on that form at the reader's level `scripts`, its page shown.
fn a_window_at(stem: &str, scripts: Scripts) -> (Rc<RefCell<ConfinedWindow>>, ScratchFile) {
    worker_programs::require(&worker_programs::SCRIPT);
    let path = written(stem, &a_form_that_opens_with_a_script());
    let confining = Confining {
        reader: viewer_host::ReaderWords {
            scripts,
            ..viewer_host::ReaderWords::default()
        },
        ..nothing_restricted()
    };
    let window = a_window_confined(&path, None, confining);
    turn_until(&window, "showed page one", |window| shown(window, 0));
    settled(&window);
    (window, path)
}

/// Turns the loop until the field `name` holds `value`.
fn until_it_holds(window: &Rc<RefCell<ConfinedWindow>>, value: &str) {
    turn_until(window, &format!("held {value}"), |window| {
        name_holds(window).as_deref() == Some(value)
    });
}

/// **The opening scripts run where the reader's level runs them, behind page one, and once in each
/// worker**: with `on` the field shows what the script made of it, after a restart as before.
#[gtk4::test]
fn the_opening_scripts_run_once_and_once_after_a_restart() {
    let (window, path) = a_window_at("opening-on", Scripts::On);
    until_it_holds(&window, "Adax");
    assert!(!window.borrow().edits.unsaved(), "no work of a person's");
    kill_the_worker(&window);
    until_it_holds(&window, "Adax");
    settled(&window);
    assert_eq!(name_holds(&window.borrow()).as_deref(), Some("Adax"));
    let _ = std::fs::remove_file(&path);
}

/// **Off, which is the default, runs none of them.**
#[gtk4::test]
fn no_opening_script_runs_with_scripts_off() {
    let (window, path) = a_window_at("opening-off", Scripts::default());
    assert!(!window.borrow().report_due.is_owed(), "the frame asked");
    assert_eq!(name_holds(&window.borrow()).as_deref(), Some("Ada"));
    let _ = std::fs::remove_file(&path);
}

/// **They run ahead of the edits made again and not over them** (ADR 9825 rule 4), and the yes the
/// person gave to them is not asked for a second time.
#[gtk4::test]
fn the_opening_scripts_do_not_write_over_an_edit_made_again() {
    let (window, path) = a_window_at("opening-ask", Scripts::Ask);
    let question = put_up(viewer_host::Subject::Scripts.title());
    assert_eq!(name_holds(&window.borrow()).as_deref(), Some("Ada"));
    button(&question, viewer_host::restriction::GO_AHEAD).emit_clicked();
    until_it_holds(&window, "Adax");
    edit(&window, "Grace");
    kill_the_worker(&window);
    assert_eq!(name_holds(&window.borrow()).as_deref(), Some("Grace"));
    let _ = std::fs::remove_file(&path);
}

/// **What the signatures come to is said once**: at the first frame, and not again by the worker
/// that replaces a dead one (ISO 32000-2 §12.8.3.4.5, ADR 9942).
#[gtk4::test]
fn the_signatures_report_is_said_once() {
    let path = written(
        "opening-signed",
        include_bytes!("../../../../viewer-core/tests/fixtures/current_crl_report/current.pdf"),
    );
    let window = a_window_confined(&path, None, nothing_restricted());
    let verified = |window: &ConfinedWindow| {
        window
            .reported
            .iter()
            .filter(|note| note.contains("that signature verifies under"))
            .count()
    };
    turn_until(&window, "reported on the signature", |window| {
        verified(window) > 0
    });
    settled(&window);
    assert_eq!(verified(&window.borrow()), 1);
    // Until then nothing was known of them, which was said first and is no longer in the title
    // (ADR 10232).
    assert_eq!(
        window.borrow().reported.first().map(String::as_str),
        Some(viewer_core::SIGNATURES_BEING_CHECKED)
    );
    assert!(!window.borrow().checking);
    let killed = |window: &Rc<RefCell<ConfinedWindow>>| {
        super::losing::kill_the_worker_with(window, viewer_core::Command::Copy);
    };
    killed(&window);
    // A report is asked for by a page that has been drawn, so "not again" is judged after the new
    // worker's page is, and not while it is still on the drawing thread.
    turn_until(&window, "drew the new worker's page", |window| {
        !window.slots.is_empty()
            && window
                .slots
                .iter()
                .all(|slot| matches!(slot.content, super::super::Content::Pixels(..)))
    });
    settled(&window);
    assert_eq!(verified(&window.borrow()), 1, "and not again");
    let _ = std::fs::remove_file(&path);
}
