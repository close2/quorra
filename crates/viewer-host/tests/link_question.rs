//! What the link question shows of a document's URI: what would be opened, with nothing a label's
//! bidirectional algorithm or a line break could disguise (review 2393's H06, ADR 8271).

use viewer_host::{asked_to_open, asked_to_open_remote, shown_in_a_question};

/// **ISO 32000-2 Table 210** types `/URI` as an ASCII string, and RFC 3986 section 2 admits no control
/// and no bidirectional formatting character, so a URI that holds U+202E (RIGHT-TO-LEFT OVERRIDE)
/// is not one the clause describes: the question writes it as its escape, and the reversed host
/// it would have shown cannot be read as the host handed over.
#[test]
fn a_right_to_left_override_in_a_link_is_shown_as_its_escape() {
    let uri = "https://evil.example/\u{202e}moc.knab.www//:sptth";
    let asked = asked_to_open(uri, viewer_host::URI_HANDLER);
    assert!(
        asked
            .reasons
            .contains("\u{2068}https://evil.example/\\u{202e}moc.knab.www//:sptth\u{2069}"),
        "{}",
        asked.reasons
    );
    assert!(!asked.reasons.contains('\u{202e}'), "{}", asked.reasons);
}

/// A line break (general category Cc) would show a second line the question did not write.
#[test]
fn a_line_break_in_a_link_is_shown_as_its_escape() {
    let asked = asked_to_open(
        "https://example.org/\nhttps://bank.example/",
        viewer_host::URI_HANDLER,
    );
    // The one break is the question's, after the line that names the host.
    assert_eq!(asked.reasons.matches('\n').count(), 1, "{}", asked.reasons);
    assert!(
        asked.reasons.contains("example.org/\\nhttps"),
        "{}",
        asked.reasons
    );
}

/// Finding 3404-C05: a link whose user information looks like a bank's address, and which goes on for many
/// lines, begins with the host it goes to, and still does where a window cuts it.
#[test]
fn a_link_says_first_which_host_it_goes_to() {
    let uri = format!(
        "https://www.bank.example:{}@evil.example/{}",
        "a".repeat(20_000),
        "a".repeat(20_000)
    );
    let first = "The host this goes to: \u{2068}evil.example\u{2069}\n";
    let asked = asked_to_open(&uri, viewer_host::URI_HANDLER);
    assert!(asked.reasons.starts_with(first));
    let put = viewer_host::question_queue::in_sight(&asked);
    assert!(put.reasons.starts_with(first));
    assert!(put.reasons.contains("are left out here"));
}

/// A URI a valid document can hold — ASCII, per Table 210 — is shown as written, whole and
/// uncut however long, between marks and inside the isolate that keeps it from reordering the sentence (UAX #9's
/// explicit directional isolates).
#[test]
fn a_valid_uri_is_shown_whole_and_as_written() {
    let long = format!("https://example.org/{}", "a".repeat(10_000));
    assert_eq!(
        shown_in_a_question(&long),
        format!("\"\u{2068}{long}\u{2069}\"")
    );
}

/// A remote go-to's file name and its resolved path are the document's choice too, and are shown
/// the same way.
#[test]
fn a_remote_file_name_is_shown_as_its_escape() {
    let asked = asked_to_open_remote(
        viewer_core::Purpose::RemoteDocument,
        "report\u{202e}fdp.exe",
        std::path::Path::new("/tmp/report.pdf"),
        true,
    );
    assert!(!asked.reasons.contains('\u{202e}'), "{}", asked.reasons);
    assert!(
        asked.reasons.contains("report\\u{202e}fdp.exe"),
        "{}",
        asked.reasons
    );
}
