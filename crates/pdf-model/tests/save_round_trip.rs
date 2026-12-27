//! Every corpus document, edited, saved, and read back by three readers (ADR 0334).
//!
//! ADR 0323's second instrument: the corpus and the oracle judge a raster, and §7.5.6's
//! incremental update — the one form of writing `CLAUDE.md` permits — had never been judged at
//! corpus scale by anybody but its own author. One synthetic [`pdf_model::view::ViewState`] edit
//! per document (a free text annotation always, a field value wherever a text field exists),
//! saved, and then three **exact** assertions with no tolerance anywhere:
//!
//! 1. **The prefix property.** §7.5.6 appends — "leaving its original contents intact" — so the
//!    producer's bytes are byte-for-byte a prefix of the saved file. Where the update is refused
//!    and a whole copy is offered in its place ([`pdf_model::view::SaveError::offers_fresh_copy`]),
//!    nothing is appended and the first assertion is the copy's own: it opens by the table it
//!    states, and **every page of it draws what that page drew before the save**, the edit in
//!    place, with the same reports ([`copy_as_before`], `doc/questions/A2805`, ADR 10241).
//! 2. **Our own readback.** This tree re-opens its save and reads the edit back. Necessary, and
//!    insufficient alone: a measurement taken with the instrument under test (trap 8).
//! 3. **The references see it too.** poppler and mupdf open the saved file and report the edit —
//!    the annotation *where it was put*, the field holding its value — which is the half that
//!    catches a malformed update this tree happens to be able to re-read. Table 231 bit 14's
//!    password rule is the precedent for what this exists to catch: the save path wrote a
//!    person's typed password into the file for as long as nobody independent read the file
//!    back (ADR 0247).
//!
//! # What each reference is asked (trap 3)
//!
//! *"Open this file and say what is in it"* — never to render, and never a coordinate in a frame
//! this instrument has not measured. mupdf answers from its raw object layer, so its coordinates
//! are the file's own `/Rect` and no page-space convention is in the answer at all. poppler has
//! no CLI that prints an annotation or a field value, so the question goes through poppler-glib
//! (`tests/save_round_trip/poppler_witness.py`), whose annotation area was **measured** before it
//! was compared: the `/Rect` translated by the crop box's own origin, y still upward, with the
//! page's `/Rotate` then applied — each case pinned against a hand-built fixture (ADR 0334), and
//! [`poppler_area`] is that measurement as arithmetic.
//!
//! # The refusal census, and the two `Restrict` levels
//!
//! The denominator is every corpus document; each one that is not judged says why, because a
//! refusal shrinks the judged set and that arithmetic must stay visible (trap 11). Two kinds are
//! *populations of interest* rather than gaps:
//!
//! - **Refused by policy.** Under the default `Restrict(On)` a document whose Table 22 flags or
//!   §12.8.2.2 certification withhold the operation is refused — the same
//!   [`pdf_model::restriction::asserted`] answer `viewer-core`'s `refusal` acts on — and that is
//!   **the policy working**, counted by clause, never folded into a failure count. The same
//!   documents are then run again as `Restrict(Off)`, which `CLAUDE.md` says shall always be
//!   possible, so the three assertions still bind them and the count that differs between the two
//!   levels is exactly the policy's own population.
//! - **Refused by construction.** [`pdf_syntax::write::UpdateError`] names every file §7.5.6
//!   cannot honestly be appended to. A table rebuilt by scanning has no offset to chain to, so
//!   such a file is saved as a whole copy and judged as one, by name; what refuses the copy too is
//!   counted under its own variant.
//!
//! Encrypted documents are **in** the population: §7.6.2's ciphers run on the way out, and
//! §7.6.3.2's fresh initialisation vectors only make their saves non-deterministic between runs
//! (ADR 0129), which costs nothing here because nothing here is cached.
//!
//! # Why nothing is cached, and what bounds the runtime instead
//!
//! `pdfref`'s cache keys on the invocation, the renderer's version and the *document's* SHA-256
//! (trap 10a) — and a freshly-written file's hash changes whenever the writer changes, which is
//! most rounds that would run this, and on **every** run for an encrypted document. A cache
//! keyed on bytes that are new each time is a cache that never hits, so this instrument does not
//! use one and says so. What bounds the runtime instead is that the questions are object reads
//! rather than renders — milliseconds against `pdftoppm`'s seconds — measured at well under the
//! oracle's cost for the whole population, so no sampling is needed and the denominator is every
//! document that saves. (The oracle-over-saved-files half of ADR 0323 stays unbuilt; ADR 0334
//! prices it.)
//!
//! # Where this lives, and why it is its own binary
//!
//! `doc/todo/02` §2's gate lines each hand `-- --ignored` to a whole test binary, so an ignored
//! test placed in `corpus.rs`'s or `text_extraction.rs`'s binary joins that gate's run and its
//! output *immediately* — and ADR 0323's own rule is that an instrument's numbers enter its section 2 only
//! after they have held across rounds. A binary of its own keeps the instrument invokable by
//! name and keeps the gate line running exactly this and nothing else:
//!
//! ```text
//! cargo test --profile gates -p pdf-model --test save_round_trip -- --ignored --nocapture
//! ```
//!
//! # The ratchet
//!
//! The census counts are stable (ADR 1011), so [`ratchet`] holds them the way the oracle
//! holds its lists: every capability count has a floor, and every refusal, exclusion and policy
//! population is a **set of names** checked in both directions, because a name that leaves is a
//! document this tree began to save or a reference began to read and is examined rather than
//! quietly enjoyed (ADR 1011). A quiet machine is done in under three minutes, and the run's only
//! clock is the thirty-second budget on each reference call, so a loaded machine can cost it a
//! `reference would not answer` line and nothing else.

#![expect(
    clippy::print_stdout,
    clippy::print_stderr,
    clippy::expect_used,
    reason = "test code: an explanatory panic is the intended failure, and the census output \
              is the point of the run"
)]

use std::collections::BTreeSet;

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use pdf_model::content::{Unsupported, interpret_with_fonts};
use pdf_model::restriction::{self, Operation, Restriction};
use pdf_model::view::{Entered, Saving, ViewState};
use pdf_model::{FontCache, Interpretation, Pages};
use pdf_render::{Rasterizer as _, TargetSpec};
use pdf_syntax::object::ObjectId;
use pdf_syntax::write::CopyEncryption;
use pdf_syntax::{Document, Limits, Object, SyntaxError};
use render_cpu::CpuRasterizer;

/// The free text the edit types, and a string no corpus document contains.
///
/// A sentinel rather than prose for ADR 0129's reason: the discriminating assertion on an
/// encrypted document is that this string is *absent* from the appended bytes (it was
/// encrypted), and present in every reader's answer — and only a string no PDF contains can
/// make both statements.
const FREE_TEXT_WITNESS: &str = "quorra save round-trip free text witness 499";

/// The value the field edit types, distinct from the annotation's so that a reference
/// answering one question cannot pass as answering the other.
const FIELD_WITNESS: &str = "quorra field witness 499";

/// The published passwords of the corpus's encrypted documents, read from the one table
/// (`crates/pdf-model/tests/support/corpus_passwords.rs`), so that the population is every document
/// the suite can open rather than every document that opens for free.
///
/// The same nine `pdf-syntax`'s `encryption.rs` verifies; the instrument's rule is ADR 0323's
/// "without a password or with the corpus's known ones". `print_protection.pdf`'s `1234` is its
/// **owner** password, which §7.6.4.1 gives full access — so Table 22 withholds nothing from it
/// and the policy census must not count it.
#[path = "support/corpus_passwords.rs"]
#[expect(
    dead_code,
    reason = "the references' spelling of a password is `REFERENCE_PASSWORDS`'s here, which also carries a file this table does not"
)]
mod corpus_passwords;

/// How long one reference invocation may run before it is killed — `pdfref`'s own bound, kept
/// here because there is deliberately no unbounded way to wait on a reference.
const REFERENCE_BUDGET: Duration = Duration::from_secs(30);

/// Passwords the *references* are handed where the one this reader authenticated with does
/// not serve them — each a measured gap in the reference, not a defect in the file.
///
/// - `pr6531_2.pdf`: the empty string is this file's **owner** password (§7.6.4.4.11's
///   Algorithm 12 — the corpus's one file exercising that branch), which this reader
///   authenticates and mupdf 1.28 refuses. The references get the user password pdf.js pull
///   request 6531 records, which both accept.
/// - `saslprep-r6.pdf`: the password is one §7.6.4.3.3's `SASLprep` *changes* (U+00AA
///   normalises to `a`, U+00AD maps to nothing), and neither reference implements the
///   preprocessing — both refuse the stated password and both accept its normalised form,
///   measured by ADR 0334. The normalised form is the same key, so handing it over asks
///   the reference the same question in the spelling it understands.
const REFERENCE_PASSWORDS: &[(&str, &str)] = &[
    ("pr6531_2.pdf", "asdfasdf"),
    ("saslprep-r6.pdf", "SaSLprep"),
];

/// Documents the references are expected to disagree about, each with the diagnosis.
///
/// Named rather than counted, the `KNOWN_SLOW` discipline: a new disagreement fails the run
/// even though a total has not moved, and resolving one deletes an entry. Every entry must be
/// diagnosed as our defect (then it is work, not an entry), the reference's gap, or a question
/// §7.5.6 answers — a name with no diagnosis is not allowed in.
const KNOWN_DISAGREEMENTS: &[(&str, &str)] = &[];

