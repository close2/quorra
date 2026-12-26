//! The PDF/UA fixtures, the gate's judgement and the corpus walk that `tests/pdf_ua_claim.rs`
//! runs every seam verb through and `pdf-archive-convert`'s `tests/pdf_ua_claim.rs` runs the
//! archive conversion through, held once (ADR 5725). Each entry of a fixture is from the clause
//! that asks for it, named beside it.

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "test fixtures: a fixture that cannot exercise the rule must fail loudly"
)]

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use pdf_model::pdfua::{self, Claim, Settlement, Unshown};
use pdf_model::xmp::Xmp;
use pdf_syntax::Document;
use pdf_transform::{Refusal, Report};

/// Which part a fixture claims.
#[derive(Clone, Copy)]
pub(crate) enum Part {
    One,
    Two,
}

/// A two-page document claiming `part`, each page one tagged `P`, and page 2 carrying `annots`.
pub(crate) fn claiming(part: Part, annots: &str) -> Vec<u8> {
    fixture(part, annots, "en", "P")
}

/// [`claiming`], in the catalog language `lang` (ISO 32000-2 §14.9.2.2), with each page's one
/// element of type `kind`.
///
/// Part 2's `Document` is in the PDF 2.0 namespace, which ISO 14289-2 section 8.2.5.2 requires: "The
/// namespace for that element shall be specified as the PDF 2.0 namespace".
pub(crate) fn fixture(part: Part, annots: &str, lang: &str, kind: &str) -> Vec<u8> {
    build(part, annots, lang, kind, Marks::Text)
}

/// What each page's one marked-content sequence draws.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Marks {
    /// A word in the standard 14 font Helvetica, which the file does not embed.
    Text,
    /// A line, tagged as a `Figure` with an alternate description (ISO 14289-1 section 7.3), so
    /// that the page shows nothing a font decides and an archival conversion has no font to embed.
    Line,
}

/// [`fixture`], with each page's marks.
pub(crate) fn build(part: Part, annots: &str, lang: &str, kind: &str, marks: Marks) -> Vec<u8> {
    build_with(part, (annots, lang, kind, marks), REDACT, &[])
}

/// Object 14, the `/Redact` annotation page 2 carries where `annots` names it: its region holds
/// page 2's word.
pub(crate) const REDACT: &str =
    "<< /Type /Annot /Subtype /Redact /Rect [15 90 120 120] /P 4 0 R >>";

