//! A document interpreted and drawn in a confined process, checked against one drawn here.
//!
//! Two questions, and they are different. **Does the confined path draw the same page?** — which
//! a comparison against `render-cpu` in this process answers to the byte, and which is the only
//! way to know that confining the interpreter did not quietly change what a person sees. **Is it
//! actually confined?** — which no amount of reading the source establishes, because it is the
//! kernel that decides, and which the two probe tests ask by trying the thing the confinement
//! exists to prevent.
//!
//! The probes are `cfg`-gated to Linux rather than skipped, for ADR 0194's reason: a test that
//! silently passed by doing nothing on a platform with no seccomp-BPF would be worse than one
//! that is not there.

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly rather than \
              pass by doing nothing"
)]

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use pdf_render::{Interrupt, Rasterizer as _};
use render_cpu::CpuRasterizer;
use viewer_confined::{Canceller, Confined, ConfinedError, Reply};
use viewer_core::{Answer, Command, DocumentId, Event, PageTarget, Query, Rendered, Viewer, Zoom};

/// A document committed in `doc/`, which every checkout has.
///
/// Not a corpus file: the corpus is an optional submodule, and a test that skipped itself
/// silently would be worse than no test.
fn specification_bytes() -> Vec<u8> {
    let path = specification_path();
    std::fs::read(&path).unwrap_or_else(|error| panic!("{} is committed: {error}", path.display()))
}

/// Where that document is, for a test that opens it on disk rather than reading it.
fn specification_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/PDF20_AN001-BPC.pdf")
}

/// The variable whose presence accepts a run with no `doc/pdf.js` checkout, in which the tests
/// that read its documents do not judge them.
const WITHOUT_CORPUS: &str = "PDFVIEWER_CONFINED_WITHOUT_CORPUS";

/// A corpus document's bytes, or `None` when the submodule is not checked out and
/// [`WITHOUT_CORPUS`] accepts that.
///
/// The submodule is optional for a checkout and CI checks it out, so its absence fails unless it
/// is accepted by name, and is said either way: a test that returned early would pass with its
/// judgement unmade (ADR 8117). A checkout that holds the corpus but not `name` is a wrong name,
/// and fails whatever the variable says.
fn corpus_bytes(name: &str) -> Option<Vec<u8>> {
    let corpus: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/pdf.js/test/pdfs");
    if !corpus.is_dir() {
        assert!(
            std::env::var_os(WITHOUT_CORPUS).is_some(),
            "{} is not checked out (`git submodule update --init doc/pdf.js`), so {name} cannot \
             be read; check it out, or set {WITHOUT_CORPUS}=1 to accept a run that does not \
             judge the corpus's documents",
            corpus.display()
        );
        println!("not judged: {name}, since {WITHOUT_CORPUS} accepts a run without doc/pdf.js");
        return None;
    }
    let path = corpus.join(name);
    Some(std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display())))
}

/// The document every test here opens, unless it says otherwise.
const DOCUMENT: DocumentId = DocumentId(1);

/// The viewport these tests look at the page through, in device pixels.
const VIEWPORT: (u32, u32) = (500, 700);

/// Opens the committed note in a confined process, at [`VIEWPORT`].
fn opened() -> (Confined, Vec<Event>) {
    let mut confined = Confined::start().expect("a confined viewer starts");
    confined
        .handle(&Command::Resize {
            width: VIEWPORT.0,
            height: VIEWPORT.1,
            scale: 1.0,
        })
        .expect("a resize crosses");
    let events = confined
        .handle(&Command::Open {
            id: DOCUMENT,
            bytes: specification_bytes().into(),
            password: None,
            fragment: None,
        })
        .expect("an open crosses");
    (confined, events)
}

/// **A signed document's report crosses in two exchanges** (ISO 32000-2 §12.8.3.4.5, ADR 10232): the
/// one that asks is answered at once with the state in between, and the `Presented` every host sends
/// behind it with the report, which is the one an unconfined viewer makes of the same file.
#[test]
fn a_signed_documents_report_comes_behind_the_sentence_that_it_is_being_made() {
    let signed = include_bytes!("../../viewer-core/tests/fixtures/current_crl_report/current.pdf");
    let open = || Command::Open {
        id: DOCUMENT,
        bytes: signed.to_vec().into(),
        password: None,
        fragment: None,
    };
    let said = |events: Vec<Event>| -> Vec<String> {
        let of_the_document = events.into_iter().filter_map(|event| match event {
            Event::Reported {
                page: None, notes, ..
            } => Some(notes),
            _ => None,
        });
        of_the_document.flatten().collect()
    };
    let mut confined = Confined::start().expect("a confined viewer starts");
    confined.handle(&open()).expect("an open crosses");
    let asked = said(confined.handle(&Command::Report).expect("it crosses"));
    assert_eq!(asked, [viewer_core::SIGNATURES_BEING_CHECKED]);
    let landed = said(confined.handle(&Command::Presented).expect("it crosses"));
    let mut here = Viewer::new(500, 700, 1.0);
    here.handle(open()).for_each(drop);
    let whole = said(here.handle(Command::Report).collect());
    assert!(whole.iter().any(|note| note.contains("verifies under")));
    assert_eq!(landed, whole);
}

/// The same document, opened and drawn in *this* process by the same two crates.
///
/// This is the comparison's other side and it is deliberately the whole loop rather than a
/// remembered image: a fixture would only say that the confined path matched a picture, and what
/// is worth knowing is that it matches the unconfined path *today*.
fn drawn_here(commands: &[Command]) -> Viewer {
    let mut viewer = Viewer::new(VIEWPORT.0, VIEWPORT.1, 1.0);
    // **One strip, because the confined side draws in one** — and pinning it is what makes this a
    // comparison of the confinement rather than of the strip planner. It is not a formality: with
    // it removed, page 2 of this document at 200% differs in **15 pixels**, each by one of
    // `tiny-skia`'s sixteen supersamples. ADR 0218 found that departure (and blamed the wrong
    // arithmetic for it); ADR 0219 fixed this crate's half — a strip's row offset is composed
    // last now — and measured the half that is the dependency's and cannot be closed.
    let mut rasterizer = CpuRasterizer::new().with_strips(1);
    let mut pending: Vec<Command> = Vec::new();
    for command in commands {
        pending.push(clone_command(command));
        while let Some(command) = pending.pop() {
            for event in viewer.handle(command) {
                if let Event::NeedsRender(request) = event {
                    let raster = rasterizer
                        .rasterize(&request.list, request.target)
                        .expect("the CPU backend draws this page");
                    pending.push(Command::RenderReady {
                        token: request.token,
                        rendered: Rendered::Raster(raster),
                    });
                }
            }
        }
    }
    viewer
}

/// `Command` is not `Clone` — it carries a whole document — so the few this test replays are
/// rebuilt by hand rather than the enum being given a derive it does not otherwise need.
fn clone_command(command: &Command) -> Command {
    match command {
        Command::Resize {
            width,
            height,
            scale,
        } => Command::Resize {
            width: *width,
            height: *height,
            scale: *scale,
        },
        Command::Open { id, .. } => Command::Open {
            id: *id,
            bytes: specification_bytes().into(),
            password: None,
            fragment: None,
        },
        Command::GoTo(target) => Command::GoTo(*target),
        Command::Zoom { zoom, at } => Command::Zoom {
            zoom: *zoom,
            at: *at,
        },
        other => panic!("this helper replays only what these tests send, not {other:?}"),
    }
}

/// How many bytes two rasters differ in.
///
/// A count rather than `assert_eq!` on the two vectors: a failure there prints eight megabytes of
/// pixels, and the number of them that moved is what a person reading the failure needs.
fn differing_bytes(ours: &[u8], theirs: &[u8]) -> usize {
    if ours.len() != theirs.len() {
        return ours.len().abs_diff(theirs.len());
    }
    ours.iter().zip(theirs).filter(|(a, b)| a != b).count()
}

/// The pixels the viewer in this process is holding.
fn frame_here(viewer: &Viewer) -> (usize, pdf_render::Raster, (f32, f32)) {
    let Answer::Frame(frames) = viewer.query(Query::Frame) else {
        panic!("a tier-1 viewer holds the frame it was handed");
    };
    let [frame] = frames.as_slice() else {
        panic!(
            "a single-page arrangement holds one frame: {} held",
            frames.len()
        );
    };
    (frame.page, (**frame.raster).clone(), frame.origin)
}

/// The pixels one crossed frame stands for, drawing the marks where marks are what crossed.
///
/// **ADR 0607's payload choice, taken the way a host takes it.** A page crossing as a display
/// list is not a weaker answer than a page crossing as pixels — it is the *same* page, drawn on
/// this side of the boundary instead of the far one — so every comparison in this file goes
/// through here. A test that reached for a raster field directly would have stopped seeing the
/// boundary on the day the boundary started working, which is trap 1's own shape.
///
/// One strip, so the expectation is the same on every machine. The worker's own width is the
/// machine's under the arena limit its spawner sets (ADR 1554), and ADR 0219 found that a strip
/// edge can move a pixel by up to two levels, so the identity asserted below holds the worker's
/// division to the page's bytes as well as the boundary.
fn pixels(framed: &viewer_confined::Framed) -> pdf_render::Raster {
    match &framed.payload {
        viewer_confined::Payload::Raster(raster) => (***raster).clone(),
        viewer_confined::Payload::List { list, target } => CpuRasterizer::new()
            .with_strips(1)
            .rasterize(list, *target)
            .expect("the host draws the list it was handed"),
        viewer_confined::Payload::Window { .. } => {
            panic!("a page whose whole raster is compared is under the bound: {framed:?}")
        }
    }
}

#[test]
fn a_document_opens_in_the_confined_process_and_says_how_many_pages_it_has() {
    let (_confined, events) = opened();
    let pages = events.iter().find_map(|event| match event {
        Event::Opened { document, pages } if *document == DOCUMENT => Some(*pages),
        _ => None,
    });
    assert_eq!(pages, Some(5), "{events:?}");
}

/// A window's open sent as one run — the empty viewport, the viewport and the open, all written
/// before the first answer is read — is answered as the same commands one at a time are, and
/// leaves the conversation in step (ADR 4301).
#[test]
fn an_open_sent_with_the_commands_before_it_is_answered_as_they_are_one_at_a_time() {
    let opening = || {
        [
            Command::Resize {
                width: 0,
                height: 0,
                scale: 1.0,
            },
            Command::Resize {
                width: VIEWPORT.0,
                height: VIEWPORT.1,
                scale: 1.0,
            },
            Command::Open {
                id: DOCUMENT,
                bytes: specification_bytes().into(),
                password: None,
                fragment: None,
            },
        ]
    };
    let mut one_at_a_time = Confined::start().expect("a confined viewer starts");
    let mut each = Vec::new();
    for command in opening() {
        each.extend(one_at_a_time.handle(&command).expect("a command crosses"));
    }
    let mut together = Confined::start().expect("a confined viewer starts");
    let all = together.handle_all(&opening()).expect("the run crosses");
    assert_eq!(format!("{all:?}"), format!("{each:?}"));

    // Two turns in one run, then one on its own: the turn after the run is answered by its own
    // answer, not by one the run left unread.
    let turned = together
        .handle_all(&[
            Command::GoTo(PageTarget::Next),
            Command::GoTo(PageTarget::Next),
        ])
        .expect("two turns cross");
    let back = together
        .handle(&Command::GoTo(PageTarget::Previous))
        .expect("the conversation is in step after the run");
    assert!(
        back.iter()
            .any(|event| matches!(event, Event::PageChanged { index: 1, .. })),
        "{turned:?} then {back:?}"
    );
}

/// The worker reads §12.3.3's outline and §7.7.3's page tree on a thread of its own after an open,
/// and the section it finds for page one comes back with the next events frame (ADR 1553).
///
/// The open's own announcement names no section, because the open reads neither (ADR 1543). The
/// question about the outline waits for that thread rather than reading the outline a second time,
/// which also makes the order this test sees fixed rather than a race; the resize after it then
/// carries page one again under the note's title item, the one whose destination is page one.
#[test]
fn the_worker_reads_the_outline_beside_page_one_and_its_next_answer_names_the_section() {
    let (mut confined, opened) = opened();
    assert!(
        opened.iter().any(|event| matches!(
            event,
            Event::PageChanged {
                index: 0,
                section: None,
                ..
            }
        )),
        "{opened:?}"
    );
    match confined.query(Query::Outline).expect("a question crosses") {
        Reply::Outline(outline) => assert_ne!(outline.items, [] as [pdf_model::outline::Item; 0]),
        other => panic!("the note's outline came back as {other:?}"),
    }
    let events = confined
        .handle(&Command::Resize {
            width: VIEWPORT.0,
            height: VIEWPORT.1.saturating_add(1),
            scale: 1.0,
        })
        .expect("a resize crosses");
    let section = events.iter().find_map(|event| match event {
        Event::PageChanged {
            index: 0,
            section: Some(section),
            ..
        } => Some(section.as_str()),
        _ => None,
    });
    assert!(
        section.is_some_and(|section| section.starts_with("PDF 2.0 Application Note 001:")),
        "{events:?}"
    );
}

/// The whole point, in one assertion: **the confined process draws the same page**.
///
/// Byte-identical rather than similar. Both sides run `render-cpu` over a display list built by
/// the same interpreter, so anything but equality would mean the confinement changed what the
/// page says — a font the confined side could not reach, an image it could not decode, a
/// difference in how many threads drew it. Each of those is a defect, and none of them is
/// visible to a comparison that allows a tolerance.
#[test]
fn the_confined_process_draws_the_page_this_one_would_have() {
    let (mut confined, _events) = opened();
    let Reply::Frame(frames) = confined.query(Query::Frame).expect("a frame crosses") else {
        panic!("the confined viewer holds the frame it drew");
    };
    let [shown] = frames.as_slice() else {
        panic!(
            "a single-page arrangement crosses as one frame: {}",
            frames.len()
        );
    };
    let (page, origin) = (shown.page, shown.origin);
    let raster = &pixels(shown);

    let here = drawn_here(&[
        Command::Resize {
            width: VIEWPORT.0,
            height: VIEWPORT.1,
            scale: 1.0,
        },
        Command::Open {
            id: DOCUMENT,
            bytes: Vec::new().into(),
            password: None,
            fragment: None,
        },
    ]);
    let (page_here, raster_here, origin_here) = frame_here(&here);

    assert_eq!(page, page_here);
    assert_eq!(origin, origin_here);
    assert_eq!(
        (raster.width, raster.height),
        (raster_here.width, raster_here.height)
    );
    assert_eq!(raster.format, raster_here.format);
    assert_eq!(
        differing_bytes(&raster.data, &raster_here.data),
        0,
        "the confined process drew a different page"
    );

    // A blank raster would satisfy every equality above if both sides were blank, so this is the
    // assertion that says a page was actually drawn.
    let ink = raster
        .data
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[0] < 200)
        .count();
    assert!(
        ink > 1000,
        "the page came back nearly blank: {ink} dark pixels"
    );
}

/// **A document open on disk crosses as its descriptor, and the confined process draws the
/// same page from it** (ADR 0812).
///
/// The host opens the file and sends nothing of it: `Command::Open` carries the file's length
/// and the descriptor rides beside the frame with `SCM_RIGHTS`, and the worker — which can name
/// no path and is killed for trying — reads the same open file where the document's offsets
/// point, through `pread64`. What proves it is the page: byte-identical to the one the same
/// document draws when it crosses as bytes, so the route changed and the pixels did not. A
/// worker built without the descriptor arm refuses the frame, which is what this fails on.
#[test]
#[cfg(unix)]
fn a_document_open_on_disk_crosses_as_a_descriptor_and_draws_the_same_page() {
    use std::io::Write as _;

    // Remove the name after opening: the held file must cross, even when reopening its
    // pathname is impossible. The memory-route control still reads the committed original.
    let path = std::env::temp_dir().join(format!(
        "pdf-view-unlinked-descriptor-{}.pdf",
        std::process::id()
    ));
    let mut temporary = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .expect("a new temporary document");
    temporary
        .write_all(&specification_bytes())
        .expect("the committed document is copied");
    drop(temporary);
    let on_disk = pdf_syntax::FileBytes::on_disk(&path).expect("the temporary document opens");
    std::fs::remove_file(&path).expect("the open file's pathname is removed");
    assert!(!path.try_exists().expect("the pathname can be checked"));
    assert!(on_disk.is_on_disk() && on_disk.descriptor().is_some());

    let mut confined = Confined::start().expect("a confined viewer starts");
    confined
        .handle(&Command::Resize {
            width: VIEWPORT.0,
            height: VIEWPORT.1,
            scale: 1.0,
        })
        .expect("a resize crosses");
    let events = confined
        .handle(&Command::Open {
            id: DOCUMENT,
            bytes: on_disk,
            password: None,
            fragment: None,
        })
        .expect("an open on disk crosses as a descriptor");
    let pages = events.iter().find_map(|event| match event {
        Event::Opened { document, pages } if *document == DOCUMENT => Some(*pages),
        _ => None,
    });
    assert_eq!(pages, Some(5), "{events:?}");
    let Reply::Frame(frames) = confined.query(Query::Frame).expect("a frame crosses") else {
        panic!("the confined viewer holds the frame it drew");
    };
    let [from_disk] = frames.as_slice() else {
        panic!("one frame: {}", frames.len());
    };
    let from_disk = pixels(from_disk);

    let (mut by_bytes, _events) = opened();
    let Reply::Frame(frames) = by_bytes.query(Query::Frame).expect("a frame crosses") else {
        panic!("the confined viewer holds the frame it drew");
    };
    let [from_bytes] = frames.as_slice() else {
        panic!("one frame: {}", frames.len());
    };
    let from_bytes = pixels(from_bytes);

    assert_eq!(
        (from_disk.width, from_disk.height),
        (from_bytes.width, from_bytes.height)
    );
    assert_eq!(
        differing_bytes(&from_disk.data, &from_bytes.data),
        0,
        "the document read through its descriptor drew a different page"
    );
    let ink = from_disk
        .data
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[0] < 200)
        .count();
    assert!(
        ink > 1000,
        "the page came back nearly blank: {ink} dark pixels"
    );
}