/// One reference's answer about a saved file, parsed from the witness scripts' line protocol.
struct Answer {
    /// Every free text annotation of page one: contents and four rectangle numbers.
    free_texts: Vec<(String, [f64; 4])>,
    /// Every text field the script reported: qualified name and value.
    fields: Vec<(String, String)>,
    /// The reference opened the file and could not reach a first page.
    page_one_missing: bool,
    /// The reference could not authenticate and read on regardless (mupdf's own behaviour).
    unauthenticated: bool,
}

/// What one level's sweep across the corpus produced.
#[derive(Default)]
struct Level {
    /// Documents saved and judged.
    saved: usize,
    /// Free text and field edits that were checked against all three readers.
    free_texts_checked: usize,
    fields_checked: usize,
    /// Documents with a fillable text field whose value did not take, so that a save checked no
    /// field of theirs: name and why.
    unfilled: Vec<(String, String)>,
    /// Documents where no edit applied, so there was nothing to save: name and why.
    nothing_to_save: Vec<(String, String)>,
    /// Saves the writer refused, by `UpdateError` — §7.5.6 cannot honestly be appended.
    save_refused: Vec<(String, String)>,
    /// Saves written as a whole copy because the update was refused and a copy offered: name, and
    /// the refusal's own words.
    copied: Vec<(String, String)>,
    /// Those of [`Self::copied`] whose newest section states a `/Root` past its own `/Size`
    /// ([`root_past_size`]), kept apart because the cause is the producer's one number.
    copied_past_size: Vec<(String, String)>,
    /// Copies with a page that does not draw what it drew before the save, or that do not open by
    /// their own table: name and what differs.
    copy_differs: Vec<(String, String)>,
    /// Assertion 1 failures: the producer's bytes were not a prefix of the save.
    prefix_failed: Vec<String>,
    /// Assertion 2 failures: this tree could not read its own save back.
    readback_failed: Vec<(String, String)>,
    /// A reference would not answer at all: refused the file, crashed, or timed out.
    reference_failed: Vec<(String, String)>,
    /// Assertion 3 failures: a reference answered and did not see the edit.
    disagreed: Vec<(String, String)>,
    /// A reference that cannot read the **original** cannot witness a save of it, so it is
    /// excluded from assertion 3's denominator for that document — printed by reason, because
    /// trap 11's arithmetic binds an exclusion exactly as it binds a report.
    reference_excluded: Vec<(String, String)>,
    /// A document whose examination panicked, which principle 1 forbids.
    panicked: Vec<(String, String)>,
}

/// The whole census.
#[derive(Default)]
struct Tally {
    /// Documents that could not be opened, by reason.
    refused_open: Vec<(String, String)>,
    /// Documents with no page an annotation can be attached to, by reason: no reachable page
    /// one at all, or a page one that is not an indirect object — `issue9105_other.pdf`'s
    /// `/Kids` holds an *inline* page dictionary, and §7.5.6's update replaces objects, so a
    /// page that is not one cannot be given an `/Annots`, nor be named by Table 166's `/P`,
    /// "[a]n indirect reference to the page object with which this annotation is associated".
    pageless: Vec<(String, String)>,
    /// Documents carrying a fillable text field (the `Edit::SetField` population).
    with_text_field: usize,
    /// The policy census: what `Restrict(On)` refused, by document and clause.
    policy_refused: Vec<(String, String)>,
    /// The sweep under the default `Restrict(On)`.
    on: Level,
    /// The sweep under `Restrict(Off)`, over only the documents `On` refused something of —
    /// the population that differs between the levels is exactly the policy's own count.
    off: Level,
}

/// Adds to the shared tally, ignoring a poisoned lock (another document's panic is already
/// being reported; losing one entry to it changes nothing).
fn record(tally: &Mutex<Tally>, update: impl FnOnce(&mut Tally)) {
    if let Ok(mut tally) = tally.lock() {
        update(&mut tally);
    }
}

/// The corpus files, or `None` when the submodule is not checked out.
fn corpus() -> Option<Vec<PathBuf>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/pdf.js/test/pdfs");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&root)
        .ok()?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().is_some_and(|extension| extension == "pdf"))
        .collect();
    if files.is_empty() {
        return None;
    }
    files.sort();
    Some(files)
}

/// Where `test`'s saved files are written for the references to read, emptied of an earlier run's.
///
/// A file that passes is deleted; one that fails any assertion is left here and named, the
/// oracle-artefact habit — what is on disk afterwards is exactly the set worth looking at. **Each
/// test has a directory of its own**: the two tests here save the same document under the same
/// name, and in one directory each deletes or rewrites the file the other's reference is reading.
fn artefacts(test: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("save-round-trip")
        .join(test);
    let emptied = std::fs::remove_dir_all(&dir);
    assert!(
        !dir.exists(),
        "{} is not emptied: {emptied:?}",
        dir.display()
    );
    std::fs::create_dir_all(&dir).expect("the target tmpdir is writable");
    dir
}

/// Whether the newest cross-reference section of `document` states a `/Root` numbered past its own
/// `/Size`, which is why the document's table is not used and it was read by scanning.
///
/// Table 15 has a reader ignore such an entry, "defined to be missing", so the table leads to no
/// catalog (ADR 5933, `doc/questions/A2196`). An update cannot mend that: §7.5.6 leaves the section
/// in place and adds entries "only for objects that have been changed, replaced, or deleted", so
/// the catalog and every object past the number would still be missing from the file it makes. A
/// whole copy states a table of its own.
fn root_past_size(document: &Document) -> bool {
    pdf_syntax::xref::sections(document.bytes(), Limits::DEFAULT)
        .first()
        .is_some_and(|newest| {
            let size = newest.trailer.get("Size").and_then(Object::as_integer);
            let root = newest.trailer.get("Root").and_then(Object::as_reference);
            size.zip(root)
                .is_some_and(|(size, root)| i64::from(root.number) > size)
        })
}

/// The witness rectangle, anchored to the page's own crop box.
///
/// ADR 0323 says "a fixed rectangle", and fixed *in the page's own frame* is the version that
/// tests something everywhere: corpus pages exist whose boxes exclude the origin entirely
/// (`160F-2019.pdf`'s crop box starts at x = −11.96), and an annotation placed off the visible
/// page would leave "where it was put" unwitnessed. Sixteen points in from the crop box's
/// lower-left corner, 180 × 60 — the same rectangle for every document, relative to the one
/// corner every page has.
fn witness_rect(crop: [f32; 4]) -> [f32; 4] {
    [
        crop[0] + 16.0,
        crop[1] + 16.0,
        crop[0] + 196.0,
        crop[1] + 76.0,
    ]
}

/// A restriction, as one census line names it.
fn reason(restriction: Restriction) -> String {
    match restriction {
        Restriction::Certified { level } => {
            format!("certified by its author (§12.8.2.2, {level:?})")
        }
        Restriction::AccessDenied { bit } => {
            format!(
                "encryption withholds it (§7.6.4.2 Table 22, bit {})",
                bit.position()
            )
        }
        Restriction::LockPermission { level } => {
            format!("a signature's /Lock permits {level:?} (§12.7.5.5's Table 236 /P)")
        }
        Restriction::FieldLocked => "a signature locks the field (§12.7.5.5)".to_owned(),
        Restriction::FieldCovered => {
            "a signature's FieldMDP transform covers the field (§12.8.2.4)".to_owned()
        }
        Restriction::AnnotationLocked => "LockedContents (Table 167 bit 10)".to_owned(),
        Restriction::AnnotationPropertiesLocked => "Locked (Table 167 bit 8)".to_owned(),
        Restriction::FieldReadOnly => "ReadOnly (Table 227 bit 1)".to_owned(),
        Restriction::AnnotationReadOnly => "ReadOnly (Table 167 bit 7)".to_owned(),
        Restriction::LayerLocked => "/Locked (§8.11.4.3's Table 99)".to_owned(),
        Restriction::RequirementsUnmet { penalty } => {
            format!("requirements this program cannot meet, {penalty} penalty points (§12.11.6)")
        }
        Restriction::MediaTemporaryFile { value } => {
            format!("a media clip's /TF ({}) (Table 286)", value.as_str())
        }
        Restriction::SaveCancelled => {
            "a preSave script's cancelAction (XFA 3.3 page 402)".to_owned()
        }
        Restriction::PrintCancelled => {
            "a prePrint script's cancelAction (XFA 3.3 page 399)".to_owned()
        }
        Restriction::PrintInvalid => {
            "a prePrint validation failing at the level error (XFA 3.3 page 1340)".to_owned()
        }
        Restriction::OpeningCancelled => {
            "a preOpen script's cancelAction (XFA 3.3 page 392)".to_owned()
        }
        Restriction::PrintScalingEnforced => {
            "/Enforce names /PrintScaling (§12.2, Table 147)".to_owned()
        }
    }
}

