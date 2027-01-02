//! The three verbs against documents already in the tree, through the seam and through the
//! program: exit statuses, the report, and — the load-bearing one — that a rendered page is
//! byte for byte what `render-cpu` draws, so the tool cannot become a fourth rasteriser.
//!
//! The documents are the committed ones under `doc/` (trap 4: real documents, not fragments)
//! plus one corpus document for the restriction test, skipped when the submodule is absent
//! exactly as `crates/pdf-syntax/tests/encryption.rs` skips it.

#![expect(
    clippy::expect_used,
    clippy::print_stderr,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly, and a \
              skipped test says so"
)]

#[path = "../../pdf-transform/tests/support/mod.rs"]
mod support;

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use pdf_transform::attachments::{Action, AttachmentsPlan};
use pdf_transform::images::{ImageFile, ImagesPlan};
use pdf_transform::range::Selection;
use pdf_transform::render::{ImageFormat, RenderPlan, Sizing};
use pdf_transform::{
    Budget, Exit, Listed, MemorySinks, Origin, Output, Plan, Policy, Source, apply,
};

/// A specification, which every checkout has once the `doc/specs` submodule is checked out.
fn committed(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../doc")
        .join(name)
}

/// A corpus document's path, or `None` when the submodule is not checked out.
fn corpus(name: &str) -> Option<PathBuf> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../doc/pdf.js/test/pdfs")
        .join(name);
    path.exists().then_some(path)
}

/// A new directory for one test's outputs, which no other run's files are in and which is removed
/// when the test ends.
fn scratch() -> ScratchDir {
    ScratchDir::new("pdf-transform-test")
}

