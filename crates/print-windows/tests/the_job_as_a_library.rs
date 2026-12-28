//! The print job as a library (ADR 4585): each step called by a host rather than a command line,
//! and what each finds returned typed — the losses, the question as data, the stage, the status.
//!
//! Everything here runs on every system: the package is the caller's ([`Output::Package`]), so no
//! queue is read and nothing is spooled.

#[path = "support/fixtures.rs"]
#[expect(dead_code, reason = "these tests use seven of the shared fixtures")]
mod fixtures;

use std::sync::{Arc, Mutex, PoisonError};

use print_job::capabilities::{BinFeature, InputBin};
use print_windows::job::{Level, Output, Prepared, PrintJob, Stage, Status};
use print_windows::system::{BandJob, PrintSystem};
use print_windows::{
    DevicePaper, Error, Job, JobTicket, QueueDefaults, SheetPaper, Spooled, dialog,
};

/// `bytes` opened as a job whose package the caller takes, at `level`.
fn job(bytes: Vec<u8>, level: Option<Level>) -> PrintJob {
    let mut job = PrintJob::open("fixture.pdf", bytes, None);
    assert_eq!(job.stage(), Stage::Opened, "{:?}", job.report());
    job.set_output(Output::Package);
    job.set_restrictions(level);
    job
}

/// The stamp's one loss (ADR 4337: an annotation Table 167 prints that was not drawn) is
/// refused by a silent job with no level, and the refusal names it, typed.
#[test]
fn a_silent_job_refuses_a_loss_and_returns_it_typed() {
    let mut job = job(fixtures::unprintable_stamp(), None);
    let stop = job.prepare().expect_err("a silent job refuses the loss");
    assert_eq!(stop.status, Status::Refused);
    assert_eq!(job.status(), Status::Refused);
    assert_eq!(job.stage(), Stage::Stopped);
    assert_eq!(job.losses().len(), 1, "{:?}", job.report());
    assert_eq!(job.losses()[0].page, 0);
    assert!(job.package().is_none(), "nothing is handed over");
    // Every later step answers the same stop.
    assert_eq!(job.deliver().expect_err("stopped"), stop);
}

/// A host with a person to ask gets the one question as data, and a yes prints past the loss it
/// names with status 1; a no stops the job with status 5.
#[test]
fn an_interactive_host_is_asked_once_and_its_answer_decides() {
    let mut asked = job(fixtures::unprintable_stamp(), None);
    asked.set_interactive(true);
    assert_eq!(asked.prepare(), Ok(Prepared::Asking));
    assert_eq!(asked.stage(), Stage::Asking);
    let question = asked.question().expect("the question waits").clone();
    assert_eq!(question.losses, asked.losses());
    assert_eq!(question.restrictions, Vec::<String>::new());
    assert!(question.headline().starts_with("Print with these losses?"));
    asked.answer(true).expect("a yes prints");
    assert_eq!(asked.status(), Status::Warned);
    assert_eq!(asked.deliver(), Ok(print_windows::job::Delivered::Package));
    assert_eq!(asked.stage(), Stage::Delivered);
    assert!(asked.package().is_some_and(|package| !package.is_empty()));

    let mut declined = job(fixtures::unprintable_stamp(), None);
    declined.set_interactive(true);
    assert_eq!(declined.prepare(), Ok(Prepared::Asking));
    let stop = declined.answer(false).expect_err("a no spools nothing");
    assert_eq!(stop.status, Status::Refused);
}

/// A document with nothing lost is ready at once, with status 0; a step out of order is status 2.
#[test]
fn a_clean_page_is_ready_and_a_step_out_of_order_is_a_usage_stop() {
    let mut clean = job(fixtures::vector_page(), None);
    assert_eq!(clean.prepare(), Ok(Prepared::Ready));
    assert_eq!(clean.status(), Status::Printed);
    assert!(clean.losses().is_empty() && clean.restrictions().is_empty());
    assert!(
        clean
            .report()
            .iter()
            .any(|line| line.starts_with("package: "))
    );
    let stop = clean.answer(true).expect_err("no question waits");
    assert_eq!(stop.status, Status::Usage);

    let unopened = PrintJob::open("broken.pdf", b"not a PDF at all".to_vec(), None);
    assert_eq!(unopened.status(), Status::Unopened);
    assert_eq!(unopened.stage(), Stage::Stopped);
}

/// A resolution outside the range is refused and leaves the setting as it was.
#[test]
fn a_resolution_outside_the_range_is_refused() {
    let mut job = job(fixtures::vector_page(), None);
    assert!(job.set_dpi(Some(10.0)).is_err());
    assert!(job.set_dpi(Some(600.0)).is_ok());
    assert!(
        job.report().is_empty(),
        "a refused setting is not a stop: {:?}",
        job.report()
    );
}