/// The first fillable text field of the document, with the page index its widget is on.
///
/// "Wherever a text field exists" (ADR 0323): the field must be one `Edit::SetField` can
/// honestly fill, so Table 227 bit 1's read-only fields and Table 231 bit 14's password fields
/// are passed over — the second because [`ViewState::save`] rightly withholds their values
/// (ADR 0247), which would leave assertion 3 asking the references to see a value the file
/// must not contain. A field whose Table 232 `/MaxLen` is zero holds no character, so what is typed
/// into it leaves nothing to look for, and it is passed over too. A field whose one-call keystroke script is Tier 0's is typed a value that
/// script accepts — [`witness_for`] — because Table 199's `/K` "may check the added text for
/// validity and reject" it, and typing letters into a number field would witness the script's
/// refusal rather than the save (ADR 1579).
fn fillable_text_field(document: &Document, pages: &Pages) -> Option<(String, usize)> {
    document.catalog().ok()?.get("AcroForm")?;
    let mut view = ViewState::of(document);
    // A hidden field is saved as any other: an import, a reset and a script set it. A host is
    // handed the fields a person can reach (ADR 10083), so each is shown first (§12.6.4.11).
    let every = pdf_model::view::widgets_by_field_name(document);
    let targets = every
        .iter()
        .flat_map(|(_, widgets)| widgets.iter().copied())
        .map(pdf_model::action::HideTarget::Annotation)
        .collect();
    let show = pdf_model::action::Hide {
        targets,
        hide: false,
    };
    view.perform(document, &pdf_model::action::Action::Hide(show));
    for index in 0..pages.len() {
        let Some(page) = pages.get(index) else {
            continue;
        };
        for field in pdf_model::form::fields(document, &page, &view) {
            if field.read_only {
                continue;
            }
            let name = field.name.qualified.to_string();
            if let pdf_model::form::Control::Text(control) = field.control
                && !control.password
                && control.max_len != Some(0)
                && ViewState::of(document).set_field(
                    document,
                    &name,
                    &Entered::Text(witness_for(document, &name)),
                ) > 0
            {
                return Some((name, index));
            }
        }
    }
    None
}

/// What the field edit types into one field: [`FIELD_WITNESS`], or, where the field's `/K` is one
/// call of `pdf_model::aform`'s library, a value that call accepts typed and committed — a number,
/// a date or time in the field's own picture, a complete zip, phone or SSN, the arbitrary mask
/// filled (`aform::Call::accepted_example`).
fn witness_for(document: &Document, name: &str) -> String {
    let table = pdf_model::view::widgets_by_field_name(document);
    let script = table
        .get(name)
        .and_then(|widgets| widgets.first())
        .and_then(|widget| {
            let object = document.get(*widget);
            object.as_dict().map(|dict| {
                pdf_model::aform::site::of_widget(
                    document,
                    dict,
                    pdf_model::aform::Trigger::Keystroke,
                )
            })
        });
    match script {
        Some(pdf_model::aform::site::Site::Library(call)) => call
            .accepted_example()
            .unwrap_or_else(|| FIELD_WITNESS.to_owned()),
        _ => FIELD_WITNESS.to_owned(),
    }
}

/// Runs one witness script with [`REFERENCE_BUDGET`] and hands back its stdout.
///
/// Polls and kills rather than waiting, `pdfref::Reference::render_within`'s rule: a reference
/// that never returns must cost this gate thirty seconds, not forever. Both streams go to files
/// rather than pipes, the same function's other rule: a pipe nobody drains while polling fills
/// at the kernel's pipe buffer and stops the witness mid-sentence, and the mupdf witness prints
/// every terminal field with its whole value (ADR 1800).
fn ask(mut command: std::process::Command) -> Result<String, String> {
    let stem = std::env::temp_dir().join(format!(
        "pdfviewer-witness-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let (out, err) = (stem.with_extension("out"), stem.with_extension("err"));
    let file = |path: &Path| {
        std::fs::File::create(path).map_err(|error| format!("{}: {error}", path.display()))
    };
    command
        .stdin(std::process::Stdio::null())
        .stdout(file(&out)?)
        .stderr(file(&err)?);
    let waited = wait_within(command);
    let stdout = std::fs::read_to_string(&out).unwrap_or_default();
    let stderr = std::fs::read_to_string(&err).unwrap_or_default();
    let _ = std::fs::remove_file(&out);
    let _ = std::fs::remove_file(&err);
    let status = waited?;
    if status.success() {
        Ok(stdout)
    } else {
        Err(format!(
            "exited {status}: {}",
            stderr.lines().next().unwrap_or("")
        ))
    }
}

/// Starts `command` and waits for it at most [`REFERENCE_BUDGET`], killing it there.
fn wait_within(mut command: std::process::Command) -> Result<std::process::ExitStatus, String> {
    let mut child = command.spawn().map_err(|error| format!("spawn: {error}"))?;
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Ok(status),
            Ok(None) if started.elapsed() > REFERENCE_BUDGET => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("timed out after {REFERENCE_BUDGET:?}"));
            }
            // A poll interval, kept as a timed bound: the standard library waits on a child with
            // no deadline, so its exit is looked for. The verdict is the exit status and never
            // the time; the interval is only how late an exit is seen (ADR 1800).
            Ok(None) => std::thread::sleep(Duration::from_millis(25)),
            Err(error) => return Err(format!("wait: {error}")),
        }
    }
}

/// Parses the witness scripts' shared line protocol.
fn parse(output: &str) -> Answer {
    let mut answer = Answer {
        free_texts: Vec::new(),
        fields: Vec::new(),
        page_one_missing: false,
        unauthenticated: false,
    };
    for line in output.lines() {
        let cells: Vec<&str> = line.split('\t').collect();
        match cells.as_slice() {
            ["freetext", contents, x0, y0, x1, y1] => {
                let numbers: Vec<f64> = [x0, y0, x1, y1]
                    .iter()
                    .filter_map(|cell| cell.parse().ok())
                    .collect();
                if let Ok(rect) = <[f64; 4]>::try_from(numbers) {
                    answer.free_texts.push(((*contents).to_owned(), rect));
                }
            }
            ["field", name, value] => {
                answer
                    .fields
                    .push(((*name).to_owned(), (*value).to_owned()));
            }
            ["pageone", "missing"] => answer.page_one_missing = true,
            ["auth", "failed"] => answer.unauthenticated = true,
            _ => {}
        }
    }
    answer
}

/// Where poppler reports an annotation, measured rather than assumed (trap 3).
///
/// ADR 0334 pins poppler-glib's annotation-mapping area against hand-built fixtures whose
/// crop box differs from their media box, at every `/Rotate`: the area is the `/Rect`
/// translated by the crop box's origin, y still upward, with the page's rotation then applied
/// as a rotation of the *page*, not of the rectangle's corners. This function is that
/// measurement; a poppler answer is compared in poppler's own frame, never poppler's answer
/// re-projected into ours.
fn poppler_area(rect: [f32; 4], crop: [f32; 4], rotate: u16) -> [f64; 4] {
    let (tx0, ty0) = (f64::from(rect[0] - crop[0]), f64::from(rect[1] - crop[1]));
    let (tx1, ty1) = (f64::from(rect[2] - crop[0]), f64::from(rect[3] - crop[1]));
    let (width, height) = (f64::from(crop[2] - crop[0]), f64::from(crop[3] - crop[1]));
    match rotate {
        90 => [ty0, width - tx1, ty1, width - tx0],
        180 => [width - tx1, height - ty1, width - tx0, height - ty0],
        270 => [height - ty1, tx0, height - ty0, tx1],
        _ => [tx0, ty0, tx1, ty1],
    }
}

/// Whether two rectangles agree within `tolerance` points on every edge.
///
/// The tolerances are representational, not judgemental: mupdf parses reals into 32-bit
/// floats, poppler's script prints four decimals, and this crate wrote the numbers from `f32`
/// — so 0.05 pt admits every representation of one rectangle and no different rectangle.
fn rects_agree(a: [f64; 4], b: [f64; 4], tolerance: f64) -> bool {
    a.iter()
        .zip(b.iter())
        .all(|(a, b)| (a - b).abs() <= tolerance)
}

/// What one pass wrote and expects the readers to see.
struct Performed {
    /// The annotation added, its object number and its rectangle.
    free_text: Option<(ObjectId, [f32; 4])>,
    /// The field filled: qualified name, widget's page index, and the value the document now
    /// holds — read back through [`ViewState::field_value`] *before* saving, because
    /// §12.7.5.3's truncation means the stored value is the document's, not the keystroke's.
    field: Option<(String, usize, String)>,
    /// Why a field that was asked for is not in [`Self::field`].
    unfilled: Option<String>,
    /// What the field displays through its format script, where that differs from its value —
    /// the text the saved appearance must show (ADR 1579).
    formatted: Option<String>,
    /// The saved file.
    written: Vec<u8>,
    /// Where [`Self::written`] is a whole copy: why no update could be appended.
    copy: Option<String>,
    /// The edits as they stood when the file was written, which is what a copy is judged against.
    view: ViewState,
    /// The pages the save said it wrote from the part of their dictionary that could be read.
    in_part: Vec<usize>,
}