/// A save of a document on disk brings back what the update appends and none of the document (ADR
/// 10158): the window opened the file, and copies it there. Before, the pipe carried the file whole.
/// What the two make together is what a viewer in this process saves of the same bytes.
///
/// Windows passes no descriptor beside a frame, so there the document crossed as its bytes, the
/// worker holds no file on disk, and its save is the whole file: the same one, to the byte.
#[test]
fn a_save_of_a_document_on_disk_crosses_as_the_section_alone() {
    let original = pdf_syntax::FileBytes::on_disk(&specification_path()).expect("opens");
    let open = |bytes| Command::Open {
        id: DOCUMENT,
        bytes,
        password: None,
        fragment: None,
    };
    let edits = [
        Command::Resize {
            width: VIEWPORT.0,
            height: VIEWPORT.1,
            scale: 1.0,
        },
        Command::Edit(viewer_core::Edit::FreeText {
            from: (100.0, 100.0),
            to: (300.0, 160.0),
            colour: [1.0, 0.0, 0.0],
        }),
    ];
    let mut confined = Confined::start().expect("a confined viewer starts");
    let mut here = Viewer::new(VIEWPORT.0, VIEWPORT.1, 1.0);
    confined.handle(&open(original.clone())).expect("crosses");
    here.handle(open(specification_bytes().into()))
        .for_each(drop);
    for edit in edits {
        confined.handle(&edit).expect("crosses");
        here.handle(edit).for_each(drop);
    }
    let events = confined.handle(&Command::Save).expect("a save crosses");
    let written = if cfg!(unix) {
        let update = events
            .iter()
            .find_map(|event| match event {
                Event::Appended { update, .. } => Some(update),
                _ => None,
            })
            .unwrap_or_else(|| panic!("no section came back: {events:?}"));
        println!(
            "a save of {} bytes brought {} back",
            original.len(),
            update.section.len()
        );
        assert!(
            !update.section.is_empty() && update.section.len() < original.len() / 4,
            "{} bytes of a document of {}",
            update.section.len(),
            original.len()
        );
        let mut written = Vec::new();
        update
            .prefix
            .copy(&original, &mut written)
            .expect("the file is the one the worker read");
        written.extend_from_slice(&update.section);
        written
    } else {
        events
            .iter()
            .find_map(|event| match event {
                Event::Saved { bytes, .. } => Some(bytes.clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("no file came back: {events:?}"))
    };
    let whole = here.handle(Command::Save).find_map(|event| match event {
        Event::Saved { bytes, .. } => Some(bytes),
        _ => None,
    });
    assert!(
        whole.is_some_and(|whole| whole == written),
        "the same file, to the byte"
    );
}

/// A page turn and a magnification, both drawn behind the filter.
///
/// Two commands rather than one because they exercise the two halves of the render scheduler
/// that the confined process now owns: `GoTo` re-interprets and `Zoom` re-rasterises the list it
/// already has.
#[test]
fn turning_a_page_and_magnifying_it_both_draw_behind_the_filter() {
    let (mut confined, _events) = opened();
    let events = confined
        .handle(&Command::GoTo(PageTarget::Next))
        .expect("a page turn crosses");
    // The outline preparation's re-raised `PageChanged` for page one may ride this same answer
    // frame (ADR 1553: a late answer crosses with the worker's next frame), so the turn's event is
    // the one for the page turned to, wherever it sits in the frame.
    let turned = events
        .iter()
        .any(|event| matches!(event, Event::PageChanged { index: 1, .. }));
    assert!(turned, "{events:?}");

    confined
        .handle(&Command::Zoom {
            zoom: Zoom::Scale(2.0),
            at: None,
        })
        .expect("a zoom crosses");

    let commands = [
        Command::Resize {
            width: VIEWPORT.0,
            height: VIEWPORT.1,
            scale: 1.0,
        },
        Command::Open {
            id: DOCUMENT,
            bytes: Vec::new().into(),
            password: None,
            fragment: None,
        },
        Command::GoTo(PageTarget::Next),
        Command::Zoom {
            zoom: Zoom::Scale(2.0),
            at: None,
        },
    ];
    let here = drawn_here(&commands);
    let (page_here, raster_here, _) = frame_here(&here);

    let Reply::Frame(frames) = confined.query(Query::Frame).expect("a frame crosses") else {
        panic!("the confined viewer holds the frame it drew");
    };
    let [frame] = frames.as_slice() else {
        panic!(
            "a single-page arrangement crosses as one frame: {}",
            frames.len()
        );
    };
    let (page, raster) = (frame.page, &pixels(frame));
    assert_eq!(page, page_here);
    assert_eq!(
        (raster.width, raster.height),
        (raster_here.width, raster_here.height),
        "a magnified page is a larger raster"
    );
    assert_eq!(
        differing_bytes(&raster.data, &raster_here.data),
        0,
        "the confined process drew a different page 2 at 200%"
    );
}

/// Two pages, the second of six thousand marks — more than a read hands over in one part, so a
/// turn to it is drawn while it is read (ADR 1871) — in a window small enough that the page
/// crosses as pixels.
fn a_turn_to_many_marks() -> Vec<u8> {
    use std::fmt::Write as _;

    let mut marks = String::new();
    for y in (0..120_u32).step_by(2) {
        for x in (0..200_u32).step_by(2) {
            // Writing to a `String` cannot fail.
            let _ = writeln!(marks, "{x} {y} 0.5 0.5 re f");
        }
    }
    let page_two = format!("<< /Length {} >>\nstream\n{marks}endstream", marks.len());
    let objects: [&[u8]; 5] = [
        b"<< /Type /Catalog /Pages 2 0 R >>",
        b"<< /Type /Pages /Count 2 /Kids [3 0 R 4 0 R] >>",
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>",
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 5 0 R >>",
        page_two.as_bytes(),
    ];
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", index.saturating_add(1)).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(b"xref\n0 6\n0000000000 65535 f \n");
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    out
}

/// **A turn's page drawn while it is read, behind the filter, is the page drawn here** (ADR
/// 1871): the drawer is a thread of the confined process, and what it draws crosses as the
/// page's pixels, byte for byte the one-strip draw of this side.
#[test]
fn a_turn_drawn_while_it_is_read_behind_the_filter_is_the_page_drawn_here() {
    const SMALL: (u32, u32) = (120, 120);
    let mut confined = Confined::start().expect("a confined viewer starts");
    let resize = Command::Resize {
        width: SMALL.0,
        height: SMALL.1,
        scale: 1.0,
    };
    confined.handle(&resize).expect("a resize crosses");
    confined
        .handle(&Command::Open {
            id: DOCUMENT,
            bytes: a_turn_to_many_marks().into(),
            password: None,
            fragment: None,
        })
        .expect("an open crosses");
    confined
        .handle(&Command::GoTo(PageTarget::Next))
        .expect("a page turn crosses");
    let Reply::Frame(frames) = confined.query(Query::Frame).expect("a frame crosses") else {
        panic!("the confined viewer holds the frame it drew");
    };
    let [frame] = frames.as_slice() else {
        panic!("one page is on the screen: {} frames", frames.len());
    };
    assert_eq!(frame.page, 1);
    let viewer_confined::Payload::Raster(raster) = &frame.payload else {
        panic!("the page crosses as the pixels the worker drew, not as its marks");
    };

    let mut viewer = Viewer::new(SMALL.0, SMALL.1, 1.0);
    let mut rasterizer = CpuRasterizer::new().with_strips(1);
    let mut pending = vec![
        Command::Open {
            id: DOCUMENT,
            bytes: a_turn_to_many_marks().into(),
            password: None,
            fragment: None,
        },
        Command::GoTo(PageTarget::Next),
    ];
    pending.reverse();
    while let Some(command) = pending.pop() {
        for event in viewer.handle(command) {
            if let Event::NeedsRender(request) = event {
                let drawn = rasterizer
                    .rasterize(&request.list, request.target)
                    .expect("the CPU backend draws this page");
                pending.push(Command::RenderReady {
                    token: request.token,
                    rendered: Rendered::Raster(drawn),
                });
            }
        }
    }
    let (page_here, raster_here, _) = frame_here(&viewer);
    assert_eq!(page_here, 1);
    assert_eq!(
        differing_bytes(&raster.data, &raster_here.data),
        0,
        "the confined process drew a different page 2"
    );
}

/// The confinement itself, as the worker reports it.
///
/// A property of the machine as much as of the code, and deliberately so: this kernel supports
/// every Landlock right the ruleset asks for and has seccomp-BPF, so anything less than full
/// enforcement here means the confinement stopped being applied — which nothing else would
/// notice, because an unconfined viewer draws exactly the same pages.
#[test]
#[cfg(target_os = "linux")]
fn the_confined_viewer_reports_a_confinement_it_actually_has() {
    let confined = Confined::start().expect("a confined viewer starts");
    let confinement = confined.confinement();
    assert!(
        confinement.is_enforced(),
        "the system-call filter is not in force: {confinement:?}"
    );
    assert_eq!(
        confinement.landlock,
        pdf_sandbox::lockdown::LandlockLevel::Enforced,
        "Landlock is not fully enforced on a kernel that supports it"
    );
    assert_eq!(
        confinement.address_space_limit,
        4 << 30,
        "an interpreter's ceiling is four times a decoder's"
    );
    assert_eq!(confinement.shortfall(), None);
}

/// On Windows the starter lays the interpreter's layers on (ADR 5309): the worker greets with every
/// one of them and the interpreter profile's own ceiling as its job object's.
#[test]
#[cfg(windows)]
fn the_confined_viewer_reports_every_windows_layer_and_its_profile_s_ceiling() {
    let confined = Confined::start().expect("a confined viewer starts");
    let confinement = confined.confinement();
    assert_eq!(
        confinement.system_calls,
        pdf_sandbox::lockdown::SystemCalls::Windows(pdf_sandbox::lockdown::WindowsLayers {
            app_container: true,
            win32k_refused: true,
            restricted_token: true,
            sole_process: true,
        }),
        "every layer, the container where this build directory grants it (ADR 5197)"
    );
    assert_eq!(
        confinement.address_space_limit,
        4 << 30,
        "an interpreter's ceiling is four times a decoder's"
    );
    assert_eq!(confinement.shortfall(), None);
}

/// A panel's worth of a document, asked across the boundary and asked here, on real content.
///
/// **Every panel answer crosses (ADR 0223), checked where it matters.** `protocol`'s unit tests
/// populate every field of every type and round trip it in memory; this one takes what a *document*
/// actually says, sends it through a pipe and a process that cannot open a file, and compares it
/// with what the same document says in this process. Three files rather than one, because no single
/// committed document has an outline, a layer order, an attachment list, a thumbnail, a metadata
/// packet and a structure tree at once — and an encoding is only exercised by an answer that is not
/// empty.
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "eleven answers, each compared against the same answer read in this process; the \
              length is the vocabulary's, and splitting it would hide which of the eleven a \
              failure is in"
)]
fn every_panel_answer_crosses_a_real_document_unchanged() {
    for name in [
        // An outline of 37 visible items, a thumbnail, and an XMP packet.
        "PDF20_AN002-AF.pdf",
        // Two embedded files, §7.11.4's own subject.
        "PDF-Declarations.pdf",
        // An optional content group, and a tagged page: 988 outline items and §14.7's structure.
        "ISO_32000-2_sponsored_EC3.pdf",
    ] {
        let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../doc")
            .join(name);
        let bytes = std::fs::read(&path)
            .unwrap_or_else(|error| panic!("{} is committed: {error}", path.display()));

        let mut confined = Confined::start().expect("a confined viewer starts");
        confined
            .handle(&Command::Resize {
                width: VIEWPORT.0,
                height: VIEWPORT.1,
                scale: 1.0,
            })
            .expect("a resize crosses");
        confined
            .handle(&Command::Open {
                id: DOCUMENT,
                bytes: bytes.clone().into(),
                password: None,
                fragment: None,
            })
            .expect("an open crosses");

        let mut here = Viewer::new(VIEWPORT.0, VIEWPORT.1, 1.0);
        for _ in here.handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        }) {}

        let ask = |confined: &mut Confined, query| {
            confined
                .query(query)
                .unwrap_or_else(|error| panic!("{name}: {query:?} crosses: {error}"))
        };

        // §12.3.3.
        match (
            ask(&mut confined, Query::Outline),
            here.query(Query::Outline),
        ) {
            (Reply::Outline(crossed), Answer::Outline(ours)) => {
                assert_eq!(crossed, ours, "{name}: an outline changed on the way over");
            }
            (Reply::None, Answer::None) => {}
            (crossed, ours) => panic!("{name}: an outline came back as {crossed:?} for {ours:?}"),
        }

        // §8.11.4.3.
        match (ask(&mut confined, Query::Layers), here.query(Query::Layers)) {
            (Reply::Layers(crossed), Answer::Layers(ours)) => {
                assert_eq!(crossed, ours, "{name}: a layer order changed");
            }
            (Reply::None, Answer::None) => {}
            (crossed, ours) => panic!("{name}: layers came back as {crossed:?} for {ours:?}"),
        }

        // §7.11.4, whose stream deliberately stays where it is.
        match (
            ask(&mut confined, Query::Attachments),
            here.query(Query::Attachments),
        ) {
            (Reply::Attachments(crossed), Answer::Attachments(ours)) => {
                assert_eq!(
                    crossed.len(),
                    ours.len(),
                    "{name}: an attachment went missing"
                );
                for (crossed, ours) in crossed.iter().zip(&ours) {
                    assert_eq!(crossed.name, ours.name);
                    assert_eq!(crossed.file_name, ours.file_name);
                    assert_eq!(crossed.description, ours.description);
                    assert_eq!(crossed.media_type, ours.media_type);
                    assert_eq!(crossed.size, ours.size);
                    assert_eq!(crossed.created, ours.created);
                    assert_eq!(crossed.modified, ours.modified);
                    assert_eq!(crossed.checksum, ours.checksum);
                    assert_eq!(crossed.relationship, ours.relationship);
                }
            }
            (Reply::None, Answer::None) => {}
            (crossed, ours) => panic!("{name}: attachments came back as {crossed:?} for {ours:?}"),
        }

        // §12.4.3.
        match (
            ask(&mut confined, Query::Articles),
            here.query(Query::Articles),
        ) {
            (Reply::Articles(crossed), Answer::Articles(ours)) => {
                assert_eq!(crossed, ours, "{name}: an article thread changed");
            }
            (Reply::None, Answer::None) => {}
            (crossed, ours) => panic!("{name}: articles came back as {crossed:?} for {ours:?}"),
        }

        // §12.3.4.
        match (
            ask(&mut confined, Query::Thumbnail(0)),
            here.query(Query::Thumbnail(0)),
        ) {
            (Reply::Thumbnail(crossed), Answer::Thumbnail(ours)) => {
                assert_eq!(crossed, ours, "{name}: a thumbnail changed");
            }
            (Reply::None, Answer::None) => {}
            (crossed, ours) => panic!("{name}: a thumbnail came back as {crossed:?} for {ours:?}"),
        }

        // §14.3.3 and §14.3.2.
        match (
            ask(&mut confined, Query::Properties),
            here.query(Query::Properties),
        ) {
            (
                Reply::Properties {
                    information: crossed,
                    metadata: crossed_metadata,
                },
                Answer::Properties {
                    information: ours,
                    metadata: our_metadata,
                },
            ) => {
                assert_eq!(*crossed, ours, "{name}: the information dictionary changed");
                assert_eq!(
                    crossed_metadata, our_metadata,
                    "{name}: the metadata changed"
                );
            }
            (Reply::None, Answer::None) => {}
            (crossed, ours) => panic!("{name}: properties came back as {crossed:?} for {ours:?}"),
        }

        // Table 29 and Table 147.
        match (
            ask(&mut confined, Query::Opening),
            here.query(Query::Opening),
        ) {
            (Reply::Opening(crossed), Answer::Opening(ours)) => assert_eq!(crossed, ours),
            (crossed, ours) => {
                panic!("{name}: an opening pair came back as {crossed:?} for {ours:?}")
            }
        }
        match (
            ask(&mut confined, Query::Preferences),
            here.query(Query::Preferences),
        ) {
            (Reply::Preferences(crossed), Answer::Preferences(ours)) => assert_eq!(*crossed, ours),
            (crossed, ours) => panic!("{name}: preferences came back as {crossed:?} for {ours:?}"),
        }

        // §12.5.6.14 and §14.7.
        match (ask(&mut confined, Query::Popups), here.query(Query::Popups)) {
            (Reply::Popups(crossed), Answer::Popups(ours)) => assert_eq!(crossed, ours),
            (Reply::None, Answer::None) => {}
            (crossed, ours) => panic!("{name}: popups came back as {crossed:?} for {ours:?}"),
        }
        match (
            ask(&mut confined, Query::AccessibilityTree),
            here.query(Query::AccessibilityTree),
        ) {
            (Reply::Accessibility(crossed), Answer::Accessibility(ours)) => {
                // Page by page, because the two types are the same answer with one side's
                // borrows owned: `Structured` is `PageStructure` across a pipe.
                assert_eq!(crossed.len(), ours.len(), "{name}: a page went missing");
                for (crossed, ours) in crossed.iter().zip(&ours) {
                    assert_eq!(crossed.page, ours.page, "{name}: a page changed");
                    assert_eq!(
                        crossed.nodes, ours.nodes,
                        "{name}: a structure tree changed"
                    );
                    assert_eq!(
                        crossed.widgets, ours.widgets,
                        "{name}: an untagged page's widgets changed"
                    );
                    assert_eq!(
                        crossed.tagging, ours.tagging,
                        "{name}: which answer the tree is changed"
                    );
                    // An untagged page's text is what a person who cannot see it reads, and the
                    // structure crosses with it or a confined window has nothing to say of the
                    // page (ADR 5214).
                    assert_eq!(
                        crossed.drawn, ours.drawn,
                        "{name}: an untagged page's text changed"
                    );
                }
            }
            (Reply::None, Answer::None) => {}
            (crossed, ours) => {
                panic!("{name}: a structure tree came back as {crossed:?} for {ours:?}")
            }
        }

        // §12.3.5: no committed document states one, and `Answer::None` is the answer rather than
        // an absence — so this checks that the *pair* agrees rather than that a collection crossed.
        match (
            ask(&mut confined, Query::Collection),
            here.query(Query::Collection),
        ) {
            (
                Reply::Collection {
                    collection: crossed,
                    initial: crossed_initial,
                    order: crossed_order,
                },
                Answer::Collection {
                    collection: ours,
                    initial: ours_initial,
                    order: ours_order,
                },
            ) => {
                assert_eq!(*crossed, ours);
                assert_eq!(crossed_initial, ours_initial);
                assert_eq!(crossed_order, ours_order);
            }
            (Reply::None, Answer::None) => {}
            (crossed, ours) => panic!("{name}: a collection came back as {crossed:?} for {ours:?}"),
        }

        // And the worker is still there afterwards.
        assert!(matches!(
            confined.query(Query::PageCount),
            Ok(Reply::Count(_))
        ));
    }
}