/// Runs the program with these arguments in `dir`, answering (exit code, stdout, stderr).
fn run(dir: &Path, arguments: &[&str]) -> (i32, Vec<u8>, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_quorra-transform"))
        .args(arguments)
        .current_dir(dir)
        .output()
        .expect("the program runs");
    (
        output.status.code().expect("the program exited"),
        output.stdout,
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

use support::scratch_dir::ScratchDir;
use support::{decode_png, oracle};

/// The rendered page is `render-cpu`'s own raster, through the seam and through the program,
/// and the two agree byte for byte — RFC 0002 section 9's determinism, and the reason the tool is not a
/// fourth rasteriser.
#[test]
fn a_rendered_page_is_the_oracle_backends_raster_byte_for_byte() {
    let path = committed("PDF20_AN001-BPC.pdf");
    let bytes = std::fs::read(&path).expect("a committed document");
    let expected = oracle(&bytes, 0);

    // Through the seam.
    let sinks = MemorySinks::new();
    let plan = Plan::Render(RenderPlan {
        source: 0,
        pages: "1".parse().expect("a selection"),
        size: Sizing::Dpi(150.0),
        format: ImageFormat::Png,
        page_box: None,
        annotations: true,
        names: "page-%d.png".parse().expect("a pattern"),
        // The program's count, so that the seam, the program and the oracle draw one division.
        strips: Some(render_cpu::MAX_STRIPS),
    });
    let report = apply(
        &plan,
        &[Source::new(bytes.clone())],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )
    .expect("the plan applies");
    assert_eq!(report.exit(false, false), Exit::Success, "{report:?}");
    assert_eq!(report.outputs.len(), 1);
    assert!(matches!(
        report.outputs[0].origin,
        Origin::Page {
            page: 1,
            width,
            height,
            ..
        } if width == expected.width && height == expected.height
    ));
    let outputs = sinks.into_outputs();
    assert_eq!(outputs[0].0, "page-1.png");
    let (width, height, data) = decode_png(&outputs[0].1);
    assert_eq!((width, height), (expected.width, expected.height));
    assert_eq!(
        data, expected.data,
        "the seam's PNG is not the oracle's raster"
    );

    // Through the program, to a file and to stdout, both the same bytes as the seam's.
    let dir = scratch();
    let (code, stdout, stderr) = run(
        &dir,
        &[
            "render",
            path.to_str().expect("utf-8"),
            "--pages",
            "1",
            "-o",
            "out-%d.png",
        ],
    );
    assert_eq!(code, 0, "{stderr}");
    assert!(
        stdout.is_empty(),
        "stdout carries nothing without -o - or --report"
    );
    let written = std::fs::read(dir.join("out-1.png")).expect("the program wrote the page");
    assert_eq!(
        written, outputs[0].1,
        "the program's bytes are not the seam's"
    );
    let (code, stdout, stderr) = run(
        &dir,
        &[
            "render",
            path.to_str().expect("utf-8"),
            "--pages",
            "1",
            "-o",
            "-",
        ],
    );
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(stdout, written, "-o - is not the same bytes");
}

/// `--scale-to` and `--format ppm` produce what they say: the longer side at the size asked
/// for, and a `P6` header over three bytes a pixel.
#[test]
fn scale_to_and_ppm() {
    let path = committed("PDF20_AN001-BPC.pdf");
    let dir = scratch();
    let (code, _stdout, stderr) = run(
        &dir,
        &[
            "render",
            path.to_str().expect("utf-8"),
            "--pages",
            "1",
            "--scale-to",
            "400",
            "--format",
            "ppm",
            "-o",
            "page.ppm",
        ],
    );
    assert_eq!(code, 0, "{stderr}");
    let ppm = std::fs::read(dir.join("page.ppm")).expect("written");
    let header_end = ppm
        .windows(4)
        .position(|window| window == b"255\n")
        .expect("a P6 header")
        + 4;
    let header = std::str::from_utf8(&ppm[..header_end]).expect("ascii");
    let mut fields = header.split_whitespace();
    assert_eq!(fields.next(), Some("P6"));
    let width: usize = fields.next().expect("width").parse().expect("a number");
    let height: usize = fields.next().expect("height").parse().expect("a number");
    assert_eq!(width.max(height), 400, "{header}");
    assert_eq!(ppm.len() - header_end, width * height * 3);
}

/// `--format pgm`: a `P5` header over one byte a pixel, and every byte the grey ISO 32000-2
/// §10.4.2.2 states for the oracle raster's pixel — "computed according to the NTSC video
/// standard", `0.3 × red + 0.59 × green + 0.11 × blue` — written out here in `f64` from the
/// clause rather than through the crate. A correctly rounded byte is within half a level of
/// the exact value, so the bound is that, plus a thousandth for the arithmetic's own error;
/// a conversion that truncated, or weighed the channels otherwise, is a whole level out on
/// most of a page.
#[test]
fn pgm_is_the_clauses_grey_of_the_oracles_raster() {
    let path = committed("PDF20_AN001-BPC.pdf");
    let bytes = std::fs::read(&path).expect("a committed document");
    let expected = oracle(&bytes, 0);
    let dir = scratch();
    let (code, _stdout, stderr) = run(
        &dir,
        &[
            "render",
            path.to_str().expect("utf-8"),
            "--pages",
            "1",
            "--format",
            "pgm",
            "-o",
            "page.pgm",
        ],
    );
    assert_eq!(code, 0, "{stderr}");
    let pgm = std::fs::read(dir.join("page.pgm")).expect("written");
    let header = format!("P5\n{} {}\n255\n", expected.width, expected.height);
    assert!(pgm.starts_with(header.as_bytes()), "{:?}", &pgm[..20]);
    let samples = &pgm[header.len()..];
    assert_eq!(samples.len(), expected.data.len() / 4);
    let mut greys = BTreeSet::new();
    for (pixel, &grey) in expected.data.as_chunks::<4>().0.iter().zip(samples) {
        let exact =
            0.3 * f64::from(pixel[0]) + 0.59 * f64::from(pixel[1]) + 0.11 * f64::from(pixel[2]);
        assert!(
            (f64::from(grey) - exact).abs() <= 0.501,
            "pixel {pixel:?}: the clause says {exact:.3}, the file says {grey}"
        );
        greys.insert(grey);
    }
    assert!(
        greys.len() > 2,
        "page 1 has text and a figure, so more than two greys"
    );
}

/// `images --format pgm` and `--format ppm`: the decoded image in the netpbm form asked for,
/// the PGM being §10.4.2.2's grey of the PNG route's RGB pixel for pixel; and, where the image
/// has a mask, the mask beside it as a `P5` PGM — a netpbm file has no alpha — whether the
/// image beside it is grey or RGB.
#[test]
fn images_in_a_netpbm_form_are_the_decoded_pixels_with_the_mask_beside() {
    let path = committed("ISO_32000-2_sponsored_EC3.pdf");
    let bytes = std::fs::read(&path).expect("a committed document");
    let extract = |format: ImageFormat, bytes: &[u8], pages: &str| -> Vec<(String, Vec<u8>)> {
        let sinks = MemorySinks::new();
        let report = apply(
            &Plan::Images(ImagesPlan {
                source: 0,
                pages: pages.parse().expect("a selection"),
                min_pixels: 0,
                list_only: false,
                native: false,
                no_mask: false,
                format,
                names: format!("img-%d.{}", format.extension())
                    .parse()
                    .expect("a pattern"),
            }),
            &[Source::new(bytes.to_vec())],
            &sinks,
            &Policy::default(),
            &Budget::default(),
        )
        .expect("extracts");
        assert!(report.refused.is_empty(), "{report:?}");
        sinks.into_outputs()
    };
    let pngs = extract(ImageFormat::Png, &bytes, "100-110");
    let greys = extract(ImageFormat::Pgm, &bytes, "100-110");
    let rgbs = extract(ImageFormat::Ppm, &bytes, "100-110");
    assert!(
        !pngs.is_empty(),
        "pages 100 to 110 of the standard embed images"
    );
    assert_eq!(pngs.len(), greys.len());
    assert_eq!(pngs.len(), rgbs.len());
    for ((png_name, png), ((grey_name, grey), (rgb_name, rgb))) in
        pngs.iter().zip(greys.iter().zip(&rgbs))
    {
        let (width, height, pixels) = decode_png(png);
        assert_eq!(grey_name, &png_name.replace(".png", ".pgm"));
        assert_eq!(rgb_name, &png_name.replace(".png", ".ppm"));
        let header = format!("P5\n{width} {height}\n255\n");
        assert!(grey.starts_with(header.as_bytes()), "{grey_name}");
        for (pixel, &level) in pixels.as_chunks::<4>().0.iter().zip(&grey[header.len()..]) {
            let exact =
                0.3 * f64::from(pixel[0]) + 0.59 * f64::from(pixel[1]) + 0.11 * f64::from(pixel[2]);
            assert!(
                (f64::from(level) - exact).abs() <= 0.501,
                "{grey_name}: {pixel:?} -> {level}"
            );
        }
        let header = format!("P6\n{width} {height}\n255\n");
        assert!(rgb.starts_with(header.as_bytes()), "{rgb_name}");
        for (pixel, triple) in pixels
            .as_chunks::<4>()
            .0
            .iter()
            .zip(rgb[header.len()..].as_chunks::<3>().0)
        {
            assert_eq!(&pixel[..3], triple, "{rgb_name}");
        }
    }

    // The masked JPEG: under PGM the base is grey and the mask is a PGM beside it, sample for
    // sample the PNG route's mask; under PPM the mask is the same PGM.
    let Some(masked) = masked_jpeg_document() else {
        eprintln!("skipped the masked half: the pdf.js corpus is not checked out");
        return;
    };
    let separate = images_of(&masked, false, true);
    let (_, _, mask_png) = decode_grey_png(&separate[1].1);
    for format in [ImageFormat::Pgm, ImageFormat::Ppm] {
        let outputs = extract(format, &masked, "1");
        assert_eq!(
            outputs
                .iter()
                .map(|(name, _)| name.as_str())
                .collect::<Vec<_>>(),
            [
                format!("img-1.{}", format.extension()),
                "img-1.mask.pgm".to_owned()
            ],
            "{format:?}: the image, and its mask beside it"
        );
        let mask = &outputs[1].1;
        let header_end = mask
            .windows(4)
            .position(|w| w == b"255\n")
            .expect("a P5 header")
            + 4;
        assert!(mask.starts_with(b"P5\n"));
        assert_eq!(
            &mask[header_end..],
            &mask_png[..],
            "one mask, whichever form"
        );
    }
}

/// RFC 0002 section 4.4's statuses, each from the condition it names.
#[test]
fn exit_statuses() {
    let path = committed("PDF20_AN001-BPC.pdf");
    let path = path.to_str().expect("utf-8");
    let dir = scratch();

    // 1: argument parsing — no verb, an unknown verb, an unknown option, a bad selection, and
    // more than one output with no %d.
    for arguments in [
        vec![],
        vec!["explode", path, "-o", "x"],
        vec!["render", path, "--loud", "-o", "x"],
        vec!["render", path, "--pages", "0", "-o", "x"],
        vec!["render", path, "--pages", "1-2", "-o", "same.png"],
        vec!["render", path, "--report=json", "-o", "-"],
    ] {
        let (code, _stdout, stderr) = run(&dir, &arguments);
        assert_eq!(code, 1, "{arguments:?}: {stderr}");
        assert!(stderr.starts_with("usage:"), "{arguments:?}: {stderr}");
    }

    // 7: there is no such file (ADR 11065).
    let (code, _stdout, stderr) = run(&dir, &["render", "no-such.pdf", "-o", "x.png"]);
    assert_eq!(code, 7, "{stderr}");
    // 2: the file, a page it does not have.
    let (code, _stdout, stderr) = run(&dir, &["render", path, "--pages", "999", "-o", "x.png"]);
    assert_eq!(code, 2, "{stderr}");
    assert!(stderr.contains("past the end"), "{stderr}");
    let (code, _stdout, stderr) = run(&dir, &["render", path, "--pages", "@zz", "-o", "x.png"]);
    assert_eq!(code, 2, "{stderr}");
    assert!(stderr.contains("labelled"), "{stderr}");

    // 4: refused by name — the budget will not admit the page, and the refusal names it while
    // the run still completes.
    let (code, stdout, stderr) = run(
        &dir,
        &[
            "render",
            path,
            "--pages",
            "1",
            "--max-pixels",
            "1",
            "--report=json",
            "-o",
            "x.png",
        ],
    );
    assert_eq!(code, 4, "{stderr}");
    assert!(stderr.starts_with("refused: x.png:"), "{stderr}");
    let report = String::from_utf8(stdout).expect("json");
    assert!(report.contains("\"refused\": [\n    {"), "{report}");
    assert!(!dir.join("x.png").exists(), "a refused page was written");

    // 0 with a usage-free `--help`, on stdout.
    let (code, stdout, _stderr) = run(&dir, &["--help"]);
    assert_eq!(code, 0);
    let usage = String::from_utf8_lossy(&stdout);
    assert!(usage.starts_with("usage:"));
    // A1412: the two statuses a script needs beyond qpdf's, in the table it reads.
    assert!(
        usage.contains("5 refused in part with files written")
            && usage.contains("6 this program could not run"),
        "{usage}"
    );
}

/// Under `--restrictions=on` a document whose Table 22 bit 5 is clear refuses extraction with
/// exit 4; under `warn` it extracts and says so; by default it extracts silently — the reader's.
/// Listing is not extraction and is never restricted.
#[test]
fn restrictions_have_levels() {
    // `/P -1084`, bit 5 clear, and the empty password is the *user* password — the same document
    // `crates/pdf-syntax/tests/encryption.rs` reads Table 22 from.
    let Some(path) = corpus("bug1815476.pdf") else {
        eprintln!("skipped: doc/pdf.js is not checked out");
        return;
    };
    let path = path.to_str().expect("utf-8");
    let dir = scratch();
    // Extraction of embedded files rather than of images, so that the answer does not depend
    // on the codec worker being built beside the test binary (trap 10): this document's images
    // are CCITT, and the worker's absence is its own refusal, by name, which is not the one
    // under test here.
    let (code, _stdout, stderr) = run(
        &dir,
        &[
            "attachments",
            path,
            "--restrictions=on",
            "--save-all",
            "-o",
            "files/",
        ],
    );
    assert_eq!(code, 4, "{stderr}");
    assert!(stderr.contains("Table 22 bit 5"), "{stderr}");
    let (code, _stdout, stderr) = run(
        &dir,
        &[
            "attachments",
            path,
            "--restrictions=warn",
            "--save-all",
            "-o",
            "warned/",
        ],
    );
    assert_eq!(code, 3, "{stderr}");
    assert!(
        stderr.starts_with("warning: this document restricts"),
        "{stderr}"
    );
    let (code, _stdout, stderr) = run(&dir, &["attachments", path, "--save-all", "-o", "files/"]);
    assert_eq!(code, 0, "{stderr}");
    // Listing is not extraction, so it is not restricted even at `on`.
    let (code, stdout, stderr) = run(&dir, &["images", path, "--restrictions=on", "--list"]);
    assert_eq!(code, 0, "{stderr}");
    assert!(!stdout.is_empty(), "the document places images");
    // The fourth level is a level here since ADR 0874, and a listing is not an operation, so
    // there is nothing to ask about and the run is clean.
    let (code, _stdout, stderr) = run(&dir, &["images", path, "--restrictions=ask", "--list"]);
    assert_eq!(code, 0, "{stderr}");
    // An extraction under `ask` with no terminal on standard input — which is what a test
    // harness is, and what a pipe is — is the honest degradation rather than a silent proceed:
    // refused by name, with the document's reasons and the sentence saying nobody was asked.
    // The interactive half is `pdf-transform`'s own `ask_before_the_operation`, which needs a
    // terminal and is therefore not a thing a gate can drive.
    let (code, _stdout, stderr) = run(
        &dir,
        &[
            "attachments",
            path,
            "--restrictions=ask",
            "--save-all",
            "-o",
            "asked/",
        ],
    );
    assert_eq!(code, 4, "{stderr}");
    assert!(stderr.contains("nobody to ask"), "{stderr}");
}

/// 2316-R12: `--restrictions` reads ADR 1144's grammar here as every window reads it, so a level
/// is one operation's. The document withholds copying (Table 22 bit 5) and assembling (bit 11):
/// with copying on and assembling off, saving its attachments is refused and splitting it is not,
/// and the other way round the other way round. A word the grammar does not take is a usage
/// error naming that word — `extract` among them, because the operation's word is `copy` in
/// every tool.
#[test]
fn restrictions_are_a_level_per_operation() {
    let Some(path) = corpus("bug1815476.pdf") else {
        eprintln!("skipped: doc/pdf.js is not checked out");
        return;
    };
    let path = path.to_str().expect("utf-8");
    let dir = scratch();
    let attachments =
        |list: &str, out: &str| run(&dir, &["attachments", path, list, "--save-all", "-o", out]);
    let split = |list: &str, out: &str| run(&dir, &["split", path, list, "-o", out]);

    let copy_on = "--restrictions=copy:on,assemble:off";
    let (code, _stdout, stderr) = attachments(copy_on, "refused/");
    assert_eq!(code, 4, "{stderr}");
    assert!(stderr.contains("Table 22 bit 5"), "{stderr}");
    // Written, with the split's own warnings — §7.9.6's script entries no piece reaches, and
    // §7.6's encryption no password was given to keep — and none of them a restriction.
    let (code, _stdout, stderr) = split(copy_on, "split-%d.pdf");
    assert_eq!(code, 3, "{stderr}");
    assert!(!stderr.contains("restricts"), "{stderr}");
    assert!(dir.join("split-1.pdf").exists(), "the split wrote no piece");

    let assemble_on = "--restrictions=copy:off,assemble:on";
    let (code, _stdout, stderr) = attachments(assemble_on, "saved/");
    assert_eq!(code, 0, "{stderr}");
    let (code, _stdout, stderr) = split(assemble_on, "never-%d.pdf");
    assert_eq!(code, 4, "{stderr}");
    assert!(stderr.contains("Table 22 bit 11"), "{stderr}");
    assert!(
        !dir.join("never-1.pdf").exists(),
        "a refused split wrote a piece"
    );

    for (list, named) in [
        ("--restrictions=copy:maybe", "\"maybe\""),
        ("--restrictions=extract:on", "\"extract\""),
        ("--restrictions=sometimes", "\"sometimes\""),
        ("--restrictions=", "--restrictions"),
    ] {
        let (code, _stdout, stderr) = split(list, "unread-%d.pdf");
        assert_eq!(code, 1, "{list}: {stderr}");
        assert!(stderr.contains(named), "{list}: {stderr}");
    }
}

/// `images`: the inventory names every image `XObject` the pages reach, each object once, and
/// extraction writes a PNG of the stated size for each.
#[test]
fn images_are_listed_and_extracted() {
    let path = committed("Tagged-PDF-Best-Practice-Guide.pdf");
    let bytes = std::fs::read(&path).expect("a committed document");
    let listing = apply(
        &Plan::Images(ImagesPlan {
            source: 0,
            pages: Selection::all(),
            min_pixels: 0,
            list_only: true,
            native: false,
            no_mask: false,
            format: ImageFormat::Png,
            names: "%d".parse().expect("a pattern"),
        }),
        &[Source::new(bytes.clone())],
        &MemorySinks::new(),
        &Policy::default(),
        &Budget::default(),
    )
    .expect("lists");
    assert_eq!(listing.outputs, [] as [Output; 0]);
    let entries: Vec<_> = listing
        .listed
        .iter()
        .map(|listed| match listed {
            Listed::Image(entry) => entry,
            Listed::Attachment(_) | Listed::Weighing(_) | Listed::Repair(_) => {
                panic!("not an image in an image listing")
            }
        })
        .collect();
    assert!(!entries.is_empty(), "the guide embeds images");
    let objects: BTreeSet<_> = entries.iter().map(|e| &e.object).collect();
    assert_eq!(objects.len(), entries.len(), "an object was listed twice");
    // `--min-pixels` leaves the small ones out.
    let floor = entries
        .iter()
        .map(|e| u64::from(e.width) * u64::from(e.height))
        .max()
        .unwrap();
    let largest_only = apply(
        &Plan::Images(ImagesPlan {
            source: 0,
            pages: Selection::all(),
            min_pixels: floor,
            list_only: true,
            native: false,
            no_mask: false,
            format: ImageFormat::Png,
            names: "%d".parse().expect("a pattern"),
        }),
        &[Source::new(bytes.clone())],
        &MemorySinks::new(),
        &Policy::default(),
        &Budget::default(),
    )
    .expect("lists");
    assert!(largest_only.listed.len() < entries.len());

    let sinks = MemorySinks::new();
    let report = apply(
        &Plan::Images(ImagesPlan {
            source: 0,
            pages: Selection::all(),
            min_pixels: 0,
            list_only: false,
            native: false,
            no_mask: false,
            format: ImageFormat::Png,
            names: "img-%d.png".parse().expect("a pattern"),
        }),
        &[Source::new(bytes)],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )
    .expect("extracts");
    assert_eq!(report.exit(false, false), Exit::Success, "{report:?}");
    assert_eq!(report.outputs.len(), entries.len());
    let outputs = sinks.into_outputs();
    for (entry, output) in entries.iter().zip(&report.outputs) {
        let (_, png) = outputs
            .iter()
            .find(|(name, _)| *name == output.name)
            .expect("written");
        let (width, height, _) = decode_png(png);
        assert_eq!(
            (width, height),
            (entry.width, entry.height),
            "{}",
            output.name
        );
        assert!(matches!(&output.origin, Origin::Image { page, .. } if *page == entry.page));
    }
}

/// `attachments`: listed, saved all into a directory under their own names, and saved one by
/// name — with the report naming what was sanitised.
#[test]
fn attachments_are_listed_and_saved() {
    let path = committed("PDF-Declarations.pdf");
    let bytes = std::fs::read(&path).expect("a committed document");
    let listing = apply(
        &Plan::Attachments(AttachmentsPlan {
            source: 0,
            action: Action::List,
        }),
        &[Source::new(bytes.clone())],
        &MemorySinks::new(),
        &Policy::default(),
        &Budget::default(),
    )
    .expect("lists");
    let entries: Vec<_> = listing
        .listed
        .iter()
        .map(|listed| match listed {
            Listed::Attachment(entry) => entry,
            Listed::Image(_) | Listed::Weighing(_) | Listed::Repair(_) => {
                panic!("not an attachment in an attachment listing")
            }
        })
        .collect();
    assert!(
        !entries.is_empty(),
        "the declarations document embeds files"
    );
    // A filing name with a colon in it is the sanitisation case, by a real document.
    assert!(
        entries.iter().any(|entry| entry.name.contains(':')),
        "{entries:?}"
    );

    let sinks = MemorySinks::new();
    let report = apply(
        &Plan::Attachments(AttachmentsPlan {
            source: 0,
            action: Action::SaveAll {
                names: "%t".parse().expect("a pattern"),
            },
        }),
        &[Source::new(bytes.clone())],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )
    .expect("saves");
    assert_eq!(report.exit(false, false), Exit::Success, "{report:?}");
    assert_eq!(report.outputs.len(), entries.len());
    for (entry, output) in entries.iter().zip(&report.outputs) {
        assert_eq!(
            output.name,
            pdf_transform::pattern::sanitise(entry.file_name.as_deref().unwrap_or(&entry.name))
        );
        assert!(!output.name.contains(['/', ':']), "{}", output.name);
        assert_eq!(Some(i64::try_from(output.bytes).unwrap()), entry.size);
    }
    // The saved bytes are the embedded file's: the first is itself a PDF, and opens.
    let outputs = sinks.into_outputs();
    let embedded_pdf = outputs
        .iter()
        .find(|(name, _)| Path::new(name).extension().is_some_and(|ext| ext == "pdf"))
        .expect("an embedded PDF");
    pdf_syntax::Document::open(embedded_pdf.1.clone()).expect("the embedded file is a PDF");
}

/// One embedded file by its own name, through the program, into a directory: `-o dir/` is
/// `dir/%t`; a directory that does not exist is the machine's failure (2), and a name the
/// document does not file is the file's (2).
#[test]
fn one_attachment_is_saved_by_name() {
    let path = committed("PDF-Declarations.pdf");
    let bytes = std::fs::read(&path).expect("a committed document");
    let listing = apply(
        &Plan::Attachments(AttachmentsPlan {
            source: 0,
            action: Action::List,
        }),
        &[Source::new(bytes)],
        &MemorySinks::new(),
        &Policy::default(),
        &Budget::default(),
    )
    .expect("lists");
    let Some(Listed::Attachment(first)) = listing.listed.first() else {
        panic!("the declarations document embeds files");
    };
    let dir = scratch();
    let wanted = first.file_name.as_deref().unwrap_or(&first.name);
    let (code, _stdout, stderr) = run(
        &dir,
        &[
            "attachments",
            path.to_str().expect("utf-8"),
            "--save",
            wanted,
            "-o",
            "files/",
        ],
    );
    assert_eq!(
        code, 2,
        "a directory that does not exist is the machine's: {stderr}"
    );
    std::fs::create_dir(dir.join("files")).expect("created");
    let (code, _stdout, stderr) = run(
        &dir,
        &[
            "attachments",
            path.to_str().expect("utf-8"),
            "--save",
            wanted,
            "-o",
            "files/",
        ],
    );
    assert_eq!(code, 0, "{stderr}");
    let saved = std::fs::read(
        dir.join("files")
            .join(pdf_transform::pattern::sanitise(wanted)),
    )
    .expect("saved under its own name");
    assert_eq!(i64::try_from(saved.len()).ok(), first.size);
    let (code, _stdout, stderr) = run(
        &dir,
        &[
            "attachments",
            path.to_str().expect("utf-8"),
            "--save",
            "no such file",
            "-o",
            "files/",
        ],
    );
    assert_eq!(code, 2, "{stderr}");
    assert!(stderr.contains("no embedded file is named"), "{stderr}");
}

/// §8.9.7's inline image is listed and extracted: `issue11124.pdf` writes one whose data —
/// unfiltered, `/W 4 /H 4 /CS /RGB /BPC 8` — contains the bytes `EI` twenty-four bytes in, so
/// its end can only be found by §8.9.3's arithmetic (4 × 4 × 3 components × 1 byte = 48
/// bytes), never by searching for the operator. The data begins `000` `00z`: §8.9.3's samples,
/// first row first, each an RGB triple, so pixel (0, 0) is (0x30, 0x30, 0x30) and pixel (1, 0)
/// is (0x30, 0x30, 0x7a), opaque.
#[test]
fn an_inline_image_is_listed_at_its_placement_and_extracted() {
    let Some(path) = corpus("issue11124.pdf") else {
        eprintln!("skipped: the doc/pdf.js submodule is not checked out");
        return;
    };
    let bytes = std::fs::read(&path).expect("a corpus document");
    let listing = apply(
        &Plan::Images(ImagesPlan {
            source: 0,
            pages: Selection::all(),
            min_pixels: 0,
            list_only: true,
            native: false,
            no_mask: false,
            format: ImageFormat::Png,
            names: "%d".parse().expect("a pattern"),
        }),
        &[Source::new(bytes.clone())],
        &MemorySinks::new(),
        &Policy::default(),
        &Budget::default(),
    )
    .expect("lists");
    assert!(listing.warnings.is_empty(), "{:?}", listing.warnings);
    let [Listed::Image(entry)] = listing.listed.as_slice() else {
        panic!("one inline image, listed once: {:?}", listing.listed);
    };
    assert!(entry.inline);
    assert_eq!(entry.object, None);
    assert_eq!((entry.width, entry.height), (4, 4));
    assert_eq!(entry.bits_per_component, Some(8));
    // Table 92's abbreviation `/RGB` expanded to the name the clause says it means.
    assert_eq!(entry.colour_space.as_deref(), Some("DeviceRGB"));
    assert_eq!(entry.filters, [] as [String; 0]);
    assert_eq!(entry.page, 1);

    let sinks = MemorySinks::new();
    let report = apply(
        &Plan::Images(ImagesPlan {
            source: 0,
            pages: Selection::all(),
            min_pixels: 0,
            list_only: false,
            native: false,
            no_mask: false,
            format: ImageFormat::Png,
            names: "img-%d.png".parse().expect("a pattern"),
        }),
        &[Source::new(bytes)],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )
    .expect("extracts");
    assert_eq!(report.exit(false, false), Exit::Success, "{report:?}");
    assert!(matches!(
        report.outputs.as_slice(),
        [Output {
            origin: Origin::Image {
                inline: true,
                object: None,
                file: ImageFile::Png,
                ..
            },
            ..
        }]
    ));
    let outputs = sinks.into_outputs();
    let (width, height, data) = decode_png(&outputs[0].1);
    assert_eq!((width, height), (4, 4));
    assert_eq!(&data[0..8], &[0x30, 0x30, 0x30, 255, 0x30, 0x30, 0x7a, 255]);
}

/// `--native`: a `DCTDecode` image is written as the JPEG it is — the bytes begin with
/// ISO/IEC 10918-1's SOI marker `FF D8` — under `.jpg`, and every other image as decoded PNG
/// under `.png`, the report naming the file form; and where the codec has no standalone file
/// form the image is decoded and the report says so, per image.
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one document, through the seam and then the program, each output checked by name"
)]
fn native_writes_the_codec_stream_where_it_is_a_file_and_says_so_where_it_is_not() {
    let bytes =
        std::fs::read(committed("ISO_32000-2_sponsored_EC3.pdf")).expect("a committed document");
    let listing = apply(
        &Plan::Images(ImagesPlan {
            source: 0,
            pages: "100-130".parse().expect("a selection"),
            min_pixels: 0,
            list_only: true,
            native: true,
            no_mask: false,
            format: ImageFormat::Png,
            names: "%d".parse().expect("a pattern"),
        }),
        &[Source::new(bytes.clone())],
        &MemorySinks::new(),
        &Policy::default(),
        &Budget::default(),
    )
    .expect("lists");
    let entries: Vec<_> = listing
        .listed
        .iter()
        .map(|listed| match listed {
            Listed::Image(entry) => entry,
            Listed::Attachment(_) | Listed::Weighing(_) | Listed::Repair(_) => {
                panic!("not an image in an image listing")
            }
        })
        .collect();
    let jpegs = entries
        .iter()
        .filter(|entry| entry.filters.last().is_some_and(|f| f == "DCTDecode"))
        .count();
    assert!(jpegs > 0, "pages 100 to 130 of the standard embed JPEGs");
    assert!(jpegs < entries.len(), "and images that are not JPEGs");

    let dir = scratch();
    std::fs::create_dir(dir.join("out")).expect("created");
    let (code, _stdout, stderr) = run(
        &dir,
        &[
            "images",
            committed("ISO_32000-2_sponsored_EC3.pdf")
                .to_str()
                .expect("utf-8"),
            "--pages",
            "100-130",
            "--native",
            "-o",
            "out/img-%d",
        ],
    );
    assert_eq!(code, 0, "{stderr}");
    for (at, entry) in entries.iter().enumerate() {
        let is_jpeg = entry.filters.last().is_some_and(|f| f == "DCTDecode");
        let name = format!("out/img-{}.{}", at + 1, if is_jpeg { "jpg" } else { "png" });
        let written = std::fs::read(dir.join(&name)).expect(&name);
        if is_jpeg {
            assert_eq!(&written[..2], &[0xFF, 0xD8], "{name} is not a JPEG");
        } else {
            let (width, height, _) = decode_png(&written);
            assert_eq!((width, height), (entry.width, entry.height), "{name}");
        }
    }

    // A CCITT-encoded inline image has no file form: decoded, and the run says so.
    let Some(path) = corpus("images_1bit_grayscale.pdf") else {
        eprintln!("skipped the CCITT half: the doc/pdf.js submodule is not checked out");
        return;
    };
    let bytes = std::fs::read(&path).expect("a corpus document");
    let sinks = MemorySinks::new();
    let report = apply(
        &Plan::Images(ImagesPlan {
            source: 0,
            pages: Selection::all(),
            min_pixels: 0,
            list_only: false,
            native: true,
            no_mask: false,
            format: ImageFormat::Png,
            names: "img-%d".parse().expect("a pattern"),
        }),
        &[Source::new(bytes)],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )
    .expect("extracts");
    assert_eq!(report.exit(false, false), Exit::Warnings, "{report:?}");
    assert!(
        report.warnings.iter().any(|warning| warning
            .detail
            .contains("CCITTFaxDecode has no standalone file form")),
        "{:?}",
        report.warnings
    );
    assert!(
        report.outputs.iter().all(|output| matches!(
            output.origin,
            Origin::Image {
                file: ImageFile::Png,
                ..
            }
        ) && Path::new(&output.name)
            .extension()
            .is_some_and(|ext| ext == "png")),
        "{:?}",
        report.outputs
    );
}