/// Applies the permitted edits and saves, or says why not.
fn perform(
    document: &Document,
    page_id: ObjectId,
    rect: [f32; 4],
    add_free_text: bool,
    field: Option<&(String, usize)>,
) -> Result<Performed, (String, bool)> {
    let mut view = ViewState::of(document);
    let free_text = if add_free_text {
        match view.add_free_text(document, page_id, rect, FREE_TEXT_WITNESS, [0.7, 0.1, 0.1]) {
            Some(id) => Some((id, rect)),
            None => {
                return Err((
                    "the witness rectangle was refused (a non-finite crop box)".to_owned(),
                    false,
                ));
            }
        }
    } else {
        None
    };
    let filled = field.map(|(name, page_index)| {
        if view.set_field(document, name, &Entered::Text(witness_for(document, name))) == 0 {
            return Err(format!("field {name:?} takes no typed value"));
        }
        // A person leaves the field after typing, which is the commit its scripts run at.
        if let pdf_model::view::Committed::Refused(why) = view.commit_field(document, name) {
            return Err(format!(
                "field {name:?} refuses the value at its commit: {why:?}"
            ));
        }
        match view.field_value(document, name).map(|shown| shown.text) {
            Some(held) if !held.is_empty() => Ok((name.clone(), *page_index, held)),
            held => Err(format!("field {name:?} holds {held:?} after its commit")),
        }
    });
    let (field, unfilled) = match filled {
        Some(Ok(field)) => (Some(field), None),
        Some(Err(why)) => (None, Some(why)),
        None => (None, None),
    };
    let formatted = field.as_ref().and_then(|(name, _, held)| {
        view.displayed_value(document, name)
            .filter(|shown| shown != held)
    });
    if free_text.is_none() && field.is_none() {
        return Err(("no edit applied".to_owned(), false));
    }
    let (written, copy) = match view.save(document) {
        Ok(written) => (written, None),
        Err(refused) => {
            if !refused.offers_fresh_copy() {
                return Err((refused.to_string(), true));
            }
            // The person's yes to the offer, in the document's own encryption.
            let copy = view
                .save_with(
                    document,
                    Saving::FreshCopy {
                        encryption: CopyEncryption::Carried,
                        entropy: &mut pdf_syntax::SystemEntropy,
                    },
                )
                .map_err(|error| (format!("{refused}; and its copy: {error}"), true))?;
            (copy, Some(refused.to_string()))
        }
    };
    let mut in_part = written.pages_in_part;
    in_part.extend(written.page_tree.into_iter().flat_map(|tree| tree.in_part));
    Ok(Performed {
        free_text,
        field,
        unfilled,
        formatted,
        written: written.bytes,
        copy,
        view,
        in_part,
    })
}

/// The scale a copy's page is compared at, and the most pixels one may have.
const COMPARED_SCALE: f32 = 1.0;
const COMPARED_PIXELS: u64 = 64 << 20;

/// Assertion 1 for a whole copy: it opens by its own table, has the document's pages, and each
/// draws what that page drew before the save with the edit in place.
///
/// The two sides are the source under the view that was saved and the copy under a view of its own.
/// Their display lists are compared as text first; a list may differ by an object's number, which a
/// copy gives anew, so lists that differ are drawn and the pictures compared byte for byte.
///
/// A page in `in_part` is whole in the copy, which holds what could be read of its dictionary, so
/// there the source's report that its dictionary stops part way has nothing to be about; the save
/// said it instead (ADR 10328).
fn copy_as_before(
    document: &Document,
    view: &ViewState,
    in_part: &[usize],
    saved: &Document,
) -> Result<(), String> {
    if saved.xref().recovered_by_scan() {
        return Err("the copy's own table is not read".to_owned());
    }
    let (before, after) = (Pages::new(document), Pages::new(saved));
    if before.len() != after.len() {
        return Err(format!(
            "{} pages before the save and {} in the copy",
            before.len(),
            after.len()
        ));
    }
    let saved_view = ViewState::of(saved);
    let (fonts_before, fonts_after) = (FontCache::new(), FontCache::new());
    let mut differing = Vec::new();
    for index in 0..before.len() {
        let (Some(was), Some(is)) = (before.get(index), after.get(index)) else {
            if before.get(index).is_some() != after.get(index).is_some() {
                differing.push(format!(
                    "page {}: on one side only",
                    index.saturating_add(1)
                ));
            }
            continue;
        };
        let mut was = interpret_with_fonts(document, &was, view, &fonts_before);
        if in_part.contains(&index) {
            was.unsupported
                .retain(|report| !matches!(report, Unsupported::PageDictionary { .. }));
        }
        let is = interpret_with_fonts(saved, &is, &saved_view, &fonts_after);
        if let Err(why) = same_page(&was, &is) {
            differing.push(format!("page {}: {why}", index.saturating_add(1)));
        }
    }
    if differing.is_empty() {
        Ok(())
    } else {
        Err(differing.join("; "))
    }
}

/// Whether two interpretations are one page: the same reports, and the same marks or the same
/// picture.
fn same_page(was: &Interpretation, is: &Interpretation) -> Result<(), String> {
    let reports = |page: &Interpretation| unnumbered(&format!("{:?}", page.unsupported));
    if reports(was) != reports(is) {
        return Err(format!("reported {} and now {}", reports(was), reports(is)));
    }
    if format!("{:?}", was.display_list) == format!("{:?}", is.display_list) {
        return Ok(());
    }
    let drawn = |page: &Interpretation| {
        let target = TargetSpec::for_page(&page.display_list, COMPARED_SCALE, COMPARED_PIXELS)
            .map_err(|error| format!("no raster of it can be made: {error}"))?;
        CpuRasterizer::new()
            .with_strips(1)
            .rasterize(&page.display_list, target)
            .map_err(|error| format!("it cannot be drawn: {error}"))
    };
    let (was, is) = (drawn(was)?, drawn(is)?);
    if (was.width, was.height) != (is.width, is.height) {
        return Err("another size".to_owned());
    }
    let moved = was
        .data
        .as_chunks::<4>()
        .0
        .iter()
        .zip(is.data.as_chunks::<4>().0)
        .filter(|(was, is)| was != is)
        .count();
    if moved == 0 {
        Ok(())
    } else {
        Err(format!("{moved} pixels drawn differently"))
    }
}

/// A report's text with every object's number left out, which a copy gives anew.
fn unnumbered(report: &str) -> String {
    const NUMBERED: &str = "ObjectId { number: ";
    let mut pieces = report.split(NUMBERED);
    let mut text = pieces.next().unwrap_or_default().to_owned();
    for piece in pieces {
        text.push_str(NUMBERED);
        text.push_str(piece.trim_start_matches(|digit: char| digit.is_ascii_digit()));
    }
    text
}

/// The added annotation's number in a copy, which numbers its objects anew: the one entry of the
/// page's `/Annots` that holds the witness.
fn relocated(saved: &Document, page_id: ObjectId) -> Result<ObjectId, String> {
    let held: Vec<ObjectId> =
        entry(saved, page_id, "Annots")
            .as_array()
            .map_or_default(|entries| {
                entries
                    .iter()
                    .filter_map(Object::as_reference)
                    .filter(|id| {
                        entry(saved, *id, "Contents")
                            .as_string()
                            .map(pdf_syntax::text_string::text_string)
                            .as_deref()
                            == Some(FREE_TEXT_WITNESS)
                    })
                    .collect()
            });
    match held.as_slice() {
        [id] => Ok(*id),
        found => Err(format!(
            "{} annotations of the copy's page hold the witness, not one",
            found.len()
        )),
    }
}

/// Judges a whole copy as [`copy_as_before`] does and answers its page one's number, with the
/// annotation's number in `performed` made the copy's own, so that the readbacks after it ask about
/// the copy's objects.
fn judge_copy(
    document: &Document,
    performed: &mut Performed,
    password: &str,
) -> Result<ObjectId, String> {
    let saved = Document::open_with_password(performed.written.clone(), Limits::DEFAULT, password)
        .map_err(|error| format!("the copy does not re-open: {error}"))?;
    copy_as_before(document, &performed.view, &performed.in_part, &saved)?;
    let page_id = Pages::new(&saved)
        .get(0)
        .and_then(|page| page.id)
        .ok_or_else(|| "the copy's page one is not an object of its own".to_owned())?;
    if let Some((id, _)) = &mut performed.free_text {
        *id = relocated(&saved, page_id)?;
    }
    Ok(page_id)
}

/// The object `key` names in the dictionary object `id`, resolved.
fn entry(document: &Document, id: ObjectId, key: &str) -> Object {
    document
        .get(id)
        .as_dict()
        .map_or(Object::Null, |dict| document.get_key(dict, key))
}