/// An embedded file listed on one side of this boundary and extracted through the other.
///
/// **The gap `doc/todo/01`'s fifth sweep found in this round's own work.** §7.11.4's stream does
/// not cross with the list — a panel drawing five rows would otherwise pull five payloads — so a
/// host holds Table 45's `/CheckSum` from one message and the bytes from another, and the clause's
/// own rule about the two of them together had no way to be asked. It has one now, and this is it
/// end to end: list, extract, compare.
#[test]
fn an_attachment_is_listed_here_and_checked_against_what_the_worker_extracted() {
    let path: PathBuf =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/PDF-Declarations.pdf");
    let bytes = std::fs::read(&path)
        .unwrap_or_else(|error| panic!("{} is committed: {error}", path.display()));

    let mut confined = Confined::start().expect("a confined viewer starts");
    confined
        .handle(&Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .expect("an open crosses");

    let Reply::Attachments(attachments) = confined
        .query(Query::Attachments)
        .expect("an attachment list crosses")
    else {
        panic!("this document states two embedded files");
    };
    assert_eq!(attachments.len(), 2, "§7.11.4's two files");

    for attachment in &attachments {
        let events = confined
            .handle(&Command::Extract {
                name: attachment.name.clone(),
            })
            .expect("an extraction crosses");
        // `Event::Extracted` names the file by Table 43's `/UF` where it states one — "that is
        // what a person would call it" — and by the tree's key otherwise, so the two names are
        // not the same string and the event is found by being the only one.
        let extracted = events
            .iter()
            .find_map(|event| match event {
                Event::Extracted { name, bytes, .. } => {
                    assert!(
                        *name == attachment.name || Some(name) == attachment.file_name.as_ref(),
                        "an extraction named {name:?}, which is neither of this file's names"
                    );
                    Some(bytes)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("{} comes back: {events:?}", attachment.name));

        // Table 45's `/Size` is "the size of the uncompressed embedded file, in bytes", which is
        // the document's claim; the bytes are the measurement, and here they agree.
        assert_eq!(
            attachment.size,
            Some(i64::try_from(extracted.len()).expect("a file this machine can hold")),
            "{}: /Size against what was decoded",
            attachment.name
        );
        // `None` for a file that states no checksum, which the clause permits and both of these
        // do — so what is under test is that the question can be *asked* from this side at all.
        assert_ne!(
            attachment.checksum_matches(extracted),
            Some(false),
            "{}: the bytes do not match the checksum the file states",
            attachment.name
        );
    }
}

/// §12.7's form, read across the boundary and filled in through it.
///
/// **The twelfth answer, and the one that decides whether a confined host can be a form at all.**
/// Without it a host on this side could place a native tree, a native popover and a native
/// attachment list and then would have to take its text fields, its check boxes and its combo boxes
/// as pixels off the raster. ADR 0235.
///
/// Two properties, and they are separate. **The description crosses unchanged** — every control,
/// every flag, every option and every quadrilateral, compared against the same document read in
/// this process, which is what `every_panel_answer_crosses_a_real_document_unchanged` does for the
/// other eleven. **And an edit built from it works**: the on-state name the confined process
/// answered with is sent back through the same pipe, and the page it draws afterwards is a
/// different page.
#[test]
fn a_form_crosses_the_boundary_and_can_be_filled_in_through_it() {
    let Some(bytes) = corpus_bytes("issue17492.pdf") else {
        return;
    };

    let mut confined = Confined::start().expect("a confined viewer starts");
    confined
        .handle(&Command::Resize {
            width: VIEWPORT.0,
            height: VIEWPORT.1,
            scale: 1.0,
        })
        .expect("a resize crosses");
    confined
        .handle(&Command::Open {
            id: DOCUMENT,
            bytes: bytes.clone().into(),
            password: None,
            fragment: None,
        })
        .expect("an open crosses");

    let mut here = Viewer::new(VIEWPORT.0, VIEWPORT.1, 1.0);
    for _ in here.handle(Command::Open {
        id: DOCUMENT,
        bytes: bytes.into(),
        password: None,
        fragment: None,
    }) {}

    let Reply::Fields(crossed) = confined.query(Query::Fields).expect("a form crosses") else {
        panic!("this document's first page states twelve fields");
    };
    let Answer::Fields(ours) = here.query(Query::Fields) else {
        panic!("and it states them here too");
    };
    assert_eq!(crossed.len(), 12, "§12.7.5's controls, all but a signature");
    assert_eq!(
        crossed, ours,
        "a form changed on the way over: every control, flag, option and quadrilateral"
    );

    // And the edit a host builds out of it. §12.7.5.2.3 keys the appearance dictionary by state
    // and the name is the file's own invention, so this string exists on this side of the pipe
    // only because the answer above carried it.
    let field = crossed
        .iter()
        .find(|field| field.name.qualified == "typeScript")
        .expect("a check box");
    let state = field.widgets[0]
        .on_state
        .clone()
        .expect("§12.7.5.2.3's on state");
    confined
        .handle(&Command::Edit(viewer_core::Edit::SetField {
            field: field.name.qualified.clone(),
            value: pdf_model::view::Entered::Text(state),
        }))
        .expect("an edit crosses");

    let Reply::Fields(after) = confined
        .query(Query::Fields)
        .expect("the form crosses again")
    else {
        panic!("the page still states a form");
    };
    let checked = after
        .iter()
        .find(|field| field.name.qualified == "typeScript")
        .expect("the same check box");
    assert_eq!(
        checked.control,
        pdf_model::form::Control::CheckBox { on: true },
        "the box the host checked is checked"
    );
    assert!(checked.widgets[0].on);
    assert!(
        matches!(confined.query(Query::Dirty), Ok(Reply::Dirty(true))),
        "and the document knows it was edited"
    );
}

/// §12.7.5.4: a confined host selects several items of a list box, and the file says so.
///
/// The transport's half of ADR 0248. `Edit::SetField` carries a *set* of Table 234 `/Opt` indices
/// now, so the wire format carries all three of `Entered`'s shapes — and a confined host that could
/// select one item where an unconfined one selects three would be ADR 0178's failure with a
/// clause's name on it.
#[test]
fn a_confined_host_selects_several_items_of_a_list_box() {
    let Some(bytes) = corpus_bytes("issue17492.pdf") else {
        return;
    };
    let mut confined = Confined::start().expect("the worker starts");
    confined
        .handle(&Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .expect("an open crosses");

    let Reply::Fields(crossed) = confined.query(Query::Fields).expect("a form crosses") else {
        panic!("this document's first page states a form");
    };
    let field = crossed
        .iter()
        .find(|field| field.name.qualified == "databases")
        .expect("Table 233 bit 22's list box");
    let pdf_model::form::Control::Choice(choice) = &field.control else {
        panic!("{:?}", field.control)
    };
    assert!(choice.multi_select, "Table 233 bit 22 crossed");

    confined
        .handle(&Command::Edit(viewer_core::Edit::SetField {
            field: field.name.qualified.clone(),
            value: pdf_model::view::Entered::Chosen(vec![0, 2]),
        }))
        .expect("a selection crosses");

    let Reply::Fields(after) = confined
        .query(Query::Fields)
        .expect("the form crosses again")
    else {
        panic!("the page still states a form");
    };
    let chosen = after
        .iter()
        .find(|field| field.name.qualified == "databases")
        .expect("the same list box");
    let pdf_model::form::Control::Choice(choice) = &chosen.control else {
        panic!("{:?}", chosen.control)
    };
    assert_eq!(choice.selected, vec![0, 2], "both, ascending");
}

/// §12.5.6.6: a confined host draws a text box, types in it, and saves the file.
///
/// **The third consumer, and the one that would silently have less.** A vocabulary that reached
/// `viewer-ui` and the headless harness and not this transport would be a confined host that can
/// read a document and not annotate one, which is ADR 0178's failure exactly. Every message this
/// round added crosses here: the drag, the question that names what it made, the text, and the
/// bytes coming back — and the *pixels* are the proof, because the confined process is what drew
/// them and this process never saw a display list.
#[test]
fn a_free_text_annotation_is_drawn_typed_and_saved_behind_the_filter() {
    let (mut confined, _) = opened();
    let Ok(Reply::Geometry(geometry)) = confined.query(Query::PageGeometry(0)) else {
        panic!("the page in the confined process has a geometry");
    };
    let corner = |across: f32, down: f32| {
        (
            geometry.origin.0 + geometry.page.width * across * geometry.scale,
            geometry.origin.1 + geometry.page.height * down * geometry.scale,
        )
    };
    let (from, to) = (corner(0.2, 0.45), corner(0.8, 0.55));
    confined
        .handle(&Command::Edit(viewer_core::Edit::FreeText {
            from,
            to,
            colour: [1.0, 0.0, 0.0],
        }))
        .expect("a drag crosses");

    let middle = (f32::midpoint(from.0, to.0), f32::midpoint(from.1, to.1));
    let Ok(Reply::FreeText {
        annotation, text, ..
    }) = confined.query(Query::FreeTextAt { at: middle })
    else {
        panic!("the annotation the drag made is under the point");
    };
    assert!(text.is_empty(), "nothing has been typed into it yet");

    confined
        .handle(&Command::Edit(viewer_core::Edit::SetFreeText {
            annotation,
            text: "Reviewed".to_owned(),
        }))
        .expect("the text crosses");
    let Ok(Reply::FreeText { text, .. }) = confined.query(Query::FreeTextAt { at: middle }) else {
        panic!("and it is still there");
    };
    assert_eq!(text, "Reviewed", "read back through the pipe");

    // The pixels, which is what this boundary exists to carry: the confined process interpreted
    // and rasterised the page, and the red is a `/DA` this side never laid out.
    let Ok(Reply::Frame(frames)) = confined.query(Query::Frame) else {
        panic!("the confined process has drawn a frame");
    };
    let [frame] = frames.as_slice() else {
        panic!(
            "a single-page arrangement crosses as one frame: {}",
            frames.len()
        );
    };
    let raster = &pixels(frame);
    let red = raster
        .data
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|pixel| pixel[0] > 150 && pixel[1] < 100 && pixel[2] < 100)
        .count();
    assert!(red > 40, "the text is on the confined frame: {red} pixels");

    // And §7.5.6's update, produced by a process with no filesystem to write it to — which is
    // exactly why the bytes come back rather than being written there.
    let events = confined.handle(&Command::Save).expect("a save crosses");
    let saved = events
        .iter()
        .find_map(|event| match event {
            Event::Saved { bytes, .. } => Some(bytes.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{events:?}"));
    assert!(
        saved.starts_with(&specification_bytes()),
        "§7.5.6 appends, leaving the producer's bytes underneath"
    );
}

/// A document whose images need a codec `pdf-sandbox` would ordinarily confine separately.
///
/// The confined viewer cannot spawn anything — the filter has no `execve` — so it decodes its
/// own images in process, which is ADR 0218's one real trade. This is the test that says the
/// arrangement works rather than dying at the first JBIG2 image.
#[test]
fn a_document_with_a_sandboxed_codec_draws_inside_the_confinement() {
    let Some(bytes) = corpus_bytes("issue12963.pdf") else {
        return;
    };
    let mut confined = Confined::start().expect("a confined viewer starts");
    confined
        .handle(&Command::Resize {
            width: VIEWPORT.0,
            height: VIEWPORT.1,
            scale: 1.0,
        })
        .expect("a resize crosses");
    let events = confined
        .handle(&Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .expect("an open crosses");
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::Opened { .. })),
        "{events:?}"
    );
    let Reply::Frame(frames) = confined.query(Query::Frame).expect("a frame crosses") else {
        panic!("the confined viewer holds the frame it drew");
    };
    let [frame] = frames.as_slice() else {
        panic!(
            "a single-page arrangement crosses as one frame: {}",
            frames.len()
        );
    };
    let raster = &pixels(frame);
    let ink = raster
        .data
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[0] < 200)
        .count();
    assert!(
        ink > 100,
        "the page came back nearly blank: {ink} dark pixels"
    );
}

/// The hostile document, shared with `examples/confined_cancel`.
#[path = "support/amplification.rs"]
mod amplification;

/// How long the hostile document is given to *not* finish before it is cancelled.
///
/// The assertion is one-sided on purpose: this says the work had not finished, which is what
/// makes the cancel that follows a cancel of something. It is two seconds against a page the
/// worker draws in 16.3 s in the `dev` profile this suite builds and 6.9 s in release (measured
/// 2026-10-08), so a machine under load moves it in the safe direction. It is the one draw in this
/// file still timed rather than held: it happens inside the confined worker, which the test
/// reaches only through the document, so [`HeldOpen`] has no way in (ADR 1780).
const UNFINISHED: Duration = Duration::from_secs(2);

/// How long the host waits for its thread back after cancelling.
///
/// Generous — the cancel is a signal and the read unblocks with the pipe, which is microseconds —
/// because what this test is about is the difference between *bounded* and *unbounded*, and a
/// tight bound here would make it a test of the scheduler.
const AFTER_CANCEL: Duration = Duration::from_secs(30);

/// What the thread that opened the hostile document has to say when it comes back.
///
/// Strings and flags rather than the values themselves, because this crosses a channel and what
/// the assertions need is what happened rather than the events that did not arrive.
#[derive(Debug)]
struct Outcome {
    /// Whether the open ended in [`ConfinedError::Cancelled`].
    open_cancelled: bool,
    /// What it ended in, in its own words, for a failure to print.
    open: String,
    /// What [`Confined::is_cancelled`] said afterwards.
    flag: bool,
    /// Whether a question asked after the cancel was refused the same way, without a pipe error.
    later_cancelled: bool,
}

/// **The cancel, end to end: a document that will not finish, and a host that takes control
/// back.**
///
/// Three things are asserted and they are separate claims. The work **had not finished** after
/// [`UNFINISHED`], which is what makes this a cancel of something rather than a race with a fast
/// page. The host thread **came back**, with [`ConfinedError::Cancelled`] rather than a worker
/// that died of something — the distinction a host prints. And the viewer is **finished**: the
/// flag says so and a later question is refused without going near the pipe, because the worker
/// and the document it held are gone. ADR 0241 argues why that last one is the price of a cancel
/// a hostile document cannot decline.
#[test]
fn a_document_that_will_not_finish_is_cancelled_and_the_host_gets_its_thread_back() {
    let bytes = amplification::document(amplification::LEVELS, amplification::BRANCH);
    assert!(
        bytes.len() < 2048,
        "the point is the amplification: {} bytes",
        bytes.len()
    );
    // **The premise, checked rather than assumed.** What this cancels is a *rasterisation*, and
    // since ADR 0640 the confined worker rasterises a page only where the page's pixels are the
    // payload that crosses: a page whose marks are smaller is shipped undrawn, so its drawing is
    // never work this cancel could be about. A level count that slipped under the raster's size
    // would leave this test racing a pipe instead — which is what it did the day the round that
    // stopped the wasted render ran it.
    assert!(
        matches!(
            crosses_as(bytes.clone(), VIEWPORT),
            viewer_confined::Crossing::Raster(_)
        ),
        "the hostile page has to be one the worker draws, or there is nothing to cancel"
    );

    cancels(bytes);
}

/// Opens `bytes` in a confined viewer on a thread of its own, checks that the open has not
/// finished after [`UNFINISHED`], cancels it, and asserts that the host gets its thread back.
fn cancels(bytes: Vec<u8>) {
    let canceller = Canceller::new();
    let mut confined = Confined::start_with(&canceller).expect("a confined viewer starts");
    confined
        .handle(&Command::Resize {
            width: VIEWPORT.0,
            height: VIEWPORT.1,
            scale: 1.0,
        })
        .expect("a resize crosses");

    let (sender, receiver) = std::sync::mpsc::channel();
    let opening = std::thread::spawn(move || {
        let opened = confined.handle(&Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        });
        let outcome = Outcome {
            open_cancelled: matches!(opened, Err(ConfinedError::Cancelled)),
            open: match opened {
                Ok(events) => format!("{events:?}"),
                Err(error) => error.to_string(),
            },
            flag: confined.is_cancelled(),
            later_cancelled: matches!(
                confined.query(Query::PageCount),
                Err(ConfinedError::Cancelled)
            ),
        };
        // The receiver outlives this thread — it is on the stack of the test that spawned it —
        // so a send that fails means the test has already failed for another reason.
        let _ = sender.send(outcome);
    });

    assert!(
        receiver.recv_timeout(UNFINISHED).is_err(),
        "the hostile document finished in {UNFINISHED:?}, so this test cancels nothing"
    );

    let at = Instant::now();
    canceller.cancel();
    let outcome = receiver
        .recv_timeout(AFTER_CANCEL)
        .expect("the host gets its thread back after a cancel");
    let took = at.elapsed();
    opening.join().expect("the opening thread ends");

    assert!(
        outcome.open_cancelled,
        "the open came back as {:?} rather than a cancel",
        outcome.open
    );
    assert!(outcome.flag, "and the viewer says it was cancelled");
    assert!(
        outcome.later_cancelled,
        "a question asked afterwards is refused the same way"
    );
    assert!(
        took < AFTER_CANCEL,
        "the cancel took {took:?}, which is not taking control back"
    );
}

/// **A page whose forms keep nothing and never finish is the person's to stop, and the cancel
/// reaches it** (`doc/questions/A1135`, ADR 4077).
///
/// The fan-out of review 2307's S04 with a leaf that paints: forty levels of `/F Do /F Do` whose
/// last form is `f` with no path. Not one form of it may go unread — the leaf states a painting
/// operator, so `pdf_model` cannot decide from its bytes that it leaves nothing (ADR 4075) — and
/// nothing is kept, so no memory bound ends it either, and no count of operators bounds a page
/// (ADR 4077). It is 2^40 readings: a time problem and nothing else, which the owner's rule gives
/// to the person (ADR 1809). What this asserts is that the person's stop is not one the page
/// can decline — the interpretation, not a rasterisation, is what is cancelled.
#[test]
fn a_page_whose_forms_keep_nothing_and_never_finish_is_cancelled() {
    let bytes = amplification::document_with_leaf(40, 2, "f");
    assert!(
        bytes.len() < 8192,
        "the point is the fan-out: {} bytes",
        bytes.len()
    );
    cancels(bytes);
}

/// Which arm of ADR 0607's payload choice a document's first page takes at a given viewport.
///
/// The same two numbers the confined worker compares, computed in this process: the display list
/// is the interpreter's, and the raster's byte count is the target's pixel count times four. It
/// is what lets a test *check* which arm it is about rather than assume one — and since ADR 0640
/// the two arms differ in more than a payload, because the worker draws the page on only one of
/// them.
fn crosses_as(bytes: Vec<u8>, viewport: (u32, u32)) -> viewer_confined::Crossing {
    let mut viewer = Viewer::new(viewport.0, viewport.1, 1.0);
    let events: Vec<Event> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .collect();
    let request = events
        .iter()
        .find_map(|event| match event {
            Event::NeedsRender(request) => Some(request.clone()),
            _ => None,
        })
        .expect("opening a document asks for its first page");
    let raster = u64::from(request.target.width)
        .saturating_mul(u64::from(request.target.height))
        .saturating_mul(4);
    viewer_confined::wire::crossing(&request.list, raster)
}

/// The window the test below uses, where the amplified page's marks are the smaller payload.
///
/// Larger than [`VIEWPORT`] on purpose: the raster it is compared against grows with the window,
/// so a wider window is what keeps a hundredfold-amplified page on the *marks* arm while making
/// the rasterisation this test says does not happen more expensive, not less.
const WIDE: (u32, u32) = (900, 1200);

/// What the open below is allowed to take, against a page that costs tens of seconds to draw.
///
/// A clock, and honestly so: what is being asserted is a *render that does not happen*, and the
/// difference between happening and not is three orders of magnitude with nothing in between.
/// Measured on this machine in release on one strip: the page draws in **26.5 s** at [`WIDE`],
/// and the open below is an interpretation and a pipe — tens of milliseconds. The worker's pool
/// divides the first by at most the strips ADR 0139's split grants (ADR 1554), and a debug worker,
/// which is what this gate builds, is many times slower on the side being excluded.
const UNDRAWN: Duration = Duration::from_secs(3);

/// **The render that does not happen: a page whose marks cross is never drawn by the worker.**
///
/// ADR 0640, and the whole of what it buys. The same generator the cancel test uses, one level
/// shallower — ten thousand page-covering fills rather than a hundred thousand — which puts the
/// marks under the raster and so on the arm the host draws for itself. Before the round that
/// added `viewer_core::Rendered::Listed` the worker drew this page anyway and threw the pixels
/// away, because the only outcome meaning *no pixels here* was a statement about the whole
/// viewer and would have taken `MAX_PIXELS` off a confined process's raster.
///
/// Two assertions and they are separate claims. The page crosses as **marks**, which is
/// structural — the pixels win the merge in `encode_answer`, so a worker that still drew this
/// page would ship the raster it drew. And the open **returns in milliseconds**, which is the
/// only evidence a test can offer that the drawing did not happen anyway.
#[test]
fn a_page_whose_marks_cross_is_shipped_without_being_drawn() {
    let levels = amplification::LEVELS.saturating_sub(1);
    let bytes = amplification::document(levels, amplification::BRANCH);
    assert!(
        matches!(
            crosses_as(bytes.clone(), WIDE),
            viewer_confined::Crossing::List(_)
        ),
        "this test is about the marks arm, so the page has to take it"
    );

    let mut confined = Confined::start().expect("a confined viewer starts");
    confined
        .handle(&Command::Resize {
            width: WIDE.0,
            height: WIDE.1,
            scale: 1.0,
        })
        .expect("a resize crosses");
    let at = Instant::now();
    confined
        .handle(&Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .expect("an open crosses");
    let Reply::Frame(frames) = confined.query(Query::Frame).expect("a frame crosses") else {
        panic!("the confined viewer holds a frame for the page on the screen");
    };
    let took = at.elapsed();
    let [shown] = frames.as_slice() else {
        panic!("a single-page arrangement crosses as one frame: {frames:?}")
    };
    assert!(
        matches!(shown.payload, viewer_confined::Payload::List { .. }),
        "{} fills are a smaller message than a window's pixels: {shown:?}",
        amplification::fills(levels)
    );
    println!(
        "{} page-covering fills opened, shipped and never drawn in {:.0} ms",
        amplification::fills(levels),
        took.as_secs_f64() * 1e3
    );
    assert!(
        took < UNDRAWN,
        "the worker took {took:?}, which is long enough to have drawn the page it did not send"
    );
}

/// A page zoomed until its whole raster would be past `MAX_PIXELS` crosses as its marks to a host
/// that said it draws such a page from them (`Command::Oversize`, ADR 1944), and is refused by name
/// to one that did not — the worker allocates no raster past the bound either way.
#[test]
fn a_page_past_the_bound_crosses_as_marks_to_a_host_that_draws_them() {
    // 612 × 792 points at 32 pixels a point is 19 584 × 25 344, 496 million pixels.
    let zoom = Command::Zoom {
        zoom: Zoom::Scale(32.0),
        at: None,
    };
    let said_cannot = |events: &[Event]| {
        events.iter().any(|event| {
            matches!(event, Event::Reported { notes, .. }
                if notes.iter().any(|note| note.contains("cannot be drawn at this size")))
        })
    };

    let (mut refusing, _) = opened();
    let events = refusing.handle(&zoom).expect("a zoom crosses");
    assert!(
        said_cannot(&events),
        "a host that holds whole rasters is refused the page: {events:?}"
    );

    let (mut listing, _) = opened();
    listing
        .handle(&Command::Oversize(viewer_core::Oversize::Listed))
        .expect("what a page past the bound is crosses");
    let events = listing.handle(&zoom).expect("a zoom crosses");
    assert!(!said_cannot(&events), "nothing is refused: {events:?}");
    let Reply::Frame(frames) = listing.query(Query::Frame).expect("a frame crosses") else {
        panic!("the confined viewer holds a frame for the page on the screen");
    };
    let [shown] = frames.as_slice() else {
        panic!("a single-page arrangement crosses as one frame: {frames:?}")
    };
    let viewer_confined::Payload::List { target, .. } = &shown.payload else {
        panic!("the page crosses as its marks: {shown:?}");
    };
    assert!(
        u64::from(target.width) * u64::from(target.height) > viewer_core::MAX_PIXELS,
        "at its whole target, which the host draws a window of: {target:?}"
    );
}

/// One letter-sized page painted whole by §8.7.4.5.2's Type 1 shading — a function of position,
/// which the list format carries as a producer resolved at the device's scale and therefore does
/// not carry at all (`Uncodable::DeferredColours`): red rising left to right, green with it.
fn a_page_whose_marks_cannot_cross() -> Vec<u8> {
    a_page_shaded_by("{ pop dup 0 }")
}

/// The same page, its shading's colours the type 4 `function`'s.
fn a_page_shaded_by(function: &str) -> Vec<u8> {
    let contents = "q 0 0 612 792 re W n /Sh0 sh Q\n";
    let page_contents = format!(
        "<< /Length {} >>\nstream\n{contents}endstream",
        contents.len()
    );
    let function = format!(
        "<< /FunctionType 4 /Domain [0 1 0 1] /Range [0 1 0 1 0 1] /Length {} >>\nstream\n\
         {function}\nendstream",
        function.len().saturating_add(1)
    );
    let objects: [&[u8]; 6] = [
        b"<< /Type /Catalog /Pages 2 0 R >>",
        b"<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R \
          /Resources << /Shading << /Sh0 5 0 R >> >> >>",
        page_contents.as_bytes(),
        b"<< /ShadingType 1 /ColorSpace /DeviceRGB /Domain [0 1 0 1] \
          /Matrix [612 0 0 792 0 0] /Function 6 0 R >>",
        function.as_bytes(),
    ];
    assembled(&objects)
}

/// A page of 612 × 792 points drawing a red square of 200 points at its middle, whose marks cross.
fn a_page_whose_marks_cross() -> Vec<u8> {
    let contents = "1 0 0 rg 206 296 200 200 re f\n";
    let page_contents = format!(
        "<< /Length {} >>\nstream\n{contents}endstream",
        contents.len()
    );
    let objects: [&[u8]; 4] = [
        b"<< /Type /Catalog /Pages 2 0 R >>",
        b"<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>",
        page_contents.as_bytes(),
    ];
    assembled(&objects)
}

/// A file of `objects`, numbered from 1 in order, with its cross-reference table and a trailer
/// whose root is the first.
fn assembled(objects: &[&[u8]]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", index.saturating_add(1)).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    let size = objects.len().saturating_add(1);
    out.extend_from_slice(format!("xref\n0 {size}\n0000000000 65535 f \n").as_bytes());
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    out
}

/// A confined viewer at [`VIEWPORT`], told `oversize`, with `bytes` open.
fn opened_at_the_viewport(bytes: Vec<u8>, oversize: viewer_core::Oversize) -> Confined {
    let mut confined = Confined::start().expect("a confined viewer starts");
    for command in [
        Command::Resize {
            width: VIEWPORT.0,
            height: VIEWPORT.1,
            scale: 1.0,
        },
        Command::Oversize(oversize),
        Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        },
    ] {
        confined.handle(&command).expect("the command crosses");
    }
    confined
}

/// The one page a single-page arrangement's frame carries.
fn the_page(confined: &mut Confined) -> viewer_confined::Framed {
    let Reply::Frame(frames) = confined.query(Query::Frame).expect("a frame crosses") else {
        panic!("the confined viewer holds a frame for the page on the screen");
    };
    let [shown]: [viewer_confined::Framed; 1] = frames
        .try_into()
        .unwrap_or_else(|frames| panic!("one page crosses: {frames:?}"));
    shown
}

/// **A page under the bound that crosses as pixels is drawn as its window where the toolkit
/// windows would draw it so** (ADRs 1994, 2016): the shading page at four times its size is 2 448 ×
/// 3 168 pixels, under the bound, and its largest window at this viewport, 750 × 1 050, is a tenth
/// of it, so it crosses as that window and not as the page. At its own size the window would hold
/// the whole page, and it crosses as its raster; and so it does at four times for a host that never
/// said it places a window.
#[test]
fn a_page_under_the_bound_whose_window_is_a_tenth_of_it_crosses_as_its_window() {
    let zoom = |confined: &mut Confined, scale: f32| {
        confined
            .handle(&Command::Zoom {
                zoom: Zoom::Scale(scale),
                at: None,
            })
            .expect("a zoom crosses");
    };
    let mut confined = opened_at_the_viewport(
        a_page_whose_marks_cannot_cross(),
        viewer_core::Oversize::Listed,
    );
    zoom(&mut confined, 1.0);
    let whole = the_page(&mut confined);
    assert!(
        matches!(whole.payload, viewer_confined::Payload::Raster(_)),
        "at its own size the page crosses whole: {whole:?}"
    );
    zoom(&mut confined, 4.0);
    let shown = the_page(&mut confined);
    let viewer_confined::Payload::Window { target, raster, .. } = &shown.payload else {
        panic!("at four times its size the page crosses as its window: {shown:?}");
    };
    assert!(u64::from(target.width) * u64::from(target.height) <= viewer_core::MAX_PIXELS);
    assert!(
        raster.width <= 751 && raster.height <= 1051,
        "a window of {}x{}",
        raster.width,
        raster.height
    );
    let mut refusing = opened_at_the_viewport(
        a_page_whose_marks_cannot_cross(),
        viewer_core::Oversize::Refused,
    );
    zoom(&mut refusing, 4.0);
    let whole = the_page(&mut refusing);
    assert!(
        matches!(whole.payload, viewer_confined::Payload::Raster(_)),
        "to a host that places no window the page crosses whole: {whole:?}"
    );
}

/// **A page that is still what it was is named and not sent** (ADR 10210): over a page that crosses
/// as pixels, and one that crosses as marks, a scroll and a pointer's move cost the pipe a few bytes
/// of the page and give the host the very pixels it held. Counted in bytes: the raster is
/// 1 224 × 1 584 × 4 of them.
#[test]
fn a_scroll_over_a_still_page_does_not_send_it_again() {
    for (bytes, as_marks) in [
        (a_page_whose_marks_cannot_cross(), false),
        (a_page_whose_marks_cross(), true),
    ] {
        let mut confined = opened_at_the_viewport(bytes, viewer_core::Oversize::Refused);
        confined
            .handle(&Command::Zoom {
                zoom: Zoom::Scale(2.0),
                at: None,
            })
            .expect("a zoom crosses");
        let whole = the_page(&mut confined);
        assert_eq!(
            matches!(whole.payload, viewer_confined::Payload::List { .. }),
            as_marks
        );
        assert!(!whole.again);
        if !as_marks {
            assert!(whole.bytes > 1224 * 1584 * 4, "{} bytes", whole.bytes);
        }
        let mut before = whole.origin;
        for command in [
            Command::Scroll { dx: 0.0, dy: 30.0 },
            Command::Scroll { dx: 0.0, dy: 30.0 },
            Command::Pointer {
                at: (40.0, 40.0),
                action: viewer_core::PointerAction::Moved,
            },
        ] {
            let scrolls = matches!(command, Command::Scroll { .. });
            confined.handle(&command).expect("the command crosses");
            let still = the_page(&mut confined);
            assert!(still.again && still.bytes <= 64, "{} bytes", still.bytes);
            assert!(held_already(&whole.payload, &still.payload));
            assert_eq!(still.origin != before, scrolls, "{:?}", still.origin);
            before = still.origin;
        }
        // A second worker is asked by a host that holds nothing of it.
        drop(confined);
        let bytes = if as_marks {
            a_page_whose_marks_cross()
        } else {
            a_page_whose_marks_cannot_cross()
        };
        let mut another = opened_at_the_viewport(bytes, viewer_core::Oversize::Refused);
        assert!(!the_page(&mut another).again);
    }
}

/// Whether `now` is the very pixels or marks `then` was, by identity.
fn held_already(then: &viewer_confined::Payload, now: &viewer_confined::Payload) -> bool {
    use viewer_confined::Payload;
    match (then, now) {
        (Payload::Raster(one), Payload::Raster(two)) => Arc::ptr_eq(one, two),
        (Payload::List { list: one, .. }, Payload::List { list: two, .. }) => Arc::ptr_eq(one, two),
        _ => false,
    }
}

/// **A layer switched off is another page, and it crosses whole** (ADR 10210): §8.11's group holds
/// the page's shading, so with it off the page is blank, and neither switch is answered with the
/// pixels from before it.
#[test]
fn a_layer_switched_is_never_the_page_last_sent() {
    let mut confined = opened_at_the_viewport(a_page_in_a_layer(), viewer_core::Oversize::Refused);
    let on = the_page(&mut confined);
    let mut switch = |on: bool| {
        confined
            .handle(&Command::SetGroup {
                group: pdf_syntax::ObjectId::new(7, 0),
                on,
            })
            .expect("a layer's switch crosses");
        the_page(&mut confined)
    };
    let off = switch(false);
    assert!(!off.again);
    assert!(
        !same_picture(&on, &off),
        "the page without its layer is blank"
    );
    let back = switch(true);
    assert!(!back.again);
    assert!(same_picture(&on, &back));
}

/// **A turn back is answered with the name of the page** (ADR 11198): the marks of the page just left
/// are the ones the host held, and an edit made between is another page's marks and crosses whole.
#[test]
fn a_turn_back_onto_the_page_left_does_not_send_it_again() {
    let mut confined = opened().0;
    let mut turned_to = |to: PageTarget| {
        confined.handle(&Command::GoTo(to)).expect("a turn crosses");
        the_page(&mut confined)
    };
    let one = turned_to(PageTarget::First);
    assert!(matches!(one.payload, viewer_confined::Payload::List { .. }));
    let two = turned_to(PageTarget::Next);
    assert!(!two.again);
    let back = turned_to(PageTarget::Previous);
    assert!(back.again && back.bytes <= 64, "{} bytes", back.bytes);
    assert!(held_already(&one.payload, &back.payload));
    let forth = turned_to(PageTarget::Next);
    assert!(forth.again && held_already(&two.payload, &forth.payload));

    confined
        .handle(&Command::Edit(viewer_core::Edit::Note {
            at: (100.0, 100.0),
            text: "changed".to_owned(),
        }))
        .expect("a note crosses");
    let changed = the_page(&mut confined);
    assert!(!changed.again && !same_picture(&changed, &forth));
}

/// **An edit on a page that crosses as pixels sends the pixels it changed** (ADR 11199), and what the
/// host makes of them is the page as a host that held nothing is sent it.
#[test]
fn an_edit_on_a_page_of_pixels_sends_only_what_it_changed() {
    let note = Command::Edit(viewer_core::Edit::Note {
        at: (100.0, 100.0),
        text: "changed".to_owned(),
    });
    let open = || {
        opened_at_the_viewport(
            a_page_whose_marks_cannot_cross(),
            viewer_core::Oversize::Refused,
        )
    };
    let mut confined = open();
    let before = the_page(&mut confined);
    confined.handle(&note).expect("a note crosses");
    let after = the_page(&mut confined);
    assert!(!after.again && !same_picture(&before, &after));
    assert!(
        after.bytes * 4 < before.bytes,
        "{} of {} bytes",
        after.bytes,
        before.bytes
    );
    let mut fresh = open();
    fresh.handle(&note).expect("a note crosses");
    assert!(same_picture(&after, &the_page(&mut fresh)));
}

/// **A command and everything asked after it are one wait** (ADR 11197), with the answers each question
/// has by itself; an answer is read once and is no other command's; and a question not named is asked.
#[test]
fn what_is_asked_behind_a_command_comes_with_its_answer() {
    let asked = [
        Query::Frame,
        Query::View,
        Query::LinkAt((100.0, 100.0)),
        Query::Fields,
    ];
    let next = Command::GoTo(PageTarget::Next);
    let mut alone = opened().0;
    let mut together = opened().0;
    let waits = |confined: &Confined| confined.traffic().round_trips;

    let before = waits(&together);
    together.ask_behind(&asked).expect("four questions");
    let events = together.handle(&next).expect("a turn crosses");
    let answers = asked.map(|question| together.query(question).expect("an answer"));
    assert_eq!(waits(&together) - before, 1);
    let alike = alone.handle(&next).expect("a turn crosses");
    assert_eq!(format!("{events:?}"), format!("{alike:?}"));
    let singly = asked.map(|question| alone.query(question).expect("an answer"));
    assert_eq!(
        format!("{:?}", &answers[1..]),
        format!("{:?}", &singly[1..])
    );
    let (Reply::Frame(one), Reply::Frame(other)) = (&answers[0], &singly[0]) else {
        panic!("a frame each: {answers:?}");
    };
    assert!(same_picture(&one[0], &other[0]));

    // Read once, and then asked again.
    together.query(Query::View).expect("an answer");
    assert_eq!(waits(&together) - before, 2);

    // The view of the page turned to is not the answer on the page after it.
    together.ask_together(&[Query::View]).expect("a question");
    assert_eq!(waits(&together) - before, 3);
    together.handle(&next).expect("a turn crosses");
    let Ok(Reply::View(view)) = together.query(Query::View) else {
        panic!("a view");
    };
    assert_eq!((view.page, waits(&together) - before), (2, 5));
}

/// Whether two pages crossed alike and are drawn to the same samples.
fn same_picture(one: &viewer_confined::Framed, two: &viewer_confined::Framed) -> bool {
    one.payload == two.payload
}

/// [`a_page_whose_marks_cannot_cross`], its shading in the optional content group of object 7.
fn a_page_in_a_layer() -> Vec<u8> {
    let contents = "/OC /L BDC q 0 0 612 792 re W n /Sh0 sh Q EMC\n";
    let page_contents = format!(
        "<< /Length {} >>\nstream\n{contents}endstream",
        contents.len()
    );
    let objects: [&[u8]; 7] = [
        b"<< /Type /Catalog /Pages 2 0 R /OCProperties << /OCGs [7 0 R] /D << /Order [7 0 R] >> >> >>",
        b"<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R \
          /Resources << /Shading << /Sh0 5 0 R >> /Properties << /L 7 0 R >> >> >>",
        page_contents.as_bytes(),
        b"<< /ShadingType 1 /ColorSpace /DeviceRGB /Domain [0 1 0 1] \
          /Matrix [612 0 0 792 0 0] /Function 6 0 R >>",
        b"<< /FunctionType 4 /Domain [0 1 0 1] /Range [0 1 0 1 0 1] /Length 14 >>\nstream\n\
          { pop dup 0 }\n\nendstream",
        b"<< /Type /OCG /Name (Shade) >>",
    ];
    assembled(&objects)
}

/// **A type 1 grid's fault crosses the pipe after the worker draws the window** (ADR 2946):
/// ISO 32000-2 §7.10.5.3, "It shall be an error for the number of remaining operands to differ
/// from the number of output variables specified by Range". The program leaves two operands for
/// an `x` between a tenth and a fifth against `/Range`'s three, so it errs only where §8.7.4.5.2's
/// grid is evaluated there — inside the window at the page's left edge, and at none of the domain's
/// corners. Opened at four times its size (Annex O's `zoom`), the page crosses as its
/// window, answered `Rendered::Listed` and drawn after the command; the worker's empty
/// `Command::Declined` is where its viewer learns that draw is over, and the fault crosses as one
/// `Event::Reported` with the command's events. A second draw of the window says nothing again.
#[test]
fn a_type_1_grids_fault_crosses_after_a_worker_drawn_window() {
    let is_a_fault = |event: &Event| {
        matches!(event, Event::Reported { page: Some(0), notes, .. }
        if notes.iter().any(|note| {
            note.starts_with("a colour the document works out could not be worked out")
        }))
    };
    let mut confined = Confined::start().expect("a confined viewer starts");
    let mut events = Vec::new();
    for command in [
        Command::Resize {
            width: VIEWPORT.0,
            height: VIEWPORT.1,
            scale: 1.0,
        },
        Command::Oversize(viewer_core::Oversize::Listed),
        Command::Open {
            id: DOCUMENT,
            bytes: a_page_shaded_by(
                "{ pop dup dup 0.1 gt exch 0.2 lt and { pop 1 1 } { dup dup } ifelse }",
            )
            .into(),
            password: None,
            fragment: Some("zoom=400".to_owned()),
        },
    ] {
        events.extend(confined.handle(&command).expect("the command crosses"));
    }
    let shown = the_page(&mut confined);
    assert!(
        matches!(shown.payload, viewer_confined::Payload::Window { .. }),
        "the page crosses as its window: {shown:?}"
    );
    assert_eq!(
        events.iter().filter(|event| is_a_fault(event)).count(),
        1,
        "{events:?}"
    );
    let again = confined
        .handle(&Command::Scroll { dx: 0.0, dy: 400.0 })
        .expect("a scroll crosses");
    assert!(!again.iter().any(is_a_fault), "said once: {again:?}");
}

/// **A page past the bound whose marks cross takes the route its host asks for** (ADR 2017,
/// `doc/questions/A477`): its marks, until the host asks for its window; then the window, from the
/// next command, with nothing encoded; and its marks again from its next render once asked.
#[test]
fn a_page_past_the_bound_whose_marks_cross_takes_the_route_its_host_asks_for() {
    let mut confined =
        opened_at_the_viewport(a_page_whose_marks_cross(), viewer_core::Oversize::Listed);
    let zoom = |confined: &mut Confined, scale: f32| {
        confined
            .handle(&Command::Zoom {
                zoom: Zoom::Scale(scale),
                at: None,
            })
            .expect("a zoom crosses");
    };
    zoom(&mut confined, 32.0);
    let listed = the_page(&mut confined);
    assert!(
        matches!(&listed.payload, viewer_confined::Payload::List { target, .. }
            if u64::from(target.width) * u64::from(target.height) > viewer_core::MAX_PIXELS),
        "the page crosses as its marks: {listed:?}"
    );
    assert!(listed.bytes > 0, "what crossed is counted");
    confined
        .route(0, viewer_confined::Route::Window)
        .expect("a route crosses");
    // Asking moves nothing: the frame is the marks until a command is performed.
    assert!(matches!(
        the_page(&mut confined).payload,
        viewer_confined::Payload::List { .. }
    ));
    confined
        .handle(&Command::Scroll { dx: 0.0, dy: 10.0 })
        .expect("a scroll crosses");
    let windowed = the_page(&mut confined);
    let viewer_confined::Payload::Window { raster, .. } = &windowed.payload else {
        panic!("after the next command the page crosses as its window: {windowed:?}");
    };
    assert!(raster.width <= 751 && raster.height <= 1051);
    // A notch keeps it a window, and draws it again at the new size.
    zoom(&mut confined, 33.0);
    assert!(matches!(
        the_page(&mut confined).payload,
        viewer_confined::Payload::Window { .. }
    ));
    confined
        .route(0, viewer_confined::Route::Marks)
        .expect("a route crosses");
    zoom(&mut confined, 34.0);
    assert!(
        matches!(
            the_page(&mut confined).payload,
            viewer_confined::Payload::List { .. }
        ),
        "asked back, its next render crosses as its marks"
    );
}

/// A page past the bound whose marks cannot cross is drawn by the worker as the window shows it
/// and crosses as that window, where it was refused (ADR 1986); a scroll past the window's margin
/// brings the next one.
#[test]
fn a_page_past_the_bound_whose_marks_cannot_cross_crosses_as_its_window() {
    let mut confined = Confined::start().expect("a confined viewer starts");
    for command in [
        Command::Resize {
            width: VIEWPORT.0,
            height: VIEWPORT.1,
            scale: 1.0,
        },
        Command::Oversize(viewer_core::Oversize::Listed),
        Command::Open {
            id: DOCUMENT,
            bytes: a_page_whose_marks_cannot_cross().into(),
            password: None,
            fragment: None,
        },
    ] {
        confined.handle(&command).expect("the command crosses");
    }
    // 612 × 792 points at 32 pixels a point is 19 584 × 25 344, 496 million pixels.
    let events = confined
        .handle(&Command::Zoom {
            zoom: Zoom::Scale(32.0),
            at: None,
        })
        .expect("a zoom crosses");
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::Reported { notes, .. }
            if notes.iter().any(|note| note.contains("cannot be drawn")))),
        "nothing is refused: {events:?}"
    );
    let window = |confined: &mut Confined| {
        let Reply::Frame(frames) = confined.query(Query::Frame).expect("a frame crosses") else {
            panic!("the confined viewer holds a frame for the page on the screen");
        };
        let [shown] = frames.as_slice() else {
            panic!("a single-page arrangement crosses as one frame: {frames:?}")
        };
        let viewer_confined::Payload::Window {
            target,
            corner,
            raster,
        } = &shown.payload
        else {
            panic!("the page crosses as its window: {shown:?}");
        };
        assert!(u64::from(target.width) * u64::from(target.height) > viewer_core::MAX_PIXELS);
        // The viewport and a quarter of it round it, at most, and a pixel more where the page's
        // corner sits at a fraction of one: the window holds every pixel any part of which shows.
        assert!(
            raster.width <= 751 && raster.height <= 1051,
            "a window of {}x{}",
            raster.width,
            raster.height
        );
        (*corner, raster.clone())
    };
    let (first, raster) = window(&mut confined);
    // The shading drew: red and green rise together and blue is nought, so no pixel is white.
    assert!(
        raster
            .data
            .as_chunks::<4>()
            .0
            .iter()
            .all(|pixel| pixel[2] < 8 && pixel[0].abs_diff(pixel[1]) < 8),
        "the window holds the shading's colours"
    );
    confined
        .handle(&Command::Scroll {
            dx: 0.0,
            dy: 2000.0,
        })
        .expect("a scroll crosses");
    let (second, _) = window(&mut confined);
    assert!(
        second.1 > first.1,
        "a scroll past the margin is drawn again further down: {first:?} then {second:?}"
    );
}