/// [`build`], with object 14 written as `redact` and `extra` written from object 16 on.
pub(crate) fn build_with(
    part: Part,
    (annots, lang, kind, marks): (&str, &str, &str, Marks),
    redact: &str,
    extra: &[String],
) -> Vec<u8> {
    let (header, identification) = match part {
        Part::One => ("%PDF-1.7", "<pdfuaid:part>1</pdfuaid:part>"),
        Part::Two => (
            "%PDF-2.0",
            "<pdfuaid:part>2</pdfuaid:part><pdfuaid:rev>2024</pdfuaid:rev>",
        ),
    };
    let packet = format!(
        "<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\
<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\
<rdf:Description rdf:about=\"\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" \
xmlns:pdfuaid=\"http://www.aiim.org/pdfua/ns/id/\">\
<dc:title><rdf:Alt><rdf:li xml:lang=\"x-default\">Two pages</rdf:li></rdf:Alt></dc:title>\
{identification}</rdf:Description></rdf:RDF></x:xmpmeta><?xpacket end=\"w\"?>"
    );
    let content = |word: &str| {
        let body = match marks {
            // Rendering mode 3: the fixture's Helvetica embeds no program, which part 1 section
            // 7.21.4.1's NOTE 2 exempts only for text that is not rendered (ADR 4687), and what
            // these fixtures exercise is the structure, not the glyphs.
            Marks::Text => {
                format!("/P <</MCID 0>> BDC BT 3 Tr /F1 12 Tf 20 100 Td ({word}) Tj ET EMC")
            }
            Marks::Line => "/Figure <</MCID 0>> BDC 0 G 20 20 m 180 180 l S EMC".to_owned(),
        };
        format!("<< /Length {} >>\nstream\n{body}\nendstream", body.len())
    };
    let resources = match marks {
        Marks::Text => "/Font << /F1 11 0 R >>",
        Marks::Line => "",
    };
    // Part 1 section 7.3: "Figure tags shall include an alternative representation or replacement
    // text that represents the contents marked with the Figure tag".
    let alternate = match marks {
        Marks::Text => "",
        Marks::Line => "/Alt (A diagonal line) ",
    };
    let page = |contents: u32, parents: u32, extra: &str| {
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << {resources} >> \
             /Contents {contents} 0 R /StructParents {parents} /Tabs /S {extra}>>"
        )
    };
    let annots_entry = if annots.is_empty() {
        String::new()
    } else {
        format!("/Annots [{annots}] ")
    };
    let namespace = match part {
        Part::One => "",
        Part::Two => "/NS 15 0 R ",
    };
    let namespaces = match part {
        Part::One => "",
        Part::Two => "/Namespaces [15 0 R] ",
    };
    let mut objects = vec![
        format!(
            "<< /Type /Catalog /Pages 2 0 R /Metadata 5 0 R /StructTreeRoot 6 0 R /MarkInfo << \
             /Marked true >> /Lang ({lang}) /ViewerPreferences << /DisplayDocTitle true >> >>"
        ),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".to_owned(),
        page(9, 0, ""),
        page(10, 1, &annots_entry),
        format!(
            "<< /Type /Metadata /Subtype /XML /Length {} >>\nstream\n{packet}\nendstream",
            packet.len()
        ),
        format!(
            "<< /Type /StructTreeRoot /K 7 0 R /ParentTree 12 0 R /ParentTreeNextKey 2 \
             {namespaces}>>"
        ),
        format!("<< /Type /StructElem /S /Document {namespace}/P 6 0 R /K [8 0 R 13 0 R] >>"),
        format!("<< /Type /StructElem /S /{kind} /P 7 0 R /Pg 3 0 R {alternate}/K 0 >>"),
        content("One"),
        content("Two"),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        "<< /Nums [0 [8 0 R] 1 [13 0 R]] >>".to_owned(),
        format!("<< /Type /StructElem /S /{kind} /P 7 0 R /Pg 4 0 R {alternate}/K 0 >>"),
        redact.to_owned(),
        "<< /Type /Namespace /NS (http://iso.org/pdf2/ssn) >>".to_owned(),
    ];
    objects.extend(extra.iter().cloned());
    let mut out = format!("{header}\n");
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
    }
    let xref = out.len();
    let _ = write!(
        out,
        "xref\n0 {}\n0000000000 65535 f \n",
        objects.len().saturating_add(1)
    );
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {} /Root 1 0 R /ID [<0123456789abcdef0123456789abcdef> \
         <0123456789abcdef0123456789abcdef>] >>\nstartxref\n{xref}\n%%EOF\n",
        objects.len().saturating_add(1)
    );
    out.into_bytes()
}

/// Each output a plan wrote, by name.
pub(crate) type Outputs = Vec<(String, Vec<u8>)>;

/// ADR 4219's whole copy of `bytes`, with nothing edited and its encryption carried
/// (`pdf_syntax::write::fresh_copy`): the copy the viewer's save writes where §7.5.6's update is
/// refused.
pub(crate) fn fresh_copy(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let document = Document::open(bytes.to_vec()).map_err(|error| error.to_string())?;
    pdf_syntax::write::fresh_copy(
        &document,
        &BTreeMap::new(),
        &[],
        &[],
        &pdf_syntax::object::Dictionary::new(),
        pdf_syntax::write::CopyEncryption::Carried,
        &mut pdf_syntax::SystemEntropy,
    )
    .map(|copy| copy.bytes)
    .map_err(|error| error.to_string())
}

