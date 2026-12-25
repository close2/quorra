//! The machine's face, embedded in real producers' files: the walk over real files the converter's
//! other walks cannot make, because they take the machine's faces away (ADR 10103).
//!
//! Every profile embeds first the face the window drew a font from (ADR 10018), and which faces a
//! machine holds is a fact of the machine. `tests/archive_corpus.rs` therefore calls
//! `pdf_font::substitute::no_machine_fonts`, and its counts are the same everywhere; what it judges
//! is a machine without fonts, which nobody has. This walk is made on the machine it brings along:
//! the installed faces are turned off, and `pdf_font::provider`'s port answers each request with a
//! face **held in this repository and read by its path**, as if this machine had it installed. Two
//! machines give one verdict.
//!
//! **The held faces are Liberation Sans's four styles** (`data/standard-fonts`, whose
//! `SHA256SUMS` fixes their bytes), each with its names made this program's own
//! (`pdf_font::modified_name`). The change of names is what makes each a face this program does not
//! ship: the converter tells the two apart by their bytes. They answer a serif and a fixed-pitch
//! request too, so the face embedded there is another than the shipped one in every glyph.
//!
//! **Each file is converted three times**: under `as-shown` before the face is there, under
//! `as-shown` with it, and with it under `state-every-loss`, which accepts every loss and names it.
//! The converter checks its own output before it writes it, so a face embedded wrongly ends as a
//! refusal; and a profile that accepts no loss of a face refuses the document that would have one.
//! The comparison is what turns either into a fault with a file's name on it. What is held, from
//! ISO 19005-2 and the owner's `doc/questions/A2746`:
//!
//! 1. every output written conforms, asked of its bytes by this tree's checker — section 6.2.11.4.1
//!    (the program is there, with every glyph shown) and section 6.2.11.5 (its advances are the
//!    dictionary's) among the rest — and no file is written without the face and refused with it;
//! 2. under `state-every-loss`, no font the window drew from the face was written in another or lost
//!    its fitting: the held faces' licence permits embedding, so nothing they are bars them;
//! 3. of the fonts the *reader* draws from the face, in the files `as-shown` writes both times, at
//!    least half are given it. The reader's count is this walk's own and none of the converter's.
//!    A half, because a font may leave the file by another route — its page kept as a picture — and
//!    those fonts are printed; a route that broke for most fonts is past any such reason.
//!
//! There is no list of expected results: the walk prints its counts, each refusal with its
//! requirement and reason, and each font that was *not* given the face, for a person to read. Without
//! the files it fails, since it then judged nothing. Its plants are tests of their own, run with the
//! fast tests, each through the walk's own verdict: a face whose licence forbids embedding, one
//! advance written wrong in the face an output embeds, and a face given to nobody.
//!
//! ```sh
//! cargo test --profile gates -p pdf-archive-convert --test archive_held_face_corpus -- --ignored --nocapture
//! ```
//!
//! A binary of its own because `no_machine_fonts` and the port are each set for the whole process.

// no sandbox worker: the converter and the checker rewrite and read the object graph and the fonts; an image no worker decodes is drawn as absent on both sides and no font's verdict turns on it.

#![expect(
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout,
    reason = "test code whose product is a report a person reads, and whose conditions must fail \
              loudly when a file breaks one"
)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use pdf_archive::survey::Survey;
use pdf_archive::{Level, Target, Verdict};
use pdf_archive_convert::profiles::Contribution;
use pdf_archive_convert::{ArchivePlan, Conversion, Converted, Decision, FaceAuthority, Loss};
use pdf_font::{Code, LoadedFont};

use pdf_font::substitute::{Family, Format};
use pdf_syntax::{Document, Limits};
use pdf_transform::tool::ToolOutputs;
use pdf_transform::{Budget, MemorySinks, Policy, Source};

/// The level the walk converts to: the lowest a real file meets, where a face makes the difference.
const TWO_B: Target = Target::Two(Level::B);

