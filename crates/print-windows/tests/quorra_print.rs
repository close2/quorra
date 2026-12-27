//! `quorra-print` run as a person runs it, on any system: `--dry-run` writes the package the queue
//! would be given, and these tests read it back (ADR 4428 point 1, ADR 4527). The spool itself is
//! Windows', and CI's `windows-latest` job prints these documents to "Microsoft Print to PDF".
#![expect(
    clippy::expect_used,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly rather than pass \
              by doing nothing"
)]

#[path = "support/fixtures.rs"]
mod fixtures;
#[path = "support/rule_marks.rs"]
mod rule_marks;

use std::path::PathBuf;
use std::process::Command;

/// A directory of this test's own, emptied first.
fn scratch(name: &str) -> PathBuf {
    let directory =
        std::env::temp_dir().join(format!("quorra-print-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("a scratch directory");
    directory
}

/// The program's exit status and standard output for `arguments`.
fn run(arguments: &[&str]) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_quorra-print"))
        .args(arguments)
        .output()
        .expect("quorra-print runs");
    (
        out.status.code().expect("an exit status"),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

/// The program's exit status and standard output for `arguments`, with `input` on its standard
/// input.
fn run_with_input(arguments: &[&str], input: &[u8]) -> (i32, String, String) {
    use std::io::Write as _;
    let mut child = Command::new(env!("CARGO_BIN_EXE_quorra-print"))
        .args(arguments)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("quorra-print runs");
    child
        .stdin
        .take()
        .expect("a piped standard input")
        .write_all(input)
        .expect("the input is written");
    let out = child.wait_with_output().expect("quorra-print ends");
    (
        out.status.code().expect("an exit status"),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

/// `clear` encrypted by §7.6.4's standard security handler under the user password `user`, every
/// object of it copied into the encrypted file.
fn encrypted(clear: &[u8], user: &str) -> Vec<u8> {
    use pdf_syntax::serialize::{Assembly, Form, Options};
    let source =
        pdf_syntax::Document::open_with_limits(clear.to_vec(), pdf_syntax::Limits::DEFAULT)
            .expect("the fixture opens");
    let mut assembly = Assembly::new(vec![&source]);
    for number in 1..=64 {
        let id = pdf_syntax::ObjectId::new(number, 0);
        if matches!(source.get(id), pdf_syntax::Object::Null) {
            break;
        }
        assembly.copy(0, id).expect("the assembly takes it");
    }
    assembly.set_root(pdf_syntax::ObjectId::new(1, 0));
    let mut out = Vec::new();
    pdf_syntax::serialize_encrypted(
        &assembly,
        pdf_syntax::Version { major: 1, minor: 7 },
        Options::new(Form::of(&source)),
        &pdf_syntax::Protection {
            user_password: user,
            owner_password: "the owner's",
            access: pdf_syntax::Access::ALL,
            encrypt_metadata: true,
        },
        &mut pdf_syntax::SystemEntropy,
        &mut out,
    )
    .expect("the fixture is encrypted");
    out
}

/// `bytes` written as `name` under `directory`, as a path string.
fn file(directory: &std::path::Path, name: &str, bytes: &[u8]) -> String {
    let path = directory.join(name);
    std::fs::write(&path, bytes).expect("the fixture writes");
    path.to_string_lossy().into_owned()
}

#[test]
fn pdfium_932s_shape_dry_runs_to_a_package_holding_every_field_value() {
    let directory = scratch("form");
    let form = file(&directory, "form.pdf", &fixtures::filled_form());
    let out = directory.join("form.xps");
    let out = out.to_string_lossy();
    let (status, report, errors) = run(&["--dry-run", &out, &form]);
    assert_eq!(status, 0, "{report}{errors}");
    assert!(
        report.contains("confinement: Windows confinement is not installed"),
        "{report}"
    );
    let package = std::fs::read(out.as_ref()).expect("the package was written");
    let pages = print_job::xps::read_pages(&package, &print_job::xps::Limits::default())
        .expect("the package reads back");
    assert_eq!(pages.len(), 1);
    let read: String = pages[0]
        .glyphs
        .iter()
        .map(|glyph| glyph.text.as_str())
        .collect();
    for value in fixtures::VALUES {
        assert!(read.contains(value), "{value} in {read:?}");
    }
}

/// ADR 4570: a Type 3 glyph whose description paints one fill is a glyph of a run over a font
/// rebuilt from that fill, carrying its text; one that paints two stays two paths.
#[test]
fn a_type_3_glyph_of_one_fill_prints_as_text_and_one_of_two_as_paths() {
    let directory = scratch("type3");
    let document = file(&directory, "type3.pdf", &fixtures::type3_text());
    let out = directory.join("type3.xps");
    let out = out.to_string_lossy();
    let (status, report, errors) = run(&["--dry-run", &out, &document]);
    assert_eq!(status, 0, "{report}{errors}");
    let package = std::fs::read(out.as_ref()).expect("the package was written");
    let pages = print_job::xps::read_pages(&package, &print_job::xps::Limits::default())
        .expect("the package reads back");
    let read: String = pages[0]
        .glyphs
        .iter()
        .map(|glyph| glyph.text.as_str())
        .collect();
    assert_eq!(read, "aa", "the one-fill glyphs' text, and nothing of b's");
    assert_eq!(pages[0].glyphs.len(), 2, "{:?}", pages[0].glyphs);
}

#[test]
fn table_147s_duplex_is_the_tickets_and_its_copies_need_the_readers_word() {
    let directory = scratch("vector");
    let page = file(&directory, "vector.pdf", &fixtures::vector_page());
    let out = directory.join("vector.xps").to_string_lossy().into_owned();
    let (status, report, errors) = run(&["--dry-run", &out, &page]);
    assert_eq!(status, 0, "{report}{errors}");
    // ADR 4546: §12.2 states `/NumCopies` for the print dialogue, and a silent job, which opens
    // none, says the request and prints the queue's count.
    assert!(report.contains("copies: the queue's DEVMODE"), "{report}");
    assert!(
        report.contains("the document's /NumCopies asks for 2"),
        "{report}"
    );
    assert!(
        report.contains("resolution: 300 dpi (the printer states none"),
        "{report}"
    );
    assert!(report.contains("duplex: Simplex (Table 147)"), "{report}");
    assert!(report.contains("paper: the queue's DEVMODE"), "{report}");
    let (status, report, _) = run(&[
        "--dry-run",
        &out,
        "--copies",
        "3",
        "--paper",
        "Letter",
        &page,
    ]);
    assert_eq!(status, 0, "{report}");
    assert!(report.contains("copies: 3 (option)"), "{report}");
    assert!(
        !report.contains("/NumCopies asks"),
        "the reader's count answers the request: {report}"
    );
    assert!(report.contains("paper: Letter (option)"), "{report}");
    let read = print_job::xps::read_pages(
        &std::fs::read(&out).expect("the package was written"),
        &print_job::xps::Limits::default(),
    )
    .expect("the package reads back");
    let text: String = read[0]
        .glyphs
        .iter()
        .map(|glyph| glyph.text.as_str())
        .collect();
    assert_eq!(text.replace(' ', ""), fixtures::LINE.replace(' ', ""));
}

#[test]
fn a_silent_job_refuses_a_loss_unless_the_reader_states_a_level() {
    let directory = scratch("stamp");
    let stamp = file(&directory, "stamp.pdf", &fixtures::unprintable_stamp());
    let out = directory.join("stamp.xps").to_string_lossy().into_owned();
    let (status, report, _) = run(&["--dry-run", &out, &stamp]);
    assert_eq!(status, 5, "{report}");
    assert!(report.contains("refused: page 1: "), "{report}");
    assert!(!std::path::Path::new(&out).exists(), "nothing was written");
    let (status, report, _) = run(&["--dry-run", &out, "--restrictions", "on", &stamp]);
    assert_eq!(status, 4, "{report}");
    let (status, report, _) = run(&["--dry-run", &out, "--restrictions=warn", &stamp]);
    assert_eq!(status, 1, "{report}");
    assert!(report.contains("printed with a loss: page 1: "), "{report}");
    let (status, report, _) = run(&["--dry-run", &out, "--restrictions=off", &stamp]);
    assert_eq!(status, 0, "{report}");
}

/// ADR 7045: a loss's level is `--restrictions`' `losses` key, and no operation's level lifts it.
#[test]
fn a_loss_is_answered_by_the_losses_key_and_by_no_operation() {
    let directory = scratch("stamp-losses");
    let stamp = file(&directory, "stamp.pdf", &fixtures::unprintable_stamp());
    let out = directory.join("stamp.xps").to_string_lossy().into_owned();
    let status = |list: &str| {
        let (status, report, _) =
            run(&["--dry-run", &out, &format!("--restrictions={list}"), &stamp]);
        (status, report)
    };
    let (code, report) = status("print:off,print-quality:off");
    assert_eq!(code, 5, "{report}");
    assert!(report.contains("refused: page 1: "), "{report}");
    let (code, report) = status("losses:warn");
    assert_eq!(code, 1, "{report}");
    assert!(report.contains("printed with a loss: page 1: "), "{report}");
    assert_eq!(status("losses:off").0, 0);
    assert_eq!(status("losses:on").0, 4);
    assert_eq!(status("losses:ask").0, 5, "a silent job cannot ask");
    assert_eq!(
        status("on,losses:off").0,
        0,
        "the document's /P asserts nothing here"
    );
    assert_eq!(status("losses:on,warn").0, 1);
    assert_eq!(status("losses:sometimes").0, 2);
}

#[test]
fn each_status_is_rfc_0017s() {
    let directory = scratch("statuses");
    let form = file(&directory, "form.pdf", &fixtures::filled_form());
    assert_eq!(run(&[]).0, 2, "no document");
    assert_eq!(run(&["--copies", "0", &form]).0, 2, "a malformed option");
    assert_eq!(run(&["--help"]).0, 0);
    let (status, _, errors) = run(&["--route=ipp", &form]);
    assert_eq!(status, 9, "{errors}");
    assert!(errors.contains("not built yet"), "{errors}");
    let out = directory.join("x.xps").to_string_lossy().into_owned();
    // `--raster` (ADR 4975): the dry run writes every page as the oracle's raster and says so;
    // with `--no-fallback`, which refuses every such region, it is a usage error.
    let (status, report, _) = run(&["--raster", "--dry-run", &out, &form]);
    assert_eq!(status, 0, "{report}");
    assert!(
        report.contains("whole page as a raster, as the reader asked (--raster)"),
        "{report}"
    );
    assert_eq!(
        run(&["--raster", "--no-fallback", "--dry-run", &out, &form]).0,
        2,
        "--raster and --no-fallback"
    );
    assert_eq!(
        run(&["--choose", "--dry-run", &out, &form]).0,
        2,
        "a dry run has no dialog"
    );
    assert_eq!(
        run(&["--dpi", "600", "--dry-run", &out, &form]).0,
        0,
        "--dpi"
    );
    let missing = directory.join("missing.pdf");
    assert_eq!(run(&[&missing.to_string_lossy()]).0, 3, "no such file");
    let broken = file(&directory, "broken.pdf", b"not a PDF at all");
    assert_eq!(run(&[&broken]).0, 3, "not a document");
    assert_eq!(
        run(&["--dry-run", &out, "--pages", "2", &form]).0,
        2,
        "no such page"
    );
}

/// `--raster --route gdi` (ADRs 5053 and 5054): the dry run writes the GDI band stream — no queue
/// to ask `CHECKPNGFORMAT`, so uncompressed, the budget's worst case — and says so; each sheet is
/// the page at 300 dpi with its white strips left out; past `--max-spool` it is status 6 with
/// nothing written; and the GDI route without `--raster` is a usage error, status 2.
#[test]
fn the_gdi_route_writes_bands_held_to_the_budget() {
    let directory = scratch("gdi-route");
    let two = file(&directory, "two.pdf", &fixtures::two_sizes(""));
    let out = directory.join("two.gdi");
    let written = out.to_string_lossy().into_owned();
    let (status, report, errors) =
        run(&["--raster", "--route", "gdi", "--dry-run", &written, &two]);
    assert_eq!(status, 0, "{report}{errors}");
    assert!(
        report.contains("route: gdi, no queue to ask CHECKPNGFORMAT, so uncompressed"),
        "{report}"
    );
    assert!(report.contains("white strips left out"), "{report}");
    let bytes = std::fs::read(&out).expect("the stream is written");
    let stream = print_job::gdi::read(&bytes).expect("the stream reads");
    // A Letter page and a Letter page turned, each on its own paper: 2550 × 3300 and 3300 × 2550
    // pixels at 300 dpi, each holding its blue square and leaving the rest white.
    let sizes: Vec<(u32, u32)> = stream
        .sheets
        .iter()
        .map(|sheet| (sheet.width, sheet.height))
        .collect();
    assert_eq!(sizes, vec![(2550, 3300), (3300, 2550)]);
    for sheet in &stream.sheets {
        let rows: u32 = sheet.strips.iter().map(|strip| strip.height).sum();
        assert!(
            rows > 0 && rows < sheet.height,
            "{rows} of {} rows sent",
            sheet.height
        );
    }
    let (status, json, _) = run(&[
        "--raster",
        "--route=gdi",
        "--report=json",
        "--dry-run",
        &written,
        &two,
    ]);
    assert_eq!(status, 0, "{json}");
    let job: serde_json::Value = serde_json::from_str(&json).expect("one JSON object");
    assert_eq!(job["route"], "gdi");
    let refused = directory.join("refused.gdi");
    let (status, report, _) = run(&[
        "--raster",
        "--route=gdi",
        "--max-spool",
        "100kB",
        "--dry-run",
        &refused.to_string_lossy(),
        &two,
    ]);
    assert_eq!(status, 6, "{report}");
    assert!(
        report.contains("the GDI spool passes --max-spool"),
        "{report}"
    );
    assert!(!refused.exists(), "nothing is written past the budget");
    let (status, report, errors) = run(&["--route=gdi", "--dry-run", &written, &two]);
    let said = format!("{report}{errors}");
    assert_eq!(status, 2, "{said}");
    assert!(said.contains("asked together with --raster"), "{said}");
    // A setting the job refused gives the report's own keys (ADR 4711), in either reading.
    for reading in ["--unconfined", "--confined"] {
        let (status, json, errors) = run(&[
            reading,
            "--route=gdi",
            "--report=json",
            "--dry-run",
            &written,
            &two,
        ]);
        assert_eq!(status, 2, "{json}{errors}");
        let job: serde_json::Value = serde_json::from_str(&json).expect("one JSON object");
        assert_eq!(job["status"], 2);
        assert!(
            job["stopped"]
                .as_str()
                .is_some_and(|why| why.contains("asked together with --raster")),
            "{json}"
        );
    }
}

/// `--n-up` divides one paper (ADR 4869): two pages on A4 are one sheet, and with no paper to
/// divide — a dry run has no queue to state one — it is a usage error, status 2.
#[test]
fn two_pages_a_sheet_are_one_sheet_and_need_a_paper() {
    let directory = scratch("n-up");
    let two = file(&directory, "two.pdf", &fixtures::two_sizes(""));
    let out = directory.join("two.xps").to_string_lossy().into_owned();
    let (status, report, errors) = run(&[
        "--n-up",
        "2",
        "--paper",
        "A4",
        "--scale",
        "fit",
        "--collate",
        "--dry-run",
        &out,
        &two,
    ]);
    assert_eq!(status, 0, "{report}{errors}");
    assert!(report.contains("2 pages on 1 sheets"), "{report}");
    let (status, _, errors) = run(&["--n-up", "2", "--dry-run", &out, &two]);
    assert_eq!(status, 2, "{errors}");
}

/// The placement options are read by the words `print_windows::job` reads for the C ABI too (ADR
/// 4903): each word RFC 0017 section 4.2 lists is taken, and any other is a usage error, status 2.
#[test]
fn the_placement_options_take_their_words_and_refuse_others() {
    let directory = scratch("placement-words");
    let page = file(
        &directory,
        "watermark.pdf",
        &fixtures::fixed_print_watermark(),
    );
    let out = directory
        .join("watermark.xps")
        .to_string_lossy()
        .into_owned();
    let (status, report, errors) = run(&[
        "--paper",
        "A4",
        "--scale",
        "actual",
        "--n-up",
        "4",
        "--tray",
        "sheet-feeder",
        "--dry-run",
        &out,
        &page,
    ]);
    assert_eq!(status, 0, "{report}{errors}");
    assert!(report.contains("pages a sheet: 4"), "{report}");
    for (option, word) in [("--scale", "larger"), ("--n-up", "3")] {
        let (status, _, errors) = run(&["--paper", "A4", option, word, "--dry-run", &out, &page]);
        assert_eq!(status, 2, "{option} {word}: {errors}");
    }
}

/// Any other `--tray` word is a tray of the queue's own (ADR 4949), read from the queue's
/// `PrintCapabilities` even for a dry run, since that is the queue the package is meant for: off
/// Windows there is none to read, which is status 7 and says so, and never the tray dropped.
#[cfg(not(windows))]
#[test]
fn off_windows_a_queues_own_tray_is_status_7_and_says_why() {
    let directory = scratch("own-tray");
    let form = file(&directory, "form.pdf", &fixtures::filled_form());
    let out = directory.join("form.xps").to_string_lossy().into_owned();
    let (status, report, _) = run(&["--tray", "Tray 2", "--dry-run", &out, &form]);
    assert_eq!(status, 7, "{report}");
    assert!(
        report.contains("--tray \"Tray 2\" is a printer's own tray")
            && report.contains("this build has no Windows print system"),
        "{report}"
    );
}

#[test]
fn an_encrypted_document_opens_with_the_password_on_standard_input_and_no_other() {
    let directory = scratch("password");
    let locked = file(
        &directory,
        "locked.pdf",
        &encrypted(&fixtures::vector_page(), "Ada"),
    );
    let out = directory.join("locked.xps").to_string_lossy().into_owned();
    let (status, report, _) = run(&["--dry-run", &out, &locked]);
    assert_eq!(status, 3, "{report}");
    assert!(report.contains("--password-stdin reads it"), "{report}");
    let (status, report, _) = run_with_input(
        &["--password-stdin", "--dry-run", &out, &locked],
        b"Lovelace\n",
    );
    assert_eq!(status, 3, "{report}");
    assert!(report.contains("opens neither"), "{report}");
    let (status, report, errors) = run_with_input(
        &["--password-stdin", "--dry-run", &out, &locked],
        b"Ada\r\n",
    );
    assert_eq!(status, 0, "{report}{errors}");
    let read = print_job::xps::read_pages(
        &std::fs::read(&out).expect("the package was written"),
        &print_job::xps::Limits::default(),
    )
    .expect("the package reads back");
    let text: String = read[0]
        .glyphs
        .iter()
        .map(|glyph| glyph.text.as_str())
        .collect();
    assert_eq!(text.replace(' ', ""), fixtures::LINE.replace(' ', ""));
}

/// Off Windows `--choose` and `--wait` reach the print system, which says it is not there.
#[cfg(not(windows))]
#[test]
fn off_windows_the_dialog_and_the_wait_are_status_7_and_say_why() {
    let directory = scratch("choose");
    let form = file(&directory, "form.pdf", &fixtures::filled_form());
    for option in ["--choose", "--wait=5"] {
        let (status, report, _) = run(&[option, &form]);
        assert_eq!(status, 7, "{option}: {report}");
        assert!(
            report.contains("this build has no Windows print system"),
            "{option}: {report}"
        );
    }
}

/// Off Windows the job is checked and written up to the spool, and then says why it stops.
#[cfg(not(windows))]
#[test]
fn off_windows_a_spool_is_status_7_and_says_why() {
    let directory = scratch("spool");
    let form = file(&directory, "form.pdf", &fixtures::filled_form());
    let (status, report, _) = run(&[&form]);
    assert_eq!(status, 7, "{report}");
    assert!(
        report.contains("this build has no Windows print system"),
        "{report}"
    );
}

/// `--native-colour` (ADRs 4618 and 4619): the job says it took native colour, the package carries
/// the fixture's `ICCBased` colours under one profile part and reads back, and its text is kept.
#[test]
fn native_colour_sends_iccbased_colours_under_the_documents_profile() {
    let directory = scratch("native-colour");
    let page = file(&directory, "icc.pdf", &fixtures::iccbased_colour());
    let out = directory.join("icc.xps").to_string_lossy().into_owned();
    let (status, report, errors) = run(&["--native-colour", "--dry-run", &out, &page]);
    assert_eq!(status, 0, "{report}{errors}");
    assert!(report.contains("native colour: "), "{report}");
    assert!(report.contains("(1 profile parts)"), "{report}");
    let read = print_job::xps::read_pages(
        &std::fs::read(&out).expect("the package was written"),
        &print_job::xps::Limits::default(),
    )
    .expect("the package reads back");
    let text: String = read[0]
        .glyphs
        .iter()
        .map(|glyph| glyph.text.as_str())
        .collect();
    assert_eq!(text.replace(' ', ""), fixtures::ICC_LINE.replace(' ', ""));
    let (status, report, _) = run(&["--dry-run", &out, &page]);
    assert_eq!(status, 0, "{report}");
    assert!(
        !report.contains("native colour: "),
        "off by default: {report}"
    );
}

/// `--native-colour` over a Type 3 line and a pattern-filled line (ADR 4725): the command prints
/// each, and says which of its colours went under the profile and which glyphs it kept in sRGB as
/// a run's.
#[test]
fn native_colour_says_a_type3_lines_route_and_a_pattern_lines() {
    let directory = scratch("native-text-routes");
    for (name, bytes, said) in [
        (
            "type3",
            fixtures::type3_iccbased(),
            "native colour: 2 colours under",
        ),
        (
            "pattern",
            fixtures::pattern_text(),
            "native colour: 0 colours under",
        ),
    ] {
        let page = file(&directory, &format!("{name}.pdf"), &bytes);
        let out = directory
            .join(format!("{name}.xps"))
            .to_string_lossy()
            .into_owned();
        let (status, report, errors) = run(&["--native-colour", "--dry-run", &out, &page]);
        assert_eq!(status, 0, "{name}: {report}{errors}");
        assert!(report.contains(said), "{name}: {report}");
        assert_eq!(
            report.contains("by the writer [(0, GlyphRun, 2)]"),
            name == "type3",
            "{name}: {report}"
        );
    }
}

/// `--native-colour` over the two `DeviceCMYK` fixtures (ADR 4621): each package carries one
/// profile part, the output intent's or the `/DefaultCMYK`'s, and keeps the black line's text.
#[test]
fn native_colour_sends_device_cmyk_under_the_stated_profile() {
    let directory = scratch("native-cmyk");
    for (name, bytes) in [
        ("intent", fixtures::devicecmyk_intent()),
        ("default", fixtures::defaultcmyk_colour()),
    ] {
        let page = file(&directory, &format!("{name}.pdf"), &bytes);
        let out = directory
            .join(format!("{name}.xps"))
            .to_string_lossy()
            .into_owned();
        let (status, report, errors) = run(&["--native-colour", "--dry-run", &out, &page]);
        assert_eq!(status, 0, "{name}: {report}{errors}");
        assert!(report.contains("(1 profile parts)"), "{name}: {report}");
        let read = print_job::xps::read_pages(
            &std::fs::read(&out).expect("the package was written"),
            &print_job::xps::Limits::default(),
        )
        .expect("the package reads back");
        let text: String = read[0]
            .glyphs
            .iter()
            .map(|glyph| glyph.text.as_str())
            .collect();
        assert_eq!(
            text.replace(' ', ""),
            fixtures::CMYK_LINE.replace(' ', ""),
            "{name}"
        );
    }
}

/// ADRs 4702, 4703 and 4846 from the command line: the three mesh fixtures CI prints on Windows dry-run to
/// packages whose report names no region, and the meshes read back as meshes.
#[test]
fn a_mesh_shading_dry_runs_to_brushes_with_no_region() {
    let directory = scratch("meshes");
    for (name, bytes) in [
        ("triangle-mesh", fixtures::triangle_mesh()),
        ("patch-mesh", fixtures::patch_mesh()),
        ("gouraud-triangle", fixtures::gouraud_triangle()),
    ] {
        let page = file(&directory, &format!("{name}.pdf"), &bytes);
        let out = directory
            .join(format!("{name}.xps"))
            .to_string_lossy()
            .into_owned();
        let (status, report, errors) = run(&["--dry-run", &out, &page]);
        assert_eq!(status, 0, "{name}: {report}{errors}");
        let read = print_job::xps::read_pages(
            &std::fs::read(&out).expect("the package was written"),
            &print_job::xps::Limits::default(),
        )
        .expect("the package reads back");
        assert!(
            read[0].list.commands().iter().any(|command| matches!(
                command,
                pdf_render::Command::Fill { paint: pdf_render::Paint::Shading(shading), .. }
                    if matches!(shading.kind.as_ref(), pdf_render::ShadingKind::Mesh { .. })
            )),
            "{name}: {report}"
        );
        assert!(
            !read[0]
                .list
                .commands()
                .iter()
                .any(|command| matches!(command, pdf_render::Command::Image { .. })),
            "{name}: no region: {report}"
        );
    }
}

/// ADR 4927 from the command line: the soft-mask fixture CI prints on Windows dry-runs to a package
/// whose report names no region, each mask read back as an alpha mask of one image.
#[test]
fn a_luminosity_mask_and_a_mask_with_a_transfer_dry_run_with_no_region() {
    let directory = scratch("soft-masks");
    let page = file(&directory, "soft-masks.pdf", &fixtures::soft_masks());
    let out = directory
        .join("soft-masks.xps")
        .to_string_lossy()
        .into_owned();
    let (status, report, errors) = run(&["--paper", "Letter", "--dry-run", &out, &page]);
    assert_eq!(status, 0, "{report}{errors}");
    assert!(!report.contains("fallback: "), "no region: {report}");
    let read = print_job::xps::read_pages(
        &std::fs::read(&out).expect("the package was written"),
        &print_job::xps::Limits::default(),
    )
    .expect("the package reads back");
    let list = &read[0].list;
    let masks: Vec<_> = list
        .commands()
        .iter()
        .filter_map(pdf_render::Command::mask)
        .map(|id| list.soft_mask(id).expect("a mask the list holds"))
        .collect();
    assert_eq!(masks.len(), 2, "{report}");
    assert!(
        masks.iter().all(|mask| matches!(
            mask.commands.as_slice(),
            [pdf_render::Command::Image { .. }]
        )),
        "each mask is the oracle's values as one image"
    );
}

/// RFC 0017 section 3.8: a job whose spool passes `--max-spool` is not started — status 6, the
/// figure and the budget said, and nothing written — and one inside it is sent as before.
#[test]
fn a_package_past_max_spool_is_refused_before_it_is_sent_with_its_figure() {
    let directory = scratch("max-spool");
    let page = file(&directory, "page.pdf", &fixtures::vector_page());
    let out = directory.join("page.xps").to_string_lossy().into_owned();
    let (status, report, errors) = run(&["--max-spool", "1kB", "--dry-run", &out, &page]);
    assert_eq!(status, 6, "{report}{errors}");
    assert!(report.contains("past --max-spool's 1000 bytes"), "{report}");
    assert!(!std::path::Path::new(&out).exists(), "nothing was written");
    let (status, report, _) = run(&["--max-spool=10MiB", "--dry-run", &out, &page]);
    assert_eq!(status, 0, "{report}");
    assert!(
        std::path::Path::new(&out).exists(),
        "the package was written"
    );
    for size in ["0", "lots", "-5MB", "12 parsecs"] {
        assert_eq!(
            run(&["--max-spool", size, "--dry-run", &out, &page]).0,
            2,
            "{size}"
        );
    }
}

/// RFC 0017 section 3.8: `--no-fallback` refuses (status 5) rather than draw a region as the
/// oracle's raster, naming each region; without it the region is drawn and said.
#[test]
fn no_fallback_refuses_a_region_the_oracle_would_draw_and_names_it() {
    let directory = scratch("no-fallback");
    let page = file(&directory, "multiply.pdf", &fixtures::multiplied_page());
    let out = directory
        .join("multiply.xps")
        .to_string_lossy()
        .into_owned();
    let (status, report, _) = run(&["--dry-run", &out, &page]);
    assert_eq!(status, 0, "{report}");
    assert!(report.contains("fallback: page 1, "), "{report}");
    assert!(report.contains("blend mode other than Normal"), "{report}");
    std::fs::remove_file(&out).expect("the package was written");
    let (status, report, _) = run(&["--no-fallback", "--dry-run", &out, &page]);
    assert_eq!(status, 5, "{report}");
    assert!(
        report.contains("refused: fallback: page 1, ") && report.contains("--no-fallback"),
        "{report}"
    );
    assert!(!std::path::Path::new(&out).exists(), "nothing was written");
    let vector = file(&directory, "vector.pdf", &fixtures::vector_page());
    assert_eq!(
        run(&["--no-fallback", "--dry-run", &out, &vector]).0,
        0,
        "a page with no fallback prints under --no-fallback"
    );
}

/// RFC 0017 section 4.2's `--report json`: one JSON object a document on standard output, with
/// the printer, route, resolution, pages, predicted and sent bytes, every loss and repair, and
/// every fallback region with its page, rectangle, construct and cost (ADR 4711's schema).
#[test]
fn report_json_is_one_object_a_document_holding_what_the_text_report_says() {
    let directory = scratch("report-json");
    let page = file(&directory, "multiply.pdf", &fixtures::multiplied_page());
    let out = directory
        .join("multiply.xps")
        .to_string_lossy()
        .into_owned();
    let (status, report, errors) = run(&["--report", "json", "--dry-run", &out, &page]);
    assert_eq!(status, 0, "{report}{errors}");
    assert_eq!(report.lines().count(), 1, "{report}");
    let job: serde_json::Value = serde_json::from_str(&report).expect("one JSON object");
    assert_eq!(job["schema"], "quorra-print-report/1");
    assert_eq!(job["document"], page.as_str());
    assert_eq!(job["status"], 0);
    assert_eq!(job["route"], "xps");
    assert_eq!(job["pages"]["selected"], 1);
    assert_eq!(job["pages"]["of"], 1);
    assert_eq!(job["dpi"]["value"], 300.0);
    let written = std::fs::metadata(&out)
        .expect("the package was written")
        .len();
    assert_eq!(job["bytes"]["predicted"], written);
    assert_eq!(job["bytes"]["sent"], written);
    assert_eq!(job["bytes"]["max_spool"], 512_000_000_u64);
    assert_eq!(job["dry_run"]["path"], out.as_str());
    let fallback = &job["fallbacks"][0];
    assert_eq!(fallback["page"], 1);
    assert_eq!(fallback["construct"], "blend_mode");
    assert!(
        fallback["bytes"].as_u64().is_some_and(|bytes| bytes > 0),
        "{fallback}"
    );
    assert_eq!(
        fallback["rect"].as_array().map(Vec::len),
        Some(4),
        "{fallback}"
    );
    assert!(job["losses"].as_array().is_some_and(Vec::is_empty), "{job}");
    let stamp = file(&directory, "stamp.pdf", &fixtures::unprintable_stamp());
    let (status, report, _) = run(&["--report=json", "--dry-run", &out, &stamp]);
    assert_eq!(status, 5, "{report}");
    let job: serde_json::Value = serde_json::from_str(&report).expect("one JSON object");
    assert_eq!(job["status"], 5);
    assert_eq!(job["losses"][0]["page"], 1);
    assert!(
        job["stopped"].as_str().is_some_and(|why| !why.is_empty()),
        "{job}"
    );
    assert_eq!(job["bytes"]["sent"], serde_json::Value::Null);
    assert_eq!(
        run(&["--report", "xml", &page]).0,
        2,
        "a report form not stated"
    );
}

/// ADRs 4893 to 4895: the page of a line of width 0, mixed mitres and a non-isolated group
/// dry-runs with no fallback region, so each is markup; CI prints the same page.
#[test]
fn the_stated_constructions_page_dry_runs_with_no_region() {
    let directory = scratch("stated-constructions");
    let page = file(
        &directory,
        "stated-constructions.pdf",
        &fixtures::stated_constructions(),
    );
    let out = directory
        .join("stated-constructions.xps")
        .to_string_lossy()
        .into_owned();
    let (status, report, errors) = run(&["--paper", "Letter", "--dry-run", &out, &page]);
    assert_eq!(status, 0, "{report}{errors}");
    assert!(!report.contains("fallback:"), "{report}");
    assert!(
        run(&["--no-fallback", "--dry-run", &out, &page]).0 == 0,
        "the page prints under --no-fallback"
    );
}

/// ADR 4810: the page of review 2572's findings 1 to 3 dry-runs to a package with no figure of no
/// area and no stroked subpath of no length, whose read-back, drawn by the oracle at 600 dpi,
/// shows every mark `rule_marks` derives from ISO 32000-2. CI prints the same page and reads the
/// printed PDF against the same marks (`printed_rules`), which is where clause 18 is asked.
#[test]
fn the_rendering_rules_page_dry_runs_to_the_marks_the_standard_paints() {
    use pdf_render::Rasterizer as _;
    let directory = scratch("rendering-rules");
    let page = file(
        &directory,
        "rendering-rules.pdf",
        &fixtures::rendering_rules(),
    );
    let out = directory
        .join("rendering-rules.xps")
        .to_string_lossy()
        .into_owned();
    let (status, report, errors) = run(&["--paper", "Letter", "--dry-run", &out, &page]);
    assert_eq!(status, 0, "{report}{errors}");
    let read = print_job::xps::read_pages(
        &std::fs::read(&out).expect("the package was written"),
        &print_job::xps::Limits::default(),
    )
    .expect("the package reads back");
    let list = &read[0].list;
    for command in list.commands() {
        match command {
            pdf_render::Command::Fill { path, .. } => {
                assert!(!path.collapses(), "a figure of no area: {path:?}");
            }
            pdf_render::Command::Stroke { path, .. } => {
                let bounds = path.hull().expect("a stroked figure has points");
                assert!(
                    bounds.max.x > bounds.min.x || bounds.max.y > bounds.min.y,
                    "a stroked figure of no length: {path:?}"
                );
            }
            _ => {}
        }
    }
    let target = pdf_render::TargetSpec::for_page(list, rule_marks::DPI / 72.0, 1 << 28)
        .expect("a Letter page at 600 dpi has a target");
    let raster = render_cpu::CpuRasterizer::new()
        .rasterize(list, target)
        .expect("the read-back draws");
    assert_eq!(rule_marks::failures(&raster), Vec::<String>::new());
}

/// ADR 4981: the line CI's `tiling-text` row prints dry-runs to a package whose page keeps the line
/// as glyph runs, each glyph's paint a tiled `VisualBrush` (ECMA-388 section 13.4.2.2's `Tile`), with
/// no fallback region.
#[test]
fn the_tiling_text_page_dry_runs_to_its_text_under_a_tiled_brush() {
    let directory = scratch("tiling-text");
    let page = file(&directory, "tiling-text.pdf", &fixtures::tiling_text());
    let out = directory
        .join("tiling-text.xps")
        .to_string_lossy()
        .into_owned();
    let (status, report, errors) = run(&["--paper", "Letter", "--dry-run", &out, &page]);
    assert_eq!(status, 0, "{report}{errors}");
    assert!(!report.contains("fallback:"), "{report}");
    let package = std::fs::read(&out).expect("the package was written");
    let pages = print_job::xps::read_pages(&package, &print_job::xps::Limits::default())
        .expect("the package reads back");
    let read: String = pages[0]
        .glyphs
        .iter()
        .map(|glyph| glyph.text.as_str())
        .filter(|text| !text.trim().is_empty())
        .collect();
    assert_eq!(
        read,
        fixtures::TILING_LINE.replace(' ', ""),
        "the line's text"
    );
}

/// ADR 5061: the line CI's `stroked-text` row prints, stroked and never filled, dry-runs to a
/// package whose page keeps the line as text beside its strokes, with no fallback region.
#[test]
fn the_stroked_text_page_dry_runs_to_its_text_beside_its_strokes() {
    let directory = scratch("stroked-text");
    let page = file(&directory, "stroked-text.pdf", &fixtures::stroked_text());
    let out = directory
        .join("stroked-text.xps")
        .to_string_lossy()
        .into_owned();
    let (status, report, errors) = run(&["--paper", "Letter", "--dry-run", &out, &page]);
    assert_eq!(status, 0, "{report}{errors}");
    assert!(!report.contains("fallback:"), "{report}");
    let package = std::fs::read(&out).expect("the package was written");
    let pages = print_job::xps::read_pages(&package, &print_job::xps::Limits::default())
        .expect("the package reads back");
    let read: String = pages[0]
        .glyphs
        .iter()
        .map(|glyph| glyph.text.as_str())
        .filter(|text| !text.trim().is_empty())
        .collect();
    assert_eq!(
        read,
        fixtures::STROKED_LINE.replace(' ', ""),
        "the line's text"
    );
}

/// ADRs 5031, 5062 and 5093: the ring CI's `tiling-fill` row prints dry-runs with no fallback
/// region, as the oracle's tiles, a path's brush being asked for alone, its package read back by
/// the oracle.
#[test]
fn the_tiling_fill_page_dry_runs_to_its_tiles_with_no_region() {
    let directory = scratch("tiling-fill");
    let page = file(&directory, "tiling-fill.pdf", &fixtures::tiling_fill());
    let out = directory
        .join("tiling-fill.xps")
        .to_string_lossy()
        .into_owned();
    let (status, report, errors) = run(&["--paper", "Letter", "--dry-run", &out, &page]);
    assert_eq!(status, 0, "{report}{errors}");
    assert!(!report.contains("fallback:"), "{report}");
    let package = std::fs::read(&out).expect("the package was written");
    let pages = print_job::xps::read(&package, &print_job::xps::Limits::default())
        .expect("the package reads back");
    assert_eq!(pages.len(), 1);
}

/// ADR 5093: the probe's two rings, at steps of 16 and 16.33 package units, dry-run as
/// `tiling-fill` does, with no fallback region and a package that reads back — so that what CI's
/// probe step prints differs from the default job in the brush alone.
#[test]
fn the_probe_rings_dry_run_to_their_tiles_with_no_region() {
    for (name, step) in [("tiling-ring-16", 12.0), ("tiling-ring-16.33", 12.2475)] {
        let directory = scratch(name);
        let page = file(
            &directory,
            &format!("{name}.pdf"),
            &fixtures::tiling_ring(step),
        );
        let out = directory
            .join(format!("{name}.xps"))
            .to_string_lossy()
            .into_owned();
        let (status, report, errors) = run(&["--paper", "Letter", "--dry-run", &out, &page]);
        assert_eq!(status, 0, "{name}: {report}{errors}");
        assert!(!report.contains("fallback:"), "{name}: {report}");
        let package = std::fs::read(&out).expect("the package was written");
        let pages = print_job::xps::read(&package, &print_job::xps::Limits::default())
            .expect("the package reads back");
        assert_eq!(pages.len(), 1, "{name}");
    }
}

/// The two pages CI prints with `--paper=auto`, a Letter one and an A5 one: two sheets of
/// the pages' own sizes, each with a ticket of its own.
#[test]
fn two_papers_dry_run_to_two_sheets_each_with_its_own_ticket() {
    let directory = scratch("papers");
    let pages = fixtures::framed_pages(&[(612, 792), (420, 595)]);
    let document = file(&directory, "papers.pdf", &pages);
    let out = directory.join("papers.xps");
    let out = out.to_string_lossy();
    let (status, report, errors) = run(&["--paper=auto", "--dry-run", &out, &document]);
    assert_eq!(status, 0, "{report}{errors}");
    let package = std::fs::read(out.as_ref()).expect("the package was written");
    let lists = print_job::xps::read(&package, &print_job::xps::Limits::default())
        .expect("the package reads back");
    let sizes: Vec<_> = lists
        .iter()
        .map(|list| (list.page_size.width, list.page_size.height))
        .collect();
    assert_eq!(sizes, [(612.0, 792.0), (420.0, 595.0)]);
    let holds = |needle: &str| {
        package
            .windows(needle.len())
            .any(|window| window == needle.as_bytes())
    };
    for part in ["Metadata/Page1_PT.xml", "Metadata/Page2_PT.xml"] {
        assert!(holds(part), "{part}");
    }
}