/// The gate's judgement of one output: the claim kept and the part met, or the claim gone and
/// the loss named.
pub(crate) fn judge(
    operation: &str,
    report: &Report,
    name: &str,
    bytes: &[u8],
) -> Result<String, String> {
    let output = Document::open(bytes.to_vec())
        .map_err(|error| format!("{operation}: {name} does not open: {error}"))?;
    let settled = report
        .accessibility
        .iter()
        .find(|settled| settled.output == name)
        .ok_or_else(|| format!("{operation}: {name} has no settlement in the report"))?;
    match (Claim::of(&output), &settled.settlement) {
        (Some(claim), Settlement::Kept(_)) => {
            let unmet = pdfua::check(&output, &claim);
            if unmet.is_empty() {
                Ok(format!("{operation}: {name} keeps {}", claim.name()))
            } else {
                Err(format!(
                    "{operation}: {name} keeps {} and does not meet it: {unmet:?}",
                    claim.name()
                ))
            }
        }
        (None, removed @ Settlement::Removed { .. }) => {
            let loss = removed.loss().unwrap_or_default();
            if loss.contains("identification removed") {
                Ok(format!("{operation}: {name}: {loss}"))
            } else {
                Err(format!(
                    "{operation}: {name}: the loss is not named: {loss:?}"
                ))
            }
        }
        (claim, settlement) => Err(format!(
            "{operation}: {name}: the third outcome — the file claims {:?} and the report says \
             {settlement:?}",
            claim.map(|claim| claim.name())
        )),
    }
}

/// The one output's claim, asserted kept and met, with the title the part requires.
pub(crate) fn kept(report: &Report, output: &[u8]) -> Document {
    let output = Document::open(output.to_vec()).expect("it opens");
    let claim = Claim::of(&output).expect("the output keeps the claim");
    assert_eq!(
        pdfua::check(&output, &claim),
        Vec::new(),
        "{}",
        claim.name()
    );
    assert!(
        report
            .accessibility
            .iter()
            .all(|settled| settled.settlement == Settlement::Kept(claim.clone())),
        "{:?}",
        report.accessibility
    );
    let packet = Xmp::document(&output)
        .expect("a packet")
        .expect("a readable packet");
    assert_eq!(packet.title(), Some("Two pages"));
    output
}

/// The environment variable, and the `tools/places.sh` name, of the PDF/UA samples' directory: the
/// PDF Association's reference suite, its techniques for accessible PDF, and the veraPDF corpus's
/// two PDF/UA directories, each under its own licence and none of it committed.
const SAMPLES_VARIABLE: &str = "PDF_UA_SAMPLES";

/// `tools/places.sh`, which derives the samples' place where the environment names none.
#[cfg(unix)]
const PLACES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tools/places.sh");

/// The samples' directory, or `None` where this machine has none. A value the environment set is
/// taken as it stands, and an empty one counts as unset, as `tools/places.sh`'s `:=` counts it.
fn samples() -> Option<PathBuf> {
    let directory = std::env::var_os(SAMPLES_VARIABLE)
        .filter(|set| !set.is_empty())
        .map(PathBuf::from)
        .or_else(samples_from_places)?;
    directory.is_dir().then_some(directory)
}

/// The place `tools/places.sh` derives, so that the gate and the tools agree on it without a second
/// copy of its default (ADR 2656). A failure to answer is a broken `places.sh`, and it is loud.
#[cfg(unix)]
#[expect(
    clippy::unnecessary_wraps,
    reason = "one signature for both platforms, and the other half answers None"
)]
fn samples_from_places() -> Option<PathBuf> {
    let answered = Command::new("bash")
        .arg("-c")
        .arg(format!(". \"$1\" && printf %s \"${SAMPLES_VARIABLE}\""))
        .arg("places")
        .arg(PLACES)
        .output()
        .expect("bash reads tools/places.sh");
    assert!(
        answered.status.success(),
        "tools/places.sh did not answer: {}",
        String::from_utf8_lossy(&answered.stderr)
    );
    Some(PathBuf::from(
        String::from_utf8_lossy(&answered.stdout).into_owned(),
    ))
}