/// The colours a `native colour: ` line says went under a profile, and the colours it says the
/// writer kept in sRGB as glyphs of a run; `None` where the line has another shape or the writer
/// gives another reason, the only one these fixtures may give being a run's.
fn sent_and_kept(line: &str) -> Option<(usize, usize)> {
    let sent = line
        .trim_start_matches("native colour: ")
        .split(' ')
        .next()?
        .parse()
        .ok()?;
    let writer = line.split("by the writer ").nth(1)?;
    let mut kept = 0_usize;
    for entry in writer
        .trim_start_matches('[')
        .trim_end_matches(']')
        .split("), (")
        .filter(|entry| !entry.is_empty())
    {
        let fields: Vec<&str> = entry.trim_matches(['(', ')']).split(", ").collect();
        if fields.get(1) != Some(&"GlyphRun") {
            return None;
        }
        kept = kept.checked_add(fields.get(2)?.parse().ok()?)?;
    }
    Some((sent, kept))
}

/// The glyphs a line sets: one for each character but a space, whose glyph has no outline.
fn glyphs(line: &str) -> usize {
    line.chars().filter(|c| !c.is_whitespace()).count()
}

/// ADRs 4618 and 4619: a job asked for native colour sends the fixture's `ICCBased` fill and
/// stroke under the document's own profile and its line's glyph run in the oracle's sRGB (ADR
/// 4725), says so in its report, and its package reads back through `print_job`'s reader; a job
/// that did not ask says nothing of it.
#[test]
fn a_job_asked_for_native_colour_sends_its_iccbased_colours_and_says_so() {
    let mut native = job(fixtures::iccbased_colour(), None);
    native.set_native_colour(true);
    assert_eq!(
        native.prepare(),
        Ok(Prepared::Ready),
        "{:?}",
        native.report()
    );
    let line = native
        .report()
        .iter()
        .find(|line| line.starts_with("native colour: "))
        .cloned()
        .expect("a job that took native colour says so");
    assert!(
        line.contains("(1 profile parts)"),
        "one profile, one part: {line}"
    );
    assert!(
        line.contains(&format!("{:?}", pdf_render::ColoursInSrgb::default())),
        "nothing left in sRGB by the interpretation: {line}"
    );
    assert_eq!(
        sent_and_kept(&line).expect("the line's shape"),
        (2, glyphs(fixtures::ICC_LINE)),
        "the fill and the stroke under the profile, each of the line's glyphs in sRGB as a glyph \
         run's (ADR 4725): {line}"
    );
    assert_eq!(native.deliver(), Ok(print_windows::job::Delivered::Package));
    let package = native.package().expect("the package is handed over");
    print_job::xps::read(package, &print_job::xps::Limits::default())
        .expect("a ContextColor package reads back");

    let mut srgb = job(fixtures::iccbased_colour(), None);
    assert_eq!(srgb.prepare(), Ok(Prepared::Ready));
    assert!(
        !srgb
            .report()
            .iter()
            .any(|line| line.starts_with("native colour: ")),
        "off by default"
    );
}

/// ADR 4621: a job asked for native colour sends a `DeviceCMYK` page's fill and stroke under the
/// CMYK profile its output intent states (§14.11.5), and the same page under a `/DefaultCMYK`
/// (§8.6.5.6) under the default's: one profile part each, nothing left in sRGB by the
/// interpretation, the black text's glyph run alone in sRGB by the writer (ADR 4725), and a
/// package that reads back.
#[test]
fn a_job_asked_for_native_colour_sends_device_cmyk_under_the_stated_profile() {
    for (name, bytes) in [
        ("the output intent", fixtures::devicecmyk_intent()),
        ("DefaultCMYK", fixtures::defaultcmyk_colour()),
    ] {
        let mut native = job(bytes, None);
        native.set_native_colour(true);
        assert_eq!(
            native.prepare(),
            Ok(Prepared::Ready),
            "{name}: {:?}",
            native.report()
        );
        let line = native
            .report()
            .iter()
            .find(|line| line.starts_with("native colour: "))
            .cloned()
            .expect("a job that took native colour says so");
        assert!(line.contains("(1 profile parts)"), "{name}: {line}");
        assert!(
            line.contains(&format!("{:?}", pdf_render::ColoursInSrgb::default())),
            "{name}: nothing left in sRGB by the interpretation: {line}"
        );
        assert_eq!(
            sent_and_kept(&line).expect("the line's shape"),
            (2, glyphs(fixtures::CMYK_LINE)),
            "{name}: the fill and the stroke under the profile, the black line's glyphs in sRGB \
             as a glyph run's (ADR 4725): {line}"
        );
        assert_eq!(native.deliver(), Ok(print_windows::job::Delivered::Package));
        let package = native.package().expect("the package is handed over");
        let pages = print_job::xps::read_pages(package, &print_job::xps::Limits::default())
            .expect("a CMYK ContextColor package reads back");
        // ADR 4705: the output intent's profile is named to the printer as section 15.1.7's
        // output-ready profile; a `DefaultCMYK` is the document's own space and names nothing.
        let named = pages[0].device_profile.is_some();
        assert_eq!(named, name == "the output intent", "{name}");
    }
}