/// Assertion 2: this tree re-opens its save and reads the edit back.
fn read_back(performed: &Performed, password: &str, page_id: ObjectId) -> Result<(), String> {
    let saved = Document::open_with_password(performed.written.clone(), Limits::DEFAULT, password)
        .map_err(|error| format!("the saved file does not re-open: {error}"))?;
    if let Some((id, rect)) = performed.free_text {
        if entry(&saved, id, "Subtype")
            .as_name()
            .is_none_or(|name| name.as_bytes() != b"FreeText")
        {
            return Err(format!("object {id:?} is not a free text annotation"));
        }
        let contents = entry(&saved, id, "Contents");
        let contents = contents
            .as_string()
            .map(pdf_syntax::text_string::text_string);
        if contents.as_deref() != Some(FREE_TEXT_WITNESS) {
            return Err(format!(
                "the annotation's contents read back as {contents:?}"
            ));
        }
        let stored: Vec<f64> = entry(&saved, id, "Rect")
            .as_array()
            .map_or_default(|edges| edges.iter().filter_map(Object::as_number).collect());
        let unchanged = <[f64; 4]>::try_from(stored)
            .is_ok_and(|stored| rects_agree(stored, rect.map(f64::from), 1e-6));
        if !unchanged {
            return Err("the annotation's /Rect read back changed".to_owned());
        }
        let attached = entry(&saved, page_id, "Annots")
            .as_array()
            .is_some_and(|entries| entries.iter().any(|entry| entry.as_reference() == Some(id)));
        if !attached {
            return Err("the page's /Annots does not name the annotation".to_owned());
        }
    }
    if let Some((name, _, held)) = &performed.field {
        let read = ViewState::of(&saved)
            .field_value(&saved, name)
            .map(|shown| shown.text);
        if read.as_deref() != Some(held.as_str()) {
            return Err(format!(
                "field {name:?} read back as {read:?}, not {held:?}"
            ));
        }
        if let Some(formatted) = &performed.formatted {
            formatted_appearance(&saved, name, formatted)?;
        }
    }
    Ok(())
}

/// Assertion 2's second half for a field with a format script: the saved appearance shows the
/// value as the format writes it, not as it was typed (ADR 1579).
///
/// Looked for as a literal string operand, escaped as §7.3.4.2 escapes one; an appearance whose
/// font is shown by hexadecimal codes carries no literal to find, and is not judged here.
fn formatted_appearance(saved: &Document, name: &str, formatted: &str) -> Result<(), String> {
    let table = pdf_model::view::widgets_by_field_name(saved);
    let Some(widget) = table.get(name).and_then(|widgets| widgets.first()) else {
        return Err(format!("the saved file has no field {name:?}"));
    };
    let normal = entry(saved, *widget, "AP")
        .as_dict()
        .map(|appearances| saved.get_key(appearances, "N"));
    let Some(stream) = normal.as_ref().and_then(Object::as_stream) else {
        return Err(format!(
            "field {name:?} was saved with no normal appearance stream"
        ));
    };
    let content = saved
        .decoded_stream_data(stream)
        .map_or_default(|data| String::from_utf8_lossy(&data).into_owned());
    let escaped: String = formatted
        .chars()
        .flat_map(|c| match c {
            '(' | ')' | '\\' => vec!['\\', c],
            other => vec![other],
        })
        .collect();
    if content.contains(&format!("({escaped})")) || !content.contains('(') {
        Ok(())
    } else {
        Err(format!(
            "field {name:?}'s saved appearance does not show {formatted:?}"
        ))
    }
}

/// Assertion 3, one reference: the answer contains the edit.
fn check_answer(
    who: &str,
    answer: &Answer,
    performed: &Performed,
    expected_rect: Option<[f64; 4]>,
) -> Result<(), String> {
    if let Some(expected) = expected_rect {
        let Some((_, reported)) = answer
            .free_texts
            .iter()
            .find(|(contents, _)| contents == FREE_TEXT_WITNESS)
        else {
            return Err(format!(
                "{who} reports no free text with the witness contents"
            ));
        };
        if !rects_agree(*reported, expected, 0.05) {
            return Err(format!(
                "{who} places the annotation at {reported:?}, not {expected:?}"
            ));
        }
    }
    if let Some((name, _, held)) = &performed.field {
        let Some((_, value)) = answer.fields.iter().find(|(reported, _)| reported == name) else {
            return Err(format!("{who} reports no field named {name:?}"));
        };
        if value != held {
            return Err(format!("{who} reads {name:?} as {value:?}, not {held:?}"));
        }
    }
    Ok(())
}

/// One witness-script invocation, ready to point at either the saved file or the original.
fn witness_command(
    who: &str,
    file: &Path,
    password: &str,
    field_page: i64,
) -> std::process::Command {
    let scripts = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/save_round_trip");
    if who == "poppler" {
        let mut command = std::process::Command::new("python3");
        command
            .arg(scripts.join("poppler_witness.py"))
            .arg(file)
            .arg(password)
            .arg(field_page.to_string());
        command
    } else {
        let mut command = std::process::Command::new(pdfref::Reference::MuPdf.program_path());
        command
            .arg("run")
            .arg(scripts.join("mupdf_witness.js"))
            .arg(file)
            .arg(password);
        command
    }
}

/// Why a reference that did not see the edit cannot be *asked*, where that is so.
///
/// The classification the exclusion category rests on: the same script pointed at the
/// **original** document. A reference that refuses the original, cannot reach its first page,
/// or cannot authenticate it is not a witness to what a save appended — mupdf and poppler do
/// not perform this reader's §7.7.3.3 page-tree recovery, and a fuzzed file several of them
/// refuse outright is still one this reader opens. `None` means the reference reads the
/// original fine, so its silence about the save is a real disagreement.
fn cannot_witness(who: &str, original: &Path, password: &str, field_page: i64) -> Option<String> {
    match ask(witness_command(who, original, password, field_page)) {
        Err(error) => Some(format!("{who} cannot read the original: {error}")),
        Ok(output) => {
            let answer = parse(&output);
            if answer.page_one_missing {
                Some(format!("{who} cannot reach the original's first page"))
            } else if answer.unauthenticated {
                Some(format!("{who} cannot authenticate the original"))
            } else {
                None
            }
        }
    }
}

/// Assertion 3, both references, over a saved file written to disk for them.
#[expect(
    clippy::too_many_arguments,
    reason = "test plumbing: the alternative is a one-use struct restating each name"
)]
fn references_see(
    name: &str,
    stem: &str,
    original: &Path,
    performed: &Performed,
    password: &str,
    crop: [f32; 4],
    rotate: u16,
    artefacts: &Path,
    level: &mut Level,
) {
    let path = artefacts.join(format!("{stem}-{name}"));
    std::fs::write(&path, &performed.written).expect("the artefact directory is writable");
    let field_page = performed
        .field
        .as_ref()
        .and_then(|(_, page, _)| i64::try_from(*page).ok())
        .unwrap_or(-1);

    let raw_rect = performed.free_text.map(|(_, rect)| rect.map(f64::from));
    let expected_area = performed
        .free_text
        .map(|(_, rect)| poppler_area(rect, crop, rotate));

    let mut healthy = true;
    for (who, expected) in [("poppler", expected_area), ("mupdf", raw_rect)] {
        let (was_error, difference) = match ask(witness_command(who, &path, password, field_page)) {
            Ok(output) => match check_answer(who, &parse(&output), performed, expected) {
                Ok(()) => continue,
                Err(difference) => (false, difference),
            },
            Err(error) => (true, format!("{who}: {error}")),
        };
        // The reference did not see the edit. Whether that says anything about the save
        // depends on whether it can read the file that was saved.
        if let Some(why) = cannot_witness(who, original, password, field_page) {
            level.reference_excluded.push((name.to_owned(), why));
            continue;
        }
        healthy = false;
        if was_error {
            level.reference_failed.push((name.to_owned(), difference));
        } else {
            level.disagreed.push((name.to_owned(), difference));
        }
    }
    if healthy {
        let _ = std::fs::remove_file(&path);
    } else {
        println!("  kept for inspection: {}", path.display());
    }
}

/// One document through one level's whole pipeline: edit, save, three assertions.
#[expect(
    clippy::too_many_arguments,
    reason = "test plumbing: the alternative is a one-use struct restating each name"
)]
fn sweep(
    name: &str,
    stem: &str,
    original: &Path,
    bytes: &[u8],
    document: &Document,
    password: &str,
    reference_password: &str,
    page_id: ObjectId,
    crop: [f32; 4],
    rotate: u16,
    add_free_text: bool,
    field: Option<&(String, usize)>,
    artefacts: &Path,
    level: &mut Level,
) {
    if !add_free_text && field.is_none() {
        // Not a gap: the operations were withheld under `Restrict(On)`, and the policy census
        // above this level's numbers names each document and clause.
        level.nothing_to_save.push((
            name.to_owned(),
            "every edit is withheld by the document — the policy census names why".to_owned(),
        ));
        return;
    }
    let mut performed = match perform(document, page_id, witness_rect(crop), add_free_text, field) {
        Ok(performed) => performed,
        Err((why, was_save)) => {
            if was_save {
                level.save_refused.push((name.to_owned(), why));
            } else {
                level.nothing_to_save.push((name.to_owned(), why));
            }
            return;
        }
    };
    level.saved = level.saved.saturating_add(1);
    if performed.free_text.is_some() {
        level.free_texts_checked = level.free_texts_checked.saturating_add(1);
    }
    if let Some(why) = &performed.unfilled {
        level.unfilled.push((name.to_owned(), why.clone()));
    }
    if performed.field.is_some() {
        level.fields_checked = level.fields_checked.saturating_add(1);
    }

    // Assertion 1. For a whole copy: the pages as they were, the edit in place.
    let mut page_id = page_id;
    if let Some(refusal) = performed.copy.clone() {
        let copies = if root_past_size(document) {
            &mut level.copied_past_size
        } else {
            &mut level.copied
        };
        copies.push((name.to_owned(), refusal));
        match judge_copy(document, &mut performed, password) {
            Ok(id) => page_id = id,
            Err(why) => {
                level.copy_differs.push((name.to_owned(), why));
                return;
            }
        }
    // For an update, the prefix property: §7.5.6 "leaving its original contents intact".
    } else if !performed.written.starts_with(bytes) {
        level.prefix_failed.push(name.to_owned());
        return;
    }
    // Assertion 2, our own readback.
    if let Err(why) = read_back(&performed, password, page_id) {
        level.readback_failed.push((name.to_owned(), why));
        return;
    }
    // Assertion 3, the independent readers.
    references_see(
        name,
        stem,
        original,
        &performed,
        reference_password,
        crop,
        rotate,
        artefacts,
        level,
    );
}