/// §12.5.6.15's file attachment annotations are the third home of an embedded file: the
/// specification's own PDF files nothing in its name tree and carries every one of its files
/// on an annotation, and each is listed with its page and saved with Table 46's `/Size` bytes.
#[test]
fn file_attachment_annotations_are_listed_with_their_page_and_saved() {
    let path = committed("ISO_32000-2_sponsored_EC3.pdf");
    let bytes = std::fs::read(&path).expect("a committed document");
    let document = pdf_syntax::Document::open(bytes.clone()).expect("a PDF");
    let expected = support::annotation_file_names(&document);
    assert_ne!(expected, [] as [(usize, String); 0]);

    let sinks = MemorySinks::new();
    let report = apply(
        &Plan::Attachments(AttachmentsPlan {
            source: 0,
            action: Action::SaveAll {
                names: "%t".parse().expect("a pattern"),
            },
        }),
        &[Source::new(bytes)],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )
    .expect("saves");
    assert_eq!(report.exit(false, false), Exit::Success, "{report:?}");
    assert!(
        report
            .outputs
            .iter()
            .all(|output| matches!(output.origin, Origin::Attachment { .. })),
        "{:?}",
        report.outputs
    );
    let listing = apply(
        &Plan::Attachments(AttachmentsPlan {
            source: 0,
            action: Action::List,
        }),
        &[Source::new(std::fs::read(&path).expect("read"))],
        &MemorySinks::new(),
        &Policy::default(),
        &Budget::default(),
    )
    .expect("lists");
    let entries: Vec<_> = listing
        .listed
        .iter()
        .map(|listed| match listed {
            Listed::Attachment(entry) => entry,
            Listed::Image(_) | Listed::Weighing(_) | Listed::Repair(_) => {
                panic!("not an attachment in an attachment listing")
            }
        })
        .collect();
    let listed: Vec<(usize, String)> = entries
        .iter()
        .map(|entry| {
            (
                entry.page.expect("every file here is an annotation's"),
                entry.file_name.clone().expect("a file name"),
            )
        })
        .collect();
    assert_eq!(listed, expected);
    let outputs = sinks.into_outputs();
    assert_eq!(outputs.len(), entries.len());
    for (entry, (name, written)) in entries.iter().zip(&outputs) {
        assert_eq!(
            *name,
            pdf_transform::pattern::sanitise(entry.file_name.as_deref().unwrap())
        );
        assert_eq!(i64::try_from(written.len()).ok(), entry.size, "{name}");
    }
}

/// The corpus fixture with one `DCTDecode` image under an `/SMask`: what §8.9.6.1 calls soft
/// masking through the `SMask` entry, on a JPEG, which is the one case the native route could
/// only drop before this flag existed.
fn masked_jpeg_document() -> Option<Vec<u8>> {
    let path = corpus("issue21570.pdf")?;
    Some(std::fs::read(path).expect("a corpus document"))
}

/// Runs `images` over the fixture with these two switches, answering the outputs by name.
fn images_of(bytes: &[u8], native: bool, no_mask: bool) -> Vec<(String, Vec<u8>)> {
    let sinks = MemorySinks::new();
    let report = apply(
        &Plan::Images(ImagesPlan {
            source: 0,
            pages: Selection::all(),
            min_pixels: 0,
            list_only: false,
            native,
            no_mask,
            format: ImageFormat::Png,
            names: if native { "img-%d" } else { "img-%d.png" }
                .parse()
                .expect("a pattern"),
        }),
        &[Source::new(bytes.to_vec())],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )
    .expect("the plan applies");
    assert_eq!(report.exit(false, false), Exit::Success, "{report:?}");
    sinks.into_outputs()
}

/// The three outputs of the module comment, on one image, and what the standard makes them
/// to each other: the composite's alpha *is* the soft mask's sample on a shared grid
/// (§11.6.5.2 — the mask's values are the opacity), its colour is the base's, and the base
/// written without its mask is opaque everywhere, since an image with no mask "mark[s] all
/// areas [it] occup[ies] on the page as if with opaque paint" (§8.9.6.1).
#[test]
fn a_soft_mask_is_composited_by_default_and_kept_beside_the_image_under_no_mask() {
    let Some(bytes) = masked_jpeg_document() else {
        eprintln!("skipped: the pdf.js corpus is not checked out");
        return;
    };
    let composite = images_of(&bytes, false, false);
    assert_eq!(composite.len(), 1, "one image, its mask inside it");
    assert_eq!(composite[0].0, "img-1.png");
    let (width, height, composite) = decode_png(&composite[0].1);

    let separate = images_of(&bytes, false, true);
    assert_eq!(
        separate
            .iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>(),
        ["img-1.png", "img-1.mask.png"],
        "the base, and the mask beside it"
    );
    let (base_width, base_height, base) = decode_png(&separate[0].1);
    assert_eq!((base_width, base_height), (width, height));
    let (mask_width, mask_height, mask) = decode_grey_png(&separate[1].1);
    assert_eq!(
        (mask_width, mask_height),
        (width, height),
        "this fixture's mask shares the base's grid"
    );

    assert!(
        base.as_chunks::<4>().0.iter().all(|px| px[3] == 255),
        "the base without its mask is opaque everywhere"
    );
    assert!(
        mask.contains(&0) && mask.contains(&255),
        "the mask masks something and keeps something"
    );
    for ((c, b), &m) in composite
        .as_chunks::<4>()
        .0
        .iter()
        .zip(base.as_chunks::<4>().0)
        .zip(mask.iter())
    {
        assert_eq!(c[3], m, "the composite's alpha is the mask's sample");
        if m > 0 {
            assert_eq!(&c[..3], &b[..3], "and its colour is the base's");
        }
    }

    // The native route: the JPEG as it is, and the same mask beside it — a JPEG has nowhere
    // to put one.
    let native = images_of(&bytes, true, false);
    assert_eq!(
        native
            .iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>(),
        ["img-1.jpg", "img-1.mask.png"]
    );
    assert_eq!(
        &native[0].1[..2],
        &[0xFF, 0xD8],
        "ISO/IEC 10918-1's SOI marker"
    );
    assert_eq!(native[1].1, separate[1].1, "one mask, whichever route");
}

/// Where the mask goes, by name: the image's extension replaced, or appended where it has none.
#[test]
fn a_mask_is_named_beside_its_image() {
    use pdf_transform::images::mask_name;
    let png = ImageFormat::Png;
    assert_eq!(mask_name("img-3.png", png), "img-3.mask.png");
    assert_eq!(mask_name("img-3.jpg", png), "img-3.mask.png");
    assert_eq!(mask_name("img-3", png), "img-3.mask.png");
    assert_eq!(mask_name("out.v2/img-3", png), "out.v2/img-3.mask.png");
    assert_eq!(mask_name("out.v2/img-3.jp2", png), "out.v2/img-3.mask.png");
    // Beside a netpbm image the mask is the one-channel netpbm form, whichever of the two
    // the image took.
    assert_eq!(mask_name("img-3.pgm", ImageFormat::Pgm), "img-3.mask.pgm");
    assert_eq!(mask_name("img-3.ppm", ImageFormat::Ppm), "img-3.mask.pgm");
    assert_eq!(mask_name("img-3.jpg", ImageFormat::Pgm), "img-3.mask.pgm");
}

/// Decodes an 8-bit greyscale PNG.
fn decode_grey_png(bytes: &[u8]) -> (u32, u32, Vec<u8>) {
    let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    let mut reader = decoder.read_info().expect("a PNG");
    let mut data = vec![0; reader.output_buffer_size().expect("a bounded size")];
    let info = reader.next_frame(&mut data).expect("a frame");
    assert_eq!(info.color_type, png::ColorType::Grayscale);
    assert_eq!(info.bit_depth, png::BitDepth::Eight);
    data.truncate(info.buffer_size());
    (info.width, info.height, data)
}

/// One page's rectangle under a key, read off the page dictionary independently of the crate
/// — and off its ancestors for the two boxes §7.7.3.4 makes inheritable, `MediaBox` and
/// `CropBox`; the other three "shall not be inherited".
fn stated_box(
    document: &pdf_syntax::Document,
    page: &pdf_syntax::Dictionary,
    key: &str,
) -> Option<[f32; 4]> {
    let inheritable = matches!(key, "MediaBox" | "CropBox");
    let mut node = page.clone();
    let mut array = document.get_key(&node, key);
    let mut depth: u32 = 0;
    while array.as_array().is_none() && inheritable && depth < 64 {
        let parent = document.get_key(&node, "Parent");
        node = parent.as_dict()?.clone();
        array = document.get_key(&node, key);
        depth = depth.saturating_add(1);
    }
    let array = array.as_array()?;
    let mut out = [0.0; 4];
    for (slot, item) in out.iter_mut().zip(array) {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a page box's coordinates are small numbers a file states"
        )]
        {
            *slot = document.resolve(item).as_number()? as f32;
        }
    }
    Some(out)
}

/// §8.3.2.3's 72 units to the inch at 150 dpi, rounded up to whole pixels the way
/// `pdf_render::TargetSpec::for_page` rounds — the raster contains the page.
fn pixels_at_150_dpi(extent: f32) -> u32 {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a page extent in pixels is a small positive number"
    )]
    let pixels = (f64::from(extent) * 150.0 / 72.0).ceil() as u32;
    pixels
}