/// Off Unix only a directory the environment names is read (the reason is
/// `crates/pdf-sandbox/tests/t88_conformance.rs`'s).
#[cfg(not(unix))]
fn samples_from_places() -> Option<PathBuf> {
    None
}

/// Fails the walk if this build cannot reach the sandboxed image decoder (trap 10): the archive's
/// conversions and the optimiser's image pass read every image a sample holds, and without the
/// worker a CCITT, JBIG2 or JPEG 2000 image would be judged undrawn.
pub(crate) fn require_the_sandbox() {
    if let Err(error) = pdf_model::image::sandboxed_decoder() {
        panic!("the sandboxed image decoder is not available: {error}");
    }
}

/// Every `.pdf` under `directory`, in path order, a repository's `.git` left out.
fn pdf_files(directory: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if path.file_name().is_none_or(|name| name != ".git") {
                pdf_files(&path, out);
            }
        } else if path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("pdf"))
        {
            out.push(path);
        }
    }
}

/// veraPDF's `--flavour` word for a part of ISO 14289.
fn flavour(part: u32) -> &'static str {
    if part == 2 { "ua2" } else { "ua1" }
}

/// What veraPDF said of each file it was given at `flavour`: the identifiers of the rules it
/// failed, empty where it passed the file. A file absent from the map is one veraPDF did not
/// answer for, which the caller names as such. `None` is veraPDF not being on this machine.
///
/// veraPDF is evidence about this tree's reading, never the definition of a part (`CLAUDE.md`
/// principle 5): where it and `pdfua::check` disagree, the clause decides, and the verdict is
/// written beside the gate.
fn verapdf(flavour: &str, files: &[PathBuf]) -> Option<BTreeMap<PathBuf, Vec<String>>> {
    let mut answered = BTreeMap::new();
    // One process per few hundred files: its start costs seconds, and a command line has a length.
    // Each of veraPDF's worker JVMs takes a quarter of the machine's memory as its heap ceiling
    // unless told otherwise, and four of them on the corpus's larger files passed the walk's
    // 6 GiB tree bound on their own; three of a gigabyte each leave the walk its room. The bound is
    // `JAVA_TOOL_OPTIONS`, which every JVM reads, the workers veraPDF starts included; a caller's
    // own stands.
    let java = std::env::var("JAVA_TOOL_OPTIONS").unwrap_or_else(|_| "-Xmx1g".to_owned());
    for chunk in files.chunks(200) {
        let done = Command::new("verapdf")
            .env("JAVA_TOOL_OPTIONS", &java)
            .args(["--flavour", flavour, "--format", "text", "--verbose"])
            .args(["--processes", "3"])
            .args(chunk)
            .output()
            .ok()?;
        let text = String::from_utf8_lossy(&done.stdout);
        let mut current: Option<PathBuf> = None;
        for line in text.lines() {
            if let Some(rule) = line.strip_prefix("  FAIL ") {
                if let Some(file) = &current {
                    answered
                        .entry(file.clone())
                        .or_insert_with(Vec::new)
                        .push(rule.trim().to_owned());
                }
            } else if let Some(rest) = line
                .strip_prefix("PASS ")
                .or_else(|| line.strip_prefix("FAIL "))
            {
                let path = rest.rsplit_once(' ').map_or(rest, |(path, _)| path);
                let path = PathBuf::from(path);
                answered.entry(path.clone()).or_insert_with(Vec::new);
                current = Some(path);
            }
        }
    }
    Some(answered)
}