/// The held face for `bold` and `italic`, read from its path once.
fn held(bold: bool, italic: bool) -> &'static [u8] {
    static HELD: OnceLock<BTreeMap<(bool, bool), Vec<u8>>> = OnceLock::new();
    HELD.get_or_init(|| {
        [
            ((false, false), "Regular"),
            ((true, false), "Bold"),
            ((false, true), "Italic"),
            ((true, true), "BoldItalic"),
        ]
        .into_iter()
        .map(|(style, name)| {
            let path = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../data/standard-fonts")
                .join(format!("LiberationSans-{name}.ttf"));
            let shipped = std::fs::read(&path).expect("the repository's own face");
            let held = pdf_font::modified_name::own_as(&shipped, Format::Sfnt)
                .expect("its names are rewritten");
            assert_ne!(held, shipped, "a face this program ships is no machine's");
            (style, held)
        })
        .collect()
    })
    .get(&(bold, italic))
    .expect("the four styles are held")
}

/// Whether the port offers [`barred`] for a fixed-pitch request, which the plants ask and the walk
/// never does.
static PLANTED: AtomicBool = AtomicBool::new(false);

/// The held upright face with its `OS/2` `fsType` restated as restricted-licence embedding (bit 1):
/// a face the window draws and no archive may hold.
fn barred() -> &'static [u8] {
    static BARRED: OnceLock<Vec<u8>> = OnceLock::new();
    BARRED.get_or_init(|| {
        let mut face = held(false, false).to_vec();
        // `fsType` is the `OS/2` table's fifth field, at byte 8.
        let field = table(&face, *b"OS/2").saturating_add(8);
        let field = face
            .get_mut(field..)
            .and_then(|rest| rest.first_chunk_mut::<2>())
            .expect("the field");
        *field = 0x0002_u16.to_be_bytes();
        face
    })
}

/// Where the table `tag` of the `sfnt` `program` begins.
fn table(program: &[u8], tag: [u8; 4]) -> usize {
    let record = (12..)
        .step_by(16)
        .take_while(|&record| record < program.len())
        .find(|&record| {
            program
                .get(record..)
                .is_some_and(|rest| rest.starts_with(&tag))
        })
        .expect("the program holds the table");
    let offset = program
        .get(record.saturating_add(8)..)
        .and_then(|rest| rest.first_chunk())
        .copied()
        .expect("four bytes");
    usize::try_from(u32::from_be_bytes(offset)).expect("an offset")
}

/// The port's answer: the held face of the style asked for, whatever Latin family is asked, and
/// nothing for `Symbol` and `ZapfDingbats`, whose characters it does not hold.
fn ask(request: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    let (request, _, skip) = pdf_font::provider::decode_request(request)?;
    if skip > 0 || matches!(request.family, Family::Symbol | Family::ZapfDingbats) {
        return None;
    }
    let face = if request.family == Family::Monospace && PLANTED.load(Ordering::Acquire) {
        barred()
    } else {
        held(request.bold, request.italic)
    };
    Some((
        pdf_font::provider::encode_identity("the held face"),
        face.to_vec(),
    ))
}

/// Whether `program` is a face [`ask`] offers.
fn is_offered(program: &[u8]) -> bool {
    [(false, false), (true, false), (false, true), (true, true)]
        .into_iter()
        .any(|(bold, italic)| program == held(bold, italic))
        || (PLANTED.load(Ordering::Acquire) && program == barred())
}

/// This process as a machine without fonts, which it is until the port is armed.
fn a_machine_without_faces() {
    pdf_font::substitute::no_machine_fonts();
    assert!(
        !pdf_font::provider::armed(),
        "the walk's first pass is made before any test of this binary arms the port: run it alone"
    );
}