/// `--page-box`: the raster's extent is the box asked for, each box defaulted as §7.7.3.3's
/// Table 31 states — the crop box "[d]efault value: the value of `MediaBox`", and the bleed,
/// trim and art boxes "[d]efault value: the value of `CropBox`" — on a corpus page whose crop
/// box is a quarter of its media box and which states none of the other three.
#[test]
fn the_page_box_asked_for_is_the_rasters_extent_and_the_unstated_boxes_default_to_the_crop_box() {
    use pdf_transform::render::Boundary;
    let Some(path) = corpus("issue2177.pdf") else {
        eprintln!("skipped: the pdf.js corpus is not checked out");
        return;
    };
    let bytes = std::fs::read(path).expect("a corpus document");
    let document = pdf_syntax::Document::open(bytes.clone()).expect("a PDF");
    let page = support::page_dictionaries(&document)
        .into_iter()
        .next()
        .expect("a page");
    let media = stated_box(&document, &page, "MediaBox").expect("the page states a media box");
    let crop = stated_box(&document, &page, "CropBox").expect("the fixture states a crop box");
    for absent in ["BleedBox", "TrimBox", "ArtBox"] {
        assert!(
            stated_box(&document, &page, absent).is_none(),
            "the fixture states no {absent}, so Table 31's default decides it"
        );
    }
    let expected = |rectangle: [f32; 4]| {
        (
            pixels_at_150_dpi(rectangle[2] - rectangle[0]),
            pixels_at_150_dpi(rectangle[3] - rectangle[1]),
        )
    };

    let extent_under = |page_box: Option<Boundary>| {
        let sinks = MemorySinks::new();
        let report = apply(
            &Plan::Render(RenderPlan {
                source: 0,
                pages: "1".parse().expect("a selection"),
                size: Sizing::Dpi(150.0),
                format: ImageFormat::Png,
                page_box,
                annotations: true,
                names: "p.png".parse().expect("a pattern"),
                strips: None,
            }),
            &[Source::new(bytes.clone())],
            &sinks,
            &Policy::default(),
            &Budget::default(),
        )
        .expect("the plan applies");
        match &report.outputs[..] {
            [
                Output {
                    origin: Origin::Page { width, height, .. },
                    ..
                },
            ] => (*width, *height),
            other => panic!("one page: {other:?}"),
        }
    };
    assert_eq!(extent_under(Some(Boundary::Media)), expected(media));
    assert_eq!(extent_under(Some(Boundary::Crop)), expected(crop));
    for defaulted in [Boundary::Bleed, Boundary::Trim, Boundary::Art] {
        assert_eq!(
            extent_under(Some(defaulted)),
            expected(crop),
            "{defaulted:?} defaults to the crop box"
        );
    }
    // No `/ViewArea` in this document, so the viewer's own display boundary is the crop box.
    assert_eq!(extent_under(None), expected(crop));
    assert_ne!(expected(media), expected(crop));
}

/// `--no-annotations`: the page is drawn as a page stating no `/Annots`, so §12.5.3's pass
/// draws nothing and the raster differs from the one §6.3.2.2 obliges — on a page of the
/// standard's own PDF that carries file attachment annotations with appearance streams.
#[test]
fn without_annotations_the_page_contents_alone_are_drawn() {
    let bytes =
        std::fs::read(committed("ISO_32000-2_sponsored_EC3.pdf")).expect("a committed document");
    let document = pdf_syntax::Document::open(bytes.clone()).expect("a PDF");
    let pages = pdf_model::Pages::new(&document);
    let page = pages.get(961).expect("page 962");
    assert!(page.dict.get("Annots").is_some(), "page 962 states /Annots");
    let drawn = pdf_transform::render::page_to_draw(&page, None, false);
    assert!(drawn.dict.get("Annots").is_none());
    assert_eq!(
        drawn.display_box.map(f32::to_bits),
        page.display_box.map(f32::to_bits),
        "the box is untouched"
    );

    let raster_with = |annotations: bool| {
        let sinks = MemorySinks::new();
        apply(
            &Plan::Render(RenderPlan {
                source: 0,
                pages: "962".parse().expect("a selection"),
                size: Sizing::Dpi(72.0),
                format: ImageFormat::Png,
                page_box: None,
                annotations,
                names: "p.png".parse().expect("a pattern"),
                strips: None,
            }),
            &[Source::new(bytes.clone())],
            &sinks,
            &Policy::default(),
            &Budget::default(),
        )
        .expect("the plan applies");
        decode_png(&sinks.into_outputs()[0].1)
    };
    let (w1, h1, with) = raster_with(true);
    let (w2, h2, without) = raster_with(false);
    assert_eq!((w1, h1), (w2, h2), "the same box either way");
    assert_ne!(with, without, "the annotations' appearances are marks");
}

/// `pages` through the program: the flag order is the composition order, `--rotate` takes
/// qpdf's `[+|-]angle:range`, and the three refusals the argument grammar owns say so on stderr.
///
/// The library's own tests (`tests/pages.rs`) hold the clauses; this holds the *command line*,
/// which is where RFC 0002 section 6.2's "operations compose left to right over the current page
/// list" actually lives — `Arguments::value` takes the last of a repeated flag, so a verb whose
/// flags are data in argv order has to read them off argv.
#[test]
fn pages_edits_compose_in_the_order_they_were_written() {
    let path = committed("PDF20_AN001-BPC.pdf");
    let path = path.to_str().expect("utf-8");
    let dir = scratch();

    // Two deletions of position 1 take out the first two pages, not the first and the third.
    let (code, _stdout, stderr) = run(
        &dir,
        &[
            "pages", path, "--delete", "1", "--delete", "1", "-o", "two.pdf",
        ],
    );
    assert!(code == 0 || code == 3, "{stderr}");
    let two = std::fs::read(dir.join("two.pdf")).expect("the output");
    let (code, _stdout, stderr) = run(&dir, &["pages", path, "--delete", "1-2", "-o", "both.pdf"]);
    assert!(code == 0 || code == 3, "{stderr}");
    assert_eq!(
        two,
        std::fs::read(dir.join("both.pdf")).expect("the output"),
        "two deletions of position 1 are one deletion of 1-2"
    );

    // §7.7.3.3: a multiple of 90, and the sign is what makes it relative.
    for (argument, accepted) in [
        ("+90:1", true),
        ("180:1-end:odd", true),
        ("-90:r1", true),
        ("45:1", false),
        ("90", false),
    ] {
        let (got, _stdout, stderr) =
            run(&dir, &["pages", path, "--rotate", argument, "-o", "r.pdf"]);
        // 3 rather than 0 because this fixture states constructs no verb of the suite carries,
        // and saying so is what exit 3 is for.
        if accepted {
            assert!(got == 0 || got == 3, "--rotate {argument}: {got}: {stderr}");
        } else {
            assert_eq!(got, 1, "--rotate {argument}: {stderr}");
        }
    }

    // The boundary between this verb and `merge` is the count of files, so a path in --insert
    // is a usage refusal that names the other verb (ADR 0830).
    let (code, _stdout, stderr) = run(
        &dir,
        &["pages", path, "--insert", "other.pdf:1@1", "-o", "x.pdf"],
    );
    assert_eq!(code, 1, "{stderr}");
    assert!(stderr.contains("merge"), "{stderr}");

    // A position the list does not have, and one past the end which appends.
    let (code, _stdout, stderr) = run(&dir, &["pages", path, "--move", "1:99", "-o", "x.pdf"]);
    assert_eq!(code, 1, "{stderr}");
    let (code, _stdout, stderr) = run(&dir, &["pages", path, "--move", "1:6", "-o", "end.pdf"]);
    assert!(code == 0 || code == 3, "{stderr}");

    // No edit at all is a usage error rather than a copy of the input.
    let (code, _stdout, stderr) = run(&dir, &["pages", path, "-o", "x.pdf"]);
    assert_eq!(code, 1, "{stderr}");
    assert!(stderr.contains("--delete"), "{stderr}");
}

/// A two-page document whose page two the redaction refuses: its `SECRET2` is in a form that draws
/// itself, while page one's `SECRET1` is removable.
fn a_redaction_with_a_refused_page() -> Vec<u8> {
    let first = "BT /F1 12 Tf 20 50 Td (SECRET1) Tj ET";
    let inner = "BT /F1 12 Tf 20 50 Td (SECRET2) Tj ET\n/Fm1 Do";
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R 8 0 R] /Count 2 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /Font << /F1 7 0 R \
         >> >> /Contents 4 0 R /Annots [6 0 R] >>"
            .to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{first}\nendstream",
            first.len().saturating_add(1)
        ),
        format!(
            "<< /Type /XObject /Subtype /Form /BBox [0 0 200 200] /Resources << /Font << /F1 7 0 \
             R >> /XObject << /Fm1 5 0 R >> >> /Length {} >>\nstream\n{inner}\nendstream",
            inner.len().saturating_add(1)
        ),
        "<< /Type /Annot /Subtype /Redact /Rect [10 40 130 66] >>".to_owned(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /XObject << /Fm1 5 \
         0 R >> >> /Contents 9 0 R /Annots [10 0 R] >>"
            .to_owned(),
        "<< /Length 8 >>\nstream\n/Fm1 Do\nendstream".to_owned(),
        "<< /Type /Annot /Subtype /Redact /Rect [10 40 130 66] >>".to_owned(),
    ];
    written(&objects)
}

