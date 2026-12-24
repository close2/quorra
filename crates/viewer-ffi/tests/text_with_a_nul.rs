//! A document's text that holds U+0000 reaches a C caller as one C string: `strlen` and `needed`
//! agree (review 2313's S10, ADR 9030).
//!
//! The header promises NUL-terminated strings, and a C host reads one with `strlen`. A title
//! `a`, U+0000, `b` is escaped upstream, where the title bar's text is made (ADR 4040, review
//! 2501-I04), so the title that reaches the ABI holds the escape's characters and no zero byte.
//! ADR 9030's U+001A copy in `abi/shared.rs` stands behind that for any text that still carries
//! U+0000. The first test checks that the C string is the whole title: its `strlen` plus one is
//! `needed`, and no zero byte lies inside it. The second reads what no layer above has escaped, a
//! field's name and its value, and so reaches the copy itself.

#![expect(
    clippy::expect_used,
    reason = "test code: a fixture that cannot be built is a test fault to say loudly"
)]

use std::ffi::{CStr, c_char};
use std::fmt::Write as _;
use std::path::Path;
use std::time::{Duration, Instant};

use pdf_model::form::Control;
use pdf_model::view::{FieldName, QualifiedName, ShownValue};
use viewer_core::FormField;
use viewer_ffi::{Form, Status, TextKind, Window};

/// A one-page document whose `/Info` title is `a`, U+0000, `b` as a UTF-16BE text string and whose
/// catalog asks, by §12.2's `/DisplayDocTitle`, for that title in the title bar. UTF-16BE, because
/// Table D.2's `PDFDocEncoding` leaves the byte 0 undefined and `pdf-syntax` already reads it as
/// U+FFFD; a UTF-16BE (or UTF-8) string carries U+0000 as a character.
fn document(path: &Path) {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /ViewerPreferences << /DisplayDocTitle true >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 40 40] /Resources << >> >>",
        "<< /Title <FEFF006100000062> >>",
    ];
    let mut pdf = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (number, object) in (1_usize..).zip(objects) {
        offsets.push(pdf.len());
        writeln!(pdf, "{number} 0 obj\n{object}\nendobj").expect("string write");
    }
    let start = pdf.len();
    pdf.push_str("xref\n0 5\n0000000000 65535 f \n");
    for offset in offsets {
        writeln!(pdf, "{offset:010} 00000 n ").expect("string write");
    }
    write!(
        pdf,
        "trailer\n<< /Size 5 /Root 1 0 R /Info 4 0 R >>\nstartxref\n{start}\n%%EOF\n"
    )
    .expect("string write");
    std::fs::write(path, pdf).expect("fixture written");
}

/// The title bar's text through the C entry point, in the two-call idiom: the bytes written and
/// the `needed` the first call answered.
fn title_through_the_abi(window: &Window) -> (Vec<u8>, usize) {
    let mut needed = 0_usize;
    // SAFETY: `window` is a live handle; a null `out` with a zero `cap` is the sizing call.
    let sized = unsafe {
        viewer_ffi::abi::quorra_window_title(window, core::ptr::null_mut(), 0, &raw mut needed)
    };
    assert_eq!(sized, Status::BufferTooSmall.code(), "the sizing call");
    let mut room = vec![0x7F_u8; needed];
    let mut again = 0_usize;
    // SAFETY: `room` is writable for `needed` bytes, the `cap` passed.
    let copied = unsafe {
        viewer_ffi::abi::quorra_window_title(
            window,
            room.as_mut_ptr().cast::<c_char>(),
            room.len(),
            &raw mut again,
        )
    };
    assert_eq!(copied, Status::Ok.code(), "the copying call");
    assert_eq!(again, needed, "both calls answer one length");
    (room, needed)
}

#[test]
fn a_title_holding_a_nul_reaches_c_whole_with_strlen_and_needed_agreeing() {
    let directory = std::env::temp_dir().join(format!("quorra-nul-title-{}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("fixture directory");
    let path = directory.join("titled.pdf");
    document(&path);
    let mut window =
        Window::open(&path, None, viewer_host::policy::Words::default()).expect("open");
    window.resize(80, 80, 1.0).expect("resize");
    let until = Instant::now()
        .checked_add(Duration::from_secs(10))
        .expect("bounded deadline");
    while !window.title().starts_with('a') && Instant::now() < until {
        window.tick();
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(
        window.title().starts_with('a'),
        "the document's own title is shown: {:?}",
        window.title()
    );
    let (room, needed) = title_through_the_abi(&window);
    let text = CStr::from_bytes_until_nul(&room).expect("a terminated string");
    assert_eq!(
        text.to_bytes().len().checked_add(1),
        Some(needed),
        "strlen + 1 is needed: the C string is the whole title"
    );
    assert!(
        text.to_bytes().starts_with(br"a\u{0}b"),
        "the document's U+0000 is written as its escape before it reaches the ABI, ADR 4040: {text:?}"
    );
    let inside = needed.checked_sub(1).expect("needed counts the terminator");
    let string = room.get(..inside).expect("room holds what needed counted");
    assert!(!string.contains(&0), "no zero byte inside the C string");
    drop(window);
    std::fs::remove_dir_all(directory).expect("remove fixtures");
}

/// A field's value and its qualified name, each holding a U+0000 the document stated, through the
/// two copies the C interface makes: one writes text whole, the other writes a name's partial names
/// one by one. Each zero byte arrives as U+001A, one byte for one, so the only zero byte is the
/// terminator `needed` counts (ADR 9030).
#[test]
fn a_zero_byte_in_a_field_s_value_and_name_is_written_as_the_substitute() {
    let form = Form::of(&[FormField {
        name: FieldName {
            qualified: QualifiedName::root(std::sync::Arc::from("a\0b"))
                .child(std::sync::Arc::from("\0c")),
            alternative: None,
        },
        control: Control::Unstated,
        value: Some(ShownValue {
            text: "x\0y".to_owned(),
            obscured: false,
        }),
        displayed: None,
        read_only: false,
        required: false,
        no_export: false,
        widgets: Vec::new(),
    }]);
    let mut value = [0x7F_u8; 4];
    let mut needed = 0_usize;
    // SAFETY: `form` is live, `value` is writable for the `cap` passed, and `needed` is writable.
    let status = unsafe {
        viewer_ffi::abi::quorra_field_value(
            &raw const form,
            0,
            value.as_mut_ptr().cast::<c_char>(),
            value.len(),
            &raw mut needed,
        )
    };
    assert_eq!((status, needed), (Status::Ok.code(), 4));
    assert_eq!(&value, b"x\x1Ay\0");

    let mut name = [0x7F_u8; 7];
    // SAFETY: as above, with `name`.
    let status = unsafe {
        viewer_ffi::abi::quorra_field_name(
            &raw const form,
            0,
            TextKind::Qualified as u32,
            name.as_mut_ptr().cast::<c_char>(),
            name.len(),
            &raw mut needed,
        )
    };
    assert_eq!((status, needed), (Status::Ok.code(), 7));
    assert_eq!(&name, b"a\x1Ab.\x1Ac\0");
}