/// `bytes` converted as `contribution` answers, and the file where one is written.
fn convert(
    bytes: Vec<u8>,
    contribution: &Contribution,
) -> Result<(Converted, Option<Vec<u8>>), String> {
    let plan = ArchivePlan {
        source: 0,
        names: "out.pdf".parse().expect("a pattern"),
        target: TWO_B,
        authorised: contribution.authorised,
        profile: None,
        press: None,
        substitute_fonts: true,
        supplied_fonts: BTreeMap::new(),
        cjk_pack: None,
        lgc_pack: None,
        departures: contribution.departures.clone(),
        claim_conformance: false,
        forms: contribution.forms,
        derivations: contribution.derivations.clone(),
        supplies: contribution.supplies.clone(),
        preservations: contribution.preservations.clone(),
        annotation_flags: contribution.annotation_flags,
        stopped: contribution.stopped.clone(),
        resolutions: contribution.resolutions.clone(),
        tool_outputs: ToolOutputs::new(),
        external_data: BTreeMap::new(),
        clock: pdf_archive_convert::Clock::System,
        source_modified: None,
        envelope: None,
    };
    let sinks = MemorySinks::new();
    let converted = pdf_archive_convert::convert(
        &plan,
        &[&Source::new(bytes)],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )
    .map_err(|refusal| refusal.to_string())?;
    Ok((
        converted,
        sinks.into_outputs().pop().map(|(_, bytes)| bytes),
    ))
}

/// What the shipped profile `name` answers at [`TWO_B`].
fn profile(name: &str) -> Contribution {
    let shipped = pdf_archive_convert::profiles::named(name).expect("a shipped profile");
    Contribution::read(shipped.text, TWO_B).expect("a shipped profile reads")
}

/// A font by the resource name that selects it and its `/BaseFont`, as the converter's report names
/// one.
type Font = (String, String);

/// What one conversion answered.
#[derive(Clone)]
enum Answer {
    /// This tree does not open the file, or the converter declines it as a source.
    Declined,
    /// No output: each requirement that stopped it, with its reason.
    Refused(Vec<String>),
    /// Written.
    Written(Written),
    /// The converter panicked, which no file may make it do.
    Panicked(String),
}

/// What there is to say of an output.
#[derive(Clone)]
struct Written {
    /// The fonts of the *source* this reader draws from a face the port offers.
    drawn: BTreeSet<Font>,
    /// The fonts the converter gave the machine's face.
    given: BTreeSet<Font>,
    /// The fonts that lost the face the window drew, or its fitting, and why.
    lost: Vec<String>,
    /// What is wrong with the output itself.
    wrong: Vec<String>,
}

impl Answer {
    /// The answer for `source` in `converted` and `output`.
    fn of(source: &[u8], converted: &Converted, output: Option<&[u8]>) -> Self {
        let conversion = &converted.conversion;
        let Some(output) = output else {
            return Self::Refused(refusals(conversion));
        };
        let given = conversion
            .substituted
            .iter()
            .filter(|font| font.authority == FaceAuthority::Machine)
            .map(|font| (font.resource.clone(), font.requested.clone()))
            .collect();
        Self::Written(Written {
            drawn: drawn_from_the_port(source),
            given,
            lost: lost(conversion),
            wrong: wrong(output),
        })
    }

    /// The answer for `source` under `contribution`.
    fn to(source: &[u8], contribution: &Contribution) -> Self {
        let answer = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            convert(source.to_vec(), contribution).map_or(Self::Declined, |(converted, output)| {
                Self::of(source, &converted, output.as_deref())
            })
        }));
        answer.unwrap_or_else(|panic| {
            Self::Panicked(
                panic
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| panic.downcast_ref::<&str>().map(|text| (*text).to_owned()))
                    .unwrap_or_default(),
            )
        })
    }
}

/// Each requirement that stopped `conversion`, with its reason.
fn refusals(conversion: &Conversion) -> Vec<String> {
    let decided = conversion.decided.iter();
    decided
        .filter_map(|decided| match &decided.decision {
            Decision::Refused(why) => Some(format!("{}: {}", decided.requirement, why.sentence())),
            Decision::Unauthorised { losses, .. } => Some(format!(
                "{}: the profile does not accept {}",
                decided.requirement,
                losses.words()
            )),
            _ => None,
        })
        .collect()
}