/// A file of `objects`, numbered from 1 with the first the catalog, under a cross-reference table
/// whose offsets are counted as they are written (ISO 32000-2 §7.5.4).
fn written(objects: &[String]) -> Vec<u8> {
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (number, object) in (1..).zip(objects) {
        offsets.push(out.len());
        let _ = writeln!(out, "{number} 0 obj {object} endobj");
    }
    let at = out.len();
    let size = objects.len().saturating_add(1);
    let _ = writeln!(out, "xref\n0 {size}\n0000000000 65535 f ");
    for offset in offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// A1188 at the command line: `redact` with a refused page writes no file and exits 4, and
/// `--partial-output` writes one whose name says it is not a redacted copy (ADR 3961) and exits 5.
#[test]
fn a_redaction_with_a_refused_page_writes_a_file_only_when_asked() {
    let dir = scratch();
    std::fs::write(dir.join("in.pdf"), a_redaction_with_a_refused_page()).expect("writable");
    let (status, _, stderr) = run(&dir, &["redact", "in.pdf", "-o", "out.pdf"]);
    assert_eq!(status, 4, "refused: {stderr}");
    assert!(!dir.join("out.pdf").exists(), "no file by default");
    assert!(
        !dir.join("out.NOT-FULLY-REDACTED.pdf").exists(),
        "no partial file by default"
    );
    assert!(stderr.contains("no file was written"), "{stderr}");
    let (status, _, stderr) = run(
        &dir,
        &["redact", "in.pdf", "--partial-output", "-o", "out.pdf"],
    );
    // A1412: a page refused and a file written is 5, where 4 says nothing was written.
    assert_eq!(
        status, 5,
        "a page is still refused, and a file written: {stderr}"
    );
    assert!(!dir.join("out.pdf").exists(), "never under the plain name");
    let partial = std::fs::read(dir.join("out.NOT-FULLY-REDACTED.pdf")).expect("the partial file");
    assert!(
        partial.windows(7).all(|window| window != b"SECRET1"),
        "page one is redacted"
    );
    assert!(stderr.contains("NOT a redacted copy"), "{stderr}");
    // 2387-Y17: standard output carries no name, so a partial output is not written there.
    let (status, stdout, stderr) = run(&dir, &["redact", "in.pdf", "--partial-output", "-o", "-"]);
    assert_eq!(status, 1, "a usage error: {stderr}");
    assert!(stdout.is_empty(), "nothing is written to standard output");
    assert!(
        stderr.contains("standard output carries no name"),
        "{stderr}"
    );
}

/// Every file in `dir`, by name, hidden ones included.
fn names_in(dir: &Path) -> BTreeSet<String> {
    std::fs::read_dir(dir)
        .expect("the directory reads")
        .map(|entry| {
            entry
                .expect("an entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect()
}

/// A one-page document embedding three files (ISO 32000-2 §7.11.4): two whose `/UF` is `a.txt`
/// and whose contents differ, and one whose `/UF` is `in.pdf` — the name the test gives the
/// document itself. The name tree's keys are in lexical order, as §7.9.6 requires.
fn three_attachments() -> Vec<u8> {
    let filespec = |name: &str, stream: u32| {
        format!("<< /Type /Filespec /F ({name}) /UF ({name}) /EF << /F {stream} 0 R >> >>")
    };
    let stream = |text: &str| {
        format!(
            "<< /Type /EmbeddedFile /Length {} >>\nstream\n{text}\nendstream",
            text.len()
        )
    };
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles << /Names [(one) 4 0 R \
         (three) 8 0 R (two) 6 0 R] >> >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_owned(),
        filespec("a.txt", 5),
        stream("first"),
        filespec("a.txt", 7),
        stream("other"),
        filespec("in.pdf", 9),
        stream("not the document"),
    ];
    written(&objects)
}

/// 2397-C01 and A1413: a name the document chose never replaces a file. `attachments --save-all
/// -o ./` names each file by its `/UF`, so a document that names one of its files like the input
/// would otherwise replace the input, and two files of one name would leave one. Each collision
/// is refused by name, what does not collide is written, and the status is 5: refused in part,
/// with files written (A1412).
#[test]
fn a_name_the_document_chose_never_replaces_a_file() {
    let dir = scratch();
    let original = three_attachments();
    std::fs::write(dir.join("in.pdf"), &original).expect("writable");
    let (status, _, stderr) = run(&dir, &["attachments", "in.pdf", "--save-all", "-o", "./"]);
    assert_eq!(
        std::fs::read(dir.join("in.pdf")).expect("the input is still there"),
        original,
        "an attachment replaced the input: {stderr}"
    );
    let saved = std::fs::read(dir.join("a.txt")).expect("one a.txt is written");
    assert!(
        saved == b"first" || saved == b"other",
        "a.txt holds one embedded file whole"
    );
    assert!(
        stderr.contains("refused: ./in.pdf:") && stderr.contains("refused: ./a.txt:"),
        "each collision is named: {stderr}"
    );
    assert_eq!(status, 5, "refused in part, a file written: {stderr}");
    assert_eq!(
        names_in(&dir),
        BTreeSet::from(["a.txt".to_owned(), "in.pdf".to_owned()]),
        "nothing staged is left behind"
    );
    // Run again, every name the document chooses is taken, and nothing is written: 4.
    let (status, _, stderr) = run(&dir, &["attachments", "in.pdf", "--save-all", "-o", "./"]);
    assert_eq!(status, 4, "every file refused: {stderr}");
    assert_eq!(
        std::fs::read(dir.join("a.txt")).expect("still there"),
        saved,
        "a second run replaced a file a first one wrote"
    );
}

/// 2397-C02 and A1413: an output that is an input — by device and inode, so a hard link or a
/// symbolic link to it counts — is a usage error unless `--replace-input` says so, and an output
/// the operator named that is not an input is replaced as it always was, without `--force`.
#[test]
fn an_output_that_is_an_input_is_refused_unless_replace_input_is_given() {
    let dir = scratch();
    let original = std::fs::read(committed("PDF20_AN001-BPC.pdf")).expect("a committed document");
    for name in ["in.pdf", "a.pdf", "b.pdf"] {
        std::fs::write(dir.join(name), &original).expect("writable");
    }
    std::fs::hard_link(dir.join("in.pdf"), dir.join("linked.pdf")).expect("a hard link");
    #[cfg(unix)]
    std::os::unix::fs::symlink("in.pdf", dir.join("pointing.pdf")).expect("a symbolic link");
    let mut refused: Vec<Vec<&str>> = vec![
        vec!["optimize", "in.pdf", "-o", "in.pdf"],
        vec!["merge", "a.pdf", "b.pdf", "-o", "a.pdf"],
        vec!["optimize", "in.pdf", "-o", "linked.pdf"],
        vec!["pages", "in.pdf", "--rotate", "+90:1", "-o", "./in.pdf"],
    ];
    if cfg!(unix) {
        refused.push(vec!["optimize", "pointing.pdf", "-o", "in.pdf"]);
    }
    for arguments in &refused {
        let (status, _, stderr) = run(&dir, arguments);
        assert_eq!(status, 1, "{arguments:?}: {stderr}");
        assert!(
            stderr.contains("is an input") && stderr.contains("--replace-input"),
            "{arguments:?}: {stderr}"
        );
        for name in ["in.pdf", "a.pdf", "b.pdf"] {
            assert_eq!(
                std::fs::read(dir.join(name)).expect("still there"),
                original,
                "{arguments:?} replaced {name}"
            );
        }
    }
    // A file that is not an input is the operator's to replace by naming it.
    std::fs::write(dir.join("other.pdf"), b"an older file").expect("writable");
    let (status, _, stderr) = run(&dir, &["optimize", "in.pdf", "-o", "other.pdf"]);
    assert_eq!(status, 0, "{stderr}");
    assert!(
        std::fs::read(dir.join("other.pdf"))
            .expect("written")
            .starts_with(b"%PDF-"),
        "the named file is replaced"
    );
    // And the input is replaced where the operator says so.
    let (status, _, stderr) = run(
        &dir,
        &["optimize", "in.pdf", "--replace-input", "-o", "in.pdf"],
    );
    assert_eq!(status, 0, "{stderr}");
    assert!(
        std::fs::read(dir.join("in.pdf"))
            .expect("written")
            .starts_with(b"%PDF-")
    );
}

/// Review 2472's T04 and A1413: a file read through a flag is an input too. `attachments in.pdf
/// --attach notes.txt -o notes.txt` read the notes, embedded them, and renamed the output over
/// them; it is a usage error, and the notes are still the notes.
#[test]
fn an_output_named_as_an_attached_file_is_refused() {
    let dir = scratch();
    let original = std::fs::read(committed("PDF20_AN001-BPC.pdf")).expect("a committed document");
    std::fs::write(dir.join("in.pdf"), &original).expect("writable");
    std::fs::write(dir.join("notes.txt"), b"mine").expect("writable");
    let arguments = [
        "attachments",
        "in.pdf",
        "--attach",
        "notes.txt",
        "-o",
        "notes.txt",
    ];
    let (status, _, stderr) = run(&dir, &arguments);
    assert_eq!(status, 1, "{stderr}");
    assert!(
        stderr.contains("is an input") && stderr.contains("--replace-input"),
        "{stderr}"
    );
    assert_eq!(
        std::fs::read(dir.join("notes.txt")).expect("still there"),
        b"mine"
    );
}

/// Two empty pages, 100 and 300 points square: at 72 dots per inch, 10 000 and 90 000 pixels.
fn two_page_sizes() -> Vec<u8> {
    written(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".to_owned(),
    ])
}

/// 2397-C08 and A1412: a run that refused part of what it was asked and wrote the rest exits 5,
/// and one that refused and wrote nothing exits 4, so a caller can tell the two apart.
#[test]
fn a_run_refused_in_part_with_files_written_exits_five() {
    let dir = scratch();
    std::fs::write(dir.join("in.pdf"), two_page_sizes()).expect("writable");
    let render = |pages: &str, pattern: &str| {
        run(
            &dir,
            &[
                "render",
                "in.pdf",
                "--dpi",
                "72",
                "--max-pixels",
                "40000",
                "--pages",
                pages,
                "-o",
                pattern,
            ],
        )
    };
    let (status, _, stderr) = render("1-2", "p-%d.png");
    assert_eq!(status, 5, "{stderr}");
    assert!(dir.join("p-1.png").exists(), "the page within budget");
    assert!(!dir.join("p-2.png").exists(), "the page refused");
    let (status, _, stderr) = render("2", "q-%d.png");
    assert_eq!(status, 4, "{stderr}");
    assert!(!dir.join("q-1.png").exists());
}

/// 2397-C14 and A1412: a confined worker that does not start is this program failing to run, not
/// the document defeating it, and the status says so: 6, never the document's 2.
#[test]
fn a_worker_that_cannot_start_is_status_six() {
    let dir = scratch();
    let path = committed("PDF20_AN001-BPC.pdf");
    let output = Command::new(env!("CARGO_BIN_EXE_quorra-transform"))
        .args(["render", path.to_str().expect("utf-8"), "-o", "page-%d.png"])
        .env(
            pdf_transform::confined::WORKER_PATH_VARIABLE,
            dir.join("no-such-worker"),
        )
        .current_dir(&dir)
        .output()
        .expect("the program runs");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(6), "{stderr}");
    assert!(!dir.join("page-1.png").exists());
}

/// 2397-C04: an argument that is not Unicode is a usage error that names it, never a panic. The
/// program's grammar and its output names are text, so such a name is refused rather than read.
#[cfg(unix)]
#[test]
fn an_argument_that_is_not_unicode_is_a_usage_error() {
    use std::os::unix::ffi::OsStrExt as _;
    let dir = scratch();
    let output = Command::new(env!("CARGO_BIN_EXE_quorra-transform"))
        .arg("render")
        .arg(std::ffi::OsStr::from_bytes(b"caf\xe9.pdf"))
        .args(["-o", "page-%d.png"])
        .current_dir(&dir)
        .output()
        .expect("the program runs");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(!stderr.contains("panicked"), "{stderr}");
    assert!(
        stderr.contains("caf\u{fffd}.pdf"),
        "the argument is named: {stderr}"
    );
}

/// 2397-C06: under `-o -` the archive conversion's report still reaches standard error — ADR
/// 0927 makes it the record of every change and permitted loss — and a listing, which has no bytes
/// to send, is refused with `-o -` rather than printed nowhere.
#[test]
fn standard_output_keeps_the_conversion_report_and_refuses_a_listing() {
    let dir = scratch();
    let path = committed("PDF20_AN001-BPC.pdf");
    let path = path.to_str().expect("utf-8");
    // §6.3.2's flags are the one change this document needs that loses something, so it is
    // authorised and the conversion writes.
    let (status, stdout, stderr) = run(
        &dir,
        &[
            "archive",
            path,
            "--to",
            "2b",
            "--authorise",
            "annotation-printing",
            "-o",
            "-",
        ],
    );
    assert!(
        status == 0 || status == 3,
        "the conversion writes: {status} {stderr}"
    );
    assert!(
        stdout.starts_with(b"%PDF-"),
        "the bytes are on standard output"
    );
    assert!(
        stderr.contains("of the requirements this file was held to were already met"),
        "the conversion report is on standard error: {stderr}"
    );
    let (status, stdout, stderr) = run(&dir, &["images", path, "--list", "-o", "-"]);
    assert_eq!(status, 1, "{stderr}");
    assert!(stdout.is_empty(), "nothing on standard output");
    assert!(stderr.contains("--list"), "{stderr}");
}

/// 2397-C07: `--report=json` answers on the failure path too — the report's fields, empty, and an
/// `error` naming the status and the reason — so a script that asked for JSON gets JSON whatever
/// the status, and never has to read standard error to learn why there is none.
#[test]
fn a_failed_run_still_answers_report_json() {
    let dir = scratch();
    let path = committed("PDF20_AN001-BPC.pdf");
    let path = path.to_str().expect("utf-8");
    let (status, stdout, stderr) = run(
        &dir,
        &[
            "render",
            path,
            "--pages",
            "999",
            "--report=json",
            "-o",
            "x.png",
        ],
    );
    assert_eq!(status, 2, "{stderr}");
    let report = String::from_utf8(stdout).expect("json");
    assert!(report.starts_with('{'), "a JSON object: {report}");
    assert!(report.contains("\"outputs\": []"), "{report}");
    assert!(report.contains("\"error\": {"), "{report}");
    assert!(report.contains("\"status\": 2"), "{report}");
    assert!(report.contains("past the end"), "{report}");
    // A page past the end is not a source that did not open, so nothing is named there.
    assert!(report.contains("\"unopened\": null"), "{report}");
}

/// ADR 6269: a source that does not open at all is named by its cause in the report's
/// `error.unopened`, at RFC 0002 section 4.4's status 2, or 8 for a password (ADR 11065), so a batch over a corpus sorts the files
/// that defeated it by remedy without reading standard error. Each input is the corpus source
/// it stands for, reduced: the four causes ADR 6269 found behind every conversion the corpora
/// defeated.
#[test]
fn a_source_that_does_not_open_is_named_by_its_cause() {
    let dir = scratch();
    // `jhove-errors/PDF-HUL-137`'s file is a macOS AppleDouble resource fork: its first bytes,
    // and no `%PDF-` header anywhere (ISO 32000-2 §7.5.2).
    std::fs::write(
        dir.join("apple-double.pdf"),
        b"\x00\x05\x16\x07\x00\x02\x00\x00Mac OS X        ",
    )
    .expect("written");
    // `pdf-handbuilt-test-corpus/minimal_test.pdf`, whole: a header, an end-of-file marker, and no
    // object or cross-reference section between them (ISO 32000-2 §7.5.4).
    std::fs::write(dir.join("header-only.pdf"), b"%PDF-1.4\n%%EOF\n").expect("written");
    let recipients = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../pdf-syntax/tests/public_key_witnesses/stream-recipients.pdf");
    let recipients = recipients.to_str().expect("utf-8").to_owned();
    let mut cases = vec![
        ("apple-double.pdf".to_owned(), "not-a-pdf"),
        ("header-only.pdf".to_owned(), "no-cross-reference"),
        // ISO 32000-2 §7.6.5.1: encrypted to recipients, and this run supplies no certificate.
        (recipients, "certificate-required"),
    ];
    // ISO 32000-2 §7.6.4.1: a user password that is not the empty string.
    match corpus("issue21579.pdf") {
        Some(path) => cases.push((
            path.to_str().expect("utf-8").to_owned(),
            "password-required",
        )),
        None => eprintln!("password case skipped: doc/pdf.js is not checked out"),
    }
    for (input, because) in &cases {
        let (status, stdout, stderr) = run(
            &dir,
            &[
                "archive",
                input,
                "--to",
                "2b",
                "--report=json",
                "-o",
                "out.pdf",
            ],
        );
        let expected = if *because == "password-required" {
            8
        } else {
            2
        };
        assert_eq!(status, expected, "{input}: {stderr}");
        let report = String::from_utf8(stdout).expect("json");
        assert!(report.contains("\"unopened\": {"), "{input}: {report}");
        assert!(report.contains("\"source\": 0"), "{input}: {report}");
        assert!(
            report.contains(&format!("\"because\": \"{because}\"")),
            "{input}: {report}"
        );
        assert!(
            !dir.join("out.pdf").exists(),
            "{input}: an output was written"
        );
    }
}

/// 2397-C05: a flag that belongs to another verb is a usage error naming the flag and the verb,
/// not an option read by nobody and passed over at exit 0.
#[test]
fn a_flag_of_another_verb_is_a_usage_error() {
    let dir = scratch();
    let path = committed("PDF20_AN001-BPC.pdf");
    let path = path.to_str().expect("utf-8");
    for (arguments, flag, verb) in [
        (
            vec!["optimize", path, "--pages", "1", "-o", "out.pdf"],
            "--pages",
            "optimize",
        ),
        (
            vec![
                "pages", path, "--pages", "1", "--rotate", "90:1", "-o", "out.pdf",
            ],
            "--pages",
            "pages",
        ),
        (
            vec!["split", path, "--info", "Title=x", "-o", "piece-%d.pdf"],
            "--info",
            "split",
        ),
        (
            vec!["render", path, "--collate", "-o", "page-%d.png"],
            "--collate",
            "render",
        ),
    ] {
        let (status, _, stderr) = run(&dir, &arguments);
        assert_eq!(status, 1, "{arguments:?}: {stderr}");
        assert!(
            stderr.contains(&format!("{flag} is not an option of {verb}")),
            "{arguments:?}: {stderr}"
        );
    }
    assert!(!dir.join("out.pdf").exists(), "nothing written");
    // And a verb's own options are its: `--info` is merge's, as its usage says.
    // Written, with the warnings this source's merge always carries (exit 3).
    let (status, _, stderr) = run(&dir, &["merge", path, "--info", "Title=x", "-o", "out.pdf"]);
    assert!(matches!(status, 0 | 3), "{status}: {stderr}");
    assert!(dir.join("out.pdf").exists(), "{stderr}");
}

/// The last line of `stderr` that begins `error: `, which is the one sentence a usage error ends
/// with under the usage text.
fn error_line(stderr: &str) -> &str {
    stderr
        .lines()
        .rev()
        .find(|line| line.starts_with("error: "))
        .unwrap_or_default()
}

/// 2397-C11: the colon form is `merge`'s (RFC 0002 section 4.3: "`merge` interleaves per-input
/// ranges with a colon"), so a file named `doc:1` given to any other verb is opened by its whole
/// name rather than as `doc` with page 1.
#[test]
fn a_colon_in_a_name_is_a_range_only_for_merge() {
    let dir = scratch();
    std::fs::copy(committed("PDF20_AN001-BPC.pdf"), dir.join("doc:1")).expect("copied");
    let (status, _, stderr) = run(&dir, &["render", "doc:1", "--pages", "1", "-o", "page.png"]);
    assert_eq!(
        status, 0,
        "the file named doc:1 is the one opened: {stderr}"
    );
    assert!(dir.join("page.png").exists(), "{stderr}");
}

/// 2397-C13: standard input is not an input of this program, and `-` given as one is refused by
/// that name; `--` ends the options, so a file whose name begins with `-` is named as it is; and a
/// flag's value that is itself one of this program's flags is refused rather than taken as a name.
#[test]
fn the_three_edges_of_the_argument_grammar() {
    let dir = scratch();
    let fixture = committed("PDF20_AN001-BPC.pdf");
    let output = Command::new(env!("CARGO_BIN_EXE_quorra-transform"))
        .args(["render", "-", "-o", "page.png"])
        .current_dir(&dir)
        .stdin(std::fs::File::open(&fixture).expect("the fixture opens"))
        .output()
        .expect("the program runs");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(
        error_line(&stderr).contains("standard input"),
        "the refusal names standard input: {stderr}"
    );

    std::fs::copy(&fixture, dir.join("-in.pdf")).expect("copied");
    let (status, _, stderr) = run(
        &dir,
        &["render", "--pages", "1", "-o", "page.png", "--", "-in.pdf"],
    );
    assert_eq!(status, 0, "-- ends the options: {stderr}");
    assert!(dir.join("page.png").exists(), "{stderr}");

    let (status, _, stderr) = run(&dir, &["render", "-o", "--report=json", "--", "-in.pdf"]);
    assert_eq!(status, 1, "{stderr}");
    assert!(
        error_line(&stderr).contains("-o") && error_line(&stderr).contains("--report"),
        "the flag taken as a value is named: {stderr}"
    );
    assert!(!dir.join("--report=json").exists(), "nothing written");
}

/// 2397-C15: a pack directory the person named that is not there is said to be not there, rather
/// than read as a pack that is not installed.
#[test]
fn a_named_pack_directory_that_is_not_there_is_named() {
    let dir = scratch();
    let path = committed("PDF20_AN001-BPC.pdf");
    let path = path.to_str().expect("utf-8");
    let missing = dir.join("no-such-pack");
    let missing = missing.to_str().expect("utf-8");
    for flag in ["--cjk-pack", "--lgc-pack"] {
        let (status, _, stderr) = run(
            &dir,
            &[
                "archive", path, "--to", "2b", flag, missing, "-o", "out.pdf",
            ],
        );
        assert_eq!(status, 1, "{flag}: {stderr}");
        assert!(
            error_line(&stderr).contains(flag) && error_line(&stderr).contains(missing),
            "{flag}: the directory is named: {stderr}"
        );
    }
    assert!(!dir.join("out.pdf").exists(), "nothing written");
}

/// 2397-C16: a refusal about one input of several names that input's file, not its position
/// counted from zero.
#[test]
fn a_refusal_about_an_input_names_its_file() {
    let dir = scratch();
    std::fs::copy(committed("PDF20_AN001-BPC.pdf"), dir.join("first.pdf")).expect("copied");
    std::fs::write(dir.join("second.pdf"), b"not a PDF at all").expect("writable");
    let (status, _, stderr) = run(&dir, &["merge", "first.pdf", "second.pdf", "-o", "out.pdf"]);
    assert_ne!(status, 0, "{stderr}");
    let said = error_line(&stderr);
    assert!(said.contains("second.pdf"), "the file is named: {stderr}");
    assert!(
        !said.contains("source 1"),
        "no position from zero: {stderr}"
    );
    assert!(!dir.join("out.pdf").exists(), "nothing written");
}

/// 2397-C17: a flag that takes one value, given two, is a usage error naming it — not the last
/// one quietly kept — while a flag that repeats on purpose still does.
#[test]
fn a_single_valued_flag_given_twice_is_a_usage_error() {
    let dir = scratch();
    let path = committed("PDF20_AN001-BPC.pdf");
    let path = path.to_str().expect("utf-8");
    for (arguments, flag) in [
        (
            vec!["archive", path, "--to", "2b", "--to", "4", "-o", "out.pdf"],
            "--to",
        ),
        (
            vec!["render", path, "-o", "a.png", "--output", "b.png"],
            "--output",
        ),
        (
            vec!["render", path, "--dpi", "72", "--dpi=300", "-o", "a.png"],
            "--dpi",
        ),
    ] {
        let (status, _, stderr) = run(&dir, &arguments);
        assert_eq!(status, 1, "{arguments:?}: {stderr}");
        assert!(
            error_line(&stderr).contains(flag),
            "{arguments:?}: the flag is named: {stderr}"
        );
    }
    assert!(
        names_in(&dir).is_empty(),
        "nothing written: {:?}",
        names_in(&dir)
    );
    let (status, _, stderr) = run(
        &dir,
        &[
            "merge", path, "--info", "Title=x", "--info", "Author=y", "-o", "out.pdf",
        ],
    );
    assert!(
        matches!(status, 0 | 3),
        "--info repeats: {status}: {stderr}"
    );
}

/// 2397-C18: an embedded file whose stream does not decode is refused in a sentence that names
/// the filter and §7.4, and not in a Rust `Debug` rendering.
#[test]
fn an_attachment_that_does_not_decode_is_refused_in_a_sentence() {
    let dir = scratch();
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles << /Names [(one) 4 0 R] >> >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_owned(),
        "<< /Type /Filespec /F (a.bin) /UF (a.bin) /EF << /F 5 0 R >> >>".to_owned(),
        "<< /Type /EmbeddedFile /Filter /NoSuchDecode /Length 4 >>\nstream\nabcd\nendstream"
            .to_owned(),
    ];
    std::fs::write(dir.join("in.pdf"), written(&objects)).expect("writable");
    let (status, _, stderr) = run(
        &dir,
        &["attachments", "in.pdf", "--save-all", "-o", "saved-%d.bin"],
    );
    let refused = stderr
        .lines()
        .find(|line| line.starts_with("refused: "))
        .unwrap_or_default();
    assert!(refused.contains("§7.4"), "the clause is cited: {stderr}");
    assert!(
        refused.contains("NoSuchDecode"),
        "the filter is named: {stderr}"
    );
    assert!(!refused.contains('{'), "no Debug rendering: {stderr}");
    assert_eq!(status, 4, "{stderr}");
}