/// ADRs 4702, 4703 and 4846: a page of a type 4 and a type 5 mesh, a page of a type 6 patch, and a
/// page of one triangle of three primaries, each prepared with no region — every mesh written as linear brushes on an aliased canvas — and read
/// back as a mesh.
#[test]
fn a_mesh_shading_prints_as_brushes_and_no_region() {
    for (name, bytes, meshes) in [
        ("triangle-mesh", fixtures::triangle_mesh(), 2),
        ("patch-mesh", fixtures::patch_mesh(), 1),
        ("gouraud-triangle", fixtures::gouraud_triangle(), 1),
    ] {
        let mut job = job(bytes, None);
        assert_eq!(
            job.prepare(),
            Ok(Prepared::Ready),
            "{name}: {:?}",
            job.report()
        );
        assert_eq!(job.deliver(), Ok(print_windows::job::Delivered::Package));
        let package = job.package().expect("the package is handed over");
        let pages = print_job::xps::read_pages(package, &print_job::xps::Limits::default())
            .expect("the package reads back");
        let commands = pages[0].list.commands();
        let read: usize = commands
            .iter()
            .filter(|command| {
                matches!(command, pdf_render::Command::Fill {
                    paint: pdf_render::Paint::Shading(shading), ..
                } if matches!(shading.kind.as_ref(), pdf_render::ShadingKind::Mesh { .. }))
            })
            .count();
        assert_eq!(read, meshes, "{name}: {:?}", job.report());
        assert!(
            !commands
                .iter()
                .any(|command| matches!(command, pdf_render::Command::Image { .. })),
            "{name}: no region was drawn as an image: {:?}",
            job.report()
        );
    }
}

/// ADR 4725's other two text routes under native colour, each by name: a Type 3 line in an
/// `ICCBased` colour, where glyph `a`'s one fill is a glyph a run carries (ADR 4570) and so is kept
/// in sRGB, while `b`'s two fills are `<Path>` elements and keep the profile; and a line filled with
/// a shading pattern, which is no marked colour at all, so nothing goes under a profile and the
/// writer keeps nothing back, while its glyphs are paths with the gradient brush beside runs that
/// carry the text and paint nothing (ADR 4877). Each is written, with the text its runs carry.
#[test]
fn a_type3_line_keeps_its_profile_and_a_pattern_line_sends_none() {
    for (name, bytes, line_text, expected) in [
        // "aab": the two `a`s in a run, which carries their text, `b`'s two fills as paths.
        ("Type 3", fixtures::type3_iccbased(), "aa", (2, 2)),
        // A pattern's glyphs are paths with their brush, and one unpainted run carries the line.
        (
            "pattern",
            fixtures::pattern_text(),
            fixtures::ICC_LINE,
            (0, 0),
        ),
    ] {
        let mut native = job(bytes, None);
        native.set_native_colour(true);
        assert_eq!(
            native.prepare(),
            Ok(Prepared::Ready),
            "{name}: {:?}",
            native.report()
        );
        let line = native
            .report()
            .iter()
            .find(|line| line.starts_with("native colour: "))
            .cloned()
            .expect("a job that took native colour says so");
        assert_eq!(
            sent_and_kept(&line).expect("the line's shape"),
            expected,
            "{name}: under a profile, and kept back as a run's: {line}"
        );
        assert_eq!(native.deliver(), Ok(print_windows::job::Delivered::Package));
        let package = native.package().expect("the package is handed over");
        let pages = print_job::xps::read_pages(package, &print_job::xps::Limits::default())
            .expect("the package reads back");
        let text: String = pages[0]
            .glyphs
            .iter()
            .map(|glyph| glyph.text.as_str())
            .collect();
        // A space has no outline to fill, so no run carries it (as `quorra_print`'s tests read).
        assert_eq!(
            text,
            line_text.replace(' ', ""),
            "{name}: the text the runs carry"
        );
        assert!(
            !pages[0].list.commands().is_empty(),
            "{name}: the line's marks are written"
        );
    }
}

/// A print system of one queue, `Lab`, which has one input bin and prints nothing, and which keeps the
/// megapixels of each page it was told was begun.
#[derive(Default)]
struct Lab {
    begun: Arc<Mutex<Vec<f64>>>,
}

