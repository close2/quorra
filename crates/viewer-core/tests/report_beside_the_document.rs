//! ISO 32000-2 §12.8.3.4.5's verification, made on a thread of the host's (ADR 10232): what the
//! thread that answers digests for it, what a person is told until it lands, and what an answer
//! made under something else is worth.

use std::error::Error;

use pdf_signature::signature::signed_octets_read_here;
use viewer_core::{Command, DocumentId, Event, Prepared, TrustPolicy, Viewer};

const DOCUMENT: DocumentId = DocumentId(7);
/// An `ETSI.CAdES.detached` document whose digest is the one its signer signed.
const SIGNED: &[u8] = include_bytes!("fixtures/current_crl_report/current.pdf");
/// What the report says of it once it has been checked.
const VERIFIED: &str = "signature verifies under";
/// What is said until then.
const BEING_CHECKED: &str = "are still being checked: whether they hold is not known yet";

/// Opens `SIGNED` as `id`.
fn open(id: DocumentId) -> Command {
    Command::Open {
        id,
        bytes: SIGNED.to_vec().into(),
        password: None,
        fragment: None,
    }
}

/// A window's viewer on `SIGNED`, its outline read and taken in, the report not asked for.
fn a_window() -> Viewer {
    let mut viewer = Viewer::new(200, 200, 1.0);
    viewer.reports_beside(true);
    viewer.handle(open(DOCUMENT)).for_each(drop);
    while let Some(outline) = viewer.preparation() {
        assert!(!outline.makes_a_report(), "nobody waits for the report");
        viewer.prepared(outline.run()).for_each(drop);
    }
    viewer
}

/// What `events` say of the document as a whole.
fn said(events: impl IntoIterator<Item = Event>) -> Vec<String> {
    events
        .into_iter()
        .filter_map(|event| match event {
            Event::Reported {
                page: None, notes, ..
            } => Some(notes),
            _ => None,
        })
        .flatten()
        .collect()
}

/// Whether `notes` hold `words`.
fn says(notes: &[String], words: &str) -> bool {
    notes.iter().any(|note| note.contains(words))
}

/// The report a person waits for, made on another thread and not yet handed back.
fn made_beside(viewer: &Viewer) -> Result<Prepared, Box<dyn Error>> {
    assert!(viewer.wants_a_preparation(), "a person waits for a report");
    let report = viewer.preparation().ok_or("a report to make")?;
    assert!(report.makes_a_report());
    assert!(!viewer.wants_a_preparation(), "one is being made");
    std::thread::spawn(move || report.run())
        .join()
        .map_err(|_| "the thread ended without an answer".into())
}

/// The counted row: octets digested on the thread that answers, for the report every window asks for
/// at the first frame and for the open's own verification, none; the same two without a thread
/// beside them digest what the signature covers.
#[test]
fn the_thread_that_answers_digests_nothing() -> Result<(), Box<dyn Error>> {
    let asks: [fn() -> Command; 2] = [|| Command::Report, || Command::Presented];
    for command in asks {
        let mut viewer = a_window();
        let before = signed_octets_read_here();
        let asked = said(viewer.handle(command()));
        assert!(says(&asked, BEING_CHECKED), "{asked:?}");
        assert!(!says(&asked, VERIFIED), "{asked:?}");
        let mut again = said(viewer.handle(command()));
        again.extend(said(viewer.handle(Command::Presented)));
        assert!(again.is_empty(), "said once: {again:?}");
        let report = made_beside(&viewer)?;
        let landed = said(viewer.prepared(report));
        assert!(says(&landed, VERIFIED), "{landed:?}");
        assert!(!says(&landed, BEING_CHECKED), "{landed:?}");
        assert_eq!(
            signed_octets_read_here(),
            before,
            "digested where it answers"
        );
        assert!(!viewer.report_waits() && !viewer.wants_a_preparation());

        let mut alone = a_window();
        alone.reports_beside(false);
        assert_eq!(said(alone.handle(command())), landed, "the same report");
        assert!(signed_octets_read_here() > before, "the count counts");
    }
    Ok(())
}