/// A configuration's `stop` is the operator's answer about its site, whatever a row beside it
/// accepts (`doc/rfc/0007` section 1); a loss named on the command line is a person's answer after
/// it, about the whole document (ADR 9554).
#[test]
fn a_stop_in_a_configuration_stands_until_the_command_line_accepts_its_loss() {
    let dir = scratch();
    // The catalog and one element each state a language that is no `Language-Tag`, and restating
    // either costs the one loss `language-identifier` (ISO 32000-2 §14.9.2.2; ISO 19005-2 section
    // 6.7.4).
    let source = written(&[
        "<< /Type /Catalog /Pages 2 0 R /MarkInfo << /Marked true >> /StructTreeRoot 4 0 R \
         /Lang (en_GB) >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << >> >>".to_owned(),
        "<< /Type /StructTreeRoot /K [5 0 R] >>".to_owned(),
        "<< /Type /StructElem /S /P /P 4 0 R /K [] /Lang (de/AT) >>".to_owned(),
    ]);
    std::fs::write(dir.join("in.pdf"), source).expect("the source");
    // Each row answers for its own site alone. The one about the catalog accepts the loss; the one
    // about the element accepts it too, or says stop.
    let accepts =
        "[site.\"logical-structure/catalog-language-identifier\"]\nremedy = \"discard\"\n";
    let element = "[site.\"logical-structure/element-and-property-list-language-identifiers\"]\n";
    let configured = |name: &str, rows: &str| {
        let config = dir.join(name);
        std::fs::write(&config, rows).expect("the configuration");
        config.to_str().expect("utf-8").to_owned()
    };
    let archived = |config: &str, further: &[&str]| {
        let arguments = [
            "archive", "in.pdf", "--to", "2a", "--config", config, "-o", "-",
        ];
        let (_, stdout, stderr) = run(&dir, &[&arguments[..], further].concat());
        (stdout.starts_with(b"%PDF-"), stdout.is_empty(), stderr)
    };
    let without = configured(
        "accepts.toml",
        &format!("{accepts}{element}remedy = \"discard\"\n"),
    );
    let (written, _, stderr) = archived(&without, &[]);
    assert!(written, "with no stop the accepted loss is taken: {stderr}");
    let with = configured(
        "stops.toml",
        &format!("{accepts}{element}remedy = \"stop\"\n"),
    );
    let (_, nothing, stderr) = archived(&with, &[]);
    assert!(nothing, "the stop writes nothing: {stderr}");
    let (written, _, stderr) = archived(&with, &["--authorise", "language-identifier"]);
    assert!(written, "a person's answer comes after it: {stderr}");
}

/// Review 2363's W05: without object streams a linearised file's two cross-reference sections take
/// the form of the input's last one, and `--help` says that, not that they are always tables.
#[test]
fn a_linearised_file_without_object_streams_keeps_the_inputs_cross_reference_form() {
    let dir = scratch();
    std::fs::write(dir.join("table.pdf"), two_page_sizes()).expect("the input is written");
    // §7.5.7's object streams put the section in §7.5.8's form, which makes the second input.
    let (code, _, stderr) = run(&dir, &["optimize", "table.pdf", "-o", "stream.pdf"]);
    assert_eq!(code, 0, "{stderr}");
    for (input, stream) in [("table.pdf", false), ("stream.pdf", true)] {
        let arguments = [
            "--linearize",
            "--object-streams",
            "disable",
            "-o",
            "out.pdf",
        ];
        let (code, _, stderr) = run(&dir, &[&["optimize", input][..], &arguments].concat());
        assert_eq!(code, 0, "{input}: {stderr}");
        let out = std::fs::read(dir.join("out.pdf")).expect("the output is there");
        let holds = |text: &[u8]| out.windows(text.len()).any(|window| window == text);
        assert_eq!(holds(b"/XRef"), stream, "{input}");
        assert_eq!(holds(b"trailer\n"), !stream, "{input}");
        std::fs::remove_file(dir.join("out.pdf")).expect("the output is removed");
    }
    let (_, usage, _) = run(&dir, &["--help"]);
    assert!(
        String::from_utf8_lossy(&usage).contains("in the form the input's last one"),
        "the usage says which form"
    );
}

/// ADR 11065: a file cut short is mended, the verb writes what there is, says so and ends with
/// RFC 0002 section 4.4's 3; and a split says once what it says of every piece (ADR 11059), with
/// each piece's own words in the JSON report.
#[test]
fn a_file_cut_short_is_said_to_be_mended() {
    let dir = scratch();
    let whole = std::fs::read(committed("PDF20_AN001-BPC.pdf")).expect("readable");
    let cut = whole.len() * 9 / 10;
    std::fs::write(dir.join("cut.pdf"), &whole[..cut]).expect("written");
    for arguments in [
        &["split", "cut.pdf", "-o", "piece-%d.pdf"][..],
        &["merge", "cut.pdf", "-o", "merged.pdf"],
        &["pages", "cut.pdf", "--rotate", "+90:1", "-o", "pages.pdf"],
        &["render", "cut.pdf", "--pages", "1", "-o", "page.png"],
    ] {
        let (status, _stdout, stderr) = run(&dir, arguments);
        assert_eq!(status, 3, "{arguments:?}: {stderr}");
        assert!(
            stderr.contains(&format!("the file seems to be cut short after {cut} bytes")),
            "{arguments:?}: {stderr}"
        );
    }
    let split = ["split", "cut.pdf", "--every", "1", "-o", "one-%d.pdf"];
    let (_, _stdout, stderr) = run(&dir, &split);
    let lines: Vec<&str> = stderr.lines().collect();
    let kinds: BTreeSet<String> = lines
        .iter()
        .map(|line| line.chars().filter(|c| !c.is_ascii_digit()).collect())
        .collect();
    assert_eq!(lines.len(), kinds.len(), "one line a kind: {stderr}");
}

/// One page of two inches with 24 000 short lines, whose places are a linear congruential
/// generator's, so that they do not pack.
fn a_heavy_page() -> Vec<u8> {
    let mut state = 7_u32;
    let mut next = || {
        state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        f64::from((state >> 8) % 100_000) / 1000.0 + 20.0
    };
    let mut content = String::new();
    for _ in 0..24_000 {
        let (x, y) = (next(), next());
        let (dx, dy) = (next() / 100.0, next() / 100.0);
        writeln!(content, "{x:.3} {y:.3} m {:.3} {:.3} l S", x + dx, y + dy).expect("a string");
    }
    written(&[
        "<</Type/Catalog/Pages 2 0 R>>".to_owned(),
        "<</Type/Pages/Count 1/Kids[3 0 R]>>".to_owned(),
        "<</Type/Page/Parent 2 0 R/MediaBox[0 0 144 144]/Contents 4 0 R/Resources<<>>>>".to_owned(),
        format!(
            "<</Length {}>>\nstream\n{content}\nendstream",
            content.len()
        ),
    ])
}

/// A page of 72 units a side with a grey picture of 400 samples a side on all of it, under a noise
/// that does not pack: 400 dots an inch.
fn a_page_with_a_picture() -> Vec<u8> {
    let mut state = 7u32;
    let samples: Vec<u8> = (0..400 * 400)
        .map(|_| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            u8::try_from((state >> 27).saturating_add(100)).expect("under 256")
        })
        .collect();
    let content = "q 72 0 0 72 0 0 cm /P Do Q";
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    let picture = format!(
        "<</Type/XObject/Subtype/Image/Width 400/Height 400/ColorSpace/DeviceGray\
         /BitsPerComponent 8/Length {}>>\nstream\n",
        samples.len()
    );
    let bodies = [
        b"<</Type/Catalog/Pages 2 0 R>>".to_vec(),
        b"<</Type/Pages/Count 1/Kids[3 0 R]>>".to_vec(),
        b"<</Type/Page/Parent 2 0 R/MediaBox[0 0 72 72]/Contents 4 0 R\
          /Resources<</XObject<</P 5 0 R>>>>>>"
            .to_vec(),
        format!(
            "<</Length {}>>\nstream\n{content}\nendstream",
            content.len()
        )
        .into_bytes(),
        [picture.as_bytes(), &samples, b"\nendstream"].concat(),
    ];
    for (body, number) in bodies.iter().zip(1..) {
        offsets.push(out.len());
        out.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    }
    let table = out.len();
    out.extend_from_slice(b"xref\n0 6\n0000000000 65535 f \n");
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<</Size 6/Root 1 0 R>>\nstartxref\n{table}\n%%EOF\n").as_bytes(),
    );
    out
}