/// Opens one corpus document under ADR 0323's rule — the default user password first, then the
/// corpus's known ones — recording a refusal by reason where neither serves.
fn open_corpus_document(
    name: &str,
    bytes: Vec<u8>,
    password: &str,
    tally: &Mutex<Tally>,
) -> Option<Document> {
    let refused = match Document::open_with_password(bytes, Limits::DEFAULT, password) {
        Ok(document) => return Some(document),
        Err(SyntaxError::PasswordRequired) => "needs a password nobody has recorded".to_owned(),
        Err(SyntaxError::UnsupportedEncryption { .. }) => {
            "encryption this reader does not implement".to_owned()
        }
        Err(error) => error.to_string(),
    };
    record(tally, |t| t.refused_open.push((name.to_owned(), refused)));
    None
}

/// Opens, edits, saves and verifies one corpus document, under both `Restrict` levels, its saved
/// files written into `artefacts`.
fn examine(path: &Path, artefacts: &Path, tally: &Mutex<Tally>) {
    let name = path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    if std::env::var_os("PDFVIEWER_CORPUS_TRACE").is_some() {
        eprintln!("start {name}");
    }
    let Ok(bytes) = std::fs::read(path) else {
        return;
    };

    let password = corpus_passwords::corpus_password(&name).map_or("", |known| known.password);
    let Some(document) = open_corpus_document(&name, bytes.clone(), password, tally) else {
        return;
    };
    let pages = Pages::new(&document);
    let Some(page) = pages.get(0) else {
        record(tally, |t| {
            t.pageless.push((name, "no reachable page one".to_owned()));
        });
        return;
    };
    let Some(page_id) = page.id else {
        record(tally, |t| {
            t.pageless.push((
                name,
                "page one is not an indirect object, so an update cannot address it".to_owned(),
            ));
        });
        return;
    };
    let (crop, rotate) = (page.crop_box, page.rotate);

    let field = fillable_text_field(&document, &pages);
    if field.is_some() {
        record(tally, |t| {
            t.with_text_field = t.with_text_field.saturating_add(1);
        });
    }

    // The policy, asked exactly where `viewer-core` asks it: `restriction::asserted`, once per
    // operation, with `Restrict(On)` refusing whatever the document asserts.
    let against_annotating = restriction::asserted(&document, Operation::Annotate, None, None);
    let against_filling = field.as_ref().map_or_else(Vec::new, |(name, _)| {
        restriction::asserted(&document, Operation::FillInForm, Some(name), None)
    });
    for (verb, against) in [
        ("adding an annotation", &against_annotating),
        ("filling in a form field", &against_filling),
    ] {
        for restriction in against {
            let line = format!("{verb}: {}", reason(*restriction));
            record(tally, |t| t.policy_refused.push((name.clone(), line)));
        }
    }

    let reference_password = REFERENCE_PASSWORDS
        .iter()
        .find(|(known, _)| *known == name)
        .map_or(password, |(_, password)| *password);
    let mut on = Level::default();
    let mut off = Level::default();
    let annotate_on = against_annotating.is_empty();
    let fill_on = against_filling.is_empty();
    sweep(
        &name,
        "on",
        path,
        &bytes,
        &document,
        password,
        reference_password,
        page_id,
        crop,
        rotate,
        annotate_on,
        field.as_ref().filter(|_| fill_on),
        artefacts,
        &mut on,
    );
    // The differing population only: where `On` refused nothing, `Off` would repeat the same
    // save byte for byte (and not even that for an encrypted document, ADR 0129) and judge
    // nothing new.
    if !annotate_on || (field.is_some() && !fill_on) {
        sweep(
            &name,
            "off",
            path,
            &bytes,
            &document,
            password,
            reference_password,
            page_id,
            crop,
            rotate,
            true,
            field.as_ref(),
            artefacts,
            &mut off,
        );
    }
    if std::env::var_os("PDFVIEWER_CORPUS_TRACE").is_some() {
        eprintln!("done  {name}");
    }
    record(tally, move |t| {
        merge(&mut t.on, on);
        merge(&mut t.off, off);
    });
}

/// Folds one document's level results into the corpus-wide ones.
fn merge(into: &mut Level, from: Level) {
    into.saved = into.saved.saturating_add(from.saved);
    into.free_texts_checked = into
        .free_texts_checked
        .saturating_add(from.free_texts_checked);
    into.fields_checked = into.fields_checked.saturating_add(from.fields_checked);
    into.unfilled.extend(from.unfilled);
    into.nothing_to_save.extend(from.nothing_to_save);
    into.save_refused.extend(from.save_refused);
    into.copied.extend(from.copied);
    into.copied_past_size.extend(from.copied_past_size);
    into.copy_differs.extend(from.copy_differs);
    into.prefix_failed.extend(from.prefix_failed);
    into.readback_failed.extend(from.readback_failed);
    into.reference_failed.extend(from.reference_failed);
    into.disagreed.extend(from.disagreed);
    into.reference_excluded.extend(from.reference_excluded);
    into.panicked.extend(from.panicked);
}

/// Whether the machine can run both witness scripts, with the one plain sentence that says what is
/// missing where it cannot.
///
/// Both instruments fail with that sentence on a machine without the references: the stage did not
/// run, and a census silently missing its third assertion would read as one that passed. The
/// package need not be installed: `GI_TYPELIB_PATH` and `LD_LIBRARY_PATH` may name an unpacked one.
fn references_available() -> Result<(), String> {
    let poppler = std::process::Command::new("python3")
        .args(["-c", "import gi; gi.require_version('Poppler', '0.18')"])
        .output();
    match poppler {
        Ok(output) if output.status.success() => {}
        Ok(_) => {
            return Err(did_not_run(
                "python3 finds no introspection data for poppler-glib (Debian's gir1.2-poppler-0.18)",
            ));
        }
        Err(error) => return Err(did_not_run(&format!("python3 does not start: {error}"))),
    }
    match std::process::Command::new(pdfref::Reference::MuPdf.program_path())
        .arg("-v")
        .output()
    {
        Ok(_) => Ok(()),
        Err(error) => Err(did_not_run(&format!("mutool does not start: {error}"))),
    }
}

/// The sentence for a stage that did not run, because of `missing`.
fn did_not_run(missing: &str) -> String {
    format!("this stage did not run, and no saved file was judged: {missing}")
}

/// Prints one census list, capped, with its length.
fn print_list(what: &str, entries: &[(String, String)]) {
    println!("  {what}: {}", entries.len());
    for (name, why) in entries.iter().take(30) {
        println!("    {name}: {why}");
    }
    if entries.len() > 30 {
        println!("    … and {} more", entries.len().saturating_sub(30));
    }
}

/// Prints one level's numbers and failures.
fn print_level(label: &str, level: &Level) {
    println!(
        "{label}: {} saved ({} free texts, {} field values checked)",
        level.saved, level.free_texts_checked, level.fields_checked
    );
    print_list("field not filled", &level.unfilled);
    print_list("nothing to save", &level.nothing_to_save);
    print_list(
        "save refused (nothing can be appended and no copy is offered or can be made)",
        &level.save_refused,
    );
    print_list("saved as a whole copy", &level.copied);
    print_list(
        "saved as a whole copy (the /Root is past the newest section's /Size)",
        &level.copied_past_size,
    );
    print_list("copy differs from the document", &level.copy_differs);
    println!("  prefix failed: {:?}", level.prefix_failed);
    print_list("readback failed", &level.readback_failed);
    print_list(
        "reference cannot witness (it cannot read the original; excluded)",
        &level.reference_excluded,
    );
    print_list("reference would not answer", &level.reference_failed);
    print_list("reference disagreed", &level.disagreed);
    print_list("panicked", &level.panicked);
}

/// Refuses to judge a copy without the sandboxed decoder (trap 10): a page whose JBIG2, JPX or
/// CCITT image the worker did not decode draws the same nothing before the save and after it.
fn require_the_sandbox() {
    let decoder = pdf_model::image::sandboxed_decoder();
    assert!(
        decoder.is_ok(),
        "the sandboxed image decoder is not available, so a copy's pages would be compared \
         without the images they hold: {decoder:?}"
    );
}