impl PrintSystem for Lab {
    fn printers(&mut self) -> Result<Vec<String>, Error> {
        Ok(vec!["Lab".to_owned()])
    }
    fn default_printer(&mut self) -> Result<Option<String>, Error> {
        Ok(Some("Lab".to_owned()))
    }
    fn queue_defaults(&mut self, _printer: &str) -> Result<QueueDefaults, Error> {
        Err(Error::NotWindows)
    }
    fn input_bins(&mut self, printer: &str) -> Result<Vec<InputBin>, Error> {
        assert_eq!(printer, "Lab");
        Ok(vec![InputBin {
            feature: BinFeature::Job,
            namespace: "http://example.com/bins".to_owned(),
            name: "Upper".to_owned(),
            written: "ns0:Upper".to_owned(),
            display_name: Some("Upper Tray".to_owned()),
        }])
    }
    fn takes_png(&mut self, _printer: &str, _sample: &[u8]) -> Result<bool, Error> {
        Err(Error::NotWindows)
    }
    fn device_papers(
        &mut self,
        _printer: &str,
        _ticket: JobTicket<'_>,
        _papers: &[Option<SheetPaper>],
    ) -> Result<Vec<DevicePaper>, Error> {
        Err(Error::NotWindows)
    }
    fn page_begun(&mut self, megapixels: f64) -> Result<(), Error> {
        self.begun
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(megapixels);
        Ok(())
    }
    fn choose(&mut self, _request: &dialog::Request) -> Result<dialog::Answer, Error> {
        Err(Error::NotWindows)
    }
    fn ask(&mut self, _title: &str, _question: &str, _detail: &str) -> Result<bool, Error> {
        Err(Error::NotWindows)
    }
    fn spool(&mut self, _job: &Job<'_>) -> Result<Spooled, Error> {
        Err(Error::NotWindows)
    }
    fn spool_bands(&mut self, _job: &BandJob<'_>) -> Result<Spooled, Error> {
        Err(Error::NotWindows)
    }
}

/// ADR 10610: each page a job reads is said to the print system before it is read, at the pixels it
/// has at the job's resolution, which is all that lengthens a confined worker's budget of processor
/// time. Three pages of 200 by 300 points at 72 dots an inch are 60 000 pixels each.
#[test]
fn each_page_is_said_to_be_begun_at_the_size_it_is_drawn() {
    let begun = Arc::new(Mutex::new(Vec::new()));
    let mut job = PrintJob::open_with(
        "fixture.pdf",
        fixtures::framed_pages(&[(200, 300); 3]),
        None,
        Box::new(Lab {
            begun: Arc::clone(&begun),
        }),
    );
    job.set_output(Output::Package);
    job.set_dpi(Some(72.0)).expect("inside the range");
    assert_eq!(job.prepare(), Ok(Prepared::Ready), "{:?}", job.report());
    let begun = begun.lock().unwrap_or_else(PoisonError::into_inner);
    assert_eq!(begun.len(), 3, "{begun:?}");
    assert!(
        begun
            .iter()
            .all(|megapixels| (megapixels - 0.06).abs() < 1e-6),
        "{begun:?}"
    );
}

#[test]
fn trays_queries_the_jobs_configured_print_system() {
    let job = PrintJob::open_with(
        "fixture.pdf",
        fixtures::vector_page(),
        None,
        Box::new(Lab::default()),
    );
    let bins = job.trays().expect("reads trays from custom PrintSystem");
    assert_eq!(bins.len(), 1);
    assert_eq!(bins[0].name, "Upper");
}

/// §12.2 Table 147's `/PrintPageRange`: a pair written backwards names no pages and is left out, as
/// ADR 9441 leaves out one that names a page the document has not, and the pairs beside it print
/// their pages. Pages 1 to 3 of ten, and not all ten.
#[test]
fn a_backwards_pair_beside_a_whole_one_prints_the_whole_ones_pages() {
    let bytes = fixtures::framed_pages(&[(200, 300); 10]);
    let text = String::from_utf8(bytes).expect("the fixture is ASCII");
    let catalog = "<< /Type /Catalog /Pages 2 0 R";
    assert!(text.contains(catalog));
    // The offsets after it move, so the document is read by its repaired cross-references.
    let stated = text.replacen(
        catalog,
        &format!("{catalog} /ViewerPreferences << /PrintPageRange [1 3 6 5] >>"),
        1,
    );
    let mut job = job(stated.into_bytes(), None);
    assert_eq!(job.prepare(), Ok(Prepared::Ready), "{:?}", job.report());
    let said = job.report().join("\n");
    assert!(said.contains("3 of 10"), "{said}");
}