/// A report is of the policy and the document it was asked under: under another it is dropped and
/// asked for again, for another file it is dropped; and an edit or its undo changes nothing of what
/// was signed.
#[test]
fn an_answer_is_judged_by_what_was_true_when_it_was_asked() -> Result<(), Box<dyn Error>> {
    let mut viewer = a_window();
    viewer.handle(Command::Report).for_each(drop);
    let under_the_old = made_beside(&viewer)?;
    viewer
        .handle(Command::Trust(TrustPolicy::default()))
        .for_each(drop);
    assert_eq!(said(viewer.prepared(under_the_old)), Vec::<String>::new());
    assert!(viewer.report_waits(), "the person still waits");
    assert!(viewer.checks_signatures(), "and was told for what");
    let under_the_new = made_beside(&viewer)?;
    viewer.handle(Command::Undo).for_each(drop);
    assert!(says(&said(viewer.prepared(under_the_new)), VERIFIED));

    let mut reopened = a_window();
    reopened.handle(Command::Report).for_each(drop);
    let of_the_old = made_beside(&reopened)?;
    let opened = said(reopened.handle(open(DOCUMENT)));
    assert!(!says(&opened, VERIFIED), "{opened:?}");
    assert_eq!(said(reopened.prepared(of_the_old)), Vec::<String>::new());

    let mut closed = a_window();
    closed.handle(Command::Report).for_each(drop);
    let of_none = made_beside(&closed)?;
    closed.handle(Command::Close(DOCUMENT)).for_each(drop);
    assert_eq!(said(closed.prepared(of_none)), Vec::<String>::new());
    Ok(())
}

/// What a file of one revision holds behind its stream, and the revision that may follow it.
#[cfg(target_os = "linux")]
struct Sized {
    /// The objects before the stream, with what the catalog and the form say.
    head: String,
    /// The stream's length: a hole in the file.
    hole: u64,
    /// Whether an update without `/Prev` writes the catalog again and names no form.
    replaced: bool,
}

#[cfg(target_os = "linux")]
impl Sized {
    /// Writes the file: a page, an object 4 of nothing but `hole` zeros, and the table.
    fn write(&self, path: &std::path::Path) -> Result<(), Box<dyn Error>> {
        use std::io::{Seek as _, SeekFrom, Write as _};
        let mut file = std::fs::File::create(path)?;
        let mut placed = Vec::new();
        file.write_all(b"%PDF-1.7\n")?;
        for (number, body) in (1..).zip(self.head.lines()) {
            placed.push((number, file.stream_position()?));
            write!(file, "{number} 0 obj\n{body}\nendobj\n")?;
        }
        let stream = placed.len().saturating_add(1);
        placed.push((stream, file.stream_position()?));
        write!(
            file,
            "{stream} 0 obj\n<< /Length {} >>\nstream\n",
            self.hole
        )?;
        file.seek(SeekFrom::Current(i64::try_from(self.hole)?))?;
        file.write_all(b"\nendstream\nendobj\n")?;
        table(&mut file, &placed)?;
        if self.replaced {
            let catalog = file.stream_position()?;
            file.write_all(b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n")?;
            for place in &mut placed {
                if place.0 == 1 {
                    place.1 = catalog;
                }
            }
            table(&mut file, &placed)?;
        }
        Ok(())
    }
}

/// Writes the section that states `placed`, with no `/Prev`, and the end of the revision.
#[cfg(target_os = "linux")]
fn table(file: &mut std::fs::File, placed: &[(usize, u64)]) -> Result<(), Box<dyn Error>> {
    use std::io::{Seek as _, Write as _};
    let at = file.stream_position()?;
    let size = placed.len().saturating_add(1);
    write!(file, "xref\n0 {size}\n0000000000 65535 f \n")?;
    for (_, offset) in placed {
        writeln!(file, "{offset:010} 00000 n ")?;
    }
    write!(
        file,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{at}\n%%EOF\n"
    )?;
    Ok(())
}

/// How many octets this thread has had returned by a read.
#[cfg(target_os = "linux")]
fn octets_read_here() -> Result<u64, Box<dyn Error>> {
    let counters = std::fs::read_to_string("/proc/thread-self/io")?;
    let read = counters
        .lines()
        .find_map(|line| line.strip_prefix("rchar:"))
        .ok_or("no count of what was read")?;
    Ok(read.trim().parse()?)
}

/// What a window's viewer reads of the file at `path` on the thread that answers while it is asked
/// for the report, and what it says.
#[cfg(target_os = "linux")]
fn asked_for_its_report(
    path: &std::path::Path,
) -> Result<(u64, Vec<String>, Viewer), Box<dyn Error>> {
    let mut viewer = Viewer::new(200, 200, 1.0);
    viewer.reports_beside(true);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: pdf_syntax::FileBytes::on_disk(path)?,
            password: None,
            fragment: None,
        })
        .for_each(drop);
    while let Some(outline) = viewer.preparation() {
        viewer.prepared(outline.run()).for_each(drop);
    }
    let before = octets_read_here()?;
    let mut asked = said(viewer.handle(Command::Report));
    asked.extend(said(viewer.handle(Command::Presented)));
    Ok((octets_read_here()?.saturating_sub(before), asked, viewer))
}