/// How long the drawing thread may take to reach [`HeldOpen`], the mark the test holds.
///
/// Bounded against unbounded, for [`AFTER_CANCEL`]'s reason: before the mark there is the planning
/// pass and the target's allocation, which ADR 0650 section 4 prices in milliseconds, and a draw
/// that never reached the mark is reported by name rather than waited on for ever.
const REACHES_THE_MARK: Duration = Duration::from_secs(30);

/// A mark whose samples are not produced until the test lets them be: **the draw it is part of
/// cannot finish before the test says so, on any machine.**
///
/// Why the draw is held rather than timed. The ten thousand page-covering fills below finish
/// unheld in 0.4 to 0.8 s in release and 1.9 to 2.4 s in debug on this machine, through
/// `CpuRasterizer::new()` as the host makes it (measured 2026-10-08 at a load average of 10 to 24;
/// ADR 1780). So no wait the test could choose establishes a draw in progress: it would be a
/// race, which a quicker machine or a quicker rasteriser loses. A producer the rasteriser calls in
/// the middle of its command loop is the one place this test can stand inside that loop, and
/// `pdf_render::ImageAtDeviceScale` is that producer — `CpuRasterizer::draw_image` asks it for
/// samples while it draws the command that names it.
///
/// It tells the test it has been reached, then waits until [`HeldOpen::release`]. Every strip that
/// draws the mark waits on the same gate, so the hold does not depend on how many strips the
/// machine's count grants.
#[derive(Debug)]
struct HeldOpen {
    /// Told once, by the first strip to ask for samples: the draw is past `rasterize`'s own check
    /// and inside the command loop.
    reached: std::sync::Mutex<Option<std::sync::mpsc::Sender<()>>>,
    /// Whether the test has let the samples be produced, and the waiting strips' wake.
    released: (std::sync::Mutex<bool>, std::sync::Condvar),
}