/// The instrument. Ignored: minutes over 974 documents and two subprocesses per save; run it
/// deliberately, in release or under the gates profile.
///
/// # What is asserted
///
/// The three exact assertions bind from the first run: no panic, every save a prefix, every
/// save read back, and every reference answer either agreeing or in [`KNOWN_DISAGREEMENTS`]
/// with a diagnosis. The census *counts* — saves, policy refusals, construction refusals,
/// exclusions — were printed by reason and deliberately not ratcheted on the first run, on ADR
/// 0323's rule that an instrument's numbers enter `doc/todo/02` §2 only after they have held
/// across rounds; they held, and [`ratchet`] holds them now.
#[test]
#[ignore = "corpus-scale; spawns poppler and mupdf per document — run explicitly, in release"]
fn every_corpus_document_saves_and_three_readers_see_the_edit() {
    require_the_sandbox();
    if let Err(missing) = references_available() {
        panic!("{missing}");
    }
    let Some(files) = corpus() else {
        panic!("doc/pdf.js is absent: run `git submodule update --init doc/pdf.js`");
    };

    let tally = Mutex::new(Tally::default());
    let artefacts = artefacts("corpus");
    let started = Instant::now();
    // Each document on a thread of its own rather than as an item of the pool's `par_iter`: a pool
    // thread waiting on a page's nested work (a JPEG decode, a render's strips) would run the next
    // document on top of it, and the interpreter's depth bound counts one per stack (ADR 3941).
    let work = |(): &mut (), _: usize, path: &PathBuf| {
        let name = path.display().to_string();
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            examine(path, &artefacts, &tally);
        }));
        if let Err(payload) = outcome {
            let what = payload
                .downcast_ref::<&str>()
                .map(ToString::to_string)
                .or_else(|| payload.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "non-string panic payload".to_owned());
            record(&tally, |t| t.on.panicked.push((name, what)));
        }
    };
    pdf_model::own_threads::map(&files, rayon::current_num_threads(), || (), work)
        .expect("the walk's threads start");
    let elapsed = started.elapsed();
    let tally = tally.into_inner().expect("reported through the tally");

    println!(
        "{} documents in {:.1}s under Restrict(On), the default",
        files.len(),
        elapsed.as_secs_f64()
    );
    print_list("refused open", &tally.refused_open);
    print_list("no page to annotate", &tally.pageless);
    println!(
        "  documents with a fillable text field: {}",
        tally.with_text_field
    );
    print_list(
        "refused by policy under Restrict(On) — the policy working",
        &tally.policy_refused,
    );
    print_level("Restrict(On)", &tally.on);
    print_level(
        "Restrict(Off), over the policy-refused population only",
        &tally.off,
    );

    // The three exact assertions. 1 and 2 admit no known-failure list: a save whose prefix or
    // readback fails is wrong, full stop.
    assert!(
        tally.on.panicked.is_empty() && tally.off.panicked.is_empty(),
        "principle 1: no panic on any input"
    );
    assert!(
        tally.on.prefix_failed.is_empty() && tally.off.prefix_failed.is_empty(),
        "§7.5.6: the producer's bytes must be a prefix of every save"
    );
    assert!(
        tally.on.copy_differs.is_empty() && tally.off.copy_differs.is_empty(),
        "every page of a whole copy must draw what it drew before the save"
    );
    assert!(
        tally.on.readback_failed.is_empty() && tally.off.readback_failed.is_empty(),
        "this tree must read back what it wrote"
    );
    // Assertion 3 admits named, diagnosed exceptions and nothing else.
    for level in [&tally.on, &tally.off] {
        for (name, difference) in level.disagreed.iter().chain(&level.reference_failed) {
            assert!(
                KNOWN_DISAGREEMENTS.iter().any(|(known, _)| known == name),
                "an undiagnosed disagreement: {name}: {difference}"
            );
        }
    }
    // And the census counts, once they had held across rounds.
    ratchet(&tally, files.len());
}

/// How many corpus documents the floors and names below were taken over — `doc/pdf.js`'s,
/// pinned by commit and identical in every clone.
const TRACKED_POPULATION: usize = 974;

/// The one document this reader cannot open at all: `PDFBOX-4352-0.pdf`, whose `/Encrypt` does
/// not resolve. Every encrypted corpus document opens with the password `corpus_passwords`
/// publishes for it — `encrypted-attachment.pdf` among them, whose crypt filter states no
/// `/AuthEvent`, so §7.6.6 Table 25's default of `DocOpen` wants the key before the document is
/// open, and whose key pdf.js's own unit test publishes (ADRs 1040 and 1534).
const REFUSED_OPEN: &[&str] = &["PDFBOX-4352-0.pdf"];

/// The documents with no page an update can put an annotation on — six with no reachable page
/// one, and `issue9105_other.pdf`, whose page one is an inline dictionary in `/Kids`.
/// `issue15716.pdf`'s page is object 10 under a `/Size` of 8, which Table 15 defines to be missing
/// (ADR 5933); `corpus.rs` holds it by the same reason.
const PAGELESS: &[&str] = &[
    "Brotli-Prototype-FileA.pdf",
    "REDHAT-1531897-0.pdf",
    "bug1020226.pdf",
    "issue15716.pdf",
    "issue9105_other.pdf",
    "poppler-85140-0.pdf",
    "poppler-937-0-fuzzed.pdf",
];

/// The policy census: every document `Restrict(On)` withholds an operation from, by name. Every
/// one withholds *adding an annotation* — `xfa_filled_imm1344e.pdf` by §12.8.2.2's certification
/// and the rest by §7.6.4.2 Table 22 bit 6 (`issue21579.pdf`'s `/P -1084` clears it) — and none
/// withholds filling a field.
const POLICY_REFUSED: &[&str] = &[
    "bug1782186.pdf",
    "bug1815476.pdf",
    "bug900822.pdf",
    "issue15893_reduced.pdf",
    "issue17215.pdf",
    "issue19484_1.pdf",
    "issue19484_2.pdf",
    "issue21579.pdf",
    "secHandler.pdf",
    "xfa_filled_imm1344e.pdf",
];

/// The documents `Restrict(On)` leaves nothing to save of: the policy-refused ones with no
/// fillable text field to fill instead.
const NOTHING_TO_SAVE_ON: &[&str] = &[
    "bug1782186.pdf",
    "bug900822.pdf",
    "issue15893_reduced.pdf",
    "issue17215.pdf",
    "issue19484_1.pdf",
    "issue19484_2.pdf",
    "issue21579.pdf",
    "xfa_filled_imm1344e.pdf",
];

/// The saves nothing can be written for, neither an update nor a copy: none.
const SAVE_REFUSED_ON: &[&str] = &[];

/// The saves written as a whole copy, by name: each document's cross-reference table was rebuilt by
/// scanning, so there is no section for §7.5.6's update to chain to, and the copy states a table of
/// its own (`doc/questions/A2805`, ADR 10241). A name that leaves this list is a document the
/// writer began to chain to and is examined, not enjoyed.
const COPIED_ON: &[&str] = &[
    "GHOSTSCRIPT-698804-1-fuzzed.pdf",
    "PDFBOX-3148-2-fuzzed.pdf",
    "bug1250079.pdf",
    "bug1606566.pdf",
    "bug1795263.pdf",
    "bug1980958.pdf",
    "close-path-bug.pdf",
    // Opened with its published password (ADR 1534); its `startxref` finds no table.
    "encrypted-attachment.pdf",
    "helloworld-bad.pdf",
    "issue10438_reduced.pdf",
    "issue15590.pdf",
    "issue17147.pdf",
    "issue17554.pdf",
    "issue18986.pdf",
    "issue19800.pdf",
    "issue6069.pdf",
    "issue9105_reduced.pdf",
    "issue9252.pdf",
    "mesh_shading_empty.pdf",
    "named_dest_collision_for_editor.pdf",
    "outlines_for_editor.pdf",
    // Its `/Root` names no catalog and its one page's dictionary stops part way: the copy states
    // a catalog and a page tree over the page found (ADRs 10326, 10328).
    "poppler-742-0-fuzzed.pdf",
    "xref_command_missing.pdf",
];

/// The saves written as a whole copy because the newest section states a `/Root` past its own
/// `/Size`, by name ([`root_past_size`] says why no update mends one).
const COPIED_PAST_SIZE_ON: &[&str] = &[
    "bug1011159.pdf",
    "bug1027533.pdf",
    "bug1028735.pdf",
    "bug1046314.pdf",
    "bug1068432.pdf",
    "bug1392647.pdf",
    "bug1811668_reduced.pdf",
    "bug1953099.pdf",
    "bug847420.pdf",
    "bug850854.pdf",
    "bug859204.pdf",
    "bug860632.pdf",
    "bug866395.pdf",
    "bug868745.pdf",
    "bug878026.pdf",
    "bug893730.pdf",
    "bug898853.pdf",
    "bug903856.pdf",
    "bug921409.pdf",
    "glyph_accent.pdf",
    "issue10084_reduced.pdf",
    "issue1045.pdf",
    "issue11549_reduced.pdf",
    "issue1171.pdf",
    "issue13147.pdf",
    "issue13316_reduced.pdf",
    "issue14048.pdf",
    "issue14462_reduced.pdf",
    "issue14618.pdf",
    "issue14953.pdf",
    "issue15441.pdf",
    "issue15443.pdf",
    "issue15977_reduced.pdf",
    "issue19550.pdf",
    "issue19695.pdf",
    "issue215.pdf",
    "issue2537r.pdf",
    "issue2833.pdf",
    "issue2840.pdf",
    "issue2931.pdf",
    "issue3025.pdf",
    "issue3323.pdf",
    "issue3438.pdf",
    "issue3566.pdf",
    "issue3584.pdf",
    "issue4304.pdf",
    "issue4573.pdf",
    "issue4630.pdf",
    "issue4650.pdf",
    "issue4668.pdf",
    "issue4800.pdf",
    "issue4801.pdf",
    "issue4875.pdf",
    "issue4934.pdf",
    "issue5010.pdf",
    "issue5039.pdf",
    "issue5244.pdf",
    "issue5291.pdf",
    "issue5704.pdf",
    "issue7507.pdf",
    "issue8187.pdf",
    "issue8586.pdf",
    "issue8707.pdf",
    "issue8795_reduced.pdf",
    "mmtype1.pdf",
];