/// `CLAUDE.md` principle 2, "a 500-page document must reach its first page no slower than a 5-page
/// one", for the report every window asks for right after that page (review 3382 C01, ADR 10466): of a
/// file nobody signed it reads the same few octets whatever the file's length. One whose chain passes
/// a certified revision by is looked through, on the other thread, once.
#[test]
#[cfg(target_os = "linux")]
fn an_unsigned_files_report_reads_no_more_of_a_longer_file() -> Result<(), Box<dyn Error>> {
    const PAGES: &str = "<< /Type /Pages /Count 1 /Kids [3 0 R] >>\n\
                         << /Type /Page /Parent 2 0 R /MediaBox [0 0 9 9] >>";
    /// What a report of a few kilobytes and the counter's own reading come to.
    const FEW: u64 = 32 << 10;
    let folder = std::env::temp_dir().join(format!("a-report-reads-{}", std::process::id()));
    std::fs::create_dir_all(&folder)?;
    let path = folder.join("file.pdf");
    let unsigned = |hole: u64| Sized {
        head: format!("<< /Type /Catalog /Pages 2 0 R >>\n{PAGES}"),
        hole,
        replaced: false,
    };
    let mut read = Vec::new();
    for hole in [6 << 20, 60 << 20] {
        unsigned(hole).write(&path)?;
        let (octets, _, viewer) = asked_for_its_report(&path)?;
        assert!(!viewer.report_waits(), "nothing is left to ask");
        read.push(octets);
    }
    assert!(read.iter().all(|&octets| octets < FEW), "{read:?}");
    // The counter's own words are among them, and hold numbers of a digit more or less.
    let [short, long] = read[..] else {
        return Err("two files".into());
    };
    assert!(short.abs_diff(long) < 16, "ten times the file: {read:?}");

    let certified = Sized {
        head: format!(
            "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 5 0 R >> \
             /AcroForm << /Fields [4 0 R] /SigFlags 3 >> >>\n{PAGES}\n\
             << /FT /Sig /T (One) /V 5 0 R /Subtype /Widget /Rect [0 0 0 0] >>\n\
             << /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
             /ByteRange [0 10 20 10] /Contents <0011> /Reference [ << /TransformMethod /DocMDP \
             /TransformParams << /V /1.2 /P 1 >> >> ] >>"
        ),
        hole: 6 << 20,
        replaced: true,
    };
    certified.write(&path)?;
    let (octets, asked, mut viewer) = asked_for_its_report(&path)?;
    assert!(octets < FEW, "{octets} octets where commands are answered");
    assert!(
        asked.is_empty(),
        "nothing says that it was signed: {asked:?}"
    );
    assert!(viewer.report_waits() && !viewer.checks_signatures());
    let landed = said(viewer.prepared(made_beside(&viewer)?));
    assert!(says(&landed, "took that signature out"), "{landed:?}");
    // Judged anew, it is not looked through again.
    viewer
        .handle(Command::Trust(TrustPolicy::default()))
        .for_each(drop);
    let before = octets_read_here()?;
    let again = said(viewer.handle(Command::Report));
    assert!(again.is_empty(), "{again:?}");
    let again = said(viewer.report_in_place());
    assert!(says(&again, "took that signature out"), "{again:?}");
    let octets = octets_read_here()?.saturating_sub(before);
    assert!(octets < 1 << 20, "{octets} octets for a file asked before");
    std::fs::remove_dir_all(&folder)?;
    Ok(())
}

/// A window shows what is said as being about the document in front, so a report that lands while
/// another is there is said when its own is again.
#[test]
fn a_report_waits_for_its_document_to_be_in_front() -> Result<(), Box<dyn Error>> {
    let other = DocumentId(8);
    let mut viewer = a_window();
    viewer.handle(Command::Report).for_each(drop);
    let report = made_beside(&viewer)?;
    viewer.handle(open(other)).for_each(drop);
    viewer.handle(Command::Focus(other)).for_each(drop);
    let landed = said(viewer.prepared(report));
    assert!(!says(&landed, VERIFIED), "{landed:?}");
    let in_front = said(viewer.handle(Command::Focus(DOCUMENT)));
    assert!(says(&in_front, VERIFIED), "{in_front:?}");
    Ok(())
}

/// A host whose thread ended without an answer has the report made where it stands, as every other
/// first use is.
#[test]
fn a_report_lost_with_its_thread_is_made_in_place() -> Result<(), Box<dyn Error>> {
    let mut viewer = a_window();
    viewer.handle(Command::Report).for_each(drop);
    let lost = viewer.preparation().ok_or("a report to make")?;
    assert!(said(viewer.report_in_place()).is_empty(), "one is coming");
    drop(lost);
    assert!(viewer.wants_a_preparation());
    assert!(says(&said(viewer.report_in_place()), VERIFIED));
    Ok(())
}
