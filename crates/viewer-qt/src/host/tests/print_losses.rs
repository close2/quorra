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

/// `level` picked out of the restrictions menu as a person picks it: the print-loss act is a row
/// under the machine's acts with its four levels, and the tick moves to the one chosen (ADR 4829).
fn chosen_from_the_menu(host: &mut Host, level: viewer_host::printing::PrintLosses) {
    let rows = host.state.restrictions.rows();
    assert!(
        rows.iter().any(|row| matches!(
            row,
            viewer_host::Row::Act { label, .. }
                if *label == viewer_host::Act::PrintingWithLosses.label()
        )),
        "the act heads its levels in the menu"
    );
    let wanted = viewer_host::ActLevel::PrintLosses(level);
    let index = rows
        .iter()
        .position(|row| matches!(row, viewer_host::Row::ActLevel(entry) if entry.level == wanted))
        .expect("every level of the act is a row");
    host.chose_restriction(index);
    let menu = host.restriction_menu();
    assert!(menu[index].chosen, "the tick is on the level chosen");
    assert_eq!(menu[index].label, level.as_str());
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
    chosen_from_the_menu(&mut host, level);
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