/// The fonts `conversion` wrote that lost the face the window drew, or its fitting, and why.
fn lost(conversion: &Conversion) -> Vec<String> {
    let fonts = conversion.substituted.iter();
    fonts
        .filter_map(|font| {
            let why = if let Some(left) = &font.machine_face_left {
                left.why
            } else if font.authority == FaceAuthority::Machine
                && (font.losses.contains(Loss::MachineFace)
                    || font.losses.contains(Loss::SubstituteStretch))
            {
                "it holds the face and is said to have lost it"
            } else {
                return None;
            };
            Some(format!("{} ({}): {why}", font.requested, font.resource))
        })
        .collect()
}

/// What is wrong with `output`, asked of its bytes.
fn wrong(output: &[u8]) -> Vec<String> {
    match Document::open_with_limits(output.to_vec(), Limits::DEFAULT) {
        Ok(document) => {
            let report = pdf_archive::check(&document, TWO_B);
            if report.verdict() == Verdict::Conforms {
                Vec::new()
            } else {
                vec![format!("the output does not conform:\n{}", report.render())]
            }
        }
        Err(error) => vec![format!("the output does not open: {error}")],
    }
}

/// The fonts `source` renders text with that this reader draws from a face the port offers.
fn drawn_from_the_port(source: &[u8]) -> BTreeSet<Font> {
    if !pdf_font::provider::armed() {
        return BTreeSet::new();
    }
    let Ok(document) = Document::open_with_limits(source.to_vec(), Limits::DEFAULT) else {
        return BTreeSet::new();
    };
    let survey = Survey::of(&document);
    let rendered = survey.fonts().filter(|font| font.rendered);
    rendered
        .filter(|font| {
            LoadedFont::load(&document, &font.dict, &font.name)
                .is_ok_and(|font| font.substitute_program().is_some_and(is_offered))
        })
        .map(|font| {
            let named = document.get_key(&font.dict, "BaseFont");
            let named = named.as_name().map_or_else(
                || "an unnamed font".to_owned(),
                |name| String::from_utf8_lossy(name.as_bytes()).into_owned(),
            );
            (font.name.clone(), named)
        })
        .collect()
}

/// The three answers for one file.
struct Answers {
    /// What the file is called.
    name: String,
    /// `as-shown`, before the face is there.
    without: Answer,
    /// `as-shown`, with it.
    with: Answer,
    /// `state-every-loss`, with it.
    accepting: Answer,
}

impl Answers {
    /// What of this file breaks the first two of the module's conditions; empty where nothing does.
    fn faults(&self) -> Vec<String> {
        let mut faults = Vec::new();
        for (pass, answer) in [
            ("without the face", &self.without),
            ("with it", &self.with),
            ("with it, every loss accepted", &self.accepting),
        ] {
            match answer {
                Answer::Panicked(said) => faults.push(format!("{pass}: PANICKED: {said}")),
                Answer::Written(written) => {
                    faults.extend(written.wrong.iter().map(|wrong| format!("{pass}: {wrong}")));
                }
                Answer::Declined | Answer::Refused(_) => {}
            }
        }
        match (&self.without, &self.with) {
            (Answer::Written(_), Answer::Refused(why)) => faults.push(format!(
                "written without the face and refused with it: {}",
                why.join("; ")
            )),
            (Answer::Written(_), Answer::Declined) => {
                faults.push("written without the face and declined with it".to_owned());
            }
            _ => {}
        }
        // With every loss accepted the shipped face is to be had wherever it answered without the
        // machine's (ADR 10221). The two passes ask different profiles, which part over a file's
        // metadata too, so only a font's requirement speaks of the face.
        if let (Answer::Written(_), Answer::Refused(why)) = (&self.without, &self.accepting) {
            let fonts = why.iter().filter(|why| why.starts_with("fonts/"));
            faults.extend(fonts.map(|why| {
                format!("written without the face and refused with it, every loss accepted: {why}")
            }));
        }
        if let Answer::Written(written) = &self.accepting {
            let lost = written.lost.iter();
            faults.extend(lost.map(|font| format!("the face the window drew was lost: {font}")));
        }
        faults
            .into_iter()
            .map(|fault| format!("{}: {fault}", self.name))
            .collect()
    }
}