impl HeldOpen {
    fn new(reached: std::sync::mpsc::Sender<()>) -> Self {
        Self {
            reached: std::sync::Mutex::new(Some(reached)),
            released: (std::sync::Mutex::new(false), std::sync::Condvar::new()),
        }
    }

    /// `list` with this mark in front of its commands.
    ///
    /// Page-covering, so that no strip passes it by as missing its rows, and first, so that every
    /// one of `list`'s commands is still to come when the draw is stopped there. The clip and mask
    /// tables stay where `list`'s commands expect them, because only the commands are moved.
    fn in_front_of(self: &Arc<Self>, list: &pdf_render::DisplayList) -> pdf_render::DisplayList {
        let mut held = list.clone();
        let commands = held.split_off_commands(0);
        let page = held.page_size;
        held.push(pdf_render::Command::Image {
            image: pdf_render::ImageSource::AtDeviceScale(pdf_render::DeferredImage::new(
                Arc::clone(self) as Arc<dyn pdf_render::ImageAtDeviceScale>,
            )),
            transform: pdf_render::Transform::scale(page.width, page.height),
            alpha: 1.0,
            clip: None,
            mask: None,
            blend: pdf_render::BlendMode::Normal,
        });
        for command in commands {
            held.push(command);
        }
        held
    }

    /// Lets every strip waiting at the mark draw it and go on to the next command.
    fn release(&self) {
        let (released, wake) = &self.released;
        *released
            .lock()
            .expect("the gate is never held across a panic") = true;
        wake.notify_all();
    }
}

impl pdf_render::ImageAtDeviceScale for HeldOpen {
    fn samples(&self, _grid: pdf_render::Grid) -> pdf_render::Image {
        if let Some(reached) = self
            .reached
            .lock()
            .expect("the gate is never held across a panic")
            .take()
        {
            // The test may already have given up and dropped its end, and then it is failing for
            // a reason it states itself.
            let _ = reached.send(());
        }
        let (released, wake) = &self.released;
        let mut open = released
            .lock()
            .expect("the gate is never held across a panic");
        while !*open {
            open = wake
                .wait(open)
                .expect("the gate is never held across a panic");
        }
        // One opaque white sample: what it draws is not what this test is about.
        pdf_render::Image {
            width: 1,
            height: 1,
            data: Arc::from(vec![0xFF; 4]),
            interpolate: false,
            sample_alpha: pdf_render::SampleAlpha::Shape,
            layout: pdf_render::SampleLayout::Rgba,
        }
    }

    fn sample_alpha(&self) -> pdf_render::SampleAlpha {
        pdf_render::SampleAlpha::Shape
    }
}

/// How long the drawing thread may take to come back once the interrupt is raised.
///
/// Generous for [`AFTER_CANCEL`]'s reason and one more of its own: the flag is read *between*
/// commands, so the wait includes finishing the command in progress — here [`HeldOpen`]'s
/// page-covering image, once the test lets it go. What is being asserted is bounded against
/// unbounded, and a tight bound here would be a test of the scheduler.
const AFTER_INTERRUPT: Duration = Duration::from_secs(30);

/// **The other half of the cancel, and the half no kill reaches: the host interrupts its own
/// draw.**
///
/// ADR 0650. Since ADR 0633 a page usually crosses this boundary as *marks*, and since ADR 0640
/// the worker does not draw them — so on that arm the expensive thing happens in the **host**,
/// outside the confinement, where `Canceller::cancel` has nothing to end. This is the same
/// document as the cancel test one level shallower, which is what puts it on that arm.
///
/// Four claims, and the last is what makes an interrupt a different object from a cancel. The
/// page crosses as **marks** — checked, never assumed, for the reason the test above states. The
/// host's draw **had not finished** when the interrupt was raised, and that is by construction:
/// the worker's marks are drawn behind [`HeldOpen`], which holds the draw inside its command loop
/// until the interrupt is up, with all ten thousand fills still to come. The drawing thread
/// **came back**, refused by name rather than with a raster. And the confined worker is
/// **untouched**: it was never told, the document is still open, and a question still answers —
/// where a cancel would have taken the worker and the document with it.
#[test]
fn a_host_drawing_marks_that_will_not_finish_interrupts_its_own_draw() {
    let levels = amplification::LEVELS.saturating_sub(1);
    let bytes = amplification::document(levels, amplification::BRANCH);
    assert!(
        matches!(
            crosses_as(bytes.clone(), WIDE),
            viewer_confined::Crossing::List(_)
        ),
        "this test is about the drawing the host owns, so the page has to cross as marks"
    );

    let mut confined = Confined::start().expect("a confined viewer starts");
    confined
        .handle(&Command::Resize {
            width: WIDE.0,
            height: WIDE.1,
            scale: 1.0,
        })
        .expect("a resize crosses");
    confined
        .handle(&Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .expect("an open crosses");
    let Reply::Frame(frames) = confined.query(Query::Frame).expect("a frame crosses") else {
        panic!("the confined viewer holds a frame for the page on the screen");
    };
    let [shown] = frames.as_slice() else {
        panic!("a single-page arrangement crosses as one frame: {frames:?}")
    };
    let viewer_confined::Payload::List { list, target } = &shown.payload else {
        panic!(
            "{} fills are smaller as marks than as pixels: {shown:?}",
            amplification::fills(levels)
        )
    };
    let (reached_sender, reached) = std::sync::mpsc::channel();
    let gate = Arc::new(HeldOpen::new(reached_sender));
    let held_list = gate.in_front_of(list);
    let still_to_come = held_list.commands().len() - 1;
    let target = *target;

    let interrupt = Interrupt::new();
    let for_the_draw = interrupt.clone();
    let (sender, receiver) = std::sync::mpsc::channel();
    let drawing = std::thread::spawn(move || {
        // `new()` because that is how `viewer_host::drawing` makes the host's rasteriser.
        let drawn = CpuRasterizer::new()
            .interruptible(for_the_draw)
            .rasterize(&held_list, target);
        // What happened rather than the value, because a raster does not need to cross a channel
        // for this test to read it: a refusal by name, or the size of the pixels that arrived.
        let _ = sender.send(match drawn {
            Err(refused) => (true, refused.to_string()),
            Ok(raster) => (false, format!("{} B of pixels", raster.data.len())),
        });
    });

    if reached.recv_timeout(REACHES_THE_MARK).is_err() {
        gate.release();
        let said = receiver.recv_timeout(AFTER_INTERRUPT).map(|(_, said)| said);
        panic!("the host's draw never reached the mark it was to be held at: {said:?}");
    }
    assert!(
        matches!(
            receiver.try_recv(),
            Err(std::sync::mpsc::TryRecvError::Empty)
        ),
        "the draw is held at the mark, so it has not answered"
    );

    interrupt.raise();
    let at = Instant::now();
    gate.release();
    let (refused, said) = receiver
        .recv_timeout(AFTER_INTERRUPT)
        .expect("the drawing thread comes back once the interrupt is raised");
    let took = at.elapsed();
    drawing.join().expect("the drawing thread ends");

    assert!(
        refused,
        "the draw came back with {said} rather than a refusal"
    );
    assert!(
        said.contains("interrupted"),
        "and it says which refusal it is: {said}"
    );
    assert!(
        took < AFTER_INTERRUPT,
        "the interrupt took {took:?}, which is not taking the thread back"
    );
    println!(
        "{still_to_come} marks still to come, interrupted {:.3} ms after the held mark was let go",
        took.as_secs_f64() * 1e3
    );

    // The worker never heard about any of this, which is the whole difference from a cancel.
    assert!(
        !confined.is_cancelled(),
        "an interrupt is about one draw in this process, not about the worker"
    );
    assert!(
        matches!(confined.query(Query::PageCount), Ok(Reply::Count(1))),
        "and the document the worker holds is still open"
    );
}

/// A canceller that fires before there is a worker starts nothing at all.
///
/// The hole [`Confined::canceller`] cannot close by itself: `Confined::start` blocks reading the
/// worker's greeting, and a handle taken from the value it returns does not exist while it is
/// blocked. So a canceller can be made first, and this is what it does when it is used first.
#[test]
fn a_cancel_before_the_worker_starts_starts_no_worker() {
    let canceller = Canceller::new();
    canceller.cancel();
    assert!(canceller.is_cancelled());
    assert!(
        matches!(
            Confined::start_with(&canceller),
            Err(ConfinedError::Cancelled)
        ),
        "a cancelled canceller spawns nothing"
    );
}

/// A cancel between two commands is the same answer as one during a page.
///
/// Not a special case in the caller's code, which is the property worth pinning: a host that
/// cancels while nothing is happening gets [`ConfinedError::Cancelled`] from the next call rather
/// than a broken pipe about a process that is gone.
#[test]
fn a_cancelled_viewer_refuses_the_next_command_without_touching_the_pipe() {
    let (mut confined, _events) = opened();
    let canceller = confined.canceller();
    assert!(!canceller.is_cancelled());
    assert!(matches!(
        confined.query(Query::PageCount),
        Ok(Reply::Count(5))
    ));

    canceller.cancel();
    // Twice, because a cancel that has already happened must not become a different answer.
    canceller.cancel();

    assert!(confined.is_cancelled());
    assert!(matches!(
        confined.handle(&Command::GoTo(PageTarget::Next)),
        Err(ConfinedError::Cancelled)
    ));
    assert!(matches!(
        confined.query(Query::PageCount),
        Err(ConfinedError::Cancelled)
    ));
}

/// Names the probe a re-executed test binary should run.
#[cfg(target_os = "linux")]
const PROBE_VARIABLE: &str = "PDF_CONFINED_TEST_PROBE";

/// The probe that asks whether the allocator's arena question can be answered in advance.
#[cfg(target_os = "linux")]
const WARM: &str = "warm";

/// The probe that confines itself as the worker does, under the arena limit its spawner sets,
/// and draws on the pool that builds.
#[cfg(target_os = "linux")]
const WIDE_POOL: &str = "wide-pool";

/// Exit code from a probe whose forbidden operation was refused.
#[cfg(target_os = "linux")]
const REFUSED: i32 = 17;
/// Exit code from a probe whose forbidden operation *succeeded*, which is the failure.
#[cfg(target_os = "linux")]
const ALLOWED: i32 = 18;
/// Exit code from a probe that drew a page, which is what says the profile permits the work.
#[cfg(target_os = "linux")]
const DREW: i32 = 19;

/// The probe that writes one line to standard error after confining itself.
#[cfg(target_os = "linux")]
const SAY: &str = "say";

/// The probe that starts a confined viewer whose worker only says something and leaves.
#[cfg(target_os = "linux")]
const LAST_WORDS: &str = "lastwords";

/// What the stand-in worker writes, and what the host must therefore be able to repeat.
#[cfg(target_os = "linux")]
const SAID: &str = "a stand-in worker with something to say";

/// **`RLIMIT_FSIZE` is 0, so a confined worker whose standard error is a *file* cannot explain
/// itself — it is killed by `SIGXFSZ` before a character is written.**
///
/// The finding that moved the worker's standard error from an inherited descriptor to a pipe
/// (ADR 0597), and the reason it is a test rather than a sentence: the descriptor a worker
/// inherits is the *host's*, and a logged deployment's standard error is a file. Measured on the
/// real worker first — the same 2.1 GB document gives `killed by signal 6` and libstd's
/// allocation message with a pipe, and `killed by signal 25` and total silence with a file — and
/// pinned here on the mechanism itself, which is one write and needs no bomb.
///
/// A pipe is not a file and `RLIMIT_FSIZE` does not apply to one, which is the whole of the fix
/// and is the second half of this test.
#[test]
#[cfg(target_os = "linux")]
fn a_confined_worker_cannot_write_a_diagnostic_to_a_file() {
    use std::os::unix::process::ExitStatusExt as _;

    let path =
        std::env::temp_dir().join(format!("pdf-view-worker-says-{}.txt", std::process::id()));
    let file = std::fs::File::create(&path).expect("a place for the worker to write");
    let to_a_file = std::process::Command::new(
        std::env::current_exe().expect("a test binary knows where it is"),
    )
    // `--nocapture` because the whole subject is a write reaching *file descriptor 2*: the
    // harness captures a test's standard error into a buffer by default, and a probe writing
    // into a buffer would prove nothing about a file.
    .args(["--exact", "confined_probe", "--test-threads=1", "--nocapture"])
    .env(PROBE_VARIABLE, SAY)
    .stdout(std::process::Stdio::null())
    .stderr(file)
    .status()
    .expect("the probe runs");
    let written = std::fs::read(&path).expect("the file is readable");
    let _ = std::fs::remove_file(&path);

    assert_eq!(
        to_a_file.signal(),
        Some(libc::SIGXFSZ),
        "a confined process writing a diagnostic to a file was expected to be killed by \
         RLIMIT_FSIZE, and instead ended {to_a_file:?}"
    );
    assert!(
        written.is_empty(),
        "it was killed and still wrote {} byte(s)",
        written.len()
    );

    // The same probe with a pipe in place of the file, which is what `Confined` now gives it.
    let to_a_pipe = std::process::Command::new(
        std::env::current_exe().expect("a test binary knows where it is"),
    )
    // `--nocapture` because the whole subject is a write reaching *file descriptor 2*: the
    // harness captures a test's standard error into a buffer by default, and a probe writing
    // into a buffer would prove nothing about a file.
    .args(["--exact", "confined_probe", "--test-threads=1", "--nocapture"])
    .env(PROBE_VARIABLE, SAY)
    .output()
    .expect("the probe runs");
    assert_eq!(
        to_a_pipe.status.code(),
        Some(ALLOWED),
        "a confined process could not write a diagnostic to a pipe either: {:?}",
        to_a_pipe.status
    );
    assert!(
        String::from_utf8_lossy(&to_a_pipe.stderr).contains(SAID),
        "the diagnostic did not arrive: {:?}",
        String::from_utf8_lossy(&to_a_pipe.stderr)
    );
}

/// **A worker that stops with something to say says it to the host, not only to a terminal.**
///
/// `doc/todo/15`'s first defect in the case no bound can prevent: an allocation the ceiling
/// refuses aborts the process, and what the host used to get was a signal number. The worker's own
/// last line is now carried in [`ConfinedError::WorkerDied`], so a host has a sentence to show.
///
/// The stand-in worker is a script rather than the real one because what is being tested is the
/// *carrying*: a real ceiling breach needs a document larger than the confinement, and a test that
/// allocated one and a half gibibytes to check a string would be paying for the wrong thing. The
/// breach itself is measured in ADR 0597.
///
/// It runs in a child because [`viewer_confined::WORKER_PATH_VARIABLE`] is read from the process
/// environment, and setting one of those in a running program is `unsafe` in this edition.
#[test]
#[cfg(target_os = "linux")]
fn a_worker_that_dies_saying_something_says_it_to_the_host() {
    let script = std::env::temp_dir().join(format!("stand-in-worker-{}.sh", std::process::id()));
    std::fs::write(&script, format!("#!/bin/sh\necho '{SAID}' >&2\nexit 3\n"))
        .expect("a stand-in worker is writable");
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755))
            .expect("a stand-in worker is runnable");
    }

    let probe = std::process::Command::new(
        std::env::current_exe().expect("a test binary knows where it is"),
    )
    .args([
        "--exact",
        "confined_probe",
        "--test-threads=1",
        "--nocapture",
    ])
    .env(PROBE_VARIABLE, LAST_WORDS)
    .env(viewer_confined::WORKER_PATH_VARIABLE, &script)
    .output()
    .expect("the probe runs");
    let _ = std::fs::remove_file(&script);

    assert_eq!(
        probe.status.code(),
        Some(ALLOWED),
        "the host did not repeat what its worker said; it printed {:?}",
        String::from_utf8_lossy(&probe.stdout)
    );
}

#[test]
#[cfg(target_os = "linux")]
fn a_confined_interpreter_cannot_open_a_file() {
    let status = run_probe("open");
    assert_ne!(
        status.code(),
        Some(ALLOWED),
        "a confined interpreter read a file it should not have been able to name"
    );
    assert!(
        refused(status),
        "expected the open to be refused or the process killed, got {status:?}"
    );
}

