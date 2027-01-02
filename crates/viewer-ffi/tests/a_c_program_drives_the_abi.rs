//! The ABI, compiled and run from C.
//!
//! **The two Rust hosts prove the vocabulary; only a C program proves the ABI.** Everything else
//! in this crate is Rust calling Rust — the entry points are `extern "C"` and the argument types
//! are C's, but no C compiler has read the header and no linker has resolved the symbols. This
//! test is what closes that: `cc` compiles `c/open_a_page.c` against `include/quorra.h`, links
//! it against the `cdylib`, and runs it on a real document.
//!
//! What it therefore catches that nothing else does: a declaration in the header that does not
//! match the Rust signature by *name* (the linker says so), a struct tag colliding with a function
//! in C's one namespace (the compiler says so — and it did, which is why the frame struct is
//! called `quorra_frame`), and a caller freeing a handle the library still owns (the allocator says
//! so, loudly, on exit).
//!
//! **Skipped rather than failed where there is no C compiler**, in the shape the rest of this tree
//! uses for a corpus that is not checked out: a machine without `cc` is a machine this test cannot
//! run on, and pretending otherwise would make the gate a coin toss. CI has one.

#![allow(
    clippy::expect_used,
    reason = "test code: a step that cannot be performed must fail loudly rather than pass by \
              doing nothing"
)]

use std::fmt::Write as _;
use std::path::Path;

#[path = "../../../tools/conformance/test-support/cargo_artifacts.rs"]
mod cargo_artifacts;
#[path = "../../../tools/conformance/test-support/signed_under_a_policy.rs"]
#[expect(
    dead_code,
    reason = "the windows' tests bind through `viewer_core`; this one binds through the C program"
)]
mod signed_under_a_policy;
// The documents `quorra-print` is checked with (ADR 4528), for the print job's C program.
#[path = "../../print-windows/tests/support/fixtures.rs"]
#[expect(
    dead_code,
    reason = "the print job's program prints two of the shared fixtures"
)]
mod print_fixtures;
use cargo_artifacts::Artifacts;
use std::process::Command;

/// A one-page document with §12.7's two commonest fields and a push-button whose §12.7.6.2
/// submit-form action the keyboard presses, written out in the private test directory.
///
/// **The form half of this gate needs a form, and the application note has none.** The other
/// candidate was a corpus document — `issue17492.pdf` is what `viewer-gtk` and `viewer-qt` were
/// driven against — and it is refused for trap 8's reason turned around: `doc/pdf.js` is optional
/// in a checkout, and a gate that skipped when it is absent would be a gate that quietly stops
/// running. Eleven objects of hand-written PDF cost nothing and are always there.
///
/// The check box carries `/AP /N << /Yes … /Off … >>` because that is the whole point of the
/// exercise: §12.7.5.2.3 makes `/V` "a name object representing the check box's appearance state",
/// and `Yes` is the *file's* invention — a C caller has to be handed it by
/// `quorra_field_widget_text`, and a guess would tick nothing.
fn form_fixture() -> Vec<u8> {
    let appearance = |colour: &str| {
        let contents = format!("{colour} 0 0 20 20 re f");
        format!(
            "<< /Type /XObject /Subtype /Form /BBox [0 0 20 20] /Length {} >>\nstream\n\
             {contents}\nendstream",
            contents.len().saturating_add(1)
        )
    };
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R 6 0 R 11 0 R] \
         /DA (/Helv 0 Tf 0 g) >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Resources << >> \
         /Contents 4 0 R /Annots [5 0 R 6 0 R 9 0 R 10 0 R 11 0 R] >>\nendobj\n\
         4 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n\
         5 0 obj\n<< /Type /Annot /Subtype /Widget /FT /Tx /T (typed) /V (hello) \
         /Rect [10 10 90 30] /F 4 >>\nendobj\n\
         6 0 obj\n<< /Type /Annot /Subtype /Widget /FT /Btn /T (ticked) /Rect [110 10 130 30] \
         /F 4 /AS /Off /AP << /N << /Yes 7 0 R /Off 8 0 R >> >> >>\nendobj\n\
         7 0 obj\n{}\nendobj\n\
         8 0 obj\n{}\nendobj\n\
         9 0 obj\n<< /Type /Annot /Subtype /Text /Rect [150 70 160 80] /F 4 /T (Drive) \
         /Contents (a red word) /Popup 10 0 R /RC ({}) >>\nendobj\n\
         10 0 obj\n<< /Type /Annot /Subtype /Popup /Rect [10 40 190 95] /Parent 9 0 R /Open true \
         /F 4 >>\nendobj\n\
         11 0 obj\n<< /Type /Annot /Subtype /Widget /FT /Btn /Ff 65536 /T (sent) \
         /Rect [150 10 190 30] /F 4 /A << /S /SubmitForm /F << /FS /URL \
         /F (https://example.org/submit) >> /Flags 1024 >> >>\nendobj\n",
        appearance("0 0 1 rg"),
        appearance("1 1 1 rg"),
        // Table 172's `/RC`: one run red, bold, set in Courier and spaced two points (ADR 1655),
        // and a tab at the paragraph's end to its one right-aligned stop (ADR 1667), a dashed
        // two-point rule its leader (ADR 1726).
        "<body xmlns=\"http://www.w3.org/1999/xhtml\"><p style=\"tab-interval:36pt;\
         tab-stops:right leader(rule(dashed 2pt)) 72pt\">a <span style=\"color:#ff0000;font-weight:bold;\
         font-family:Courier;letter-spacing:2pt\">red</span> word<span \
         style=\"xfa-tab-count:1\"/></p></body>",
    );
    written(&body)
}

/// One text field whose validation asks with `app.alert` — RFC 0008 section 4.2's question, the
/// icon a question's and the buttons Yes and No, in Adobe's numbers 2 and 2 — for the window's
/// script dialogue (ADR 2121).
fn script_fixture() -> Vec<u8> {
    written(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] \
         /DA (/Helv 0 Tf 0 g) >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Resources << >> \
         /Annots [4 0 R] >>\nendobj\n\
         4 0 obj\n<< /Type /Annot /Subtype /Widget /FT /Tx /T (kept) /V (1) \
         /Rect [10 10 90 30] /F 4 /AA << /V << /S /JavaScript \
         /JS (app.alert\\('Keep it?', 2, 2\\);) >> >> >>\nendobj\n",
    )
}

/// One page stating Table 147's `/FitWindow` and `/CenterWindow`, for the C window's placement
/// (ADR 2308).
fn placed_fixture() -> Vec<u8> {
    written(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /ViewerPreferences \
         << /FitWindow true /CenterWindow true >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] >>\nendobj\n",
    )
}

/// One page whose viewer preferences enforce their print scaling: Table 147's `/PrintScaling
/// /None` and `/Enforce [/PrintScaling]`, which Table 148 admits because `None` is a valid value
/// other than `AppDefault`. `/Enforce` is PDF 2.0's, so the header says 2.0 — the same length as
/// `written`'s, so its offsets stand.
fn enforced_fixture() -> Vec<u8> {
    let bytes = written(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /ViewerPreferences \
         << /PrintScaling /None /Enforce [/PrintScaling] >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] >>\nendobj\n",
    );
    let mut versioned = b"%PDF-2.0".to_vec();
    versioned.extend_from_slice(bytes.get(8..).unwrap_or_default());
    versioned
}

/// A deck stating Table 29's `/PageMode /FullScreen`, whose one slide is a link to a URI over the
/// whole page: under `--links=ask` the click's question is held while the window presents (ADR
/// 2309), the C window's form of the toolkits' drive step 106.
fn held_fixture() -> Vec<u8> {
    written(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /PageMode /FullScreen >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 640 480] /Annots [4 0 R] >>\nendobj\n\
         4 0 obj\n<< /Type /Annot /Subtype /Link /Rect [0 0 640 480] /Border [0 0 0] \
         /A << /S /URI /URI (https://example.org/held) >> >>\nendobj\n",
    )
}

