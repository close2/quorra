//! What a C caller is told about a save and about bytes that are none: two saves of one document on
//! their way at once (ADR 10548), a file of no bytes in either direction, a view no page has (ADR
//! 10549), and the document's own `/Duplex` given back (ADR 10549, ISO 32000-2 Table 147).

#![expect(
    clippy::expect_used,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly rather than \
              pass by doing nothing"
)]

use std::ffi::CStr;
use std::fmt::Write as _;
use std::ptr::{null, null_mut};

use viewer_ffi::abi;
use viewer_ffi::{Events, Session, Status};

/// The one document of these tests.
const DOCUMENT: u64 = 7;

/// One page with the text field `name`, whose value is `a`, U+0000, `b`, and `catalog` among the
/// entries of the catalog.
fn form(catalog: &str) -> Vec<u8> {
    let objects = [
        &format!(
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] /DA (/Helv 12 Tf 0 g) \
             /DR << /Font << /Helv 5 0 R >> >> >> {catalog} >>"
        ),
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /F 4 /Rect [20 200 220 230] \
         /V <FEFF006100000062> >>",
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    ];
    written(&objects)
}

/// A file of these objects, numbered from 1, the first its catalog.
fn written(objects: &[&str]) -> Vec<u8> {
    let mut out = String::from("%PDF-2.0\n");
    let mut offsets = Vec::new();
    for (body, number) in objects.iter().zip(1_u32..) {
        offsets.push(out.len());
        let _ = write!(out, "{number} 0 obj\n{body}\nendobj\n");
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

/// A session with [`form`] open, called as a C program calls it.
struct Caller(*mut Session);

impl Drop for Caller {
    fn drop(&mut self) {
        // SAFETY: made by `quorra_viewer_new` in `Caller::new` and freed once, here.
        unsafe { abi::quorra_viewer_free(self.0) };
    }
}

impl Caller {
    fn new() -> Self {
        Self::over(&form(""))
    }

    /// A session with the file of these bytes open.
    fn over(bytes: &[u8]) -> Self {
        let caller = Self(abi::quorra_viewer_new(400, 400, 1.0));
        caller.told(|viewer, events| {
            // SAFETY: `bytes` is readable for its length, and both pointers are live.
            unsafe {
                abi::quorra_open(
                    viewer,
                    DOCUMENT,
                    bytes.as_ptr(),
                    bytes.len(),
                    null(),
                    null(),
                    events,
                )
            }
        });
        caller
    }

    /// One call that has to succeed, and what `read` takes out of its events.
    fn asked<T>(
        &self,
        call: impl FnOnce(*mut Session, *mut *mut Events) -> i32,
        read: impl FnOnce(&Events) -> T,
    ) -> T {
        let mut events = null_mut();
        assert_eq!(call(self.0, &raw mut events), Status::Ok.code());
        // SAFETY: the call answered OK, so it allocated `events`, which is freed once below.
        let answer = read(unsafe { events.as_ref() }.expect("a call answers with events"));
        // SAFETY: as above.
        unsafe { abi::quorra_events_free(events) };
        answer
    }

    fn told(&self, call: impl FnOnce(*mut Session, *mut *mut Events) -> i32) {
        self.asked(call, |_| ());
    }

    fn fill(&self, text: &CStr) {
        self.told(|viewer, events| {
            // SAFETY: the strings are NUL-terminated and both pointers are live.
            unsafe { abi::quorra_set_field_text(viewer, c"name".as_ptr(), text.as_ptr(), events) }
        });
    }

    /// A save, by the number `quorra_event_save` reads off its event.
    fn save(&self) -> u64 {
        self.asked(
            // SAFETY: both pointers are live.
            |viewer, events| unsafe { abi::quorra_save(viewer, events) },
            |events| {
                (0..events.len())
                    .find_map(|index| {
                        let mut save = 0;
                        // SAFETY: `events` is live and `save` writable.
                        let status =
                            unsafe { abi::quorra_event_save(events, index, &raw mut save) };
                        assert!(
                            status == Status::Ok.code() || status == Status::WrongKind.code(),
                            "{status}"
                        );
                        (status == Status::Ok.code()).then_some(save)
                    })
                    .expect("the save is handed over")
            },
        )
    }

    fn written_save(&self, save: u64) {
        // SAFETY: both pointers are live.
        self.told(|viewer, events| unsafe {
            abi::quorra_written_save(viewer, DOCUMENT, save, events)
        });
    }

    fn unsaved(&self) -> bool {
        let mut dirty = false;
        // SAFETY: the session is live and `dirty` writable.
        let status = unsafe { abi::quorra_dirty(self.0, &raw mut dirty) };
        assert_eq!(status, Status::Ok.code());
        dirty
    }
}

/// Save, edit, save again before the first is on disk: the first one's word leaves the second one's
/// work unsaved, a number made up says nothing, and the second one's word takes the mark off.
#[test]
fn the_word_for_one_save_is_not_the_word_for_another() {
    let caller = Caller::new();
    caller.fill(c"first");
    let first = caller.save();
    caller.fill(c"second");
    let second = caller.save();
    assert!(first != 0 && second != first);
    caller.written_save(first);
    assert!(caller.unsaved(), "the second is not on disk");
    caller.written_save(0);
    caller.written_save(second.wrapping_add(1));
    assert!(caller.unsaved(), "no save has those numbers");
    caller.written_save(second);
    assert!(!caller.unsaved());
}

/// `quorra_written` is about the last save handed over, as it was before a save had a number.
#[test]
fn a_caller_that_names_no_save_speaks_of_the_last_one() {
    let caller = Caller::new();
    let written = || {
        // SAFETY: both pointers are live.
        caller.told(|viewer, events| unsafe { abi::quorra_written(viewer, DOCUMENT, events) });
    };
    caller.fill(c"first");
    written();
    assert!(caller.unsaved(), "nothing was handed over");
    caller.save();
    // Its write failed, so nothing is said of it.
    caller.fill(c"second");
    caller.save();
    written();
    assert!(!caller.unsaved());
}

/// An empty file is attached from the null pointer some `malloc(0)` answers with, and taken out
/// into one: OK and 0 bytes, never a buffer that is too small for ever.
#[test]
fn a_file_of_no_bytes_goes_in_and_comes_out() {
    let caller = Caller::new();
    caller.told(|viewer, events| {
        // SAFETY: a null pointer beside a length of 0 is the empty file; the rest is live.
        unsafe {
            abi::quorra_attach(
                viewer,
                null(),
                0,
                c"empty.txt".as_ptr(),
                null(),
                null(),
                0,
                0.0,
                0.0,
                events,
            )
        }
    });
    let answers = caller.asked(
        // SAFETY: the name is NUL-terminated and both pointers are live.
        |viewer, events| unsafe { abi::quorra_extract(viewer, c"empty.txt".as_ptr(), events) },
        |events| {
            (0..events.len())
                .map(|index| {
                    let mut needed = usize::MAX;
                    // SAFETY: `out` is null with a capacity of 0, and `needed` writable.
                    let status = unsafe {
                        abi::quorra_event_bytes(events, index, null_mut(), 0, &raw mut needed)
                    };
                    (status, needed)
                })
                .collect::<Vec<_>>()
        },
    );
    assert!(answers.contains(&(Status::Ok.code(), 0)), "{answers:?}");
}

/// A null pointer beside a length that is not 0 is refused still, and a file of no bytes is
/// opened as what it is: a file that is no document.
#[test]
fn a_length_without_its_bytes_is_refused_and_an_empty_document_does_not_open() {
    let caller = Caller::new();
    let open = |len: usize, events: *mut *mut Events| {
        // SAFETY: a null pointer is refused or stands for no bytes; the rest is live.
        unsafe { abi::quorra_open(caller.0, 9, null(), len, null(), null(), events) }
    };
    let mut events = null_mut();
    assert_eq!(open(1, &raw mut events), Status::NullArgument.code());
    assert!(events.is_null());
    let said = caller.asked(
        |_, events| open(0, events),
        |events| {
            (0..events.len())
                .filter_map(|index| events.kind(index).ok())
                .collect::<Vec<_>>()
        },
    );
    assert_eq!(said, [viewer_ffi::EventKind::OpenFailed]);
}

/// A view whose scroll or scale is no number is refused, and the one there was is kept; a scale
/// is read under the code that reads it and no other.
#[test]
fn a_view_that_is_no_number_is_refused_and_changes_nothing() {
    let caller = Caller::new();
    let view = || {
        let mut view = abi::PdfvViewing {
            page: 0,
            zoom: 0,
            scale: 0.0,
            scroll_x: 0.0,
            scroll_y: 0.0,
            turned: 0,
        };
        // SAFETY: the session is live and `view` writable.
        let status = unsafe { abi::quorra_view(caller.0, &raw mut view) };
        assert_eq!(status, Status::Ok.code());
        view
    };
    let numbers = |view: abi::PdfvViewing| [view.scale, view.scroll_x, view.scroll_y];
    let before = view();
    let scaled = |scale| abi::PdfvViewing {
        zoom: 3,
        scale,
        ..before
    };
    for refused in [
        abi::PdfvViewing {
            scroll_y: f32::NAN,
            ..before
        },
        abi::PdfvViewing {
            scroll_x: f32::INFINITY,
            ..before
        },
        scaled(f32::NAN),
        scaled(f32::NEG_INFINITY),
        abi::PdfvViewing {
            turned: 45,
            ..before
        },
    ] {
        let mut events = null_mut();
        // SAFETY: both pointers are live.
        let status = unsafe { abi::quorra_set_view(caller.0, refused, &raw mut events) };
        assert_eq!(status, Status::OutOfRange64.code());
        assert!(events.is_null(), "a refusal hands back nothing");
        assert_eq!(numbers(view()), numbers(before));
    }
    assert_ne!(
        before.zoom, 3,
        "the page is fitted, so its scale is not read"
    );
    let unread = abi::PdfvViewing {
        scale: f32::NAN,
        ..before
    };
    // SAFETY: both pointers are live.
    caller.told(|viewer, events| unsafe { abi::quorra_set_view(viewer, unread, events) });
}

/// The numbers a leader is drawn from and a window of a page is placed by are refused where they
/// are none, as every other float is.
#[test]
fn a_leader_and_a_path_of_no_number_are_refused() {
    let caller = Caller::new();
    let mut needed = usize::MAX;
    let needed = &raw mut needed;
    let nan = f32::NAN;
    let path = [10.0, 10.0, nan, 10.0];
    // SAFETY: every out-parameter is null or writable, and `path` holds two pairs.
    let answers = unsafe {
        [
            abi::quorra_leader_cycles(0.0, f32::INFINITY, 0.0, 1.0, null_mut(), 0, needed),
            abi::quorra_leader_cycles(0.0, 10.0, nan, 1.0, null_mut(), 0, needed),
            abi::quorra_rule_pieces(0, nan, 0.0, 10.0, 0.0, null_mut(), 0, needed),
            abi::quorra_measure(caller.0, path.as_ptr(), 2, 0, null_mut(), 0, needed),
        ]
    };
    assert_eq!(answers, [Status::OutOfRange64.code(); 4]);
}

/// Table 147's `/Duplex` is the job's own choice, `QUORRA_DUPLEX_SIMPLEX` is the caller's and is
/// 0, and `QUORRA_DUPLEX_INHERIT` gives the document's back.
#[test]
fn the_documents_own_sides_are_given_back() {
    let bytes = form("/ViewerPreferences << /Duplex /DuplexFlipLongEdge >>");
    let sides = |set: &[u32]| {
        let mut job = null_mut();
        // SAFETY: `bytes` is readable for its length; a null worker reads it in this process.
        let status = unsafe {
            abi::quorra_print_job_open_in(
                bytes.as_ptr(),
                bytes.len(),
                c"sides".as_ptr(),
                null(),
                null(),
                &raw mut job,
            )
        };
        assert_eq!(status, Status::Ok.code());
        let mut exit = 0;
        for sides in set {
            // SAFETY: `job` is live.
            let status = unsafe { abi::quorra_print_job_set_duplex(job, *sides) };
            assert_eq!(status, Status::Ok.code());
        }
        // SAFETY: `job` is live, and `exit` writable.
        unsafe {
            abi::quorra_print_job_set_package_only(job, true);
            abi::quorra_print_job_prepare(job, &raw mut exit);
        }
        let mut report = vec![0_u8; 1 << 16];
        // SAFETY: `job` is live and `report` writable for its length.
        let status = unsafe {
            abi::quorra_print_job_report(job, report.as_mut_ptr().cast(), report.len(), null_mut())
        };
        assert_eq!(status, Status::Ok.code());
        // SAFETY: opened above, freed once.
        unsafe { abi::quorra_print_job_free(job) };
        let report = CStr::from_bytes_until_nul(&report)
            .expect("a report ends")
            .to_string_lossy()
            .into_owned();
        report
            .lines()
            .find(|line| line.starts_with("duplex"))
            .map(str::to_owned)
            .unwrap_or(report)
    };
    let own = sides(&[]);
    assert!(own.contains("FlipLongEdge"), "{own}");
    let one_sided = sides(&[0]);
    assert!(one_sided.contains("Simplex"), "{one_sided}");
    assert_eq!(sides(&[0, abi::QUORRA_DUPLEX_INHERIT]), own);
}

/// ADR 10547: a caller hands back the value it read, with U+001A where the document has U+0000 and
/// one letter more, and the field holds the document's own character and the letter.
#[test]
fn a_value_handed_back_keeps_the_zero_character_the_caller_could_not_see() {
    let caller = Caller::new();
    let typed = |text: &str| {
        // SAFETY: the session is live and nothing else refers to it here.
        unsafe { caller.0.as_ref() }
            .expect("a session")
            .typed_into_field("name", text.to_owned())
    };
    assert_eq!(typed("a\u{1A}bc"), "a\0bc");
    caller.fill(c"a\x1Abc");
    // Read against what the field holds now, which has the character still.
    assert_eq!(typed("a\u{1A}bcd"), "a\0bcd");
    assert_eq!(typed("new"), "new");
}

/// The same where the caller has turned the page meanwhile (review 3419's C05): `quorra_set_field_text`
/// sets a field of any page, and `quorra_set_note_text` the words of any note, so what each held is asked
/// of the document and not of the page shown.
#[test]
fn a_value_of_a_page_not_shown_keeps_its_zero_character_as_well() {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] /DA (/Helv 12 Tf 0 g) >> >>",
        "<< /Type /Pages /Count 2 /Kids [3 0 R 4 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [5 0 R 6 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>",
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /F 4 /Rect [20 200 220 230] \
         /V <FEFF004100000042> >>",
        "<< /Type /Annot /Subtype /Text /Rect [20 20 40 40] /Contents <FEFF004100000042> >>",
    ];
    let caller = Caller::over(&written(&objects));
    let typed = || {
        // SAFETY: the session is live and nothing else refers to it here.
        let session = unsafe { caller.0.as_ref() }.expect("a session");
        (
            session.typed_into_field("name", "A\u{1A}BC".to_owned()),
            session.typed_into_note(6, 0, "A\u{1A}BC".to_owned()),
        )
    };
    let kept = || ("A\0BC".to_owned(), "A\0BC".to_owned());
    assert_eq!(typed().0, kept().0, "on the page shown");
    caller.told(|viewer, events| {
        // SAFETY: both pointers are live. The first number is `QUORRA_PAGE_INDEX`.
        unsafe { abi::quorra_go_to_page(viewer, 0, 1, events) }
    });
    assert_eq!(typed(), kept(), "from the next page");
}