#[test]
#[cfg(target_os = "linux")]
fn a_confined_interpreter_cannot_reach_the_network() {
    let status = run_probe("socket");
    assert_ne!(
        status.code(),
        Some(ALLOWED),
        "a confined interpreter opened a socket"
    );
    assert!(
        refused(status),
        "expected the socket to be refused or the process killed, got {status:?}"
    );
}

/// A confined interpreter can stand in for a font it cannot look up.
///
/// **The defect this is about was found in `pdf-vfs`'s corpus walk and is the viewer's too**
/// (ADR 0870): a page naming a face the machine has and the document does not embed
/// sends `pdf_font::substitute` walking `/usr/share/fonts`, and `read_dir` is `openat`, which is
/// off the allow-list. `SECCOMP_RET_KILL_PROCESS` does not hand back the `Err` that code is
/// written to shrug off — it ends the worker, and the viewer loses the page rather than a glyph.
/// Four of the first sixty corpus documents that walk read do exactly this.
///
/// So `viewer_confined::confine` states, before the confinement, that this process has no machine
/// fonts; substitution then answers from the compiled-in faces, which
/// `pdf_font::substitute::find` guarantees never fails, and §9.10.2's coverage note is what says
/// a glyph is missing. Calibrated: with that line commented out, this probe is killed by `SIGSYS`.
#[test]
#[cfg(target_os = "linux")]
fn a_confined_interpreter_can_stand_in_for_a_font_it_cannot_look_up() {
    let status = run_probe("substitute");
    assert_eq!(
        status.code(),
        Some(ALLOWED),
        "a confined interpreter could not substitute a font: {status:?} — a `SIGSYS` here is the \
         walk over the machine's font directories"
    );
}

/// A confined interpreter cannot start another program.
///
/// The one that makes the interpreter profile's extra system calls defensible: it permits a
/// *thread* and this says it does not permit a *program*. Without it, "we allowed `clone`" would
/// be a claim about a list rather than about the kernel.
#[test]
#[cfg(target_os = "linux")]
fn a_confined_interpreter_cannot_start_a_program() {
    let status = run_probe("spawn");
    assert_ne!(
        status.code(),
        Some(ALLOWED),
        "a confined interpreter started another program"
    );
    assert!(
        refused(status),
        "expected the spawn to be refused or the process killed, got {status:?}"
    );
}

/// A confined interpreter can read a descriptor it was handed, where the file's offsets point.
///
/// The one system call ADR 0812 admitted for the document — `pread64` — proved against the
/// kernel rather than against the list: a file opened *before* the confinement is read at an
/// offset behind it. The next test is this one's other half.
#[test]
#[cfg(target_os = "linux")]
fn a_confined_interpreter_can_read_a_descriptor_it_holds_where_its_offsets_point() {
    let status = run_probe("pread");
    assert_eq!(
        status.code(),
        Some(ALLOWED),
        "a confined interpreter could not read a descriptor it holds: {status:?}"
    );
}

/// And it cannot ask the file system about that descriptor.
///
/// `fstat` is not on the allow-list, and that is the whole of what keeps a descriptor to one
/// file from being a file system: `statx` takes a path, so admitting it for the document would
/// let a confined process ask whether any file exists. The length crosses beside the descriptor
/// instead. **This is the test that fails if somebody admits `statx` "for the file's length"**,
/// and it is here so that the shape of the filter is pinned rather than described.
#[test]
#[cfg(target_os = "linux")]
fn a_confined_interpreter_cannot_stat_a_descriptor_it_holds() {
    let status = run_probe("fstat");
    assert_ne!(
        status.code(),
        Some(ALLOWED),
        "a confined interpreter asked the file system about a descriptor and was answered"
    );
    assert!(
        refused(status),
        "expected the stat to be refused or the process killed, got {status:?}"
    );
}

/// And it *can* give a descriptor back, which is one system call and was not on the list.
///
/// **The positive half of ADR 0888.** `std::os::fd::OwnedFd::drop` asks `fcntl(fd, F_GETFD)`
/// before `close`, under `core::ub_checks::check_library_ub()`, so a worker handed a descriptor
/// per document (ADR 0812) could not close one in any build with library-UB checks on — a release
/// build survived and every debug build died, which is the worst shape a defect can take
/// (trap 32). The rule admitted for it is narrowed by argument to that one command.
///
/// The probe asks the question **explicitly** rather than by dropping a handle, and that is
/// deliberate: `OwnedFd::drop` issues the call only where those checks are compiled in, so a probe
/// written as a `drop` would pass by doing nothing under `--profile gates`, which inherits
/// `release`. `a_document_closed_in_the_confined_process_leaves_a_worker_that_still_answers` is
/// the end-to-end half and is the one that runs in the profile where the check is on.
#[test]
#[cfg(target_os = "linux")]
fn a_confined_interpreter_can_close_a_descriptor_it_was_handed() {
    let status = run_probe("fcntl-getfd");
    assert_eq!(
        status.code(),
        Some(ALLOWED),
        "a confined interpreter could not ask `F_GETFD` about a descriptor it holds, so it \
         cannot close one either: {status:?}"
    );
}

/// And it cannot use the *same system call* to change that descriptor.
///
/// **This is what makes ADR 0888's rule a narrowing rather than a permission**, and it is the test
/// that fails if somebody ever writes `libc::SYS_fcntl` into
/// `PERMITTED_INTERPRETER_EXTRA` alongside the others. `F_SETFD` is the command next to the one
/// admitted — it writes the close-on-exec flag — and the filter's condition is on the command
/// argument, so this call reaches the mismatch action and the kill, exactly as every `fcntl` did
/// before the rule existed.
#[test]
#[cfg(target_os = "linux")]
fn a_confined_interpreter_cannot_set_a_descriptors_flags() {
    let status = run_probe("fcntl-setfd");
    assert_ne!(
        status.code(),
        Some(ALLOWED),
        "a confined interpreter changed a descriptor's flags, so `fcntl` is permitted for more \
         than the one command ADR 0888 narrowed it to"
    );
    assert!(
        refused(status),
        "expected `F_SETFD` to be refused or the process killed, got {status:?}"
    );
}

/// And it cannot use it to *manufacture* a descriptor.
///
/// The second forbidden command, and the one that would matter: `F_DUPFD_CLOEXEC` is how a
/// process makes a new descriptor out of one it holds, which is the only thing in `fcntl`'s
/// dispatch table that creates anything. It is what `std::fs::File::try_clone` issues on Linux, so
/// the probe is written as the ordinary safe operation a future round would reach for rather than
/// as a raw command number — and a standard library that changed it to `dup3` would still be
/// killed, because that is on no list either.
#[test]
#[cfg(target_os = "linux")]
fn a_confined_interpreter_cannot_duplicate_a_descriptor_it_holds() {
    let status = run_probe("fcntl-dupfd");
    assert_ne!(
        status.code(),
        Some(ALLOWED),
        "a confined interpreter duplicated a descriptor it holds"
    );
    assert!(
        refused(status),
        "expected the duplication to be refused or the process killed, got {status:?}"
    );
}

/// And it *can* still interpret and draw a page.
///
/// The other half of the previous three: a filter that refused everything would pass them all and
/// be useless. This one confines the process and then does the work, which is what the profile's
/// four extra system calls are for — a rasterising thread needs every one of them. Started with no
/// arena limit, as this test binary is, the pool is one thread.
#[test]
#[cfg(target_os = "linux")]
fn a_confined_interpreter_can_still_draw_a_page() {
    let status = run_probe("draw");
    assert_eq!(
        status.code(),
        Some(DREW),
        "a confined interpreter could not draw a page: {status:?}"
    );
}

/// **The measurement `doc/todo/34`'s item 4 asked for, kept runnable.**
///
/// The confined worker rasterises on one thread because `glibc`'s allocator sizes its arena count
/// from `__get_nprocs`, which reads `/sys/devices/system/cpu/online` — an `openat` the filter
/// kills for, on a thread's first allocation (ADR 0218 section 2). One of the two candidate answers is to
/// build the pool *before* seccomp with a `start_handler` that allocates, so that the question is
/// asked while it can still be answered; and `doc/todo/34` says of it that "it rests on the
/// allocator not asking again later, which is a claim about `glibc` internals — write it down as
/// one, or measure it".
///
/// **This measures it**, and it is a *precondition* rather than the arrangement this crate ships:
/// a pool warmed first has the seccomp filter (it is installed with `TSYNC`) and **not** the
/// Landlock domain, which `landlock_restrict_self` gives only to the calling thread and its
/// future children (ADR 0241). [`viewer_confined::confine`] builds its pool after the confinement
/// instead, as wide as the machine where the arena count is limited, which
/// [`a_pool_built_inside_the_confinement_under_an_arena_limit_draws_on_every_thread`] pins
/// (ADR 1554).
///
/// What the probe does: 24 threads warmed before the filter, the filter, a real page drawn on 24
/// strips, and then twenty rounds of four-mebibyte allocations broadcast to every one of them —
/// because the question is asked on a *later* allocation, not the first. `strace` counts 25
/// `clone3` before the filter, none after, and no `openat` at all after it.
#[test]
#[cfg(target_os = "linux")]
fn an_allocator_warmed_before_the_filter_does_not_ask_the_kernel_again() {
    let status = run_probe(WARM);
    assert_eq!(
        status.code(),
        Some(DREW),
        "a pool warmed before the confinement could not draw behind it: {status:?} — if this is \
         SIGSYS, the allocator asked again and `doc/todo/34`'s first candidate is dead"
    );
}

/// The `warm` probe's body: a thread pool warmed *before* the confinement, then the work.
///
/// Separate from [`confined_probe`]'s match because it has to run before
/// [`viewer_confined::confine`] rather than after it, and the order is the whole subject. Never
/// returns.
#[cfg(target_os = "linux")]
fn warm_then_confine(bytes: Vec<u8>) -> ! {
    // The confined process cannot spawn a decoder, exactly as `worker::confine` arranges.
    pdf_sandbox::set_isolation(pdf_sandbox::Isolation::InProcess);

    // Asked here for the same reason `worker::confine` asks it here: it reads `/proc/self/cgroup`.
    let threads = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .start_handler(|_| allocate())
        .build_global()
        .expect("a thread pool");
    // `build_global` is not enough on its own to be sure every thread has run its handler, so
    // every thread is made to do something before the filter goes on.
    rayon::broadcast(|_| allocate());

    let confinement = pdf_sandbox::lockdown::apply_for(pdf_sandbox::lockdown::Profile::Interpreter)
        .expect("a probe that cannot confine itself proves nothing");
    assert!(confinement.is_enforced(), "{confinement:?}");

    let mut viewer = Viewer::new(VIEWPORT.0, VIEWPORT.1, 1.0);
    let mut rasterizer =
        CpuRasterizer::new().with_strips(u32::try_from(threads).unwrap_or(u32::MAX));
    let mut drew = false;
    for event in viewer.handle(Command::Open {
        id: DOCUMENT,
        bytes: bytes.into(),
        password: None,
        fragment: None,
    }) {
        if let Event::NeedsRender(request) = event
            && rasterizer.rasterize(&request.list, request.target).is_ok()
        {
            drew = true;
        }
    }

    // And then far more allocation than the page needed, on every thread, because `arena_get2`
    // asks `__get_nprocs` only once `narenas > mp_.arena_test` — so a page that happened not to
    // cross that threshold would prove nothing.
    for _ in 0..20 {
        rayon::broadcast(|_| {
            let more: Vec<u8> = vec![3u8; 4 << 20];
            std::hint::black_box(more.len());
        });
    }

    std::process::exit(if drew { DREW } else { REFUSED });
}

/// One allocation large enough that the allocator has to go to the operating system for it.
#[cfg(target_os = "linux")]
fn allocate() {
    let warm: Vec<u8> = vec![7u8; 1 << 20];
    std::hint::black_box(warm.len());
}

/// **The arrangement the worker ships**: confined first, then a pool as wide as the machine, under
/// the `MALLOC_ARENA_MAX` its spawner sets (ADR 1554).
///
/// The probe is started with that variable, as `confined_transport::Host::start` starts every
/// worker, calls [`viewer_confined::confine`] — which therefore builds the pool after the filter
/// and the Landlock domain, so that every thread inherits both — draws a page on that many strips
/// and then broadcasts twenty rounds of four-mebibyte allocations to every thread, because the
/// allocator's question is asked on a later allocation and not the first. A pool whose threads
/// asked it would be killed with `SIGSYS` here.
#[test]
#[cfg(target_os = "linux")]
fn a_pool_built_inside_the_confinement_under_an_arena_limit_draws_on_every_thread() {
    let status = std::process::Command::new(
        std::env::current_exe().expect("a test binary knows where it is"),
    )
    .args(["--exact", "confined_probe", "--test-threads=1"])
    .env(PROBE_VARIABLE, WIDE_POOL)
    .env("MALLOC_ARENA_MAX", "1")
    .output()
    .expect("the probe runs")
    .status;
    assert_eq!(
        status.code(),
        Some(DREW),
        "a pool built inside the confinement could not draw: {status:?}"
    );
}

/// Whether a probe was stopped rather than served.
///
/// Two outcomes count. `SIGSYS` is the seccomp filter firing, which is what happens when the
/// system call is not on the allow-list at all. A clean `REFUSED` exit is the operation having
/// failed for a reason the confinement caused before the call could be made. Both are the
/// confinement working; only `ALLOWED` is not.
#[cfg(target_os = "linux")]
fn refused(status: std::process::ExitStatus) -> bool {
    use std::os::unix::process::ExitStatusExt as _;
    status.signal() == Some(libc::SIGSYS) || status.code() == Some(REFUSED)
}

/// Runs one probe in a fresh child and waits for it.
///
/// The child is this same test binary, re-executed with a filter that selects the one test
/// below. Confinement cannot be tested in the process doing the testing: it is irreversible and
/// process-wide, so the first thing it would break is the test harness.
#[cfg(target_os = "linux")]
fn run_probe(probe: &str) -> std::process::ExitStatus {
    std::process::Command::new(std::env::current_exe().expect("a test binary knows where it is"))
        .args(["--exact", "confined_probe", "--test-threads=1"])
        .env(PROBE_VARIABLE, probe)
        .output()
        .expect("the probe runs")
        .status
}

/// The child half of the four confinement tests, and not a test of anything by itself.
///
/// Run normally it does nothing, because the variable is unset. Run by [`run_probe`] it confines
/// itself with the *interpreter* profile and then attempts the thing in question, reporting the
/// answer as an exit code — the only channel it has left.
#[test]
#[cfg(target_os = "linux")]
fn confined_probe() {
    let Ok(probe) = std::env::var(PROBE_VARIABLE) else {
        return;
    };

    // Read before the confinement, because a confined process has no filesystem — which is the
    // whole reason a document reaches the real worker inside a command: as bytes, or as a
    // descriptor the host opened. The open handle beside the bytes is the second of those, for
    // the two probes about what a confined process may do with one.
    let bytes = specification_bytes();
    let handle = std::fs::File::open(specification_path()).expect("the committed document opens");

    // The one probe that must run *before* `confine()`, because what it is about is the order.
    if probe == WARM {
        warm_then_confine(bytes);
    }

    // And one that must run before it for a plainer reason: it *spawns* a worker, which is the
    // one thing the interpreter profile permits nothing to do.
    if probe == LAST_WORDS {
        let said = match Confined::start() {
            Ok(_) => String::from("the stand-in worker greeted the host, which it cannot do"),
            Err(error) => error.to_string(),
        };
        println!("{said}");
        std::process::exit(if said.contains(SAID) {
            ALLOWED
        } else {
            REFUSED
        });
    }

    // Asked before the confinement, which would kill a process asking it: it reads a file.
    let machine = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    let limits =
        viewer_confined::confine().expect("a probe that cannot confine itself proves nothing");
    let strips = limits.strips;

    let permitted = match probe.as_str() {
        // `/proc/self/maps` rather than anything under `/etc`, because it is guaranteed to exist
        // and to be readable by this user: a failure here has to be the confinement.
        "open" => std::fs::File::open("/proc/self/maps").is_ok(),
        // One positional read of the header, which is `pread64` and nothing else; the answer is
        // checked so that a read that returned nothing would not count as permitted.
        "pread" => {
            use std::os::unix::fs::FileExt as _;
            let mut header = [0u8; 5];
            handle
                .read_at(&mut header, 0)
                .is_ok_and(|read| read == 5 && &header == b"%PDF-")
        }
        "fstat" => handle.metadata().is_ok(),
        // The one `fcntl` command ADR 0888 admits, asked directly so that it is issued whatever
        // the profile's library-UB checks are set to. `OwnedFd::drop` asks exactly this.
        "fcntl-getfd" => rustix::io::fcntl_getfd(&handle).is_ok(),
        // The command beside it, which must still be a kill. Writing back the flags the call
        // above would have read is the smallest possible widening and is therefore the one worth
        // pinning: nothing about this process changes if it succeeds, and everything about the
        // rule does.
        "fcntl-setfd" => rustix::io::fcntl_setfd(&handle, rustix::io::FdFlags::CLOEXEC).is_ok(),
        // And the command that would make a descriptor: `File::try_clone` is `F_DUPFD_CLOEXEC`
        // here.
        "fcntl-dupfd" => handle.try_clone().is_ok(),
        // A `/BaseFont` that is *not* one of ISO 32000-2 §9.6.2.2's fourteen, so the answer is
        // looked for on the machine before the compiled-in faces — which is the path that reads a
        // directory.
        "substitute" => {
            let (face, _) = pdf_font::substitute::find(pdf_font::substitute::Request {
                family: pdf_font::substitute::Family::Serif,
                bold: false,
                italic: false,
                standard: false,
            });
            !face.is_empty() && !pdf_font::substitute::machine_fonts()
        }
        "socket" => std::net::UdpSocket::bind("127.0.0.1:0").is_ok(),
        "spawn" => std::process::Command::new("/bin/true").status().is_ok(),
        // Writing one line to whatever standard error the parent handed over. With a file it
        // never returns — `RLIMIT_FSIZE` is 0 and the write raises `SIGXFSZ` — and with a pipe it
        // does, which is the pair the caller asserts.
        "say" => {
            eprintln!("{SAID}");
            true
        }
        // The pool is as wide as the machine because the arena count is limited; one strip would
        // be a probe of the one-thread arrangement instead.
        WIDE_POOL if u32::try_from(machine).is_ok_and(|machine| strips != machine) => {
            std::process::exit(REFUSED)
        }
        WIDE_POOL => {
            let mut viewer = Viewer::new(VIEWPORT.0, VIEWPORT.1, 1.0);
            let mut rasterizer = CpuRasterizer::new().with_strips(strips);
            let mut drew = false;
            for event in viewer.handle(Command::Open {
                id: DOCUMENT,
                bytes: bytes.into(),
                password: None,
                fragment: None,
            }) {
                if let Event::NeedsRender(request) = event
                    && rasterizer.rasterize(&request.list, request.target).is_ok()
                {
                    drew = true;
                }
            }
            for _ in 0..20 {
                rayon::broadcast(|_| {
                    let more: Vec<u8> = vec![3u8; 4 << 20];
                    std::hint::black_box(more.len());
                });
            }
            std::process::exit(if drew { DREW } else { REFUSED });
        }
        "draw" => {
            let mut viewer = Viewer::new(VIEWPORT.0, VIEWPORT.1, 1.0);
            let mut rasterizer = CpuRasterizer::new().with_strips(strips);
            let mut drew = false;
            for event in viewer.handle(Command::Open {
                id: DOCUMENT,
                bytes: bytes.into(),
                password: None,
                fragment: None,
            }) {
                if let Event::NeedsRender(request) = event
                    && rasterizer.rasterize(&request.list, request.target).is_ok()
                {
                    drew = true;
                }
            }
            std::process::exit(if drew { DREW } else { REFUSED });
        }
        other => panic!("no probe named {other}"),
    };

    std::process::exit(if permitted { ALLOWED } else { REFUSED });
}