/// The walk's verdict over `answers`: what breaks one of the module's three conditions, after its
/// counts, every refusal and every font not given the face are printed.
fn verdict(answers: &[Answers]) -> Vec<String> {
    let count = |which: fn(&Answer) -> bool| {
        let with = answers.iter().map(|answers| &answers.with);
        with.filter(|answer| which(answer)).count()
    };
    let (mut drawn, mut given) = (0_usize, 0_usize);
    for file in answers {
        for (profile, answer) in [
            ("as-shown", &file.with),
            ("state-every-loss", &file.accepting),
        ] {
            if let Answer::Refused(why) = answer {
                println!(
                    "    {}: refused under {profile}: {}",
                    file.name,
                    why.join("; ")
                );
            }
        }
        if let (Answer::Written(_), Answer::Written(written)) = (&file.without, &file.with) {
            drawn = drawn.saturating_add(written.drawn.len());
            given = given.saturating_add(written.drawn.intersection(&written.given).count());
            for (resource, font) in written.drawn.difference(&written.given) {
                println!("    {}: not given: {font} ({resource})", file.name);
            }
        }
    }
    println!(
        "held face {TWO_B}: {} files, {} written, {} refused, {} declined; {given} of the {drawn} \
         fonts drawn from the face were given it",
        answers.len(),
        count(|answer| matches!(answer, Answer::Written(_))),
        count(|answer| matches!(answer, Answer::Refused(_))),
        count(|answer| matches!(answer, Answer::Declined)),
    );
    let mut faults: Vec<String> = answers.iter().flat_map(Answers::faults).collect();
    if drawn == 0 || given.saturating_mul(2) < drawn {
        faults.push(format!(
            "{given} of the {drawn} fonts drawn from the held face were given it, and at least \
             half are to be"
        ));
    }
    faults
}