/// `optimize --images` says what the pictures lost, `--at-most` what it tried, and where nothing
/// fits it writes nothing and ends with 10 (ADR 11142, ADR 11143).
#[test]
fn pictures_have_fewer_dots_and_a_file_is_made_to_fit_only_when_asked() {
    let dir = scratch();
    std::fs::write(dir.join("in.pdf"), a_page_with_a_picture()).expect("written");
    let length = |name: &str| std::fs::metadata(dir.join(name)).expect("written").len();

    let (code, _, said) = run(
        &dir,
        &[
            "optimize",
            "in.pdf",
            "--images",
            "downsample=100,above=150,quality=70",
            "-o",
            "fewer.pdf",
        ],
    );
    assert_eq!(code, 0, "{said}");
    assert!(
        said.contains("pictures: 1 of 1 written smaller") && said.contains("100 an inch"),
        "{said}"
    );
    let (code, out, _) = run(
        &dir,
        &["optimize", "in.pdf", "--what", "--images", "downsample=100"],
    );
    assert_eq!(code, 0);
    let listing = String::from_utf8(out).expect("text");
    assert!(
        listing.contains("downsample=100,above=150\t1 of 1 pictures"),
        "{listing}"
    );

    let (code, _, said) = run(
        &dir,
        &[
            "optimize",
            "in.pdf",
            "--at-most",
            "0.03MB",
            "-o",
            "fits.pdf",
        ],
    );
    assert_eq!(code, 0, "{said}");
    assert!(length("fits.pdf") <= 30_000, "{said}");
    assert!(
        said.contains("at most: nothing lost:") && said.contains("which fits and was written"),
        "{said}"
    );
    let (code, _, said) = run(
        &dir,
        &["optimize", "in.pdf", "--at-most", "900b", "-o", "no.pdf"],
    );
    assert_eq!(code, 10, "{said}");
    assert!(said.contains("the nearest is with"), "{said}");

    for refused in [
        &["--images", "downsample=100,above=99"][..],
        &["--images", "above=200"],
        &["--images", "downsample=20"],
        &["--images", "quality=0"],
        &["--images", "sharper"],
        &["--at-most", "ten"],
        &["--at-most", "0"],
        &["--at-most", "1.5b"],
        &["--at-most", "1MB", "--images", "grey"],
    ] {
        let words = [&["optimize", "in.pdf", "-o", "no.pdf"][..], refused].concat();
        assert_eq!(run(&dir, &words).0, 1, "{refused:?}");
    }
    assert!(!dir.join("no.pdf").exists());
}

/// `optimize --what` lists and writes nothing, `--draw-heavy` names each page it drew on standard
/// error, and without the flag no page is drawn (ADR 11056, ADR 11141).
#[test]
fn a_file_is_weighed_and_its_heavy_page_is_drawn_only_when_asked() {
    let dir = scratch();
    std::fs::write(dir.join("in.pdf"), a_heavy_page()).expect("written");
    let (code, out, _) = run(&dir, &["optimize", "in.pdf", "--what"]);
    assert_eq!(code, 0);
    let listing = String::from_utf8(out).expect("text");
    assert!(listing.contains("painting"), "{listing}");
    let (code, out, _) = run(&dir, &["optimize", "in.pdf", "--what", "--report=json"]);
    assert_eq!(code, 0);
    assert!(out.starts_with(b"{"), "a JSON object");

    let (code, _, said) = run(&dir, &["optimize", "in.pdf", "-o", "plain.pdf"]);
    assert_eq!(code, 0, "{said}");
    assert!(!said.contains("heavy:"), "{said}");
    let (code, _, said) = run(
        &dir,
        &["optimize", "in.pdf", "--draw-heavy=72", "-o", "drawn.pdf"],
    );
    assert_eq!(code, 0, "{said}");
    assert!(said.contains("heavy: page 1"), "{said}");
    let length = |name: &str| std::fs::metadata(dir.join(name)).expect("written").len();
    assert!(length("drawn.pdf") * 2 < length("plain.pdf"));

    // 72 and 600 are the bounds `--draw-heavy` states, and a weighing has no file to name.
    for refused in [
        &["optimize", "in.pdf", "--draw-heavy=71", "-o", "no.pdf"][..],
        &["optimize", "in.pdf", "--draw-heavy=601", "-o", "no.pdf"],
        &["optimize", "in.pdf", "--what", "-o", "no.pdf"],
    ] {
        assert_eq!(run(&dir, refused).0, 1, "{refused:?}");
    }
    assert!(!dir.join("no.pdf").exists());
}

/// `--report=facts` says on standard output what a window shows: the shares and that a page may be heavy,
/// and of a file that is made each heavy page (ADR 11585). It is for `optimize` with a file to write, and
/// `--shares-only` for a weighing.
#[test]
fn a_window_is_told_facts() {
    use pdf_transform::smaller::facts::Fact;
    let dir = scratch();
    std::fs::write(dir.join("in.pdf"), a_heavy_page()).expect("written");
    let facts = |arguments: &[&str]| {
        let (code, out, said) = run(
            &dir,
            &[&["optimize", "in.pdf", "--report=facts"], arguments].concat(),
        );
        assert_eq!(code, 0, "{said}");
        let lines = String::from_utf8(out).expect("text");
        lines
            .lines()
            .map(|line| Fact::read(line).expect("a fact"))
            .collect::<Vec<_>>()
    };
    let shares = facts(&["--what", "--shares-only"]);
    let whole = std::fs::metadata(dir.join("in.pdf")).expect("there").len();
    assert_eq!(
        shares.first(),
        Some(&Fact::File(usize::try_from(whole).expect("small")))
    );
    assert!(shares.contains(&Fact::MayBeHeavy), "{shares:?}");
    let drawn = facts(&["--draw-heavy=72", "-o", "drawn.pdf"]);
    assert!(
        matches!(
            drawn[..],
            [Fact::Heavy {
                page: 1,
                stays: None,
                ..
            }]
        ),
        "{drawn:?}"
    );
    for refused in [
        &["optimize", "in.pdf", "--report=facts", "-o", "-"][..],
        &["optimize", "in.pdf", "--shares-only", "-o", "no.pdf"],
    ] {
        assert_eq!(run(&dir, refused).0, 1, "{refused:?}");
    }
}

/// `archive --report=facts` says on standard output what the archive lost, or what stands in its way and what
/// each place admits (ADR 11666).
#[test]
fn a_window_is_told_what_an_archive_loses() {
    use pdf_archive_convert::facts::{Answer, Fact};
    let dir = scratch();
    std::fs::write(
        dir.join("in.pdf"),
        written(&[
            "<</Type/Catalog/Pages 2 0 R/OpenAction<</S/JavaScript/JS(a)>>>>".to_owned(),
            "<</Type/Pages/Count 1/Kids[3 0 R]>>".to_owned(),
            "<</Type/Page/Parent 2 0 R/MediaBox[0 0 144 144]/Resources<<>>>>".to_owned(),
        ]),
    )
    .expect("written");
    let facts = |profile: &str| {
        let arguments = [
            "archive",
            "in.pdf",
            "--to=2b",
            profile,
            "--report=facts",
            "-o",
            "out.pdf",
        ];
        let (code, out, said) = run(&dir, &arguments);
        let lines = String::from_utf8(out).expect("text");
        let read = lines.lines().map(|line| Fact::read(line).expect("a fact"));
        (code, read.collect::<Vec<_>>(), said)
    };
    let (_, lost, said) = facts("--profile=as-shown");
    assert!(dir.join("out.pdf").exists(), "{said}");
    assert!(matches!(lost[..], [Fact::Lost { .. }, ..]), "{lost:?}");
    assert!(lost.iter().all(|fact| matches!(fact, Fact::Lost { .. })));
    std::fs::remove_file(dir.join("out.pdf")).expect("made");
    let (code, stands, _) = facts("--profile=refuse-any-loss");
    assert_ne!(code, 0);
    assert!(!dir.join("out.pdf").exists());
    assert!(
        matches!(stands.first(), Some(Fact::Stands { .. })),
        "{stands:?}"
    );
    assert!(
        stands.iter().any(|fact| matches!(
            fact,
            Fact::Admits {
                answer: Answer::Lose(_) | Answer::PicturesOfAllPages,
                ..
            }
        )),
        "{stands:?}"
    );
}

/// `archive --show-changes` says on standard error which pages look different and how much, and whether a loss
/// has said that they may; the file and the exit status are those of a run without it (ADR 11694).
#[test]
fn an_archive_is_held_against_its_document() {
    let dir = scratch();
    let drawn = "q 80 0 0 80 10 10 cm /P Do Q";
    std::fs::write(
        dir.join("in.pdf"),
        written(&[
            "<</Type/Catalog/Pages 2 0 R>>".to_owned(),
            "<</Type/Pages/Count 2/Kids[3 0 R 4 0 R]/MediaBox[0 0 100 100]>>".to_owned(),
            "<</Type/Page/Parent 2 0 R/Contents 5 0 R/Resources<</XObject<</P 6 0 R>>>>>>".to_owned(),
            "<</Type/Page/Parent 2 0 R/Resources<<>>>>".to_owned(),
            format!("<</Length {}>>\nstream\n{drawn}\nendstream", drawn.len()),
            "<</Type/XObject/Subtype/Image/Width 2/Height 2/BitsPerComponent 8/ColorSpace/DeviceGray\
             /Interpolate true/Length 4>>\nstream\n\x00\x7f\x7f\x00\nendstream"
                .to_owned(),
        ]),
    )
    .expect("written");
    let archive = |name: &str, more: &[&str]| {
        let mut arguments = vec![
            "archive",
            "in.pdf",
            "--to=2b",
            "--profile=as-shown",
            "-o",
            name,
        ];
        arguments.extend(more);
        let (code, out, said) = run(&dir, &arguments);
        (code, out, said, std::fs::read(dir.join(name)).ok())
    };
    let (code, _, said, without) = archive("without.pdf", &[]);
    assert!(!said.contains("changes:"), "{said}");
    let (shown_code, _, said, with) = archive("with.pdf", &["--show-changes"]);
    assert_eq!(shown_code, code);
    assert!(with.is_some() && with == without, "the same file");
    let changes: Vec<&str> = said
        .lines()
        .filter_map(|line| line.strip_prefix("changes: "))
        .collect();
    let [page, sum] = changes[..] else {
        panic!("one page and the sum: {said}");
    };
    // The smoothing of the picture on page 1 is what is lost, and that loss is announced.
    assert!(
        page.starts_with("page 1: looks different in 1 place, "),
        "{page}"
    );
    assert!(page.ends_with("a loss above says that it may"), "{page}");
    assert_eq!(sum, "1 of 2 pages looks different");
    // What goes to standard output is no file that could be read again.
    assert_eq!(archive("-", &["--show-changes"]).0, 1);
}

/// `optimize --paths shorten` says how many numbers lost digits and what that saved, `--what` says
/// what it would give, and without the flag no number changes (ADR 11561, ADR 11562).
#[test]
fn numbers_of_paths_lose_digits_only_when_asked() {
    let dir = scratch();
    let mut drawn = String::new();
    for at in 1..200_u32 {
        let across = f64::from(at) * 0.700_123 + 1.0;
        writeln!(drawn, "{across:.6} 3.123456 m {across:.6} 140.654321 l S").expect("a string");
    }
    let file = written(&[
        "<</Type/Catalog/Pages 2 0 R>>".to_owned(),
        "<</Type/Pages/Count 1/Kids[3 0 R]>>".to_owned(),
        "<</Type/Page/Parent 2 0 R/MediaBox[0 0 144 144]/Contents 4 0 R/Resources<<>>>>".to_owned(),
        format!("<</Length {}>>\nstream\n{drawn}\nendstream", drawn.len()),
    ]);
    std::fs::write(dir.join("in.pdf"), file).expect("written");
    let length = |name: &str| std::fs::metadata(dir.join(name)).expect("written").len();

    let (code, _, said) = run(&dir, &["optimize", "in.pdf", "-o", "plain.pdf"]);
    assert_eq!(code, 0, "{said}");
    assert!(!said.contains("paths:"), "{said}");
    let shorten = ["optimize", "in.pdf", "--paths", "shorten"];
    let (code, _, said) = run(&dir, &[&shorten[..], &["-o", "short.pdf"]].concat());
    assert_eq!(code, 0, "{said}");
    assert!(
        said.contains("paths: ") && said.contains("numbers of lines and areas have fewer digits"),
        "{said}"
    );
    assert!(length("short.pdf") < length("plain.pdf"));
    let (code, out, _) = run(
        &dir,
        &[&shorten[..], &["--report=json", "-o", "json.pdf"]].concat(),
    );
    assert_eq!(code, 0);
    let report = String::from_utf8(out).expect("text");
    assert!(report.contains("numbers_shortened"), "{report}");

    let (code, out, _) = run(&dir, &["optimize", "in.pdf", "--what"]);
    assert_eq!(code, 0);
    let listing = String::from_utf8(out).expect("text");
    assert!(listing.contains("--paths shorten"), "{listing}");

    for refused in [
        &["--paths", "round", "-o", "no.pdf"][..],
        &["--paths", "shorten", "--what"],
        &["--paths", "shorten", "--at-most", "1MB", "-o", "no.pdf"],
    ] {
        let words = [&["optimize", "in.pdf"][..], refused].concat();
        assert_eq!(run(&dir, &words).0, 1, "{refused:?}");
    }
    assert!(!dir.join("no.pdf").exists());
}

/// Each file a repair can do nothing for has an answer of its own, in words, with its status.
#[test]
fn a_repair_answers_each_kind_of_file_it_cannot_mend_by_itself() {
    let dir = scratch();
    std::fs::write(dir.join("empty.pdf"), b"").expect("written");
    std::fs::write(dir.join("letter.pdf"), b"Dear all, this is a letter.").expect("written");
    std::fs::write(dir.join("start.pdf"), b"%PDF-1.7\n").expect("written");
    for (name, status, words) in [
        ("empty.pdf", 2, "the file is empty"),
        ("letter.pdf", 2, "this is not a PDF"),
        ("start.pdf", 2, "only the start of a PDF is left"),
        ("absent.pdf", 7, "cannot be read"),
    ] {
        for more in [&["--check"][..], &["-o", "out.pdf"][..]] {
            let (code, _, err) = run(&dir, &[&["repair", name], more].concat());
            assert_eq!(code, status, "{name}: {err}");
            assert!(err.contains(words), "{name}: {err}");
        }
    }
    assert!(!dir.join("out.pdf").exists());
}

/// A check says all a repair says and writes nothing; the copy a repair writes is one a second
/// repair finds nothing to do in; and the account reaches a person when the copy goes to standard
/// output.
#[test]
fn a_repair_and_its_check_say_the_same() {
    let dir = scratch();
    let mut bytes = std::fs::read(committed("PDF20_AN001-BPC.pdf")).expect("a committed document");
    let end = bytes
        .windows(9)
        .rposition(|window| window == b"startxref")
        .expect("the end of a file");
    bytes.truncate(end);
    std::fs::write(dir.join("cut.pdf"), &bytes).expect("written");

    let (code, said, _) = run(&dir, &["repair", "cut.pdf", "--check"]);
    assert_eq!(code, 3);
    let said = String::from_utf8(said).expect("text");
    assert!(said.contains("Nothing was written, because only a check was asked for."));
    assert!(said.contains("nothing in it has to be mended"), "{said}");

    let (code, wrote, _) = run(&dir, &["repair", "cut.pdf", "-o", "out.pdf"]);
    assert_eq!(code, 3);
    let wrote = String::from_utf8(wrote).expect("text");
    assert_eq!(said.lines().next(), wrote.lines().next());
    assert!(wrote.contains("Written: out.pdf"), "{wrote}");

    let (code, again, _) = run(&dir, &["repair", "out.pdf", "--check"]);
    assert_eq!(
        (code, again),
        (0, b"No damage was found in this file.\n".to_vec())
    );

    let (_, copy, err) = run(&dir, &["repair", "cut.pdf", "-o", "-"]);
    assert_eq!(copy, std::fs::read(dir.join("out.pdf")).expect("the copy"));
    assert!(err.contains("Mended:"), "{err}");
}