/// Every first page of a handful of real documents, written down and read back unchanged.
///
/// ADR 0607 decided that a display list is what crosses this boundary once the window is on it.
/// This is that codec against the artefact it exists for — a page `pdf_model::interpret`
/// produced, rather than a fixture built to suit the encoder. `DisplayList`'s own `PartialEq`
/// compares both tables, every command and the clip index, so the assertion is exact.
///
/// The documents are the committed one plus whatever of the corpus is checked out; a corpus that
/// is not there says so rather than passing in silence.
#[test]
fn a_real_pages_display_list_survives_the_round_trip() {
    let mut pages = vec![("PDF20_AN001-BPC.pdf".to_owned(), specification_bytes())];
    for name in [
        "issue17492.pdf",
        "issue12963.pdf",
        "alphatrans.pdf",
        "issue7891_bc0.pdf",
    ] {
        if let Some(bytes) = corpus_bytes(name) {
            pages.push((name.to_owned(), bytes));
        }
    }
    if pages.len() == 1 {
        eprintln!("only the committed document: doc/pdf.js is not checked out");
    }

    for (name, bytes) in pages {
        let document = pdf_syntax::Document::open(bytes)
            .unwrap_or_else(|error| panic!("{name} opens: {error}"));
        let page = pdf_model::Pages::new(&document)
            .get(0)
            .unwrap_or_else(|| panic!("{name} has a first page"));
        let list = pdf_model::interpret(&document, &page).display_list;

        let encoded = match viewer_confined::wire::encode_display_list(&list) {
            Ok(encoded) => encoded,
            // The two deferred producers ADR 0607 leaves to the raster arm. Named rather than
            // skipped in silence: a refusal is a payload choice and this says which page made it.
            Err(refusal) => {
                eprintln!("{name}: crosses as pixels — {refusal}");
                continue;
            }
        };
        let back = viewer_confined::wire::display_list(&encoded)
            .unwrap_or_else(|error| panic!("{name}'s list decodes: {error}"));
        assert_eq!(back, list, "{name}'s list changed on the way across");
    }
}

/// And the page it draws is the same page, to the byte.
///
/// The stronger half of the test above and the one trap 1 asks for: two lists comparing equal is
/// an assertion about a data structure, and what a reader sees is pixels. The host under ADR
/// 0607 rasterises a list it did not interpret, so this rasterises the decoded list with the
/// same backend and the same target as the original and compares the samples.
#[test]
fn a_page_drawn_from_a_decoded_list_is_the_page_that_was_sent() {
    let document = pdf_syntax::Document::open(specification_bytes()).expect("the committed note");
    let page = pdf_model::Pages::new(&document)
        .get(0)
        .expect("the committed note has a first page");
    let list = pdf_model::interpret(&document, &page).display_list;

    let encoded = viewer_confined::wire::encode_display_list(&list).expect("a codable page");
    let back = viewer_confined::wire::display_list(&encoded).expect("what this build wrote");

    let target =
        pdf_render::TargetSpec::for_page(&list, 1.0, 1 << 26).expect("a page-sized target");
    let mut rasterizer = CpuRasterizer::new().with_strips(1);
    let sent = rasterizer.rasterize(&list, target).expect("the page draws");
    let received = rasterizer.rasterize(&back, target).expect("the page draws");
    assert_eq!((sent.width, sent.height), (received.width, received.height));
    assert_eq!(
        sent.data, received.data,
        "the page drawn from the decoded list is not the page that was sent"
    );
}

/// What ADR 0607 predicted, re-derived here rather than quoted.
///
/// ADR 0607 priced a list by walking it and summing what an encoder *must* write; this is the
/// encoder, so the price is a measurement. Printed rather than asserted against a constant — a byte
/// count is a property of this build's format and pinning it would fail on every change to the
/// format for no reason anybody could act on. What *is* asserted is the direction the whole
/// decision rests on: the committed note's list is a small fraction of its raster at a window's
/// scale.
#[test]
#[expect(
    clippy::cast_precision_loss,
    reason = "test code: a ratio printed to four decimals out of two byte counts, both well \
              inside an f64's exact integer range for any page a target admits"
)]
fn a_lists_price_beside_its_raster_is_printed() {
    let document = pdf_syntax::Document::open(specification_bytes()).expect("the committed note");
    let page = pdf_model::Pages::new(&document)
        .get(0)
        .expect("the committed note has a first page");
    let list = pdf_model::interpret(&document, &page).display_list;

    for scale in [1.0_f32, 1.333, 2.0] {
        let target =
            pdf_render::TargetSpec::for_page(&list, scale, 1 << 28).expect("a page-sized target");
        let raster = u64::from(target.width) * u64::from(target.height) * 4;
        match viewer_confined::wire::crossing(&list, raster) {
            viewer_confined::Crossing::List(bytes) => {
                println!(
                    "PDF20_AN001-BPC.pdf p1 at {scale}: list {} B, raster {raster} B, {:.4}",
                    bytes.len(),
                    bytes.len() as f64 / raster as f64
                );
                assert!(
                    (bytes.len() as u64) * 4 < raster,
                    "a sparse page's list should be a small fraction of its pixels"
                );
            }
            refused @ viewer_confined::Crossing::Raster(_) => {
                panic!("a sparse page crosses as a list, not as {refused:?}")
            }
        }
    }
}

/// **The wiring itself: the committed note crosses as marks, not as pixels.**
///
/// Every other assertion in this file goes through [`pixels`] and is therefore true of either
/// arm — which is what makes them good comparisons and useless as a statement that ADR 0607's
/// choice is switched on at all. This one says which arm a sparse page took, and prints the two
/// byte counts the choice was made from.
///
/// **Since ADR 0640 it is also the structural guard on the render that does not happen.** The
/// pixels win the merge in `encode_answer`, so a worker that drew this page anyway would be
/// holding a raster of it and would ship that raster; the assertion below is what fails.
#[test]
fn a_sparse_page_crosses_the_confinement_as_marks_rather_than_as_pixels() {
    let (mut confined, _events) = opened();
    let Reply::Frame(frames) = confined.query(Query::Frame).expect("a frame crosses") else {
        panic!("the confined viewer holds the frame it drew");
    };
    let [shown] = frames.as_slice() else {
        panic!("a single-page arrangement crosses as one frame")
    };
    let viewer_confined::Payload::List { list, target } = &shown.payload else {
        panic!("a sparse page's marks are a small fraction of its pixels: {shown:?}")
    };
    let sent = viewer_confined::wire::encode_display_list(list).expect("a codable page");
    let raster = u64::from(target.width) * u64::from(target.height) * 4;
    println!(
        "PDF20_AN001-BPC.pdf p1 at {}x{}: {} B of marks against {raster} B of pixels",
        target.width,
        target.height,
        sent.len(),
    );
    assert!(
        (sent.len() as u64) * 4 < raster,
        "a sparse page's marks should be a small fraction of its pixels"
    );
}

/// **A scan crosses as pixels**, which is the arm ADR 0607 kept and the reason it kept it.
///
/// A scanned page's decoded samples *are* its display list: one `Command::Image` whose data is
/// most of the file, so writing the list down costs more than writing the pixels down and the
/// comparison the confined process makes says so. The page is named rather than counted, and a
/// corpus that is not checked out says so rather than passing in silence.
#[test]
fn a_scanned_page_crosses_the_confinement_as_pixels() {
    let Some(bytes) = corpus_bytes("scan-bad.pdf") else {
        return;
    };
    let mut confined = Confined::start().expect("a confined viewer starts");
    confined
        .handle(&Command::Resize {
            width: VIEWPORT.0,
            height: VIEWPORT.1,
            scale: 1.0,
        })
        .expect("a resize crosses");
    confined
        .handle(&Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .expect("an open crosses");
    let Reply::Frame(frames) = confined.query(Query::Frame).expect("a frame crosses") else {
        panic!("the confined viewer holds the frame it drew");
    };
    let [shown] = frames.as_slice() else {
        panic!("a single-page arrangement crosses as one frame")
    };
    assert!(
        matches!(shown.payload, viewer_confined::Payload::Raster(_)),
        "scan-bad.pdf's samples are its display list, so its pixels are the smaller payload"
    );
}

/// **The two deferred producers are refused into the raster arm by name, on four named pages.**
///
/// ADR 0607 deferred `ImageSource::AtDeviceScale` and `ShadingKind::Sampled` with a reason rather
/// than by attrition — they are *producers* the backend invokes once it knows how many device
/// pixels the mark covers, and for a page whose colours are a function of position at the
/// device's own resolution, pixels are what this boundary is for. Trap 5 is why the refusal is
/// checked by variant rather than by "something went the other way": a page that quietly went
/// blank would satisfy any assertion that only counted arms.
///
/// §8.7.4.5.2's type 1 shading is the first pair, §11.6.5.2's soft-mask image on a grid of its
/// own the second.
#[test]
fn the_two_deferred_producers_reach_the_raster_arm_by_name() {
    let expected = [
        (
            "function_based_shading.pdf",
            viewer_confined::Uncodable::DeferredColours,
        ),
        (
            "function_based_shading_cmyk.pdf",
            viewer_confined::Uncodable::DeferredColours,
        ),
        ("issue16263.pdf", viewer_confined::Uncodable::DeferredImage),
        ("issue19517.pdf", viewer_confined::Uncodable::DeferredImage),
    ];
    let mut seen = 0;
    for (name, producer) in expected {
        let Some(bytes) = corpus_bytes(name) else {
            continue;
        };
        let document = pdf_syntax::Document::open(bytes).expect("the document opens");
        let page = pdf_model::Pages::new(&document)
            .get(0)
            .unwrap_or_else(|| panic!("{name} has a first page"));
        let list = pdf_model::interpret(&document, &page).display_list;
        let target =
            pdf_render::TargetSpec::for_page(&list, 1.0, 1 << 28).expect("a page-sized target");
        let raster = u64::from(target.width) * u64::from(target.height) * 4;
        match viewer_confined::wire::crossing(&list, raster) {
            viewer_confined::Crossing::Raster(viewer_confined::RasterReason::Uncodable(named)) => {
                assert_eq!(named, producer, "{name} names the wrong producer");
            }
            other => panic!("{name} should reach the raster arm by name, not {other:?}"),
        }
        seen += 1;
    }
    if seen == 0 {
        eprintln!("skipped: doc/pdf.js is not checked out");
    }
}

/// **The encoder stops at the size it is being compared against.**
///
/// ADR 0626 encoded a list in full and then compared it, with the cost written down as "one
/// buffer, on the four percent of pages where the answer is pixels". On the frame path that
/// buffer is paid **per render**: `scan-bad.pdf` is 33.7 MB of samples and 7.7 ms of encoding to
/// learn something the comparison already knew. So [`viewer_confined::wire::crossing`] hands the
/// encoder the raster's size and the encoder stops there.
///
/// The discriminator is the number it reports back. A run that stopped early reports what it had
/// accounted for, which is strictly less than the whole list — so this fails if the stop is
/// removed, and it needs no clock to say so.
#[test]
fn an_encoder_given_a_budget_stops_at_it_rather_than_finishing() {
    let document = pdf_syntax::Document::open(specification_bytes()).expect("the committed note");
    let page = pdf_model::Pages::new(&document)
        .get(0)
        .expect("the committed note has a first page");
    let list = pdf_model::interpret(&document, &page).display_list;
    let whole = viewer_confined::wire::encode_display_list(&list)
        .expect("a codable page")
        .len();

    // One byte, so that the very first check must fire: what comes back is what the encoder had
    // accounted for at that point and not what the page costs.
    match viewer_confined::wire::crossing(&list, 1) {
        viewer_confined::Crossing::Raster(viewer_confined::RasterReason::Larger {
            list: stopped_at,
            raster,
        }) => {
            assert_eq!(raster, 1);
            assert!(
                stopped_at < whole,
                "the encoder ran to the end: {stopped_at} of {whole} bytes"
            );
        }
        other => panic!("a budget of one byte is one no page fits in, not {other:?}"),
    }

    // And the control: with no budget in the way the same page crosses whole, so the stop is an
    // early exit rather than a refusal that swallowed the page.
    match viewer_confined::wire::crossing(&list, u64::from(u32::MAX)) {
        viewer_confined::Crossing::List(bytes) => assert_eq!(bytes.len(), whole),
        other @ viewer_confined::Crossing::Raster(_) => {
            panic!("a sparse page crosses as a list, not as {other:?}")
        }
    }
}

/// `doc/todo/59`'s resource port: a face this process can look up reaches the worker that cannot.
///
/// **This is ADR 0870's stated cost, measured and then paid.** That round stopped a confined
/// worker being killed for walking `/usr/share/fonts` by declaring the machine's fonts
/// unreachable, and wrote down what it cost: a document naming an uninstalled CJK face is drawn
/// from the compiled-in Latin faces instead, so the confined viewer loses the page rather than a
/// glyph. `XiaoBiaoSong.pdf` is one of the four documents that walk found.
///
/// The port (ADR 0880) does not widen the confinement — the worker's system-call set is
/// byte-for-byte the one `PERMITTED_INTERPRETER_EXTRA` already held, and it still cannot name a
/// path. What it gains is that a *description* it sends comes back as a descriptor this process
/// opened. So the discriminating comparison is against **this** process, unconfined, with the
/// machine's own fonts: offered, the two rasters agree; withheld, they do not.
///
/// Calibrated by its own second half, which is what makes it a test of the port rather than of
/// rendering: if `offer_machine_faces` did nothing, the first assertion would fail with the two
/// columns equal.
#[test]
fn a_face_this_host_can_look_up_reaches_a_worker_that_cannot() {
    let Some(bytes) = corpus_bytes("XiaoBiaoSong.pdf") else {
        return;
    };

    // What this machine draws with every font it has, which is the fidelity the port is for.
    // One strip, for `drawn_here`'s reason and because the confined side rasterises with one;
    // the loop is written out because `drawn_here`'s `clone_command` replays the *committed*
    // document whatever it is handed.
    let mut here = Viewer::new(VIEWPORT.0, VIEWPORT.1, 1.0);
    let mut rasterizer = CpuRasterizer::new().with_strips(1);
    let mut pending = vec![Command::Open {
        id: DOCUMENT,
        bytes: bytes.clone().into(),
        password: None,
        fragment: None,
    }];
    while let Some(command) = pending.pop() {
        for event in here.handle(command) {
            if let Event::NeedsRender(request) = event {
                let raster = rasterizer
                    .rasterize(&request.list, request.target)
                    .expect("the CPU backend draws this page");
                pending.push(Command::RenderReady {
                    token: request.token,
                    rendered: Rendered::Raster(raster),
                });
            }
        }
    }
    let ours = frame_here(&here).1;
    assert!(
        ours.data
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[0] < 200)
            .count()
            > 1000,
        "the reference page came back nearly blank, so nothing below discriminates"
    );

    let confined_raster = |offer: bool| {
        let mut confined = Confined::start().expect("a confined viewer starts");
        if offer {
            confined.offer_machine_faces();
        }
        confined
            .handle(&Command::Resize {
                width: VIEWPORT.0,
                height: VIEWPORT.1,
                scale: 1.0,
            })
            .expect("a resize crosses");
        confined
            .handle(&Command::Open {
                id: DOCUMENT,
                bytes: bytes.clone().into(),
                password: None,
                fragment: None,
            })
            .expect("an open crosses");
        let Reply::Frame(frames) = confined.query(Query::Frame).expect("a frame crosses") else {
            panic!("a page draws in the confined process");
        };
        let [shown] = frames.as_slice() else {
            panic!("a single-page arrangement crosses as one frame");
        };
        pixels(shown)
    };

    let offered = differing_bytes(&confined_raster(true).data, &ours.data);
    let withheld = differing_bytes(&confined_raster(false).data, &ours.data);
    assert_eq!(
        offered, 0,
        "the port was offered and the confined page still differs from this machine's own in \
         {offered} bytes ({withheld} without the port)"
    );
    assert!(
        withheld > 0,
        "the calibration: without the port this document is exactly the fidelity ADR 0870 traded \
         away, and a run where the two agree is measuring a machine with no CJK face installed \
         rather than the port"
    );
}

/// Closing a document in a confined worker drops the descriptor it was handed, and that is a
/// system call.
///
/// **Trap 32, aimed at the instance ADR 0880 did not fix.** ADR 0812 hands the worker a descriptor
/// per document opened on disk; `Command::Close` drops the `pdf_syntax::FileBytes` holding it, and
/// `std::os::fd::OwnedFd::drop` asks `fcntl(fd, F_GETFD)` before `close` under
/// `core::ub_checks::check_library_ub()`. `fcntl` is not on `PERMITTED_INTERPRETER_EXTRA`, so a
/// build with those checks on would be killed by `SIGSYS` where a release build is not.
///
/// This test exists because `doc/todo/61` says the class is found by sweeping rather than by
/// waiting, and because the claim "nothing in this tree closes a document in a confined worker"
/// was one nobody had run. The worker is alive afterwards, and *that* is the assertion.
///
/// **It was `#[ignore]`d when it was written, because it failed.** ADR 0880 ran it both ways
/// and the answer was exactly trap 32's — killed by `SIGSYS` under a debug worker, passing under a
/// release one — and declined to fix it, because the only fix that leaks nothing is a
/// seccomp rule for `fcntl` narrowed by argument and widening the allow-list is `doc/todo/61`'s
/// decision to take deliberately. **ADR 0888 took it**, so this runs. It is the end-to-end half of
/// `a_confined_interpreter_can_close_a_descriptor_it_was_handed`, and the half that matters most
/// under `cargo nextest run --workspace`, where the worker beside it is a `dev` build and the
/// library-UB check is therefore compiled in — `--profile gates` inherits `release` and would not
/// issue the call at all.
#[test]
#[cfg(unix)]
fn a_document_closed_in_the_confined_process_leaves_a_worker_that_still_answers() {
    let on_disk = pdf_syntax::FileBytes::on_disk(&specification_path())
        .expect("the committed document opens");
    assert!(
        on_disk.descriptor().is_some(),
        "a descriptor is what crosses"
    );

    let mut confined = Confined::start().expect("a confined viewer starts");
    confined
        .handle(&Command::Resize {
            width: VIEWPORT.0,
            height: VIEWPORT.1,
            scale: 1.0,
        })
        .expect("a resize crosses");
    confined
        .handle(&Command::Open {
            id: DOCUMENT,
            bytes: on_disk,
            password: None,
            fragment: None,
        })
        .expect("a document on disk crosses as a descriptor");
    confined
        .handle(&Command::Close(DOCUMENT))
        .expect("a close crosses, and the worker survives dropping the descriptor");
    assert!(
        confined.query(Query::Frame).is_ok(),
        "the worker answered a close and then died"
    );
}

/// The worker reads the next page ahead when the host says its loop rests, and keeps it: asked
/// again until the read is in, the worker has nothing left to read, because the page is kept.
/// After the turn onto it there is a next page to read again; a cancel crosses and answers
/// (`doc/questions/A1203`, ADR 4244).
#[test]
fn the_worker_reads_the_next_page_ahead_and_keeps_it() {
    use viewer_confined::Ahead;

    let (mut confined, _events) = opened();
    assert_eq!(
        confined.read_ahead().expect("a read ahead crosses"),
        Ahead::Started,
        "page one is drawn, so page two is read"
    );
    let began = Instant::now();
    let kept = loop {
        match confined.read_ahead().expect("a read ahead crosses") {
            Ahead::Reading if began.elapsed() < Duration::from_secs(120) => {
                std::thread::sleep(Duration::from_millis(5));
            }
            other => break other,
        }
    };
    assert_eq!(
        kept,
        Ahead::Nothing,
        "the read ended and page two is kept, so nothing is left to read"
    );
    let events = confined
        .handle(&Command::GoTo(PageTarget::Next))
        .expect("a page turn crosses");
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::PageChanged { index: 1, .. })),
        "{events:?}"
    );
    assert_eq!(
        confined.read_ahead().expect("a read ahead crosses"),
        Ahead::Started,
        "page two is drawn, so page three is read"
    );
    confined.cancel_read_ahead().expect("a cancel crosses");
}

