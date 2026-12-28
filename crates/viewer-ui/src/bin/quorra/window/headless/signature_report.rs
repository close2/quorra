//! ISO 32000-2 §12.8.3.4.5's verification in this window: made on a thread of its own, and named in
//! the title, which is the window's name to an assistive technology, until it lands (ADR 10232).

use pdf_signature::signature::signed_octets_read_here;
use viewer_host::ReaderWords;
use viewer_host::status::CHECKING_SIGNATURES;

use super::window_on;

/// The title names the wait from the frame that asks until the report is in, and the thread that
/// answers the reader digests none of the file.
#[test]
fn the_title_names_the_wait_and_the_window_digests_nothing() {
    let path = std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../viewer-core/tests/fixtures/current_crl_report/current.pdf"
    ));
    let mut app = window_on(path, ReaderWords::default());
    let before = signed_octets_read_here();
    assert!(!app.said_about_the_drawing().contains(CHECKING_SIGNATURES));
    for command in viewer_host::report::owed() {
        app.dispatch(command);
    }
    let title = app.said_about_the_drawing();
    assert!(title.contains(CHECKING_SIGNATURES), "{title}");
    let began = std::time::Instant::now();
    while app.viewer.report_waits() {
        assert!(
            began.elapsed() < std::time::Duration::from_mins(2),
            "the report never landed"
        );
        app.take_the_preparation();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let title = app.said_about_the_drawing();
    assert!(!title.contains(CHECKING_SIGNATURES), "{title}");
    assert_eq!(signed_octets_read_here(), before, "digested on this thread");
}

/// A document that names no signature is not said to have one checked while its earlier revision is
/// asked for one, though its report waits as well (ADR 10466).
#[test]
fn the_title_says_nothing_of_signatures_nobody_named() -> Result<(), Box<dyn std::error::Error>> {
    use std::fmt::Write as _;
    let mut file = String::from("%PDF-1.7\n");
    let mut placed = Vec::new();
    for (number, body) in [
        (1, "<< /Type /Catalog /Pages 2 0 R >>"),
        (2, "<< /Type /Pages /Count 1 /Kids [3 0 R] >>"),
        (3, "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 9 9] >>"),
    ] {
        placed.push(file.len());
        write!(file, "{number} 0 obj\n{body}\nendobj\n")?;
    }
    let first = file.len();
    file.push_str("xref\n0 4\n0000000000 65535 f \n");
    for at in &placed {
        writeln!(file, "{at:010} 00000 n ")?;
    }
    write!(
        file,
        "trailer\n<< /Size 4 /Root 1 0 R >>\nstartxref\n{first}\n%%EOF\n"
    )?;
    let page = file.len();
    file.push_str("3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 8 8] >>\nendobj\n");
    let second = file.len();
    write!(
        file,
        "xref\n3 1\n{page:010} 00000 n \ntrailer\n<< /Size 4 /Root 1 0 R /Prev {first} >>\n\
         startxref\n{second}\n%%EOF\n"
    )?;
    let path = std::env::temp_dir().join(format!("saved-twice-{}.pdf", std::process::id()));
    std::fs::write(&path, file)?;
    let mut app = window_on(&path, ReaderWords::default());
    for command in viewer_host::report::owed() {
        app.dispatch(command);
    }
    let title = app.said_about_the_drawing();
    std::fs::remove_file(&path)?;
    assert!(app.viewer.report_waits(), "{title}");
    assert!(!title.contains(CHECKING_SIGNATURES), "{title}");
    Ok(())
}