/// The one document of the policy-refused population that `Restrict(Off)` saves as a copy.
const COPIED_OFF: &[&str] = &["issue15893_reduced.pdf"];

/// The references that cannot read an **original**, by document and reference, under
/// `Restrict(On)` — every one a file this reader opens through §7.7.3.3's recovery and the
/// reference refuses. A pair that leaves is a reference that learned to read a file, or this
/// reader that stopped opening one, and either is examined.
///
/// Taken with poppler 25.03 and the pinned mupdf 1.28.0 (`PDFREF_MUTOOL`, ADR 4309).
/// `operator_list_cycle.pdf`'s table puts its page tree's object at offset 4 294 967 295 of a file of
/// under two thousand bytes: this reader finds the object by its own header, and this poppler reads
/// the tree as null and reaches no page.
const REFERENCE_EXCLUDED_ON: &[(&str, &str)] = &[
    ("bug1978317.pdf", "poppler"),
    ("issue15590.pdf", "mupdf"),
    ("issue15590.pdf", "poppler"),
    ("issue21436.pdf", "mupdf"),
    ("issue9418.pdf", "mupdf"),
    ("operator_list_cycle.pdf", "poppler"),
    ("poppler-395-0-fuzzed.pdf", "mupdf"),
    ("poppler-395-0-fuzzed.pdf", "poppler"),
    ("poppler-67295-0.pdf", "poppler"),
    ("poppler-91414-0-53.pdf", "poppler"),
    ("poppler-91414-0-54.pdf", "poppler"),
];

/// The same under `Restrict(Off)`: `issue19484_1/2.pdf`, whose two key-length claims contradict
/// each other, so neither reference reads the original's own streams.
const REFERENCE_EXCLUDED_OFF: &[(&str, &str)] = &[
    ("issue19484_1.pdf", "mupdf"),
    ("issue19484_1.pdf", "poppler"),
    ("issue19484_2.pdf", "mupdf"),
    ("issue19484_2.pdf", "poppler"),
];

/// A population is held as a set of names, in both directions.
///
/// A name that joins is a document this tree stopped saving, or a reference stopped reading —
/// a regression, or a reference upgrade, and the run says which. A name that leaves is the
/// other direction and is examined all the same: the oracle's lists are held to equality both
/// ways (ADR 0282), because a document that quietly started to save is a change in the writer
/// nobody read.
fn held(what: &str, found: impl IntoIterator<Item = String>, named: &[&str]) {
    let found: BTreeSet<String> = found.into_iter().collect();
    let named: BTreeSet<String> = named.iter().map(|name| (*name).to_owned()).collect();
    let joined: Vec<&String> = found.difference(&named).collect();
    let left: Vec<&String> = named.difference(&found).collect();
    assert!(
        joined.is_empty() && left.is_empty(),
        "{what}: the population moved — joined {joined:?}, left {left:?}; examine each and \
         then edit the list, in that order"
    );
}

/// One reference exclusion as a name: the document and the reference that could not read it.
fn excluded_pair((name, why): &(String, String)) -> String {
    format!("{name}: {}", why.split(' ').next().unwrap_or(""))
}

/// The ratchet, which is what ADR 0323 called this instrument's verdict shape once its numbers
/// had held: floors under the capability counts, and names for every population that shrinks
/// the judged set. Run over the tracked population only, and says so where it is not.
fn ratchet(tally: &Tally, population: usize) {
    if population != TRACKED_POPULATION {
        println!(
            "not ratcheted: {population} documents against the {TRACKED_POPULATION} the floors \
             and names were taken over — `git submodule update --init doc/pdf.js`"
        );
        return;
    }
    let names = |entries: &[(String, String)]| -> Vec<String> {
        entries.iter().map(|(name, _)| name.clone()).collect()
    };
    held("refused open", names(&tally.refused_open), REFUSED_OPEN);
    held("no page to annotate", names(&tally.pageless), PAGELESS);
    held(
        "refused by policy",
        names(&tally.policy_refused),
        POLICY_REFUSED,
    );
    held(
        "nothing to save under Restrict(On)",
        names(&tally.on.nothing_to_save),
        NOTHING_TO_SAVE_ON,
    );
    held(
        "save refused under Restrict(On)",
        names(&tally.on.save_refused),
        SAVE_REFUSED_ON,
    );
    held(
        "saved as a copy under Restrict(On)",
        names(&tally.on.copied),
        COPIED_ON,
    );
    held(
        "saved as a copy for a /Root past /Size under Restrict(On)",
        names(&tally.on.copied_past_size),
        COPIED_PAST_SIZE_ON,
    );
    held(
        "saved as a copy for a /Root past /Size under Restrict(Off)",
        names(&tally.off.copied_past_size),
        &[],
    );
    held(
        "save refused under Restrict(Off)",
        names(&tally.off.save_refused),
        &[],
    );
    held(
        "saved as a copy under Restrict(Off)",
        names(&tally.off.copied),
        COPIED_OFF,
    );
    let pairs = |named: &[(&str, &str)]| -> Vec<String> {
        named
            .iter()
            .map(|(name, who)| format!("{name}: {who}"))
            .collect()
    };
    held(
        "reference cannot witness under Restrict(On)",
        tally.on.reference_excluded.iter().map(excluded_pair),
        &pairs(REFERENCE_EXCLUDED_ON)
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
    );
    held(
        "reference cannot witness under Restrict(Off)",
        tally.off.reference_excluded.iter().map(excluded_pair),
        &pairs(REFERENCE_EXCLUDED_OFF)
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
    );
    // A capability count may only rise, and each is printed beside the floor that holds it: a
    // floor below its population is that much capability that could be lost without this gate
    // saying anything (ADR 1075).
    gate_ratchet::floor(
        "documents with a fillable text field",
        tally.with_text_field,
        80,
    );
    // `poppler-742-0-fuzzed.pdf`'s page tree leads to no page, and a copy that states one over the
    // pages found holds the edit, so it saves (ADR 10326) and its free text is one more checked.
    gate_ratchet::floor("saved under Restrict(On)", tally.on.saved, 958);
    gate_ratchet::floor(
        "free texts checked under Restrict(On)",
        tally.on.free_texts_checked,
        956,
    );
    gate_ratchet::floor(
        "field values checked under Restrict(On)",
        tally.on.fields_checked,
        80,
    );
    gate_ratchet::floor("saved under Restrict(Off)", tally.off.saved, 10);
    gate_ratchet::floor(
        "field values checked under Restrict(Off)",
        tally.off.fields_checked,
        2,
    );
    println!("ratchet held: every floor and every named population as ADR 0334 set them");
}

/// One document through the whole instrument, so the witness scripts can be checked in a minute
/// rather than over the whole corpus.
///
/// Ignored by default because it needs poppler-glib's Python bindings, which neither CI nor every
/// developer machine carries; where they are installed it is run explicitly and fails, naming
/// what is missing, rather than passing without judging.
#[test]
#[ignore = "needs poppler-glib's Python bindings (gi Poppler 0.18) and mutool; run with \
            --run-ignored where they are installed"]
fn the_witness_readers_see_one_documents_saved_edit() {
    if let Err(missing) = references_available() {
        panic!("{missing}");
    }
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/pdf.js/test/pdfs/160F-2019.pdf");
    assert!(
        path.exists(),
        "{} is absent: run `git submodule update --init doc/pdf.js`",
        path.display()
    );
    let tally = Mutex::new(Tally::default());
    examine(&path, &artefacts("one-document"), &tally);
    let tally = tally.into_inner().expect("nothing panicked");
    assert_eq!(tally.on.saved, 1, "the fixture saves");
    assert_eq!(tally.on.fields_checked, 1, "160F-2019.pdf has a text field");
    assert_eq!(tally.on.prefix_failed, [] as [String; 0]);
    assert!(
        tally.on.readback_failed.is_empty(),
        "{:?}",
        tally.on.readback_failed
    );
    assert!(
        tally.on.reference_failed.is_empty() && tally.on.disagreed.is_empty(),
        "poppler and mupdf see the edit: {:?} {:?}",
        tally.on.reference_failed,
        tally.on.disagreed
    );
}

/// A witness that prints more than a pipe holds is read whole, inside the budget: [`ask`]'s
/// streams go to files, so the child is never stopped against a buffer nobody drains while the
/// loop polls (ADR 1800). Four times Linux's default pipe buffer of 64 KiB.
#[test]
fn a_witness_that_says_more_than_a_pipe_holds_is_read_whole() {
    const SAID: usize = 4 * 65_536;
    let mut command = std::process::Command::new("sh");
    command
        .arg("-c")
        .arg(format!("head -c {SAID} /dev/zero | tr '\\0' x"));
    let said = ask(command).expect("the witness answers rather than being killed at the budget");
    assert_eq!(said.len(), SAID, "every byte the witness printed");
}
