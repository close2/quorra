//! `QUORRA_ACT_SAVE_REVOCATION` reaches a `quorra_viewer` caller with the function that carries it
//! out (review 2470's V07, ADR 9202): the act names `quorra_save_revocation`, the header declares
//! it, and the call sends `viewer_core::Command::SaveRevocation`, whose refusal with nothing
//! fetched is the sentence the core says.

use std::fmt::Write as _;

use viewer_ffi::{Events, Session, Status};

/// A document of one blank page.
fn one_page() -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
    ];
    let mut out = String::from("%PDF-2.0\n");
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
    }
    let xref = out.len();
    out.push_str("xref\n0 4\n0000000000 65535 f \n");
    for offset in offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size 4 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
    );
    out.into_bytes()
}

/// The act's line names the function, and the header declares that function.
#[test]
fn the_act_names_the_function_the_header_declares() {
    let header = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("include/quorra.h"),
    )
    .expect("the header reads");
    let act = header
        .lines()
        .find(|line| line.starts_with("#define QUORRA_ACT_SAVE_REVOCATION"))
        .expect("the act is defined");
    assert!(act.contains("quorra_save_revocation"), "{act}");
    assert!(
        header.contains(
            "int32_t quorra_save_revocation(quorra_viewer *viewer, quorra_events **events);"
        ),
        "the function is declared"
    );
}

/// The call reaches the core: with nothing fetched it writes nothing and says why.
#[test]
fn the_function_sends_the_core_s_store_save() {
    let mut session = Session::new(300, 200, 1.0);
    let opened = session.open(1, one_page(), None, None);
    assert!(!opened.is_empty());
    let mut events: *mut Events = std::ptr::null_mut();
    // SAFETY: `session` is a live session and `events` a place for the answer; the answer is
    // freed once, below.
    let status =
        unsafe { viewer_ffi::abi::quorra_save_revocation(&raw mut session, &raw mut events) };
    assert_eq!(status, Status::Ok.code());
    // SAFETY: the call above allocated `events` and nothing has freed it.
    let answer = unsafe { events.as_ref() }.expect("the call answers with events");
    let said: Vec<String> = (0..answer.len())
        .filter_map(|index| answer.describe(index).ok())
        .collect();
    assert!(
        said.iter()
            .any(|said| said.contains("nothing has been fetched")),
        "{said:?}"
    );
    // SAFETY: allocated by the call above, freed once here.
    unsafe { viewer_ffi::abi::quorra_events_free(events) };
}