/// **While a scroll goes on the worker begins the next read itself**, because its host is never at
/// rest then (`doc/questions/A2806`, ADR 10246): once a scroll has uncovered page two, page three is
/// being read, or is kept, when the host next asks. Before the host has said once that it rests,
/// nothing is: it says so when its first frame is up. The scroll comes to page two whether or not
/// its read has ended, and shows it either way (ADR 10247).
#[test]
fn the_worker_reads_ahead_of_a_scroll_whose_host_never_rests() {
    use viewer_confined::Ahead;

    let scrolled_onto_page_two = |confined: &mut Confined| {
        let mut turned = false;
        for _ in 0..40 {
            let events = confined
                .handle(&Command::Scroll { dx: 0.0, dy: 60.0 })
                .expect("a scroll crosses");
            turned |= events
                .iter()
                .any(|event| matches!(event, Event::PageChanged { index: 1, .. }));
            if turned {
                break;
            }
        }
        assert!(turned, "the scroll came to page two");
    };
    let column = || {
        let (mut confined, _events) = opened();
        confined
            .handle(&Command::Layout(
                pdf_model::viewer_preferences::PageLayout::OneColumn,
            ))
            .expect("a layout crosses");
        confined
    };

    let mut untold = column();
    scrolled_onto_page_two(&mut untold);
    assert_eq!(
        untold.read_ahead().expect("a read ahead crosses"),
        Ahead::Started,
        "a host that never said it rested is read something ahead"
    );

    let mut confined = column();
    assert_eq!(
        confined.read_ahead().expect("a read ahead crosses"),
        Ahead::Started
    );
    scrolled_onto_page_two(&mut confined);
    assert_ne!(
        confined.read_ahead().expect("a read ahead crosses"),
        Ahead::Started,
        "nothing was read beside the scroll"
    );
}

/// Two pages, the second showing text in a face it does not embed and page one does not name, so
/// that reading page two ahead wants a face from the host.
fn a_second_page_wanting_a_face() -> Vec<u8> {
    let text = b"BT /F1 24 Tf 20 100 Td (Read ahead) Tj ET";
    let page_two = format!(
        "<< /Length {} >>\nstream\n{}\nendstream",
        text.len(),
        String::from_utf8_lossy(text)
    );
    let objects: [&[u8]; 6] = [
        b"<< /Type /Catalog /Pages 2 0 R >>",
        b"<< /Type /Pages /Count 2 /Kids [3 0 R 4 0 R] >>",
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>",
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 5 0 R \
          /Resources << /Font << /F1 6 0 R >> >> >>",
        page_two.as_bytes(),
        // Not one of the standard fourteen, and no `/FontFile`: only the host can offer a face.
        b"<< /Type /Font /Subtype /TrueType /BaseFont /Verdana /FirstChar 32 /LastChar 126 \
          /Encoding /WinAnsiEncoding >>",
    ];
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", index.saturating_add(1)).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(b"xref\n0 7\n0000000000 65535 f \n");
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size 7 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    out
}

/// **A page read ahead asks the host for a face only while the host waits on an answer** (review
/// 2466 B01, ADR 4300).
///
/// The read ahead runs on a thread of the worker while the host rests, and a page it reads can
/// name a face only the host can offer. Asked then, the request reaches a host waiting on nothing,
/// and the reading thread and the serving one both read the one socket: the next command's bytes
/// go to whichever is waiting, and the conversation is out of step. So the question waits for the
/// next exchange, and every turn after it is answered in step.
#[test]
fn a_face_a_page_read_ahead_wants_is_asked_inside_an_exchange() {
    use viewer_confined::Ahead;

    let mut confined = Confined::start().expect("a confined viewer starts");
    confined
        .handle(&Command::Resize {
            width: VIEWPORT.0,
            height: VIEWPORT.1,
            scale: 1.0,
        })
        .expect("a resize crosses");
    confined
        .handle(&Command::Open {
            id: DOCUMENT,
            bytes: a_second_page_wanting_a_face().into(),
            password: None,
            fragment: None,
        })
        .expect("an open crosses");
    assert_eq!(
        confined.read_ahead().expect("a read ahead crosses"),
        Ahead::Started,
        "page one is drawn, so page two is read"
    );
    // The host rests, as a window does between a reader's gestures.
    std::thread::sleep(Duration::from_millis(200));
    for turn in 0..20_usize {
        let (target, index) = if turn % 2 == 0 {
            (PageTarget::Next, 1)
        } else {
            (PageTarget::Previous, 0)
        };
        let events = confined
            .handle(&Command::GoTo(target))
            .unwrap_or_else(|error| panic!("turn {turn} is answered: {error}"));
        assert!(
            events
                .iter()
                .any(|event| matches!(event, Event::PageChanged { index: at, .. } if *at == index)),
            "turn {turn}: {events:?}"
        );
        // The host rests again, and the worker reads whatever is left beside this page.
        let _: Ahead = confined.read_ahead().expect("a read ahead crosses");
    }
    confined.cancel_read_ahead().expect("a cancel crosses");
}

/// The list a frame carries for its one page.
fn the_list_crossed(confined: &mut Confined) -> Arc<pdf_render::DisplayList> {
    let Reply::Frame(frames) = confined.query(Query::Frame).expect("a frame crosses") else {
        panic!("a frame query is answered by a frame");
    };
    let [shown] = frames.as_slice() else {
        panic!("one page is on the screen: {}", frames.len())
    };
    let viewer_confined::Payload::List { list, .. } = &shown.payload else {
        panic!("the specification's pages cross as marks")
    };
    Arc::clone(list)
}

/// A turn back onto the page just left hands the host the list it drew before, the same `Arc`, so
/// nothing a device keyed by `Arc` holds for that page is uploaded again (ADR 4269).
///
/// Against the real worker rather than hand-built bytes, because the promise rests on the worker:
/// it keeps the page a reader left (ADR 4228) and must send that page's bytes unchanged.
#[test]
fn a_turn_back_onto_the_page_just_left_hands_back_the_list_drawn_before() {
    let (mut confined, _events) = opened();
    let first = the_list_crossed(&mut confined);
    confined
        .handle(&Command::GoTo(PageTarget::Next))
        .expect("a page turn crosses");
    let second = the_list_crossed(&mut confined);
    assert!(!Arc::ptr_eq(&first, &second), "two pages are two lists");
    confined
        .handle(&Command::GoTo(PageTarget::Previous))
        .expect("a page turn crosses");
    let back = the_list_crossed(&mut confined);
    assert!(
        Arc::ptr_eq(&first, &back),
        "the page just left comes back as the list the host already drew"
    );
}

/// An open made before the window has a viewport is answered before page one is interpreted
/// (ADR 4271): the interpretation is an exchange of its own, which the host asks for while its
/// device comes up.
///
/// The page is one that never finishes, so an open that still interpreted page one before its
/// answer would never answer. The open of `bug1815476.pdf` carried 40 ms of its page one this way
/// (ADR 4256), where the in-process window's open carries none.
#[test]
fn an_open_before_the_viewport_answers_before_page_one_is_interpreted() {
    let bytes = amplification::document_with_leaf(40, 2, "f");
    let canceller = Canceller::new();
    let mut confined = Confined::start_with(&canceller).expect("a confined viewer starts");
    confined
        .handle(&Command::Resize {
            width: 0,
            height: 0,
            scale: 1.0,
        })
        .expect("a resize crosses");
    let (sender, receiver) = std::sync::mpsc::channel();
    let opening = std::thread::spawn(move || {
        let opened = confined.handle(&Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        });
        // The receiver outlives this thread, on the stack of the test that spawned it.
        let _ = sender.send(opened.map(|events| events.len()).map_err(|e| e.to_string()));
        confined
    });
    let answered = receiver.recv_timeout(AFTER_CANCEL);
    canceller.cancel();
    drop(opening.join().expect("the opening thread ends"));
    assert!(
        matches!(answered, Ok(Ok(_))),
        "the open's answer waited on page one: {answered:?}"
    );
}

/// The anticipation a host asks for after its open reads page one, and the first viewport finds it
/// read (ADRs 1539, 4271): the frame that follows the resize carries the page.
#[test]
fn an_anticipation_after_the_open_reads_page_one_for_the_first_viewport() {
    let mut confined = Confined::start().expect("a confined viewer starts");
    confined
        .handle(&Command::Resize {
            width: 0,
            height: 0,
            scale: 1.0,
        })
        .expect("a resize crosses");
    confined
        .handle(&Command::Open {
            id: DOCUMENT,
            bytes: specification_bytes().into(),
            password: None,
            fragment: None,
        })
        .expect("an open crosses");
    confined.anticipate().expect("an anticipation crosses");
    assert!(
        confined.anticipate().expect("a second crosses").is_empty(),
        "page one is read once"
    );
    confined
        .handle(&Command::Resize {
            width: VIEWPORT.0,
            height: VIEWPORT.1,
            scale: 1.0,
        })
        .expect("a resize crosses");
    let _page_one = the_list_crossed(&mut confined);
}

/// A page one that asks its host for something while it is anticipated is asked inside the
/// anticipation's exchange, where the host is reading (ADR 4271).
///
/// `bug1815476.pdf`'s page one has CCITT images, which the worker decodes through its host. An
/// anticipation run unasked after the open's answer read the host's next frame as that decode's
/// answer, and the worker died of it on the first resize.
#[test]
fn a_page_one_that_asks_its_host_is_anticipated_inside_an_exchange() {
    let Some(bytes) = corpus_bytes("bug1815476.pdf") else {
        return;
    };
    let mut confined = Confined::start().expect("a confined viewer starts");
    confined
        .handle(&Command::Resize {
            width: 0,
            height: 0,
            scale: 1.0,
        })
        .expect("a resize crosses");
    confined
        .handle(&Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .expect("an open crosses");
    confined.anticipate().expect("an anticipation crosses");
    confined
        .handle(&Command::Resize {
            width: VIEWPORT.0,
            height: VIEWPORT.1,
            scale: 1.0,
        })
        .expect("the worker is alive for the first viewport");
    let Reply::Frame(frames) = confined.query(Query::Frame).expect("a frame crosses") else {
        panic!("a frame query is answered by a frame");
    };
    assert!(!frames.is_empty(), "page one is on the screen");
}

/// One page of two lines of Helvetica, nothing else: a page every row of which an XPS writer states
/// as markup, so its glyphs are the runs' to carry.
fn text_page() -> Vec<u8> {
    use std::fmt::Write as _;

    let content = "BT /Helv 24 Tf 72 700 Td (Printed in confinement) Tj 0 -40 Td \
                   (and written as runs) Tj ET";
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] \
         /Resources << /Font << /Helv 5 0 R >> >> /Contents 4 0 R >>"
            .to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
            .to_owned(),
    ];
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
    }
    let xref = out.len();
    let size = objects.len().saturating_add(1);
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

/// ADR 4494: a page printed in the confined process crosses with its glyph marks, so that the XPS
/// job written on this side states its text as glyph runs — as many as the same page printed here
/// — and reads back within ADR 4448's bound.
#[test]
fn a_confined_print_writes_its_glyphs_as_runs_as_a_print_here_does() {
    let printed = print_confined_and_here(&text_page(), print_job::xps::Options::default());
    assert!(
        printed.compared.max_difference <= print_job::check::LEVEL_BOUND,
        "{:?}",
        printed.compared
    );
}

/// ADRs 5046 and 5061: a page of text filled and stroked with a tiling, a path filled with one and
/// a line only stroked, printed in the confined process, crosses with its tiling records and its
/// stroked glyphs' marks, so that the job written on this side states each tiling as its brush and
/// every line as text — as the same page printed here does — and reads back within ADR 4983's
/// placed bound.
#[test]
fn a_confined_print_of_tiled_and_stroked_text_keeps_its_brushes_and_its_text() {
    let printed = print_confined_and_here(
        &tiled_page(),
        print_job::xps::Options {
            tiled_paths_as_brushes: true,
            ..print_job::xps::Options::default()
        },
    );
    assert!(
        printed.tiled_fills > 0,
        "the path's and the strokes' records crossed"
    );
    assert!(printed.brushed, "the tilings are brushes");
    assert!(
        printed.compared.within_placed_bound(),
        "{:?}",
        printed.compared
    );
    assert!(
        printed.compared.keeps_every_placed_mark(),
        "{:?}",
        printed.compared
    );
    assert_eq!(
        printed.text,
        TILED_LINES.concat().replace(' ', ""),
        "every line is text"
    );
}

/// What [`print_confined_and_here`] read back of the confined print.
struct PrintedConfined {
    /// The oracle's list against the package's.
    compared: print_job::check::ReadBack,
    /// How many tiling records crossed.
    tiled_fills: usize,
    /// Whether the package is smaller than the same page written with no tiling records: one cell
    /// a brush, where the tiles are every copy.
    brushed: bool,
    /// The package's text, its spaces left out.
    text: String,
}

/// Page one of `bytes` printed in the confined process and here, each written as an XPS job under
/// `options`: every mark and record crossed, the two jobs' glyphs alike, the page's text in runs.
#[expect(
    clippy::too_many_lines,
    reason = "one print in two processes and the two jobs compared, read in the order it runs"
)]
fn print_confined_and_here(bytes: &[u8], options: print_job::xps::Options) -> PrintedConfined {
    let sheet = viewer_core::Sheet {
        media: None,
        scale: 150.0 / 72.0,
        page_scale: 1.0,
    };
    let mut confined = Confined::start().expect("a confined viewer starts");
    let open = || Command::Open {
        id: DOCUMENT,
        bytes: bytes.to_vec().into(),
        password: None,
        fragment: None,
    };
    let resize = || Command::Resize {
        width: VIEWPORT.0,
        height: VIEWPORT.1,
        scale: 1.0,
    };
    confined.handle(&resize()).expect("a resize crosses");
    confined.handle(&open()).expect("an open crosses");
    confined
        .handle(&Command::Print(viewer_core::Printing::Start(sheet)))
        .expect("a print job crosses");
    let Reply::PrintPage {
        list,
        glyphs,
        images,
        tiled_fills,
        target,
        ..
    } = confined
        .query(Query::PrintPage(0))
        .expect("a print page crosses")
    else {
        panic!("a job is running, so page one prints");
    };
    let target = target.expect("page one fits 150 dpi");
    // Not `drawn_here`, which replays an open as the committed note's.
    let mut here = Viewer::new(VIEWPORT.0, VIEWPORT.1, 1.0);
    let mut pending = vec![open(), resize()];
    while let Some(command) = pending.pop() {
        for event in here.handle(command) {
            if let Event::NeedsRender(request) = event {
                let raster = CpuRasterizer::new()
                    .rasterize(&request.list, request.target)
                    .expect("the CPU backend draws this page");
                pending.push(Command::RenderReady {
                    token: request.token,
                    rendered: Rendered::Raster(raster),
                });
            }
        }
    }
    let _: Vec<Event> = here
        .handle(Command::Print(viewer_core::Printing::Start(sheet)))
        .collect();
    let Answer::PrintPage(printed_here) = here.query(Query::PrintPage(0)) else {
        panic!("a job is running here too");
    };
    assert_eq!(
        glyphs.len(),
        printed_here.glyphs.len(),
        "every mark crossed"
    );
    let write = |list: &pdf_render::DisplayList,
                 (glyphs, tiled_fills): (&[pdf_render::GlyphMark], &[pdf_render::TiledFill]),
                 images: &[pdf_render::ImageMark]| {
        print_job::xps::write(
            &[print_job::xps::PageToWrite {
                list,
                target,
                glyphs,
                tiled_fills,
                images,
                colours: &[],
            }],
            &print_job::ticket::Ticket::default(),
            &options,
        )
        .expect("the page writes")
    };
    assert_eq!(
        tiled_fills.len(),
        printed_here.tiled_fills.len(),
        "every record crossed"
    );
    let confined_job = write(&list, (&glyphs, &tiled_fills), &images);
    let job_here = write(
        &printed_here.list,
        (&printed_here.glyphs, &printed_here.tiled_fills),
        &printed_here.images,
    );
    assert!(
        confined_job.glyphs.in_runs > 0,
        "the page's text is runs: {} marks, {:?}, {:?}",
        glyphs.len(),
        confined_job.glyphs,
        confined_job.fallbacks
    );
    assert_eq!(confined_job.glyphs, job_here.glyphs);
    assert!(
        confined_job.glyphs.as_paths.is_empty(),
        "{:?}",
        confined_job.glyphs
    );
    assert!(
        confined_job.fallbacks.is_empty(),
        "{:?}",
        confined_job.fallbacks
    );
    let limits = print_job::xps::Limits::default();
    let read =
        print_job::xps::read(&confined_job.package, &limits).expect("the package reads back");
    let text = print_job::xps::read_pages(&confined_job.package, &limits)
        .expect("the package reads back")[0]
        .glyphs
        .iter()
        .map(|glyph| glyph.text.as_str())
        .filter(|text| !text.trim().is_empty())
        .collect();
    PrintedConfined {
        compared: print_job::check::read_back(&list, &read[0], target).expect("both draw"),
        tiled_fills: tiled_fills.len(),
        brushed: confined_job.package.len() < write(&list, (&glyphs, &[]), &images).package.len(),
        text,
    }
}

/// The lines [`tiled_page`] sets, in order: filled with a tiling, stroked with one, and stroked in
/// a solid colour.
const TILED_LINES: [&str; 3] = ["Filled tiles", "Stroked tiles", "Outlined"];

/// [`TILED_LINES`] at 36 points in Helvetica — the first filled with a coloured tiling (§9.3.6's
/// mode 0), the second stroked with it (mode 1), the third stroked in blue (mode 1) — over a ring
/// filled with the same tiling under the even-odd rule (§8.5.3.3.3).
fn tiled_page() -> Vec<u8> {
    use std::fmt::Write as _;

    let [filled, stroked, outlined] = TILED_LINES;
    let content = format!(
        "/Pattern cs /P scn 40 40 200 100 re 100 70 60 40 re f* \
         /Pattern CS /P SCN 1.5 w BT /Helv 36 Tf 72 680 Td ({filled}) Tj 1 Tr 0 -60 Td \
         ({stroked}) Tj 0.1 0.2 0.7 RG 0 -60 Td ({outlined}) Tj ET"
    );
    let cell = "0.6 0.1 0.1 rg 0 0 6 6 re f 0.1 0.2 0.7 rg 2 2 2 2 re f";
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] \
         /Resources << /Font << /Helv 5 0 R >> /Pattern << /P 6 0 R >> >> /Contents 4 0 R >>"
            .to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
            .to_owned(),
        format!(
            "<< /Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 6 6] \
             /XStep 6 /YStep 6 /Resources << >> /Length {} >>\nstream\n{cell}\nendstream",
            cell.len()
        ),
    ];
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
    }
    let xref = out.len();
    let size = objects.len().saturating_add(1);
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

/// A worker that replaced another numbers its saves from the first again, and the window is given
/// numbers of its own (ADR 10618): the word that a dead worker's save is on disk, said late, is no word
/// about the new worker's, whose mark stays on until its own bytes are written.
#[test]
fn a_dead_workers_save_is_never_the_new_ones() {
    let edited = || {
        let mut confined = Confined::start().expect("a confined viewer starts");
        for command in [
            Command::Open {
                id: DOCUMENT,
                bytes: specification_bytes().into(),
                password: None,
                fragment: None,
            },
            Command::Resize {
                width: VIEWPORT.0,
                height: VIEWPORT.1,
                scale: 1.0,
            },
            Command::Edit(viewer_core::Edit::FreeText {
                from: (100.0, 100.0),
                to: (300.0, 160.0),
                colour: [1.0, 0.0, 0.0],
            }),
        ] {
            confined.handle(&command).expect("crosses");
        }
        let events = confined.handle(&Command::Save).expect("a save crosses");
        let save = events
            .iter()
            .find_map(Event::save)
            .unwrap_or_else(|| panic!("no save among {} events", events.len()));
        (confined, save)
    };
    let written = |confined: &mut Confined, save| {
        confined
            .handle(&Command::Written {
                document: DOCUMENT,
                save,
            })
            .expect("crosses")
            .iter()
            .any(|event| matches!(event, Event::Dirty { dirty: false, .. }))
    };
    let (dead, first) = edited();
    drop(dead);
    let (mut next, second) = edited();
    assert_ne!(first, second);
    assert!(!written(&mut next, first), "the dead worker's save");
    assert!(written(&mut next, second), "its own");
}