/// The three outcomes `doc/todo/81` section 3 names, counted for one operation, and the refusals,
/// which write no file and so no claim.
#[derive(Default)]
struct Outcomes {
    /// (a): the claim kept, and both readers find the part met.
    kept: usize,
    /// (b): the claim removed, and the loss named: each loss, with the inputs it was named for.
    named: BTreeMap<String, Vec<String>>,
    /// No file written: each reason given, with the inputs it was given for.
    refused: BTreeMap<String, Vec<String>>,
    /// (c): anything else, each with what it was.
    third: Vec<String>,
    /// Each input's outcome and its reason, one line per output or refusal, so that a count that
    /// moves between two walks can be traced to the inputs that moved.
    inputs: Vec<String>,
}

/// What one operation run by the walk returned: its report, its outputs, and the rewrites it made
/// by the stable words its report names them with, where the operation names any (the archive
/// conversion does; a seam verb makes none of its own).
pub(crate) type Ran = (Report, Outputs, Vec<&'static str>);

/// A loss by a short name for the walk's per-input lines: an archival rewrite by its stable word,
/// a part not met by its findings' count, and anything else by its variant's name. The sentence a
/// person is told is the report's; a census line needs only enough to group inputs by.
fn reason(unshown: &Unshown) -> String {
    match unshown {
        Unshown::ArchivalRewrite { rewrite, .. } => (*rewrite).to_owned(),
        Unshown::PartNotMet(shortfall) => {
            format!("part-not-met ({} unmet)", shortfall.unmet().len())
        }
        other => format!("{other:?}")
            .split(['(', ' ', '{'])
            .next()
            .unwrap_or_default()
            .to_owned(),
    }
}

/// What a walk holds of the inputs its operations write nothing for, so that an operation that stops
/// working over these documents is a failure and not a refusal among others.
#[derive(Clone, Copy)]
pub(crate) struct Declining<'a> {
    /// Whether the input holds nothing for the operation to act on, read from the input and never
    /// from what the operation said.
    pub(crate) nothing_to_do: fn(&str, &Document) -> bool,
    /// Every other pair of an operation and an input it declines, as `operation: input`.
    pub(crate) named: &'a [&'a str],
}

