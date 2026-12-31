//! ADR 4337 point 5 on Qt's dialogue route: the job's losses are counted once the dialogue is
//! accepted and before a page is drawn, and the reader's `--print-losses=` decides (ADR 4797).

use super::{Host, opened, untitled, written};

/// ISO 32000-2 §12.5.5: a `Stamp` with no `/AP`, which no construction here draws (ADR 4337 point
/// 4), as object 4 with Table 167's Print flag (`/F 4`) set.
fn a_stamp_with_no_appearance() -> Vec<u8> {
    written(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /Stamp /F 4 /Rect [20 20 120 60] /Name /Draft >>",
    ])
}

/// `level` chosen in the settings as a person chooses it (ADR 4829).
fn chosen_in_the_settings(host: &mut Host, level: viewer_host::printing::PrintLosses) {
    use viewer_host::native_window::NativeWindow as _;
    use viewer_host::settings_dialogue::{Given, Holds, Which};
    let name = viewer_host::kept_settings::Name::Act(viewer_host::Act::PrintingWithLosses);
    let row = host
        .settings_pages(Which::Settings)
        .into_iter()
        .flat_map(|page| page.rows)
        .find(|row| row.name == name)
        .expect("the act has a row");
    let Holds::Choice { words, .. } = row.holds else {
        panic!("its levels are words to choose from");
    };
    let at = words
        .iter()
        .position(|word| word.eq_ignore_ascii_case(level.as_str()))
        .expect("every level of the act is a word");
    assert_eq!(
        host.setting_given(Which::Settings, name, Given::Word(at)),
        Ok(())
    );
    assert_eq!(host.state.restrictions.print_losses(), level);
}

/// A window over `bytes` with a print granted and standing, at `level`.
fn printing(label: &str, bytes: &[u8], level: viewer_host::printing::PrintLosses) -> Host {
    let directory = std::env::temp_dir().join(format!(
        "quorra-qt-print-losses-{label}-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&directory).expect("a temporary directory");
    let path = directory.join("printed.pdf");
    std::fs::write(&path, bytes).expect("the document is written");
    let mut host = opened(&path);
    std::fs::remove_dir_all(&directory).expect("the temporary directory is removed");
    chosen_in_the_settings(&mut host, level);
    host.key(0x50, true, false, false);
    assert!(
        host.take_update().print_dialogue,
        "the grant asks for a dialogue"
    );
    host
}

#[test]
fn a_mark_the_page_cannot_draw_is_asked_about_and_a_no_prints_nothing() {
    let bytes = a_stamp_with_no_appearance();
    let mut host = printing("ask", &bytes, viewer_host::printing::PrintLosses::Ask);
    let hold = host.print_hold(vec![0]);
    assert_eq!(hold.verdict, 1, "ask puts a question");
    assert_eq!(hold.title, viewer_host::printing::PRINT_LOSSES_TITLE);
    assert!(
        hold.reasons.contains("page 1") && hold.reasons.contains("object 4"),
        "{}",
        hold.reasons
    );
    host.print_answered(false);
    host.print_finish();
    assert!(
        host.status().starts_with("nothing was printed"),
        "{}",
        host.status()
    );
    assert!(host.status().contains("object 4"), "{}", host.status());

    let mut host = printing("ask-yes", &bytes, viewer_host::printing::PrintLosses::Ask);
    assert_eq!(host.print_hold(vec![0]).verdict, 1);
    host.print_answered(true);
    host.print_page_start(0);
    let mut size = host.print_page_wait(10_000);
    while size.is_empty() {
        size = host.print_page_wait(10_000);
    }
    host.print_finish();
    assert!(
        host.status().starts_with("the print job was sent"),
        "a yes prints the job as it is: {}",
        host.status()
    );
}

#[test]
fn a_mark_the_page_cannot_draw_refuses_the_job_at_refuse_and_is_said_at_warn() {
    let bytes = a_stamp_with_no_appearance();
    let mut host = printing("refuse", &bytes, viewer_host::printing::PrintLosses::Refuse);
    let hold = host.print_hold(vec![0]);
    assert_eq!(hold.verdict, 2, "refuse spools nothing");
    host.print_finish();
    assert!(
        host.status().starts_with("nothing was printed"),
        "{}",
        host.status()
    );
    assert!(
        host.status().contains("set to refuse such a job"),
        "{}",
        host.status()
    );

    let mut host = printing("warn", &bytes, viewer_host::printing::PrintLosses::Warn);
    let hold = host.print_hold(vec![0]);
    assert_eq!(hold.verdict, 0, "warn prints");
    assert_eq!(hold.reasons, "");
    assert!(host.status().contains("object 4"), "{}", host.status());
    host.print_finish();
}

#[test]
fn a_page_with_nothing_to_lose_prints_without_a_question() {
    let mut host = printing("none", &untitled(), viewer_host::printing::PrintLosses::Ask);
    let hold = host.print_hold(vec![0]);
    assert_eq!(hold.verdict, 0, "nothing is lost, so nothing is asked");
    assert_eq!(hold.reasons, "");
    host.print_finish();
}

/// Every question a job's pages are counted by.
fn of_a_printed_page(asked: viewer_seat::unheard::Asked<'_>) -> bool {
    matches!(
        asked,
        viewer_seat::unheard::Asked::Query(
            viewer_core::Query::PrintSize(_) | viewer_core::Query::PrintPage(_)
        )
    )
}

/// While the viewer has not answered for a page the job stands behind a progress dialogue, with the
/// window's loop turning: the answer brings the question the losses put, and the dialogue's Cancel ends
/// the job with nothing printed (ADRs 10459, 11567).
#[test]
fn a_print_waits_behind_a_dialogue_until_its_pages_are_answered_for() {
    for (label, cancel, unanswered) in [("waits", false, 60), ("cancel", true, usize::MAX)] {
        let (failed, left) = super::window_checks::on_the_window_thread(move || {
            let host = printing(
                label,
                &a_stamp_with_no_appearance(),
                viewer_host::printing::PrintLosses::Ask,
            );
            let silence = viewer_seat::unheard::for_the_next(unanswered, of_a_printed_page);
            let failed = crate::bridge::ffi::uncounted_print_checks(Box::new(host), cancel);
            (failed, silence.left())
        });
        assert!(failed.is_empty(), "{label}: {failed:#?}");
        assert_eq!(left > 0, cancel, "{label}: {left} questions unanswered");
    }
}