/// Every PDF file under `directory`, in a stable order.
fn documents(directory: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut open = vec![directory.to_path_buf()];
    while let Some(directory) = open.pop() {
        let Ok(entries) = std::fs::read_dir(&directory) else {
            continue;
        };
        for path in entries.flatten().map(|entry| entry.path()) {
            if path.is_dir() {
                open.push(path);
            } else if path
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("pdf"))
            {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

#[test]
#[ignore = "needs doc/pdf.js and doc/corpora, which are not part of a checkout"]
fn real_files_given_the_machines_face_conform_and_lose_nothing() {
    let doc = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc");
    let paths: Vec<PathBuf> = ["pdf.js", "corpora"]
        .into_iter()
        .flat_map(|corpus| documents(&doc.join(corpus)))
        .collect();
    assert!(
        !paths.is_empty(),
        "neither doc/pdf.js nor doc/corpora is here, so nothing was judged"
    );
    // A thread of its own for each document, as the other walks have: the interpreter's depth bound
    // counts one document per stack (ADR 3941).
    let pass = |contribution: &Contribution| {
        pdf_model::own_threads::map(
            &paths,
            rayon::current_num_threads(),
            || (),
            |(), _, path| {
                std::fs::read(path)
                    .map_or(Answer::Declined, |bytes| Answer::to(&bytes, contribution))
            },
        )
        .expect("the walk's threads start")
    };
    a_machine_without_faces();
    let without = pass(&profile("as-shown"));
    pdf_font::provider::faces_come_from(ask);
    let with = pass(&profile("as-shown"));
    let accepting = pass(&profile("state-every-loss"));

    let answers: Vec<Answers> = paths
        .iter()
        .zip(without)
        .zip(with.into_iter().zip(accepting))
        .map(|((path, without), (with, accepting))| Answers {
            name: path
                .strip_prefix(&doc)
                .unwrap_or(path)
                .display()
                .to_string(),
            without,
            with,
            accepting,
        })
        .collect();
    let faults = verdict(&answers);
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// A page showing `AB` in a TrueType font `named` that is not embedded, is described by `flags`
/// (Table 121: 1 fixed pitch, 2 serif, 32 nonsymbolic) and states `width` for both.
fn a_page((named, flags): (&str, u32), width: u32) -> Vec<u8> {
    let content = "/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td (AB) Tj ET";
    format!(
        "%PDF-1.7\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n2 0 obj\n<< /Type /Pages \
         /Kids [3 0 R] /Count 1 >>\nendobj\n3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 \
         200 200] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> /ColorSpace << /CS0 \
         [/CalGray << /WhitePoint [0.9505 1.0 1.089] >>] >> >> >>\nendobj\n4 0 obj\n<< /Length {} \
         >>\nstream\n{content}\nendstream\nendobj\n5 0 obj\n<< /Type /Font /Subtype /TrueType \
         /BaseFont /{named} /FirstChar 65 /LastChar 66 /Widths [{width} {width}] /FontDescriptor \
         6 0 R /Encoding /WinAnsiEncoding >>\nendobj\n6 0 obj\n<< /Type /FontDescriptor /FontName \
         /{named} /Flags {flags} /FontBBox [0 0 1000 1000] /ItalicAngle 0 /Ascent 800 /Descent -200 \
         /CapHeight 700 /StemV 80 >>\nendobj\ntrailer\n<< /Root 1 0 R /Size 7 >>\n%%EOF\n",
        content.len()
    )
    .into_bytes()
}

/// `output` with the advance of the glyph its one embedded program draws `A` by moved by a fifth of
/// an em, written as §7.5.6's incremental update: a face restated wrongly.
fn one_advance_wrong(output: &[u8]) -> Vec<u8> {
    let document = Document::open_with_limits(output.to_vec(), Limits::DEFAULT).expect("it opens");
    let font_named = |key: &str| {
        document
            .xref()
            .object_numbers()
            .map(|number| pdf_syntax::ObjectId::new(number, 0))
            .find_map(|id| {
                let object = document.get(id);
                let dict = object.as_dict()?.clone();
                dict.get(key).is_some().then_some(dict)
            })
            .unwrap_or_else(|| panic!("a dictionary stating /{key}"))
    };
    let font = font_named("FontDescriptor");
    let loaded = LoadedFont::load(&document, &font, "F1").expect("it loads");
    let glyph = loaded
        .glyph_index(Code::single_byte(b'A'))
        .expect("A is drawn");
    let descriptor = font_named("FontFile2");
    let pdf_syntax::Object::Reference(at) = descriptor.get("FontFile2").expect("the program")
    else {
        panic!("Table 124 has the program be a stream, which is indirect");
    };
    let stream = document.get(*at);
    let stream = stream.as_stream().expect("a stream");
    let mut program = document
        .decoded_stream_data(stream)
        .expect("it decodes")
        .to_vec();

    let hmtx = table(&program, *b"hmtx");
    let advance = hmtx.saturating_add(usize::from(glyph).saturating_mul(4));
    let field = program
        .get_mut(advance..)
        .and_then(|rest| rest.first_chunk_mut::<2>())
        .expect("the glyph's advance");
    *field = u16::from_be_bytes(*field).wrapping_add(400).to_be_bytes();

    let text = String::from_utf8_lossy(output);
    let previous = text
        .rsplit("startxref")
        .next()
        .and_then(|tail| tail.split_whitespace().next())
        .expect("an offset")
        .to_owned();
    let trailer = text
        .rsplit_once("trailer")
        .and_then(|(_, tail)| tail.split_once("startxref"))
        .and_then(|(trailer, _)| trailer.trim_end().strip_suffix(">>"))
        .expect("a trailer after a cross-reference table")
        .to_owned();
    let mut out = output.to_vec();
    let object = out.len();
    out.extend_from_slice(
        format!(
            "{} 0 obj\n<< /Length {length} /Length1 {length} >>\nstream\n",
            at.number,
            length = program.len()
        )
        .as_bytes(),
    );
    out.extend_from_slice(&program);
    out.extend_from_slice(b"\nendstream\nendobj\n");
    let table = out.len();
    out.extend_from_slice(
        format!(
            "xref\n{} 1\n{object:010} 00000 n \ntrailer{trailer}/Prev {previous} \
             >>\nstartxref\n{table}\n%%EOF\n",
            at.number
        )
        .as_bytes(),
    );
    out
}

/// The serif font the port answers with the held face.
const SERIF: (&str, u32) = ("Garamond", 34);

/// The fixed-pitch font the port answers with the face no archive may hold.
const FIXED: (&str, u32) = ("AuditMono", 33);

/// The plants' answers under `as-shown` before the port was armed, which this makes and then arms
/// it, once for the process: the serif page's at each of its widths, and the fixed-pitch page's.
fn before_the_face_came() -> &'static BTreeMap<(&'static str, u32), Answer> {
    static BEFORE: OnceLock<BTreeMap<(&'static str, u32), Answer>> = OnceLock::new();
    BEFORE.get_or_init(|| {
        a_machine_without_faces();
        let as_shown = profile("as-shown");
        let before = [(SERIF, 500), (SERIF, 667), (FIXED, 600)]
            .map(|(font, width)| ((font.0, width), Answer::to(&a_page(font, width), &as_shown)))
            .into();
        PLANTED.store(true, Ordering::Release);
        pdf_font::provider::faces_come_from(ask);
        before
    })
}

/// [`a_page`] with Table 121's Symbolic flag beside the `/WinAnsiEncoding` it states, showing `A`
/// and code 233, `eacute` there (Annex D.2). Once a face is embedded under those flags §9.6.5.4
/// takes the code to the face's (1,0) `cmap`, Standard Roman encoding, where 233 is `Egrave`.
fn a_symbolic_page() -> Vec<u8> {
    let mut page = a_page((SERIF.0, 4), 500);
    let widths = format!("/LastChar 233 /Widths [{}]", ["500"; 169].join(" "));
    for (stated, instead) in [
        (&b"(AB)"[..], &b"(A\xe9)"[..]),
        (b"/LastChar 66 /Widths [500 500]", widths.as_bytes()),
    ] {
        let at = page
            .windows(stated.len())
            .position(|window| window == stated)
            .expect("the page states it");
        page.splice(at..at.saturating_add(stated.len()), instead.iter().copied());
    }
    page
}

/// The glyphs the one font of `bytes` has for `A` and code 233, neither of them `.notdef`.
fn glyphs_shown(bytes: &[u8]) -> [u16; 2] {
    let document = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let survey = Survey::of(&document);
    let used = survey.fonts().next().expect("the page's font");
    let font = LoadedFont::load(&document, &used.dict, &used.name).expect("it loads");
    [b'A', 0xe9].map(|byte| {
        font.glyph_index(Code::single_byte(byte))
            .filter(|glyph| *glyph != pdf_font::NOTDEF_GLYPH)
            .expect("the code reaches a glyph")
    })
}

/// A symbolic `TrueType` font that states an encoding is given the held face the window drew it
/// from, its codes sent to the glyphs the window drew: ISO 19005-2 section 6.2.11.6 forbids such a
/// font its `/Encoding`, so the output states none and the face's `cmap` is written for its codes
/// (ADR 10175).
#[test]
fn a_symbolic_font_with_an_encoding_is_given_the_face_the_window_drew() {
    before_the_face_came();
    let source = a_symbolic_page();
    for named in ["as-shown", "state-every-loss"] {
        let (converted, output) =
            convert(source.clone(), &profile(named)).expect("the conversion applies");
        let output = output.unwrap_or_else(|| panic!("{named}: {}", converted.conversion.render()));
        let given = converted.conversion.substituted.first();
        assert_eq!(
            given.map(|font| font.authority),
            Some(FaceAuthority::Machine),
            "{named}"
        );
        assert_eq!(lost(&converted.conversion), [] as [String; 0], "{named}");
        assert_eq!(wrong(&output), [] as [String; 0], "{named}");
        let [before, after] = [&source, &output].map(|bytes| glyphs_shown(bytes));
        assert_eq!(before, after, "{named}");
    }
}

/// The three answers for the page of `font` at `width`.
fn answers(font: (&'static str, u32), width: u32) -> Answers {
    let without = before_the_face_came()
        .get(&(font.0, width))
        .expect("the plant was converted before the port was armed")
        .clone();
    Answers {
        name: format!("{}-{width}.pdf", font.0),
        without,
        with: Answer::to(&a_page(font, width), &profile("as-shown")),
        accepting: Answer::to(&a_page(font, width), &profile("state-every-loss")),
    }
}

/// The plant of the walk's first condition: an output holding the held face is faultless, and the
/// same output with one advance of that face written wrong is not, by ISO 19005-2 section 6.2.11.5.
#[test]
fn one_advance_of_the_held_face_written_wrong_is_a_fault() {
    for width in [500, 667] {
        let mut answers = answers(SERIF, width);
        assert_eq!(verdict(&[answers]), [] as [String; 0], "{width}");

        answers = self::answers(SERIF, width);
        let source = a_page(SERIF, width);
        let (converted, output) =
            convert(source.clone(), &profile("as-shown")).expect("the conversion applies");
        let output = output.unwrap_or_else(|| panic!("{width}: {}", converted.conversion.render()));
        answers.with = Answer::of(&source, &converted, Some(&one_advance_wrong(&output)));
        let planted = verdict(&[answers]);
        assert!(
            matches!(planted.as_slice(), [fault]
                if fault.starts_with("Garamond-") && fault.contains("6.2.11.5")),
            "{width}: the wrong advance is found: {planted:?}"
        );
    }
}

/// The plant of the first two conditions' other halves: a face the window draws and its licence
/// keeps out of any archive (ISO 19005-2 section 6.2.11.4.1 admits a program that is "legally
/// embeddable") refuses the file under the profile that accepts no loss of a face, and is lost under
/// the one that accepts them all. Each is a fault that names the file and the reason, and the second
/// the font.
#[test]
fn a_file_the_face_alone_refuses_and_a_font_that_lost_it_are_faults() {
    let answers = answers(FIXED, 600);
    assert!(matches!(answers.without, Answer::Written(_)));
    assert!(matches!(answers.with, Answer::Refused(_)));
    let faults = answers.faults();
    let [refused, lost] = faults.as_slice() else {
        panic!("the refusal and the lost font: {faults:?}");
    };
    assert!(
        refused.starts_with("AuditMono-600.pdf: written without the face and refused with it: ")
            && refused.contains("fonts/font-programs-embedded: "),
        "{refused}"
    );
    assert!(
        lost.starts_with("AuditMono-600.pdf: ")
            && lost.contains("AuditMono (F1): ")
            && lost.contains("permits no embedding"),
        "{lost}"
    );
}

/// A file written without the face and refused with every loss accepted is a fault where a font's
/// requirement stopped it, and none where its metadata did: the two passes ask different profiles.
#[test]
fn a_font_refused_where_every_loss_is_accepted_is_a_fault() {
    let mut answers = answers(SERIF, 667);
    assert!(matches!(answers.without, Answer::Written(_)));
    answers.accepting = Answer::Refused(vec![
        "metadata/properties-use-known-schemas: a budget".to_owned(),
        "fonts/font-programs-embedded: no program".to_owned(),
    ]);
    let faults = answers.faults();
    let last = faults.last().expect("the font's refusal");
    assert!(
        last.ends_with("every loss accepted: fonts/font-programs-embedded: no program"),
        "{last}"
    );
    assert!(
        !faults.iter().any(|fault| fault.contains("metadata/")),
        "{faults:?}"
    );
}

/// The plant of the third condition: a font the reader draws from the face and no route gave it.
#[test]
fn a_face_given_to_fewer_than_half_the_fonts_drawn_from_it_is_a_fault() {
    let mut answers = answers(SERIF, 667);
    let Answer::Written(written) = &mut answers.with else {
        panic!("the plant is written");
    };
    assert_eq!(
        written.drawn, written.given,
        "the reader and the converter agree"
    );
    assert_eq!(written.drawn.len(), 1);
    written.given.clear();
    let faults = verdict(&[answers]);
    assert!(
        matches!(faults.as_slice(), [fault] if fault.starts_with("0 of the 1 fonts")),
        "{faults:?}"
    );
}