/// A check has no file to name, so naming one is a mistake to be told of.
#[test]
fn a_check_takes_no_output() {
    let dir = scratch();
    for more in [&["-o", "out.pdf"][..], &["--anyway"][..]] {
        let (code, _, err) = run(&dir, &[&["repair", "x.pdf", "--check"], more].concat());
        assert_eq!(code, 1, "{err}");
        assert!(err.contains("--check says what a repair would do"), "{err}");
    }
}

/// `clean` writes one file that opens and has one state, and never writes over the document it is
/// of (ADR 11329).
#[test]
fn clean_writes_a_copy_without_its_past() {
    let dir = scratch();
    std::fs::copy(committed("PDF20_AN001-BPC.pdf"), dir.join("in.pdf")).expect("a document");
    let (exit, _, said) = run(
        &dir,
        &["clean", "in.pdf", "--without-who-and-when", "-o", "out.pdf"],
    );
    assert_eq!(exit, 0, "{said}");
    let copy = std::fs::read(dir.join("out.pdf")).expect("the copy");
    let copy = pdf_syntax::Document::open(copy).expect("a document");
    assert_eq!(copy.ends().len(), 1);
    let about = copy.trailer().get("Info").map(|about| copy.resolve(about));
    let about = about.as_ref().and_then(pdf_syntax::Object::as_dict);
    for key in ["Author", "Creator", "Producer", "CreationDate", "ModDate"] {
        assert!(about.is_none_or(|about| about.get(key).is_none()), "{key}");
    }
    let before = std::fs::read(dir.join("in.pdf")).expect("the document");
    let (exit, _, said) = run(&dir, &["clean", "in.pdf", "-o", "in.pdf"]);
    assert_ne!(exit, 0, "{said}");
    assert!(before == std::fs::read(dir.join("in.pdf")).expect("the document"));
}

/// Runs `script` in `dir` by the shell, whose redirections give a password a descriptor, with the
/// program as `$0`, in a session of its own that has no terminal.
fn shell(dir: &Path, script: &str) -> (i32, String) {
    let ran = Command::new("setsid")
        .args([
            "-w",
            "sh",
            "-c",
            script,
            env!("CARGO_BIN_EXE_quorra-transform"),
        ])
        .current_dir(dir)
        .stdin(std::process::Stdio::null())
        .output()
        .expect("the shell runs");
    let mut said = String::from_utf8_lossy(&ran.stdout).into_owned();
    said.push_str(&String::from_utf8_lossy(&ran.stderr));
    (ran.status.code().expect("the program exited"), said)
}

/// Every file in `dir` but those named in `but` is free of `secret`.
fn nowhere_in(dir: &Path, secret: &str, but: &[&str]) {
    for entry in std::fs::read_dir(dir).expect("a directory") {
        let entry = entry.expect("an entry");
        let name = entry.file_name().to_string_lossy().into_owned();
        if but.contains(&name.as_str()) {
            continue;
        }
        let bytes = std::fs::read(entry.path()).expect("a file");
        assert!(
            !bytes
                .windows(secret.len())
                .any(|window| window == secret.as_bytes()),
            "{name} holds the password"
        );
    }
}

/// `protect` puts a password on a copy and takes it off again, by descriptor and by file, and the
/// password is in nothing the program says or writes, its report included.
#[test]
fn protect_puts_a_password_on_and_takes_it_off() {
    const SECRET: &str = "Zwetschkenknoedel mit Broesel";
    const SECOND: &str = "Marillenmarmelade am Morgen";
    let dir = scratch();
    std::fs::copy(committed("PDF20_AN001-BPC.pdf"), dir.join("in.pdf")).expect("a document");
    std::fs::write(dir.join("first"), format!("{SECRET}\n")).expect("written");
    std::fs::write(dir.join("second"), SECOND).expect("written");
    let mut everything = String::new();
    for (script, expected) in [
        (
            "\"$0\" protect in.pdf --encrypt-user-file first -o a.pdf",
            0,
        ),
        (
            "\"$0\" protect in.pdf --encrypt-user-fd 3 --report=json -o b.pdf 3<first",
            0,
        ),
        (
            "\"$0\" protect in.pdf --encrypt-user-file first --owner --encrypt-owner-file second \
             --forbid copy,change -o c.pdf",
            0,
        ),
        ("\"$0\" render a.pdf --pages 1 --dpi 20 -o p.png", 8),
        (
            "\"$0\" render a.pdf --pages 1 --dpi 20 --password-file second -o p.png",
            8,
        ),
        (
            "\"$0\" render a.pdf --pages 1 --dpi 20 --password-file first -o p.png",
            0,
        ),
        (
            "\"$0\" render c.pdf --pages 1 --dpi 20 --password-file second -o q.png",
            0,
        ),
        (
            "\"$0\" protect a.pdf --none --password-file first -o open.pdf",
            0,
        ),
        ("\"$0\" render open.pdf --pages 1 --dpi 20 -o r.png", 0),
        // Nobody is asked in a script, and nothing is written there.
        ("\"$0\" protect in.pdf -o none.pdf", 8),
        ("\"$0\" protect in.pdf --none -o none.pdf", 2),
        (
            "\"$0\" protect in.pdf --encrypt-user-file missing -o none.pdf",
            7,
        ),
        (
            "\"$0\" protect in.pdf --encrypt-user-file first --forbid copy -o none.pdf",
            1,
        ),
        (
            "\"$0\" protect in.pdf --encrypt-user-file first --password-fd 3 -o in.pdf 3<first",
            1,
        ),
    ] {
        let (exit, said) = shell(&dir, script);
        assert_eq!(exit, expected, "{script}: {said}");
        everything.push_str(&said);
    }
    assert!(!dir.join("none.pdf").exists());
    for secret in [SECRET, SECOND] {
        assert!(!everything.contains(secret), "{everything}");
        nowhere_in(&dir, secret, &["first", "second"]);
    }
    let limits = pdf_syntax::Limits::default();
    let copy = std::fs::read(dir.join("c.pdf")).expect("the copy");
    assert!(pdf_syntax::Document::open_with_password(copy.clone(), limits, SECRET).is_ok());
    assert!(pdf_syntax::Document::open_with_password(copy.clone(), limits, SECOND).is_ok());
    assert!(pdf_syntax::Document::open(copy).is_err());
}

/// `protect --for`: a copy for people by the files they handed over, who can open it said by name,
/// and what does not fit refused before anything is written.
#[test]
fn protect_makes_a_copy_for_certain_people() {
    let dir = scratch();
    std::fs::copy(committed("PDF20_AN001-BPC.pdf"), dir.join("in.pdf")).expect("a document");
    let people = Path::new(env!("CARGO_MANIFEST_DIR")).join("../pdf-pki/tests/people");
    for file in [
        "anna.pem",
        "ben.cer",
        "carla.cer",
        "carla.key.der",
        "signs.cer",
        "two-people.pem",
    ] {
        std::fs::copy(people.join(file), dir.join(file)).expect("a certificate");
    }
    for (arguments, expected, part) in [
        (
            "--for anna.pem --for ben.cer --forbid copy,change --for-me carla.cer -o a.pdf",
            0,
            "Only these people can open this copy",
        ),
        ("--for anna.pem -o b.pdf", 3, "You did not say that you are"),
        ("--for-me carla.cer --report=json -o c.pdf", 0, "\"people\""),
        ("--for signs.cer -o none.pdf", 2, "no copy can be made for"),
        ("--for two-people.pem -o none.pdf", 2, "different people"),
        ("--for carla.key.der -o none.pdf", 2, "private key"),
        ("--for missing.cer -o none.pdf", 7, "missing.cer"),
        ("--for anna.pem --none -o none.pdf", 1, "one of the two"),
        ("--for anna.pem --owner -o none.pdf", 1, "--owner"),
        (
            "--forbid copy --for anna.pem -o none.pdf",
            1,
            "--forbid stands",
        ),
        (
            "--for-me anna.pem --forbid copy -o none.pdf",
            1,
            "--forbid stands",
        ),
        ("--for anna.pem --for-me anna.pem -o anna.pem", 1, ""),
    ] {
        let (exit, said) = shell(&dir, &format!("\"$0\" protect in.pdf {arguments}"));
        assert_eq!(exit, expected, "{arguments}: {said}");
        assert!(said.contains(part), "{arguments}: {said}");
    }
    assert!(!dir.join("none.pdf").exists());
    let (_, said) = shell(&dir, "\"$0\" render a.pdf --pages 1 --dpi 20 -o p.png");
    assert!(said.contains("certificate"), "{said}");

    let key = pdf_syntax::RecipientKey::new(
        std::fs::read(people.join("ben.cer")).expect("ben's certificate"),
        &std::fs::read(people.join("ben.key.der")).expect("ben's key"),
    )
    .expect("they go together");
    let copy = std::fs::read(dir.join("a.pdf")).expect("the copy");
    let opened =
        pdf_syntax::Document::open_with_recipient(copy, pdf_syntax::Limits::default(), &key)
            .expect("ben opens it");
    let granted = opened.permissions().expect("it is encrypted");
    assert!(granted.print && !granted.copy && !granted.modify && !granted.owner);
}

/// Two pages whose parts carry a file each, by every subclause of ISO 32000-2 §14.13 that names
/// one no catalog entry leads to: the page (§14.13.4), a run of its content (§14.13.5, by the
/// property list's `MCAF` on page one and by §14.13.10's EXAMPLE 2, the array itself, on page
/// two), a structure element (§14.13.6), a form in a form, an image and an annotation's
/// appearance (§14.13.7), and an annotation (§14.13.9). One file is the element's and the form's.
fn files_carried_by_parts() -> Vec<u8> {
    let stream = |dict: &str, text: &str| {
        format!(
            "<< {dict} /Length {} >>\nstream\n{text}\nendstream",
            text.len()
        )
    };
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 5 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 8 0 R /AF [20 0 R] \
         /Annots [12 0 R] /Resources << /XObject << /Outer 9 0 R >> \
         /Properties << /MC0 << /MCAF [21 0 R] >> >> >> >>"
            .to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 13 0 R \
         /Resources << /XObject << /Outer 9 0 R >> /Properties << /MC0 [22 0 R] >> >> >>"
            .to_owned(),
        "<< /Type /StructTreeRoot /K 6 0 R >>".to_owned(),
        "<< /S /Document /P 5 0 R /K 7 0 R >>".to_owned(),
        "<< /S /Formula /P 6 0 R /Pg 4 0 R /AF [23 0 R 25 0 R] >>".to_owned(),
        stream("", "/Outer Do /AF /MC0 BDC 0 0 9 9 re f EMC"),
        stream(
            "/Type /XObject /Subtype /Form /BBox [0 0 9 9] \
             /Resources << /XObject << /Inner 10 0 R /Im 11 0 R >> >>",
            "/Inner Do",
        ),
        stream(
            "/Type /XObject /Subtype /Form /BBox [0 0 9 9] /AF [25 0 R]",
            "",
        ),
        stream(
            "/Type /XObject /Subtype /Image /Width 1 /Height 1 /BitsPerComponent 8 \
             /ColorSpace /DeviceGray /AF [26 0 R]",
            "x",
        ),
        "<< /Type /Annot /Subtype /Square /Rect [0 0 9 9] /AF [24 0 R] \
         /AP << /N << /On 14 0 R >> >> /AS /On >>"
            .to_owned(),
        stream("", "/AF /MC0 BDC 0 0 9 9 re f EMC"),
        stream(
            "/Type /XObject /Subtype /Form /BBox [0 0 9 9] /AF [27 0 R]",
            "",
        ),
    ];
    while objects.len() < 19 {
        objects.push("null".to_owned());
    }
    let names = [
        "page", "run", "array", "element", "note", "shared", "image", "look",
    ];
    for (number, name) in (28..).zip(names) {
        objects.push(format!(
            "<< /Type /Filespec /F ({name}.xml) /UF ({name}.xml) /AFRelationship /Supplement \
             /EF << /F {number} 0 R >> >>"
        ));
    }
    for name in names {
        objects.push(stream(
            "/Type /EmbeddedFile /Subtype /application#2Fxml",
            &format!("<{name}/>"),
        ));
    }
    written(&objects)
}

/// 3223-T12: ISO 32000-2 §14.13 lets a page, an annotation, an `XObject`, a run of marked content
/// and a structure element carry files, and each is listed with its page and saved by its name.
/// §14.13.6: "the structure element dictionary shall contain an AF entry which represents the
/// associated files for that structure element." A file two of them name is one file, under the
/// first that carries it, and a form both pages draw is read for the first.
#[test]
fn a_file_carried_by_a_part_of_the_document_is_listed_and_saved() {
    let bytes = files_carried_by_parts();
    let plan = |action| Plan::Attachments(AttachmentsPlan { source: 0, action });
    let ask = |action| {
        apply(
            &plan(action),
            &[Source::new(bytes.clone())],
            &MemorySinks::new(),
            &Policy::default(),
            &Budget::default(),
        )
    };
    let report = ask(Action::List).expect("lists");
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    let listed: Vec<(String, Option<usize>, String)> = report
        .listed
        .iter()
        .filter_map(|listed| match listed {
            Listed::Attachment(entry) => {
                Some((entry.name.clone(), entry.page, entry.relationship.clone()))
            }
            _ => None,
        })
        .collect();
    let expected = [
        ("page.xml", 1),
        ("note.xml", 1),
        ("look.xml", 1),
        ("run.xml", 1),
        ("image.xml", 1),
        ("shared.xml", 1),
        ("array.xml", 2),
        ("element.xml", 2),
    ]
    .map(|(name, page)| (name.to_owned(), Some(page), "Supplement".to_owned()));
    assert_eq!(listed, expected);

    // The name tree files none of them, so none is taken out of it, and the refusal says where
    // the file is.
    let names = || "out.pdf".parse().expect("a plain name");
    let refused = ask(Action::RemoveAt {
        ordinal: 8,
        names: names(),
    })
    .expect_err("no tree entry");
    assert!(
        refused
            .to_string()
            .contains("the associated files (/AF) of a structure element on page 2"),
        "{refused}"
    );

    let dir = scratch();
    std::fs::write(dir.join("in.pdf"), &bytes).expect("writable");
    let (status, stdout, stderr) = run(&dir, &["attachments", "in.pdf", "--list"]);
    assert_eq!(status, 0, "{stderr}");
    assert_eq!(
        String::from_utf8_lossy(&stdout).lines().count(),
        expected.len()
    );
    let (status, _, stderr) = run(
        &dir,
        &["attachments", "in.pdf", "--save", "element.xml", "-o", "e"],
    );
    assert_eq!(status, 0, "{stderr}");
    assert_eq!(
        std::fs::read(dir.join("e")).expect("the element's file"),
        b"<element/>"
    );
}