/// What one operation did with one input, before veraPDF reads what was kept.
enum Seen {
    /// A refusal, which writes no file and so no claim, and what it said.
    Refused(String, String),
    /// (b): the identification removed and the loss named: the input and output, and each
    /// reason by [`reason`].
    Named(String, Vec<String>),
    /// (c), as it was found, and the input it was found for.
    Third(String, String),
    /// An output keeping its claim that our reading finds meeting the part: the part, what it was
    /// made from, the file it was written to for veraPDF — written as it is judged, so that the
    /// walk holds no output's bytes past its own operation — and the rewrites the operation made.
    Kept(u32, String, PathBuf, Vec<&'static str>),
}

/// `doc/todo/81` section 4 step 2: the gate over the PDF/UA corpus.
///
/// Each input that `pdfua::check` and veraPDF both read as meeting the part it claims goes through
/// every operation the fixture gate lists, and each output is classified as section 3 asks: (a) it
/// keeps the identification and both readers find the part met, (b) it drops the identification
/// and the report names the loss, or (c) anything else, which fails. Where the two readers disagree
/// about an input, the disagreement is printed for a verdict from the clause, and the input is not
/// walked: what neither reading agrees meets the part is not a witness of keeping it.
///
/// `operations` are the verbs a crate's walk runs each input through, by `run`; the seam's walk
/// also writes ADR 4219's whole copy (`with_fresh_copy`). `declining` is what the walk holds of the
/// refusals, `None` where the crate's walk holds none. `tools/state.sh writer` runs both crates'
/// walks (`doc/todo/02` section 2); each names what it lacks and passes where the samples or
/// veraPDF are not on the machine.
#[expect(
    clippy::too_many_lines,
    clippy::print_stdout,
    clippy::arithmetic_side_effects,
    reason = "one walk read top to bottom, which prints its census and counts it in `usize`s no \
              corpus reaches the end of"
)]
pub(crate) fn walk<J: Sync>(
    operations: &[(&'static str, J, bool)],
    run: impl Fn(&[u8], &J, bool) -> Result<Ran, Refusal> + Sync,
    with_fresh_copy: bool,
    declining: Option<Declining<'_>>,
) {
    let Some(root) = samples() else {
        println!("pdf-ua-corpus: {SAMPLES_VARIABLE} names no directory here; nothing to walk");
        return;
    };
    let mut inputs = Vec::new();
    pdf_files(&root, &mut inputs);
    inputs.sort();
    let (Some(vera_one), Some(vera_two)) = (verapdf("ua1", &inputs), verapdf("ua2", &inputs))
    else {
        println!("pdf-ua-corpus: veraPDF is not on PATH here; nothing to walk");
        return;
    };
    let mut walked: Vec<(PathBuf, u32, Vec<u8>)> = Vec::new();
    let mut disagreements = Vec::new();
    let mut claiming = [0_usize; 2];
    for path in &inputs {
        let Ok(bytes) = std::fs::read(path) else {
            continue;
        };
        let named = path
            .strip_prefix(&root)
            .unwrap_or(path)
            .display()
            .to_string();
        let ours = Document::open(bytes.clone()).ok().and_then(|document| {
            let claim = Claim::of(&document)?;
            Some((claim.part_number(), pdfua::check(&document, &claim)))
        });
        let theirs = |part: u32| {
            if part == 2 { &vera_two } else { &vera_one }
                .get(path)
                .map(Vec::as_slice)
        };
        match ours {
            Some((Some(part @ (1 | 2)), unmet)) => {
                claiming[usize::from(part == 2)] += 1;
                match (unmet.is_empty(), theirs(part)) {
                    (true, Some([])) => walked.push((path.clone(), part, bytes)),
                    (true, failed) => disagreements.push(format!(
                        "input {named}: ours reads part {part} met, veraPDF fails {failed:?}"
                    )),
                    (false, Some([])) => disagreements.push(format!(
                        "input {named}: veraPDF reads part {part} met, ours finds {unmet:?}"
                    )),
                    (false, _) => {}
                }
            }
            _ => {
                for part in [1, 2] {
                    if theirs(part) == Some(&[]) {
                        disagreements.push(format!(
                            "input {named}: veraPDF reads part {part} met, ours reads no claim"
                        ));
                    }
                }
            }
        }
    }
    let written = Path::new(env!("CARGO_TARGET_TMPDIR")).join("pdf-ua-corpus");
    if written.exists() {
        std::fs::remove_dir_all(&written).expect("the last walk's outputs are removed");
    }
    std::fs::create_dir_all(&written).expect("the outputs' directory is made");
    // Each input on a thread of its own rather than as an item of the pool's `par_iter`: an
    // operation's nested work (a decode, the archive's renders) would otherwise run the next input
    // on top of a waiting pool thread (ADR 3941, ADR 4251).
    let seen = pdf_model::own_threads::map(
        &walked,
        rayon::current_num_threads(),
        || (),
        |(), index, (path, part, bytes)| {
            let named = path
                .strip_prefix(&root)
                .unwrap_or(path)
                .display()
                .to_string();
            let mut seen = Vec::new();
            let mut kept = 0_usize;
            let mut keep = |output: &[u8]| {
                let file = written.join(format!("{index:05}-{kept:03}.pdf"));
                kept += 1;
                std::fs::write(&file, output).expect("a kept output is written");
                file
            };
            for (operation, plan, second) in operations {
                match run(bytes, plan, *second) {
                    Err(refusal) => {
                        seen.push((
                            *operation,
                            Seen::Refused(refusal.to_string(), named.clone()),
                        ));
                    }
                    Ok((report, outputs, _)) if outputs.is_empty() => {
                        seen.push((
                            *operation,
                            if report.refused.is_empty() {
                                Seen::Third(
                                    format!(
                                        "{operation} of {named}: wrote nothing and refused nothing"
                                    ),
                                    named.clone(),
                                )
                            } else {
                                Seen::Refused(
                                    report
                                        .refused
                                        .iter()
                                        .map(|declined| {
                                            format!("{}: {}", declined.subject, declined.detail)
                                        })
                                        .collect::<Vec<_>>()
                                        .join("; "),
                                    named.clone(),
                                )
                            },
                        ));
                    }
                    Ok((report, outputs, rewrites)) => {
                        for (name, output) in outputs {
                            let settled = report
                                .accessibility
                                .iter()
                                .find(|settled| settled.output == name)
                                .map(|settled| &settled.settlement);
                            let outcome = match (judge(operation, &report, &name, &output), settled)
                            {
                                (Ok(_), Some(Settlement::Kept(_))) => Seen::Kept(
                                    *part,
                                    format!("{named} -> {name}"),
                                    keep(&output),
                                    rewrites.clone(),
                                ),
                                (Ok(_), Some(Settlement::Removed { because, .. })) => Seen::Named(
                                    format!("{named} -> {name}"),
                                    because.iter().map(reason).collect(),
                                ),
                                (Ok(_), settled) => Seen::Third(
                                    format!(
                                        "{operation}: {name}: judged named, settled {settled:?}"
                                    ),
                                    named.clone(),
                                ),
                                (Err(failure), _) => {
                                    Seen::Third(format!("{failure} ({named})"), named.clone())
                                }
                            };
                            seen.push((*operation, outcome));
                        }
                    }
                }
            }
            if with_fresh_copy {
                // ADR 4219's whole copy writes no report, so it has no loss to name: a copy that does
                // not keep the claim and meet the part is the third outcome.
                let outcome = match fresh_copy(bytes) {
                    Err(refusal) => Seen::Refused(refusal, named.clone()),
                    Ok(copy) => {
                        let unmet = Document::open(copy.clone())
                            .ok()
                            .map(|read| Claim::of(&read).map(|claim| pdfua::check(&read, &claim)));
                        match unmet {
                            Some(Some(unmet)) if unmet.is_empty() => Seen::Kept(
                                *part,
                                format!("{named} -> fresh copy"),
                                keep(&copy),
                                Vec::new(),
                            ),
                            other => Seen::Third(
                                format!("fresh copy of {named}: {other:?}"),
                                named.clone(),
                            ),
                        }
                    }
                };
                seen.push(("fresh copy", outcome));
            }
            seen
        },
    )
    .expect("the walk's threads start");
    let seen: Vec<(&'static str, Seen)> = seen.into_iter().flatten().collect();
    // Each kept output goes to veraPDF, the second reader (a) asks for.
    let mut census: BTreeMap<&'static str, Outcomes> = BTreeMap::new();
    let mut awaiting: Vec<(PathBuf, &'static str, u32, String, Vec<&'static str>)> = Vec::new();
    for (operation, seen) in seen {
        let tally = census.entry(operation).or_default();
        match seen {
            Seen::Refused(why, input) => {
                tally.inputs.push(format!("{input}: refused: {why}"));
                tally.refused.entry(why).or_default().push(input);
            }
            Seen::Named(described, because) => {
                let loss = because.join("; ");
                tally.inputs.push(format!("{described}: removed: {loss}"));
                tally.named.entry(loss).or_default().push(described);
            }
            Seen::Third(what, input) => {
                tally.inputs.push(format!("{input}: (c)"));
                tally.third.push(what);
            }
            Seen::Kept(part, described, file, rewrites) => {
                awaiting.push((file, operation, part, described, rewrites));
            }
        }
    }
    for part in [1, 2] {
        let files: Vec<PathBuf> = awaiting
            .iter()
            .filter(|(_, _, of, ..)| *of == part)
            .map(|(file, ..)| file.clone())
            .collect();
        let read = verapdf(flavour(part), &files).expect("veraPDF answered for the inputs");
        for (file, operation, _, described, rewrites) in
            awaiting.iter().filter(|(_, _, of, ..)| *of == part)
        {
            let tally = census.entry(operation).or_default();
            let verdict = match read.get(file).map(Vec::as_slice) {
                Some([]) => "kept",
                _ => "(c)",
            };
            tally.inputs.push(if rewrites.is_empty() {
                format!("{described}: {verdict}")
            } else {
                format!("{described}: {verdict}, rewrites {}", rewrites.join(", "))
            });
            match read.get(file).map(Vec::as_slice) {
                Some([]) => tally.kept += 1,
                Some(failed) => tally.third.push(format!(
                    "{operation}: {described} keeps part {part}, ours reads it met, veraPDF \
                     fails {failed:?} ({})",
                    file.display()
                )),
                None => tally.third.push(format!(
                    "{operation}: {described}: veraPDF did not answer ({})",
                    file.display()
                )),
            }
        }
    }
    println!(
        "pdf-ua-corpus: inputs {}, claiming part 1 {}, part 2 {}, read as meeting it by both {}",
        inputs.len(),
        claiming[0],
        claiming[1],
        walked.len()
    );
    // An input veraPDF fails and our check passes is the check's coverage, which is narrower than
    // the part by design; one our check fails and veraPDF passes is a reading to take to the clause.
    let coverage = disagreements
        .iter()
        .filter(|line| line.contains("ours reads part"))
        .count();
    println!(
        "pdf-ua-corpus: inputs the readers disagree on: {}, of which veraPDF alone fails {coverage}",
        disagreements.len()
    );
    for disagreement in &disagreements {
        println!("  {disagreement}");
    }
    let mut failures = Vec::new();
    for (operation, tally) in &census {
        println!(
            "pdf-ua-corpus: {operation}: (a) {} (b) {} refused {} (c) {}",
            tally.kept,
            tally.named.values().map(Vec::len).sum::<usize>(),
            tally.refused.values().map(Vec::len).sum::<usize>(),
            tally.third.len()
        );
        // Each reason with its count and one input it was given for, so that a refusal or a loss
        // that is ours rather than the input's can be told from the input's own.
        for (loss, given) in &tally.named {
            println!("  lost {} times, first {}: {loss}", given.len(), given[0]);
        }
        for (reason, given) in &tally.refused {
            println!(
                "  refused {} times, first {}: {reason}",
                given.len(),
                given[0]
            );
        }
        failures.extend(tally.third.iter().cloned());
    }
    // Each input's outcome by operation, after the counts, so that the counts read first and a
    // count that moved can be traced to the inputs that moved.
    for (operation, tally) in &mut census {
        tally.inputs.sort();
        for line in &tally.inputs {
            println!("pdf-ua-corpus: {operation}: {line}");
        }
    }
    if let Some(declining) = declining {
        let read: BTreeMap<String, Document> = walked
            .into_iter()
            .filter_map(|(path, _, bytes)| {
                let named = path
                    .strip_prefix(&root)
                    .unwrap_or(&path)
                    .display()
                    .to_string();
                Some((named, Document::open(bytes).ok()?))
            })
            .collect();
        let found = census.iter().flat_map(|(operation, tally)| {
            tally
                .refused
                .values()
                .flatten()
                .filter(|input| {
                    read.get(*input)
                        .is_none_or(|document| !(declining.nothing_to_do)(operation, document))
                })
                .map(move |input| format!("{operation}: {input}"))
        });
        gate_ratchet::population("operations that declined an input", found, declining.named);
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