/// The toolkits' drive step 89's folding strokes: five circles of radius one to three points
/// stroked eight points wide with round joins, each bending more tightly than its half-width and
/// so measured from the union of its pieces (ADR 1348) — the marks a planted open row declines.
fn union_fixture() -> Vec<u8> {
    let mut content = String::from("8 w 1 j 1 J 0 G\n");
    for (x, r) in [
        (60.0_f64, 1.0_f64),
        (130.0, 1.3),
        (200.0, 1.7),
        (270.0, 2.2),
        (340.0, 2.9),
    ] {
        let (y, k) = (200.0_f64, 0.5523 * r);
        // Writing into a `String` cannot fail.
        let _ = writeln!(
            content,
            "{} {y} m {} {} {} {} {x} {} c {} {} {} {} {} {y} c {} {} {} {} {x} {} c {} {} {} {} \
             {} {y} c h S",
            x + r,
            x + r,
            y + k,
            x + k,
            y + r,
            y + r,
            x - k,
            y + r,
            x - r,
            y + k,
            x - r,
            x - r,
            y - k,
            x - k,
            y - r,
            y - r,
            x + k,
            y - r,
            x + r,
            y - k,
            x + r,
        );
    }
    written(&format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Contents 4 0 R >>\n\
         endobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{content}endstream\nendobj\n",
        content.len()
    ))
}

/// One optional content group intended for the individual Ada — Table 100's `/User` with `/Type
/// /Ind` — whose state §8.11.4.4's `/AS` manages at the `View` event, over a filled rectangle:
/// "[i]f there is an exact match, the ON state shall be used; otherwise OFF shall be used", so the
/// rectangle is drawn for a reader named Ada and not for one named Grace; where nobody is named the
/// comparison is not made and the configuration's own state, on, stands (ADR 2173).
fn audience_fixture() -> Vec<u8> {
    let content = "/OC /L BDC 0 0 1 rg 20 20 160 60 re f EMC\n";
    written(&format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /OCProperties << /OCGs [5 0 R] \
         /D << /Order [5 0 R] /AS [<< /Event /View /Category [/User] /OCGs [5 0 R] >>] >> >> \
         >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] \
         /Resources << /Properties << /L 5 0 R >> >> /Contents 4 0 R >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{content}endstream\nendobj\n\
         5 0 obj\n<< /Type /OCG /Name (For Ada) /Usage << /User << /Type /Ind /Name (Ada) >> >> \
         >>\nendobj\n",
        content.len()
    ))
}

/// `body`'s objects behind a header, with the cross-reference table and the trailer that index
/// them.
fn written(body: &str) -> Vec<u8> {
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
        offsets.push(out.len());
        out.push_str(object);
    }
    let xref_at = out.len();
    let size = offsets.len().saturating_add(1);
    let _ = writeln!(out, "xref\n0 {size}");
    out.push_str("0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// Who reads the documents of a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    /// The C program itself.
    Here,
    /// Confined workers, which stand in another folder than the program.
    Workers,
}

/// A C program, and who reads the documents of its runs.
struct Program {
    path: std::path::PathBuf,
    /// The folder of the workers, where they read.
    workers: Option<std::path::PathBuf>,
}

impl Program {
    /// The program `name` of `side`, each side's own so that both may run at once.
    fn named(name: &str, private: &Path, artifacts: &Artifacts, side: Side) -> Self {
        let workers = (side == Side::Workers).then(|| {
            let worker = artifacts
                .executable("viewer-confined", "pdf-view-worker", &[])
                .expect("the matching worker is built");
            let folder = worker.parent().expect("the worker has a parent");
            folder.to_owned()
        });
        Self {
            path: private.join(format!("{name}_{side:?}")),
            workers,
        }
    }

    fn command(&self) -> Command {
        let mut command = Command::new(&self.path);
        match &self.workers {
            Some(folder) => command.env("QUORRA_C_WORKERS", folder),
            None => command.env_remove("QUORRA_C_WORKERS"),
        };
        command
    }
}

/// Where a side's run keeps its files.
fn files_of(side: Side, private: &Path) -> std::path::PathBuf {
    let folder = private.join(format!("files_{side:?}"));
    std::fs::create_dir_all(&folder).expect("the folder is made in the private test directory");
    folder
}

/// The first of `cc` and `gcc` that answers `--version`.
fn compiler() -> Option<String> {
    let named = std::env::var("CC").ok();
    let candidates = named.iter().map(String::as_str).chain(["cc", "gcc"]);
    for candidate in candidates {
        if Command::new(candidate)
            .arg("--version")
            .output()
            .is_ok_and(|output| output.status.success())
        {
            return Some(candidate.to_owned());
        }
    }
    None
}

#[test]
fn a_c_program_opens_a_document_turns_a_page_asks_a_query_and_gets_pixels() {
    open_a_page(Side::Here);
}

/// The same program, in a folder the worker is not in.
#[test]
fn a_c_program_does_the_same_of_a_document_a_worker_reads() {
    open_a_page(Side::Workers);
}

fn open_a_page(side: Side) {
    let Some(cc) = compiler() else {
        println!("skipped: no C compiler on this machine");
        return;
    };
    let crate_root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let workspace = crate_root.join("../..");
    let artifacts = Artifacts::new(&workspace).expect("the native Cargo profile is identified");
    let private = &files_of(side, artifacts.fixtures());

    let library = artifacts
        .library("viewer-ffi")
        .expect("the matching cdylib is built");
    let library_dir = library.parent().expect("the cdylib has a parent");
    // The worker `quorra_archive` converts in, named to the program because the program is not
    // beside it (ADR 4553).
    let transform_worker = artifacts
        .executable("quorra-transform", "quorra-transform-worker", &[])
        .expect("the matching transform worker is built");
    let program = Program::named("quorra_open_a_page", private, &artifacts, side);
    let compiled = Command::new(&cc)
        .arg("-std=c11")
        .arg("-Wall")
        .arg("-Wextra")
        .arg("-Werror")
        .arg("-O2")
        .arg("-I")
        .arg(crate_root.join("include"))
        .arg(crate_root.join("c/open_a_page.c"))
        .arg("-o")
        .arg(&program.path)
        .arg(&library)
        // The library is not installed anywhere a loader looks, so the path it was linked against
        // is recorded in the program. That is a test fixture's answer and not a shipping one.
        .arg(format!("-Wl,-rpath,{}", library_dir.display()))
        .output()
        .expect("the compiler runs");
    assert!(
        compiled.status.success(),
        "{cc} refused the header or the program:\n{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    // `-Werror` above means this is already empty, and saying so is what makes the assertion
    // above about *errors* rather than about noise.
    assert!(
        compiled.stderr.is_empty(),
        "the C compiler had something to say:\n{}",
        String::from_utf8_lossy(&compiled.stderr)
    );

    let document = crate_root.join("../../doc/PDF20_AN001-BPC.pdf");
    let form = private.join("quorra_form_fixture.pdf");
    std::fs::write(&form, form_fixture())
        .expect("the fixture is written in the private test directory");
    let ran = program
        .command()
        .arg(&document)
        .arg(&form)
        .env("QUORRA_TRANSFORM_WORKER", &transform_worker)
        .output()
        .expect("the program runs");
    let said = String::from_utf8_lossy(&ran.stdout).into_owned();
    println!("{said}");
    assert!(
        ran.status.success(),
        "the C program failed:\n{}",
        String::from_utf8_lossy(&ran.stderr)
    );

    what_it_printed(&said);
    // The open read no outline, so its announcement had no section; the preparation, run and
    // handed back through the ABI, announces page one again under §12.3.3's item whose
    // destination is page one — the note's title item, whose `/Title` breaks the line after
    // "001:" (ADR 1553).
    let prepared = said.contains("prepared: page 1 is in \"PDF 2.0 Application Note 001:");
    // A worker reads the outline itself after page one, and there is nothing for the caller to read.
    assert_eq!(prepared, side == Side::Here, "{said}");
    let confinement = match side {
        Side::Here => "confinement: the document is read in this process: ",
        Side::Workers => "confinement: the document is read in a process of its own: ",
    };
    assert!(said.contains(confinement), "{said}");
    assert!(
        said.contains("archive: ") && !said.contains("archive: 0 byte(s) written"),
        "the conversion wrote its file:\n{said}"
    );
    a_page_s_structure_crosses(&said);
}

/// The readers of a page's structure, reached from C over a tagged document: each element's layout
/// (`quorra_structure_layout`, ADR 3278), the languages inside its name
/// (`quorra_structure_language_run`, ADR 8950) and what cut the tree (`quorra_structure_cut`, ADR
/// 8974). A layout is answered for every element, and the note states an alignment on some; each
/// reader refuses what is past the last. The note is in one language throughout, so no run of a
/// name is answered here; `structure_layout_and_languages.rs` holds one that is.
fn a_page_s_structure_crosses(said: &str) {
    let page = said
        .lines()
        .find(|line| line.starts_with("  page 1: ") && line.contains(" node(s), root is "))
        .unwrap_or_default();
    assert!(
        !page.is_empty(),
        "the document is tagged, and page one has a tree:\n{said}"
    );
    let counted = |what: &str| -> Option<usize> {
        page.split([',', ':'])
            .find_map(|part| part.trim().strip_suffix(what)?.trim().parse().ok())
    };
    assert!(counted("node(s)") > Some(0), "{page}");
    assert_eq!(counted("laid out"), counted("node(s)"), "{page}");
    assert!(counted("aligned") > Some(0), "{page}");
    for expected in [
        "layout past the last node refused",
        "language run past the last node refused",
        "cut answered",
        "cut past the last entry refused",
    ] {
        assert!(page.contains(expected), "expected {expected:?} in {page}");
    }
}

/// The numbers the C program printed, checked here rather than in the C.
///
/// So that a change to the ABI that still *runs* cannot pass by printing something else. The
/// application note is five pages, its outline is fourteen rows, its first page is where a search
/// for "black point" lands, and the page after it draws.
fn what_it_printed(said: &str) {
    for expected in [
        "abi 3 (header 3), 40 event kind(s) (header 40)",
        // ISO 19005's conversion asked for at the reader's default level, granted once, and its
        // report's first line naming the profile the library listed second (ADR 1954), and that
        // profile's own sentence as the windows offer it (ADR 1966).
        "archive: 8 profile(s), the second at-least-a-scan: Convert whenever a mitigation exists. \
         Keep at least what a scan of the pages would keep, and more wherever that costs nothing.",
        "archive: 1 grant(s), ",
        "line(s), the first: converting to PDF/A-2b under the profile \"at-least-a-scan\"",
        // Converted in the worker, and the file and the JSON both handed back (ADR 4553).
        "JSON report present",
        "Opened says document 1 has 5 page(s)",
        "page 1 of 5 (5 page(s) in the document)",
        "outline: 14 row(s)",
        // The application note is unsigned, so no policy references a trusted list; the answer is
        // an empty list rather than no answer, which is a document that is open (ADR 2936).
        "trusted list references: 0",
        // Annex O's `search`, pumped one page at a time by the C loop, and the view moves to the
        // page the occurrence is on, which is the annex's "selecting the first matching word in
        // the document" as far as a C caller can see it. The first occurrence is page one's title,
        // set as `[(B) -5 (la) 1 (c)] TJ` in a `1 Tf` font under `32 0 0 32 Tm`: §9.4.4's
        // displacement is in text space, where `-5` is 0.005 em and no word gap, so the readback
        // is "Black Point" at bytes 57..68 after "Application Note\n2018-09\nPDF 2.0 Application
        // Note 001: \n\n" (ADR 1490). One step, for the one page searched.
        "search: found on page 1, bytes 57..68, after 1 step(s)",
        // `quorra_page_text` hands over the readback the search reads, at every level (ADR
        // 2844), so the eleven bytes the search names are, in page one's own text, the title's
        // "Black Point" by the §9.4.4 reading above.
        "page 1's text, bytes 57..68: \"Black Point\"",
        "after the search: page 1 of 5",
        "after the turn: page 2 of 5, drawn in ",
        "frame: page 2, 708x1000, format 0, 2832000 byte(s)",
        // ADR 0346's enumerations, each line read off the library. The two counted enumerations,
        // the name it gives a number it does not define, and the refusal an enumeration this ABI
        // *takes* answers with are the whole of what C has in place of a build failure — so they
        // are asserted rather than printed.
        "control kinds 8 (header 8), row kinds 11 (header 11), unknown is unknown",
        "an undefined pointer action: the message at that index is not of the kind this accessor \
         reads",
        // The note states no optional content and no `/EmbeddedFiles` tree. Both answer an
        // **empty list** rather than `QUORRA_NO_ANSWER`, which is `viewer-core`'s existing choice
        // and worth pinning here rather than assuming: a document with no layers has answered the
        // question, and the two would be the same picture in a panel and different sentences in a
        // status bar.
        // Where the reader is looking, taken away and put back (ADR 0737). **The values are
        // asserted as well as the verdict**, and that is not belt and braces: "exactly" compares
        // one answer with another, so an accessor that reported the same wrong number twice would
        // satisfy it. The numbers below are the note's own first page at 2.5 logical pixels per
        // user unit in an 800x1000 window — larger than the window on both axes, so a scroll of
        // (40, 120) is clamped to the page's own corner and the offset is not something a caller
        // could have asked for.
        "view: page 0, zoom 3 at 2.500, scroll 385.1,672.4",
        "view restored: exactly",
        // Table 22's bit 5 is asked by `quorra_copy` and nowhere else, so the copy text has no
        // answer before one; after it, the readback is the `QUORRA_EVENT_COPIED`'s own string, in
        // the logical order the note's structure tree gives (ADR 2087).
        "copy before quorra_copy: there is nothing to answer with",
        "in logical content order, the event's own text: 1",
        "layers: 0 row(s)",
        "attachments: 0 row(s)",
        // §12.7's form, on the fixture in the private test directory. Two fields, the check box ticked
        // with the name the library handed over, and the edit read back rather than assumed.
        "form: 3 field(s)",
        "[0] Entry flags 0",
        "ticking ticked with the state Yes",
        "after the edit: 1 widget(s) on",
        "dirty after the edit: 1",
        // **The C program saves between the two**, so the undo takes back an edit the file already
        // holds and the document is unsaved again: `Open::dirty` means "the cursor is not where the
        // last save left it", not "the log is not empty", which would answer the same for a
        // document saved and one never saved at all.
        "dirty after the undo: 1",
        // Table 172's `/RC` as runs (ADR 1655): three pieces, the middle one the note's red bold
        // Courier run with its two points of spacing, read through the header's own structs.
        "rich: 1 paragraph(s), 0 unapplied; paragraph 0 align 0, 3 piece(s)",
        "rich piece 1: \"red\" bold 1 colour 1.00,0.00,0.00 family Courier spacing 2.0pt",
        "rich piece 2: \" word\t\"",
        // The paragraph's stops as it states them: the interval and one right-aligned stop.
        "rich tabs: 1 stated, interval 1 at 36.0pt",
        "rich tab 0: align 2 at 72.0pt",
        // Its leader crosses with it (ADR 1726): a rule, dashed, two points thick, and broken
        // across the stop's 72 points from the margin as a dash every eight — nine pieces, each
        // a left edge and a width.
        "rich leader 0: pattern 2 style 1 thickness 1 at 2.0pt; 18 float(s) across 72pt",
        // The window names its note, object 9, and the note retyped through it is what the
        // window shows next (ADR 1726).
        "note 9 0 retyped: \"retyped\"",
        // The eight commands RFC 0010 section 3.1 priced (ADRs 2060, 2061). The clock is what the
        // save writes as Table 166's `/M`, a server's FDF answer is the field's value, and an
        // answer to a script that is not waiting reaches nothing.
        "clock: the save writes /M as the caller's clock said: 1",
        "respond: the field holds the server's value: 1",
        "an answer to a script that is not waiting: 0 event(s)",
        // `viewer_host::keys`' table through `quorra_key_press` (ADR 2072): the counts against the
        // header's, the acts the windows' keys come to, the markup key's sentence with nothing
        // selected, and Space on the push-button the Tab key reached — whose §12.7.6.2 submission
        // owes Table 240 bit 11, set without bit 8, as a sentence beside the request.
        "keys 52 (header 52), acts 52 (header 52), unknown is unknown",
        "keyboard: Down scrolls 60.0, Control + F is Find, F presenting is Nothing, Control + T is \
         Nothing, Escape warned is AbortDrawing",
        "keyboard: H with nothing selected says \"Select some text on the page first",
        "keyboard: Space on the focused button 11 submits to https://example.org/submit, owing 1 \
         sentence(s): the form asks to be sent in a way that does not fit together (Table 240 bit \
         11's ExclNonUserAnnots shall be used only when",
        // A page past `MAX_PIXELS` under `QUORRA_OVERSIZE_LISTED`: asked for whole at 40 logical
        // pixels per unit rather than refused, and drawn as a window of the viewport grown by a
        // quarter on each side — 1200 x 1500, and no pixel more, since the page stands on a whole
        // one (ADR 10141).
        "oversize: page 2 is 23812x33676, a window 1200x1500 at ",
        // And what the window's draw declined handed back, which for this page is nothing
        // (ADR 2316); `session`'s own test draws a window that declines a mark.
        "oversize: what the window declined, told: 0 event(s)",
        "ok",
    ] {
        assert!(
            said.contains(expected),
            "the C program did not say {expected:?}"
        );
    }
    // And the page is not blank, which is the one thing a count of bytes cannot say. The line the
    // count is read out of also carries a wall clock, which is why it is split on the semicolon
    // rather than matched whole: a number that moves between runs is not something to assert.
    let inked = said
        .lines()
        .find(|line| line.starts_with("copied 2832000 byte(s) in "))
        .and_then(|line| line.split("); ").nth(1))
        .and_then(|rest| rest.split(' ').next())
        .and_then(|count| count.parse::<usize>().ok())
        .expect("the program says how many pixels are not white");
    assert!(inked > 1000, "only {inked} pixels of the page are inked");
    // The three wall clocks are printed rather than asserted on — a machine's speed is not this
    // test's business — but that they were *taken* is: a C host measures its own time to first
    // page, because the viewer has no clock (rule 3).
    for measured in [
        "first page drawn and handed back at ",
        "after the turn: page 2 of 5, drawn in ",
    ] {
        assert!(
            said.contains(measured),
            "the C program did not measure {measured:?}"
        );
    }
}

/// `quorra_window` from C: `c/drive_a_window.c` runs the loop a toolkit host runs — a resize, the
/// window's timer, some keys, an answer — and every one of them is one call and the same reading of
/// what the window owes, then the rows, the marks and a control's commit read and sent through it
/// (RFC 0010 section 3.2a, ADRs 2088 and 2104).
#[test]
fn a_c_program_drives_a_window_one_call_per_thing_that_happened() {
    drive_a_window(Side::Here);
}

/// The same program, in a folder the worker is not in.
#[test]
fn a_c_program_drives_the_same_window_over_workers() {
    drive_a_window(Side::Workers);
}

fn drive_a_window(side: Side) {
    let Some(cc) = compiler() else {
        println!("skipped: no C compiler on this machine");
        return;
    };
    let crate_root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let workspace = crate_root.join("../..");
    let artifacts = Artifacts::new(&workspace).expect("the native Cargo profile is identified");
    let private = &files_of(side, artifacts.fixtures());
    // The `cdylib`, for the first test's reason.
    let library = artifacts
        .library("viewer-ffi")
        .expect("the matching cdylib is built");
    let library_dir = library.parent().expect("the cdylib has a parent");
    let worker = artifacts
        .executable("pdf-script-worker", "pdf-script-worker", &["engine"])
        .expect("the matching script worker is built with its engine");
    let program = Program::named("quorra_drive_a_window", private, &artifacts, side);
    let compiled = Command::new(&cc)
        .args(["-std=c11", "-Wall", "-Wextra", "-Werror", "-O2", "-I"])
        .arg(crate_root.join("include"))
        .arg(crate_root.join("c/drive_a_window.c"))
        .arg("-o")
        .arg(&program.path)
        .arg(&library)
        .arg(format!("-Wl,-rpath,{}", library_dir.display()))
        .output()
        .expect("the compiler runs");
    assert!(
        compiled.status.success() && compiled.stderr.is_empty(),
        "{cc} refused the header or the program:\n{}",
        String::from_utf8_lossy(&compiled.stderr)
    );

    let document = crate_root.join("../../doc/PDF20_AN001-BPC.pdf");
    // A file of the window's own, beside the first test's, so the two may run at once.
    let form = private.join("quorra_window_form_fixture.pdf");
    std::fs::write(&form, form_fixture())
        .expect("the fixture is written in the private test directory");
    let script = private.join("quorra_window_script_fixture.pdf");
    std::fs::write(&script, script_fixture())
        .expect("the fixture is written in the private test directory");
    // The reader's directory: one file that is neither a certificate nor a PDF, so that both the
    // anchors and the target documents refuse it by name (ADR 2156).
    let directory = private.join("quorra_window_reader_words");
    std::fs::create_dir_all(&directory)
        .expect("the directory is made in the private test directory");
    std::fs::write(
        directory.join("words.txt"),
        b"neither a certificate nor a PDF\n",
    )
    .expect("the file is written");
    let audience = private.join("quorra_window_audience_fixture.pdf");
    std::fs::write(&audience, audience_fixture())
        .expect("the fixture is written in the private test directory");
    let placed = private.join("quorra_window_placed_fixture.pdf");
    std::fs::write(&placed, placed_fixture())
        .expect("the fixture is written in the private test directory");
    let held = written_to(private, "quorra_window_held_fixture.pdf", &held_fixture());
    let ran = program.command()
        .arg(&document)
        .arg(&form)
        .arg(&script)
        .arg(&directory)
        .arg(&audience)
        .arg(&placed)
        .arg(&held)
        .env("PDF_SCRIPT_WORKER", &worker)
        // Two seconds rather than the reader's wait, so the question left unanswered is withdrawn
        // inside the test (ADR 1643).
        .env("PDF_VIEWER_SCRIPT_ANSWER_WAIT_MS", "2000")
        .output()
        .expect("the program runs");
    let said = String::from_utf8_lossy(&ran.stdout).into_owned();
    println!("{said}");
    assert!(
        ran.status.success(),
        "the C program failed:\n{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    what_the_window_owed(&said);
    what_the_settings_answered(&said);
    what_the_settings_said(&said);
    what_the_titles_say(&said);
    let union = written_to(private, "quorra_window_union_fixture.pdf", &union_fixture());
    the_declined_page_is_titled(&program, &union);
    let enforced = written_to(
        private,
        "quorra_window_enforced_fixture.pdf",
        &enforced_fixture(),
    );
    the_enforced_scaling_is_held_where_the_level_obeys(&program, &enforced);
    let stamped = written_to(private, "quorra_print_losses_fixture.pdf", &stamp_fixture());
    the_losses_hold_the_job_at_the_readers_level(&program, &stamped, true);
    let plain = written_to(private, "quorra_print_plain_fixture.pdf", &placed_fixture());
    the_losses_hold_the_job_at_the_readers_level(&program, &plain, false);
}

/// `QUORRA_NO_ANSWER`'s message, as `quorra_status_message` gives it.
const NO_ANSWER: &str = "there is nothing to answer with";
/// `QUORRA_WRONG_KIND`'s.
const WRONG_KIND: &str = "the message at that index is not of the kind this accessor reads";

/// ISO 32000-2 §12.5.5: a `Stamp` with no `/AP`, which no construction here draws (ADR 4337 point
/// 4), as object 4 with Table 167's Print flag (`/F 4`) set.
fn stamp_fixture() -> Vec<u8> {
    written(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Annots [4 0 R] >>\nendobj\n\
         4 0 obj\n<< /Type /Annot /Subtype /Stamp /F 4 /Rect [20 20 120 60] /Name /Draft >>\nendobj\n",
    )
}

/// ADR 4337 point 5 through the ABI (ADR 4797): `quorra_print_hold` refuses the stamped job at
/// `refuse`, asks at `ask` — every loss named with its page and object, and a declined sentence —
/// prints and says at `warn`, and prints unsaid at `print`; a page with nothing to lose prints at
/// every level with nothing to say, which is the control (trap 13). Before a print operation
/// there is no job to hold, and a level that is none is refused. A window opened under
/// `QUORRA_POLICY_PRINT_LOSSES` holds its print key's job the same way before its `PRINT` record
/// (ADR 4829).
fn the_losses_hold_the_job_at_the_readers_level(program: &Program, document: &Path, lossy: bool) {
    let ran = program
        .command()
        .arg("--losses")
        .arg(document)
        .output()
        .expect("the program runs");
    let said = String::from_utf8_lossy(&ran.stdout).into_owned();
    println!("{said}");
    assert!(
        ran.status.success(),
        "the C program failed on the held job:\n{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    // A part may be several lines, as the question's reasons are: it ends where the next one is said.
    let line = |level: &str, part: &str| -> String {
        let (_, from) = said
            .split_once(&format!("held {level} {part}: "))
            .expect("the program says each part of the decision at each level");
        let part = from.split_once("\nheld ").map_or(from, |(part, _)| part);
        part.trim_end().to_owned()
    };
    for (level, verdict) in [("refuse", 2), ("ask", 1), ("warn", 0), ("print", 0)] {
        let verdict = if lossy { verdict } else { 0 };
        let expected = format!(
            "held {level}: verdict {verdict}; before the job: {NO_ANSWER}; level 7: {WRONG_KIND}"
        );
        assert!(said.contains(&expected), "missing {expected:?} in:\n{said}");
        assert_eq!(line(level, "title"), "Marks this print would leave out");
    }
    let named = |words: String| {
        assert!(
            words.contains("page 1") && words.contains("object 4"),
            "{words}"
        );
    };
    if lossy {
        named(line("refuse", "said"));
        named(line("ask", "reasons"));
        assert!(line("ask", "choice").contains("What a Document May Do"));
        named(line("ask", "declined"));
        named(line("ask", "each"));
        named(line("warn", "said"));
        assert_eq!(line("print", "said"), NO_ANSWER);
    } else {
        for level in ["refuse", "ask", "warn", "print"] {
            assert_eq!(line(level, "said"), NO_ANSWER, "{level}");
            assert_eq!(line(level, "reasons"), NO_ANSWER, "{level}");
        }
    } // The window route (ADR 4829): the same hold before the `PRINT` record, which is what lets the
    // caller print — refused and declined jobs owe none and say so, and the question names the
    // stamp. The plain page owes its record at every level without a word (the control).
    for (level, owed) in [
        ("refuse", (0, 0, 0, 0, 1)),
        ("ask, no", (1, 1, 0, 0, 1)),
        ("ask, yes", (1, 1, 0, 1, 0)),
        ("warn", (0, 0, 1, 1, 0)),
        ("print", (0, 0, 1, 1, 0)),
    ] {
        let (questions, stamp_named, before, after, refused) =
            if lossy { owed } else { (0, 0, 1, 1, 0) };
        let expected = format!(
            "window held {level}: {questions} question(s) naming the stamp {stamp_named}, {before} \
             print(s) before the answer, {after} after, {refused} said nothing was printed"
        );
        assert!(said.contains(&expected), "missing {expected:?} in:\n{said}");
    }
}

/// §12.2's `/Enforce` reaches a C caller's own dialogue, through a window's `PRINT` record and a
/// viewer's `QUORRA_EVENT_PRINTING` alike (ADR 2908). Table 147: the names in `/Enforce` "shall
/// not be overridden by subsequent selections in the application user interface", and the
/// reader's level decides whether this reader obeys (ADR 2840's table): `off` and `warn` leave the
/// scaling the reader's, `on` holds it, `ask` asks once and its `no` holds it. Held, the scaling the
/// caller keeps is the document's `/PrintScaling /None` — `QUORRA_PRINT_SCALING_NONE`, 1 — and
/// unheld it is `APP_DEFAULT`, 0, the caller's own. The unheld levels are the control (trap 13).
fn the_enforced_scaling_is_held_where_the_level_obeys(program: &Program, enforced: &Path) {
    let ran = program
        .command()
        .arg("--enforced")
        .arg(enforced)
        .output()
        .expect("the program runs");
    let said = String::from_utf8_lossy(&ran.stdout).into_owned();
    println!("{said}");
    assert!(
        ran.status.success(),
        "the C program failed on the enforcing document:\n{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    for (level, questions, held) in [
        ("off", 0, false),
        ("warn", 0, false),
        ("on", 0, true),
        ("ask, no", 1, true),
        ("ask, yes", 1, false),
    ] {
        let (held, scaling) = (u8::from(held), u8::from(held));
        let window = format!(
            "window enforced {level}: {questions} question(s), 1 print(s), held {held}, \
             scaling {scaling}\n"
        );
        assert!(said.contains(&window), "missing {window:?} in:\n{said}");
        let viewer =
            format!("viewer enforced {level}: 1 grant(s), held {held}, scaling {scaling};");
        assert!(said.contains(&viewer), "missing {viewer:?} in:\n{said}");
        // §12.2's `/PickTrayByPDFSize` chooses each sheet by the page's size, asked before the
        // page is drawn (ADR 2919): the fixture's `/MediaBox [0 0 200 100]`, whatever the level.
        let sized = format!("viewer enforced {level}: page 1 prints at 200 by 100; page 2: ");
        assert!(said.contains(&sized), "missing {sized:?} in:\n{said}");
    }
}

/// `bytes` written as `name` in the private test directory, and its path.
fn written_to(private: &Path, name: &str, bytes: &[u8]) -> std::path::PathBuf {
    let path = private.join(name);
    std::fs::write(&path, bytes).expect("the fixture is written in the private test directory");
    path
}

/// The union's decline named in the C window's title as the toolkits' drive step 89 reads theirs:
/// planted in the program's environment (`PDFVIEWER_PLANT_OPEN_ROW`, ADR 2290), and once without,
/// the control that must stay silent (trap 13).
fn the_declined_page_is_titled(program: &Program, union: &Path) {
    let titled = |planted: bool| {
        let mut run = program.command();
        run.arg("--declined").arg(union);
        if planted {
            run.env("PDFVIEWER_PLANT_OPEN_ROW", "1");
        } else {
            run.env_remove("PDFVIEWER_PLANT_OPEN_ROW");
        }
        let ran = run.output().expect("the program runs");
        let said = String::from_utf8_lossy(&ran.stdout).into_owned();
        println!("{said}");
        assert!(
            ran.status.success(),
            "the C program failed on the declined page:\n{}",
            String::from_utf8_lossy(&ran.stderr)
        );
        said
    };
    let planted = titled(true);
    assert!(
        planted.contains(
            "window declined: title: quorra_window_union_fixture.pdf — page 1 of 1 — drawn on the \
             processor: this window does not use the graphics card — fine edges drawn a \
             little coarser on page 1"
        ),
        "planted, the title does not name the page: {planted}"
    );
    let control = titled(false);
    assert!(
        control.contains(
            "window declined: title: quorra_window_union_fixture.pdf — page 1 of 1 — drawn on the \
             processor: this window does not use the graphics card\n"
        ),
        "unplanted, the title names a decline: {control}"
    );
}

/// The lines the toolkit windows' drive steps 105 and 106 read off their windows, as the C window
/// states them (ADR 2328).
fn what_the_titles_say(said: &str) {
    for expected in [
        // The same page where the platform places every window itself (`positions = 0`): fitted,
        // not moved, and the centre it was not given said and named in the title after the
        // caption, as the toolkits' titles name it (ADRs 2308, 2328).
        "said: this document asks for its window in the centre of the screen; this \
         platform places every window itself",
        "window uncentred: 1 resize(s), 0 move(s), then there is nothing to answer with; title: \
         quorra_window_placed_fixture.pdf — page 1 of 1 — drawn on the processor: this window does \
         not use the graphics card — not centred: the platform places this window",
        // Table 29's `FullScreen`: the link's question held while the deck presents, said and owed
        // as no record, then put up by Escape and answered "Do not" (ADR 2309).
        "window held: presenting 1, 0 question(s) while presenting, \"a question waits until the \
         presentation ends\"; after Escape presenting 0, 1 question(s), answered: \
         declined — you answered \"Do not\"; title: quorra_window_held_fixture.pdf — page 1 \
         of 1",
    ] {
        assert!(
            said.contains(expected),
            "the C program did not say {expected:?}"
        );
    }
}

/// Every setting as a list (ADR 11419): the name written in its row, and a number that is none refused
/// with a reason.
fn what_the_settings_said(said: &str) {
    for expected in [
        "window settings: named \"Grace\"; lots: there is nothing to answer with",
        "\"Write a whole number, or 0 for none.\"; leads: there is nothing to answer with",
    ] {
        assert!(said.contains(expected), "not {expected:?} in {said}");
    }
}

/// What the settings a host states answered, the reader's words among them, and what there is before a
/// document.
fn what_the_settings_answered(said: &str) {
    for expected in [
        // The levels a host states, by word and by number, read as every window reads them; the
        // refusal is `--links=`' own sentence, and the form's submission is refused under them
        // where the default level asked (ADR 2120).
        "settings: --submissions=refuse taken 1, --cpu taken 0; --links=sometimes: the message at \
         that index is not of the kind this accessor reads, \"--links=sometimes: no such level. \
         One of refuse, ask, warn, open\"",
        "window under the stated levels: 0 question(s); ",
        // Before there is a document: the words are there, no file is, and the last time has nothing
        // to open (ADR 11443).
        "without a document: \"Open…\", 0 file(s); the last time: there is nothing to answer with; \
         under other settings: there is nothing to answer with",
        // The reader's other words, by word and by number, refused in the command line's
        // sentences; the file in the directory said by name for the anchors and for the target
        // documents, as the toolkit windows say it; the conversion stated is where the chooser
        // starts; and the print key ends the print that stands (ADRs 2156, 2157).
        "reader: --reader-name used 2, --accept-unknown-revocation used 1; --trust-anchors \
         alone: the message at that index is not of the kind this accessor reads, \
         \"--trust-anchors wants a directory of PEM or DER certificates\"; no such directory: \
         the message at that index is not of the kind this accessor reads; word 6: the message at \
         that index is not of the kind this accessor reads; target 99: the index names nothing",
        "said: words.txt in the trust anchor directory is neither DER nor a PEM CERTIFICATE block",
        "window under the reader's words: the chooser starts on 1 and 0",
    ] {
        assert!(
            said.contains(expected),
            "the C program did not say {expected:?}"
        );
    }
}

/// What the window owed the C program, checked here rather than in the C, as
/// [`what_it_printed`] checks the vocabulary's program.
fn what_the_window_owed(said: &str) {
    for expected in [
        // The counted kinds against the header's, and a path that names no file refused by its
        // own status rather than opened into a window that says nothing.
        "owed kinds 37 (header 37), unknown is unknown",
        "errands 3, over them \"One Thing with a File\"; the first is smaller, begun after --errand",
        // The host's opener refused an OPEN_URI record's URL; the window says it, and a null
        // argument is refused by status (ADRs 3217, 3219).
        "window open failed: \"https://example.org/clip.mp4\" was handed to the program hosting this \
         window, for the platform's own opener, which did not open it: no player; null is 1",
        // `viewer_host::Tab`'s six, in the order and the words every window shows them.
        "panels offered 8 (header 8): Contents Pages Layers Files Read About Comments Finds",
        "an unreadable file: the file named could not be opened for reading",
        // Table 147's `/FitWindow` and `/CenterWindow` (ADR 2308): a 200 by 100 page fitted to the
        // width of an 800-pixel page area is drawn 800 by 400, so a window of 800 by 640 whose page
        // area is 800 by 600 becomes 800 by 440; then its outer 810 by 470 is centred on a 1920 by
        // 1080 work area at 555, 305, and nothing more is owed; the document states no full screen.
        "window placement: 1 resize(s) to 800x440, 1 move(s) to 555,305, then there is nothing to \
         answer with; full screen 0",
        // Table 29's `/PageLayout`, obeyed when the document opened and said, as every window says
        // it.
        "said: this document asks for the page layout Continuous",
        // The first resize joined the open and the timer ran until the window asked for none: page
        // one, drawn on the drawing thread at the 800 x 1000 viewport, the size the vocabulary's
        // program gets for page two at the same viewport.
        "window frame: 1 picture(s), page 1, 708x1000 shown 708x1000, 2832000 byte(s); ",
        // What a screen reader is told (ADR 11634): §12.4.2's label with the page counted, and the first
        // element with words, which is a figure called by its `/Alt` (§14.9.3); past the last is refused.
        "window told: \"page Cover (1 of 5)\" is a page, its first words are of kind 8, \"PDF Association \
         logo\", placed 1, past the last is 2, with text, and stands",
        // §12.2's `/DisplayDocTitle` title, then the caption: §12.4.2's label, the page counted,
        // and §12.3.3's item the page is in.
        "window title: PDF 2.0 Application Note 001: Usage of Black Point Compensation — Cover — \
         page 1 of 5",
        // The panels' rows, read on the record the open owed through the vocabulary's own
        // handles: §12.3.3's fourteen items (mutool lists the same fourteen, as evidence), the
        // five pages, and §12.4.2's label for the first (ADR 2104). The information is ADR 11314's
        // *About*: the four fields, the four other entries the file has of §14.3.3's Table 349, the
        // heading of all that is known and the row that saves it, and two rows for each of the
        // eleven things known: the file's six entries and five more that only its XMP states.
        " owed, 14 outline row(s), 32 property row(s), 5 page(s); page 1 is \
         labelled \"Cover\" (ok), its thumbnail: ok",
        // Page Down is a message the window sent itself, so nothing is handed back.
        "window frame: 1 picture(s), page 2, 708x1000",
        // A window with no device lane says so after the caption (ADR 3984).
        "— page 2 of 5 — PDF 2.0 Application Note 001: Black Point Compensation — drawn on the \
         processor: this window does not use the graphics card, act Nothing",
        // Control + F is the find bar, a widget, so it is handed back; H with nothing selected is
        // the sentence `viewer_host::decide` owes, said by the window.
        "window keys: Control + F is Find, H is Nothing and said \"Select some text on the page first",
        // The find bar's search, from page two, read a page per tick: the phrase is not on the
        // copyright page and is on the third, which `pdftotext` agrees with as evidence.
        "said: searching for \"Black Point\": 5 page(s) left",
        "window search: found \"Black Point\" on page 3",
        // What a repaint draws over the frames: the page's three occurrences of the needle, any
        // case, as the search counts them, the one it landed on selected; and none once the bar
        // closed, while the selection stays.
        "window marks with the find bar open: 3 match(es), 6 selection quad(s), 0 highlight(s)",
        // The bar closed takes the occurrences away and draws no pixel again, so its repaint says
        // the marks and no picture; a pointer moved where it was changes nothing and owes no
        // repaint (ADR 2168).
        "window repaint: the find bar closed owed 1 repaint(s) changing 4 with 0 fresh picture(s); \
         the pointer where it was owed 0",
        "window marks after it closed: 0 match(es), 6 selection quad(s), 0 highlight(s)",
        "window pointer at the corner: over a link 0",
        // An outline row's click: `/Dest` names page 3, so the caption and the count follow.
        "window outline row \"Preface\" activated: PDF 2.0 Application Note 001: Usage of Black \
         Point Compensation — 2 — page 3 of 5",
        // Control and the wheel about the viewport's middle: three events of two fifths of a line
        // are one step, no event a step on its own, and the page is drawn a quarter larger; a
        // touchpad's sixty pixels back, with the fifth of a line carried, are one step out and the
        // page is drawn at the size it had (ADR 2152).
        "page 3, 884x1250 shown 884x1250",
        "window wheel repaints: frames 1, places 1, a fresh picture",
        "window wheel: 1.2 lines in three events, 1 step(s); sixty pixels back, -1; unit 7: the \
         message at that index is not of the kind this accessor reads; not a number: a number \
         does not fit the type this boundary states for it",
        "page 3, 708x1000 shown 708x1000",
        // A file chooser's answer opens in a tab of its own and takes the front; the first is
        // chosen and closed, and closing the other is the last, which the window leaves open for
        // its caller to close.
        "said: quorra_window_form_fixture.pdf opened beside — 2 document(s) open",
        "window strip: 2 document(s), quorra_window_form_fixture.pdf in front at 1, the strip \
         owed yes",
        "window closed one: closed PDF20_AN001-BPC.pdf — 1 document(s) open; the last 0",
        "window closing the other: the last 1, 1 document(s) left open",
        // Tab reaches the push-button and Space presses it: the submission's owed sentence, then
        // the reader's default level for a form leaving this machine, which asks.
        "said: page 1: this annotation submits — the form asks to be sent in a way that does not \
         fit together",
        // `viewer_host::may_submit`'s question, its reasons and its choice as one record; the
        // host stands on its first line (ADR 10555).
        "window question: The host this goes to: \u{2068}example.org\u{2069}\nThis docu | You have set this \
         reader to ask before a form is sent",
        "window answered no: declined — you answered \"Do not\". It would have been \
         POST \"https://example.org/submit\"",
        // And the question was taken by the answer, so a dialogue closed twice answers once.
        "a second answer: there is nothing to answer with",
        // And a password for a document no prompt is out for opens nothing.
        "a password nobody asked for: there is nothing to answer with",
        // The fixture's text field is a control placed over the page — the open owed the controls
        // once — and toggles nothing; a field the page does not show refuses an edit by status;
        // typed into and finished with, the field holds what was typed.
        "window form: 3 field(s), typed; 1 control record(s); toggling it: the message at that \
         index is not of the kind this accessor reads; an unknown field: there is nothing to \
         answer with",
        "window control committed: typed is \"typed in C\" (ok)",
        // What was typed is in no file, so the window may not close until the question is answered,
        // and its no closes nothing (ADR 10054).
        "window closing over typed text: may 0, \"Changes made here are in no file, and \", then 1 \
         document(s) open",
        // The measured fit: a control half the height it needs fits at a magnification `w` then
        // sends, and once every control fits `w` says so; `viewer_host::ControlFit` is the
        // arithmetic, as it is `viewer-qt`'s (ADR 2169).
        "window fit: a magnification; W said \"enlarged so that the fie\", act Nothing; once they \
         fit 0.0 and \"every field on this page has room as it is\"; no sizes: a required pointer \
         argument was null",
        // §12.9's two points, put down by two presses while measuring, are a mark the repaint says;
        // the mode ended takes them with it (ADR 2168).
        "window traced path: 4 float(s), from 100,100 to 200,100, the marks repainted; 0 after the \
         mode ended",
        // ISO 19005's chooser, a record on the six targets and the shipped profiles, starting on
        // the first of each; an index past the list leaves it out, closing it says nothing was
        // converted, and a second answer finds nothing to answer (ADR 2121).
        "archive chooser: Convert to an Archive File (PDF/A)\nA profile is the least a conversion \
         may lose",
        "window chooser: 6 target(s) from PDF/A-2b, ",
        "starting on 0 and 0, act Nothing; past the list: the index names nothing; closed: nothing \
         was converted: no target and profile were chosen; again: there is nothing to answer with",
        // Control + P asks §7.6.4.2's bit 3 on the window's own default sheet, as `viewer-qt`
        // asks it; the grant is a record, the print stands until it is ended, and once.
        "print: printing, over 5 page(s)",
        "window print: act Nothing, 5 page(s), degraded 0; finished again: there is nothing to \
         answer with; a script answer nobody asked for: there is nothing to answer with",
        // Control + Shift + P's record states the three entries; the typing language is answered
        // with the other two and read back, a tag of the wrong shape is said and changes none of
        // them, and a null tag is refused by status (ADRs 4191, 4991, 5039).
        "window preferences: act Nothing; stated \"Ada|64|de-AT\"; a tag of the wrong shape: \"",
        "\", then \"Ada|64|de-AT\"; no tag: a required pointer argument was null",
        "window print key again: \"the printed page is no longer what this window shows\"; then \
         finished: there is nothing to answer with",
        // A script's `app.alert` at the scripts' PROCEED level: the record in Adobe's numbers —
        // the question icon 2, Yes and No 2, closed answering No 3 — answered once; the second,
        // left, withdrawn by its wait (ADRs 1628, 1643).
        "window script: \"Keep it?\", icon 2, buttons 2, closed answers 3",
        "window script again: there is nothing to answer with; the second withdrawn 1, then \
         answered: there is nothing to answer with",
        // §8.11.4.4's `User` category, at the audience a host states: the layer on and its
        // rectangle drawn for a reader named Ada, off and undrawn for Grace, and the
        // configuration's own state where nobody is named — each read on the panels record the
        // open owed (ADR 2173), which over workers is owed once for what came in one call.
        "window audience: \"For Ada\" on 1 for Ada, 38400 inked; on 0 for Grace, 0 inked; on 1 \
         for nobody, 38400 inked; ",
        "ok",
    ] {
        assert!(
            said.contains(expected),
            "the C program did not say {expected:?}"
        );
    }
    let inked = said
        .lines()
        .find(|line| line.starts_with("window frame: 1 picture(s), page 1, "))
        .and_then(|line| line.split("; ").nth(1))
        .and_then(|rest| rest.split(' ').next())
        .and_then(|count| count.parse::<usize>().ok())
        .expect("the program says how many pixels of page one are not white");
    assert!(inked > 1000, "only {inked} pixels of page one are inked");
}

/// `quorra_policy_copy` from C: `c/hand_on_a_policy.c` finds the policy a signature publishes,
/// binds the caller's copy of its document and hands it to the document's validation, which
/// enforces ISO 32000-2 §12.8.3.4.4's constraints from it (ADR 3169).
///
/// **What shows the copy was enforced** is the trusted list its one trust point references: ETSI TS
/// 119 172-2 clause 4.22.2.1 b) takes that point's anchors from the list, and a policy whose copy
/// nobody handed in has no rules to reference one with (ADR 2936). The control is the same run's
/// own first reading, before the copy, which names none; an entry point that bound the copy and
/// did not hand it on would leave the second reading the same as the first.
#[test]
fn a_c_program_hands_a_fetched_policy_copy_to_the_documents_validation() {
    hand_on_a_policy(Side::Here);
}

/// The same program, in a folder the worker is not in.
#[test]
fn a_c_program_hands_the_copy_to_the_worker_that_validates() {
    hand_on_a_policy(Side::Workers);
}

fn hand_on_a_policy(side: Side) {
    let Some(cc) = compiler() else {
        println!("skipped: no C compiler on this machine");
        return;
    };
    let crate_root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let workspace = crate_root.join("../..");
    let artifacts = Artifacts::new(&workspace).expect("the native Cargo profile is identified");
    let private = &files_of(side, artifacts.fixtures());
    // The `cdylib`, for the first test's reason.
    let library = artifacts
        .library("viewer-ffi")
        .expect("the matching cdylib is built");
    let library_dir = library.parent().expect("the cdylib has a parent");
    let program = Program::named("quorra_hand_on_a_policy", private, &artifacts, side);
    let compiled = Command::new(&cc)
        .args(["-std=c11", "-Wall", "-Wextra", "-Werror", "-O2", "-I"])
        .arg(crate_root.join("include"))
        .arg(crate_root.join("c/hand_on_a_policy.c"))
        .arg("-o")
        .arg(&program.path)
        .arg(&library)
        .arg(format!("-Wl,-rpath,{}", library_dir.display()))
        .output()
        .expect("the compiler runs");
    assert!(
        compiled.status.success() && compiled.stderr.is_empty(),
        "{cc} refused the header or the program:\n{}",
        String::from_utf8_lossy(&compiled.stderr)
    );

    let document = private.join("quorra_signed_under_a_policy.pdf");
    std::fs::write(&document, signed_under_a_policy::document())
        .expect("the fixture is written in the private test directory");
    let copy = private.join("quorra_signature_policy.xml");
    std::fs::write(&copy, signed_under_a_policy::policy())
        .expect("the copy is written in the private test directory");
    let ran = program
        .command()
        .arg(&document)
        .arg(&copy)
        .output()
        .expect("the program runs");
    let said = String::from_utf8_lossy(&ran.stdout).into_owned();
    println!("{said}");
    assert!(
        ran.status.success(),
        "the C program failed:\n{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    let reference = format!("  reference: {}", signed_under_a_policy::REFERENCE);
    for expected in [
        "before: 0 reference(s)",
        "published: 1 policy copy(ies)",
        // Not a PDF, so nothing opens beside the document; the sentence says the copy is the
        // signer's and where its constraints are enforced.
        "bound: opens 0: ",
        "is the document the signer committed to",
        "The rules in it are applied to the signature when this document is checked",
        // `QUORRA_OUT_OF_RANGE` and `QUORRA_WRONG_KIND`, and nothing sent for either.
        "refused: past the list 2, another kind 3, events none",
        // The validation's own words for an enforced copy, on the event the call answered with.
        "  handed: the rules that signature was made under were applied to it (ISO 32000-2: \
         §12.8.3.4.4 ",
        "after: 1 reference(s)",
        reference.as_str(),
    ] {
        assert!(
            said.contains(expected),
            "the C program did not say {expected:?}"
        );
    }
}

/// `quorra_print_job_set_route` (ADR 5082): `gdi` with the raster prints by it, alone it is the
/// job's refusal, a later phase's word is out of range, and a null job is said.
fn the_route_is_the_executables_word(said: &str) {
    for expected in [
        "route set: 0 1",
        "gdi: exit 0",
        "route: gdi, no queue to ask CHECKPNGFORMAT, so uncompressed",
        "gdi alone: exit 2",
        "--route gdi sends every page as the oracle's raster and nothing else",
        "route null: 1",
    ] {
        assert!(
            said.contains(expected),
            "the C program did not say {expected:?}"
        );
    }
}

/// A queue's own tray from C (ADR 4973): the list, and a name the queue does not offer answered
/// when the job is prepared. Off Windows no queue's capabilities can be read, so both are status
/// 7, each saying why; on Windows the program's queue answers 2, naming its bins.
fn a_queues_own_tray_is_answered(said: &str) {
    let expected = if cfg!(windows) {
        [
            "trays: status 0, exit 0",
            "drawer: exit 2",
            "offers no tray named \"drawer\"",
        ]
    } else {
        [
            "trays: status 0, exit 7",
            "drawer: exit 7",
            "--tray \"drawer\" is a printer's own tray",
        ]
    };
    for expected in expected {
        assert!(
            said.contains(expected),
            "the C program did not say {expected:?}"
        );
    }
}

/// Where the C program's jobs read the document (ADR 5254): off Windows the default job reads it
/// in this process, as `quorra-print` does there, and says so; a job opened with no worker reads it
/// here too; and a worker that is not there stops the job at `QUORRA_PRINT_UNOPENED`.
fn where_the_document_is_read(said: &str) {
    for expected in [
        "default confinement: the document is read in this process: ",
        "in this process: the document is read in this process: ",
        "no worker: exit 3, stage 5",
    ] {
        assert!(
            said.contains(expected),
            "the C program did not say {expected:?}"
        );
    }
}

/// RFC 0017 section 4.1's `quorra_print_*` from C (ADR 4586), as far as this system reaches: the
/// settings, a silent job's refusal with its loss read from the owned batch, an interactive job's
/// one question answered and its package handed over, a run in one call, a queue that is not
/// there, and a file that is not a document. The Windows half — the dialog, the spool and the wait
/// on a real queue — is the same calls, and is the `print-windows` CI job's.
#[test]
fn a_c_program_prepares_a_print_job_reads_its_losses_and_takes_its_package() {
    let Some(cc) = compiler() else {
        println!("skipped: no C compiler on this machine");
        return;
    };
    let crate_root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let workspace = crate_root.join("../..");
    let artifacts = Artifacts::new(&workspace).expect("the native Cargo profile is identified");
    let private = artifacts.fixtures();
    let library = artifacts
        .library("viewer-ffi")
        .expect("the matching cdylib is built");
    let library_dir = library.parent().expect("the cdylib has a parent");
    let program = Program::named("quorra_print_a_job", private, &artifacts, Side::Here);
    let compiled = Command::new(&cc)
        .args(["-std=c11", "-Wall", "-Wextra", "-Werror", "-O2", "-I"])
        .arg(crate_root.join("include"))
        .arg(crate_root.join("c/print_a_job.c"))
        .arg("-o")
        .arg(&program.path)
        .arg(&library)
        .arg(format!("-Wl,-rpath,{}", library_dir.display()))
        .output()
        .expect("the compiler runs");
    assert!(
        compiled.status.success() && compiled.stderr.is_empty(),
        "{cc} refused the header or the program:\n{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    let stamp = written_to(
        private,
        "quorra_print_stamp.pdf",
        &print_fixtures::unprintable_stamp(),
    );
    let page = written_to(
        private,
        "quorra_print_page.pdf",
        &print_fixtures::vector_page(),
    );
    let out = private.join("quorra_print_stamp.xps");
    let ran = program
        .command()
        .arg(&stamp)
        .arg(&page)
        .arg(&out)
        .output()
        .expect("the program runs");
    let said = String::from_utf8_lossy(&ran.stdout).into_owned();
    println!("{said}");
    assert!(
        ran.status.success(),
        "the C program failed:\n{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    for expected in [
        // Status 5 at QUORRA_PRINT_STAGE_STOPPED, and no package: QUORRA_NO_ANSWER.
        "silent: exit 5, stage 5, package 5",
        "silent: 1 finding(s)",
        "  kind 0, page 0: page 1: ",
        // QUORRA_OUT_OF_RANGE past the batch.
        "silent: past the batch 2",
        "asked: exit 0, stage 2, question: Print with these losses?",
        "answered: exit 1",
        "delivered: exit 1, stage 4, package ",
        "starts PK",
        "asked: 1 finding(s)",
        // QUORRA_OUT_OF_RANGE for each, and the settings unchanged.
        "refused settings: 2 2 2 2 2 2 2",
        "clean: exit 0, stage 4",
        "pages: 1 of 1 (option)",
        "scale: fit (option)",
        "pages a sheet: 2",
        "collate: true (option)",
        "tray: Cassette (option)",
        "own paper: exit 0",
        "paper by each page's size: true (option)",
        // A queue's own tray is taken by the setter (ADR 4973).
        "drawer set: 0",
        "copies: 2 (option)",
        "duplex: FlipLongEdge (option)",
        "resolution: 150 dpi (option)",
        // Every page as a raster, and the two setters together refused (ADRs 4975, 4997).
        "raster: exit 0",
        "the whole page as a raster, as the reader asked (--raster)",
        "no fallback: exit 0",
        "raster and no fallback: exit 2, stage 5",
        "--raster sends every page as the oracle's raster",
        // QUORRA_NULL_ARGUMENT for each.
        "raster null: 1 1",
        // QUORRA_PRINT_SPOOL_TOO_LARGE at QUORRA_PRINT_STAGE_STOPPED (ADR 4709).
        "budgeted: exit 6, stage 5, too large 1",
        "queued: exit 7",
        "not spooled: ",
        "broken: exit 3, stage 5",
        "null: 1",
    ] {
        assert!(
            said.contains(expected),
            "the C program did not say {expected:?}"
        );
    }
    a_queues_own_tray_is_answered(&said);
    where_the_document_is_read(&said);
    the_route_is_the_executables_word(&said);
    let package = std::fs::read(&out).expect("the C program wrote the package");
    let pages = print_job::xps::read_pages(&package, &print_job::xps::Limits::default())
        .expect("the package the C program took reads back");
    assert_eq!(pages.len(), 1);
}
