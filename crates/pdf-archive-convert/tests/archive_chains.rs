//! Every rule of every profile makes of a file whose every value is named through a chain of
//! references what it makes of the same file named directly (ADR 10388).
//!
//! ISO 32000-2 §7.3.10, NOTE:
//!
//! > Any object outside of an object stream (see 7.5.7, "Object streams") can consist solely of an
//! > object reference. PDF syntax thus permits chains of such objects.
//!
//! and "any object value may be a direct or an indirect reference; the semantics are equivalent", so
//! the two files are one document. The validator judges them alike, and the converter decides,
//! loses and writes the same.
//!
//! `a-file-per-rule/` holds, for each rule the validator checks, the smallest file of this crate's and
//! the validator's tests that fails it; `rules.txt` there says which file fails which rule at which
//! target. [`every_rule_has_its_file`] holds the list complete. A rule whose file fails it one way
//! only has a second file for another.

#![expect(
    clippy::expect_used,
    reason = "test code: a fixture that is not what it states stops the test"
)]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::PathBuf;

use pdf_archive::{Check, Target};
use pdf_archive_convert::profiles::{self, SHIPPED};
use pdf_archive_convert::{ArchivePlan, Clock, Configuration, FormAnswers};
use pdf_syntax::object::{Dictionary, Object, ObjectId, Stream};
use pdf_syntax::{Document, write::incremental_update};
use pdf_transform::tool::ToolOutputs;
use pdf_transform::{Budget, MemorySinks, Policy, Source};

/// One line of `rules.txt`.
struct Rule {
    id: String,
    target: Target,
    file: String,
}

fn directory() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/a-file-per-rule")
}

fn rules() -> Vec<Rule> {
    let list = std::fs::read_to_string(directory().join("rules.txt")).expect("the list reads");
    list.lines()
        .filter(|line| !line.starts_with('#') && !line.is_empty())
        .map(|line| {
            let mut fields = line.split('\t');
            let mut field = || fields.next().expect("three fields a line").to_owned();
            let (id, target, file) = (field(), field(), field());
            Rule {
                id,
                target: Target::ALL
                    .into_iter()
                    .find(|one| one.to_string() == target)
                    .expect("a target of this program"),
                file,
            }
        })
        .collect()
}

/// The two links that lead to each object: the first names it, and the second names the first.
type Links = BTreeMap<ObjectId, [ObjectId; 2]>;

/// `value` with every reference naming a link, the one after the other as they are met, so that two
/// places naming one object name it by two numbers.
fn through_links(value: &Object, links: &Links, met: &mut usize) -> Object {
    let mut dictionary = |dict: &Dictionary| {
        let mut out = Dictionary::new();
        for (key, value) in dict.iter() {
            out.insert(key.clone(), through_links(value, links, met));
        }
        out
    };
    match value {
        Object::Reference(id) => {
            *met = met.wrapping_add(1);
            let link = links
                .get(id)
                .and_then(|two| two.get(met.checked_rem(two.len())?));
            Object::Reference(link.copied().unwrap_or(*id))
        }
        Object::Array(items) => Object::Array(
            items
                .iter()
                .map(|item| through_links(item, links, met))
                .collect::<Vec<_>>()
                .into(),
        ),
        Object::Dictionary(dict) => Object::Dictionary(dictionary(dict)),
        Object::Stream(stream) => Object::Stream(std::sync::Arc::new(Stream {
            dict: dictionary(&stream.dict),
            data: stream.data.clone(),
            decryption_failed: stream.decryption_failed,
        })),
        other => other.clone(),
    }
}

/// The file with every object written again after it (§7.5.6), each reference naming its object
/// directly, or through one or two objects that are only a reference; `None` where it cannot be updated.
///
/// Both are written again, so that they differ in how a value is named and in nothing else.
fn written_again(bytes: &[u8], chained: bool) -> Option<Vec<u8>> {
    let document = Document::open(bytes.to_vec()).ok()?;
    if document.was_recovered() {
        return None;
    }
    let kept_whole = |object: &Object| {
        object.as_stream().is_some_and(|stream| {
            stream.decryption_failed
                || stream
                    .dict
                    .get("Type")
                    .and_then(Object::as_name)
                    .is_some_and(|name| matches!(name.as_bytes(), b"ObjStm" | b"XRef"))
        })
    };
    let encryption = document
        .trailer()
        .get("Encrypt")
        .and_then(Object::as_reference);
    let objects: Vec<(ObjectId, Object)> = document
        .xref()
        .object_numbers()
        .map(|number| document.defined_id(number))
        .filter(|id| Some(*id) != encryption)
        .map(|id| (id, document.get(id)))
        .filter(|(_, object)| !matches!(object, Object::Null) && !kept_whole(object))
        .collect();
    let first = document.next_object_number_searched();
    let links: Links = (first..)
        .step_by(2)
        .zip(&objects)
        .map(|(number, (id, _))| {
            let two = [number, number.checked_add(1).expect("a free number")];
            (*id, two.map(|number| ObjectId::new(number, 0)))
        })
        .collect();
    let mut edits = BTreeMap::new();
    let mut met = 0;
    for (id, object) in &objects {
        let [near, far] = links[id];
        if chained {
            edits.insert(*id, through_links(object, &links, &mut met));
            edits.insert(near, Object::Reference(*id));
            edits.insert(far, Object::Reference(near));
        } else {
            // The plain file holds as many objects, so that what is numbered next is numbered alike.
            edits.insert(*id, object.clone());
            edits.insert(near, Object::Boolean(true));
            edits.insert(far, Object::Boolean(true));
        }
    }
    incremental_update(&document, &edits).ok()
}

/// A text without what the length of a file and its digest decide: the offset of a byte, and the
/// identifiers this program draws from the bytes.
fn without_the_digests(text: &str) -> String {
    let without = |text: &str, word: &str, drop: fn(char) -> bool| {
        let mut parts = text.split(word);
        let mut out = parts.next().unwrap_or_default().to_owned();
        for part in parts {
            out.push_str(word);
            out.push_str(part.trim_start_matches(drop));
        }
        out
    };
    let text = without(text, "uuid:", |c| c.is_ascii_hexdigit() || c == '-');
    let text = without(&text, "byte ", |c| c.is_ascii_digit());
    let text = without(&text, "ByteRange stops ", |c| c.is_ascii_digit());
    // The same sentence on a page this program composes, "Range stops " in the string it shows.
    without(&text, "52616E67652073746F707320", |c| c.is_ascii_hexdigit())
}

/// What a reader reaches from the trailer, objects named by the order they are first met in.
struct Reached<'a> {
    document: &'a Document,
    met: BTreeMap<ObjectId, usize>,
    out: String,
}

impl Reached<'_> {
    fn of(bytes: &[u8]) -> String {
        let document = Document::open(bytes.to_vec()).expect("the output opens");
        let mut reached = Reached {
            document: &document,
            met: BTreeMap::new(),
            out: String::new(),
        };
        for key in ["Root", "Info"] {
            let value = document.trailer().get(key).cloned().unwrap_or(Object::Null);
            reached.value(&value);
        }
        without_the_digests(&reached.out)
    }

    fn line(&mut self, text: &str) {
        writeln!(self.out, "{text}").expect("a string takes it");
    }

    fn value(&mut self, value: &Object) {
        let mut held = value.clone();
        if let Object::Reference(named) = value {
            let (place, at) = self.document.place_of(*named);
            let next = self.met.len();
            if let Some(earlier) = self.met.get(&place) {
                let earlier = format!("the object met as {earlier}");
                return self.line(&earlier);
            }
            self.met.insert(place, next);
            held = at;
        }
        match &held {
            Object::Array(items) => {
                self.line("[");
                for item in items.iter() {
                    self.value(item);
                }
                self.line("]");
            }
            Object::Dictionary(dict) => self.dictionary(dict),
            Object::Stream(stream) => {
                self.dictionary(&stream.dict);
                let data = self.document.decoded_stream_data(stream);
                let data = data.map(|data| String::from_utf8_lossy(&data).into_owned());
                self.line(&data.unwrap_or_else(|| format!("undecoded {:?}", stream.data)));
            }
            direct => self.line(&format!("{direct:?}")),
        }
    }

    fn dictionary(&mut self, dict: &Dictionary) {
        self.line("<<");
        let mut entries: Vec<_> = dict
            .iter()
            .map(|(key, value)| (key.escaped(), value))
            .collect();
        entries.sort_by(|a, b| a.0.cmp(&b.0));
        for (key, value) in entries {
            // The compressed length follows the digests in a packet, which the caller leaves out.
            if key == "Length" {
                continue;
            }
            self.line(&key);
            self.value(value);
        }
        self.line(">>");
    }
}

/// What the profile `text` makes of `bytes` at `target`: every decision, loss and refusal, and the
/// archive as a reader reaches it.
fn made_of(bytes: Vec<u8>, text: &str, target: Target) -> String {
    let config = Configuration::read(text, target).expect("a shipped profile reads");
    let plan = ArchivePlan {
        source: 0,
        names: "out.pdf".parse().expect("a pattern"),
        target,
        authorised: config.everywhere(),
        profile: None,
        press: None,
        substitute_fonts: true,
        supplied_fonts: BTreeMap::new(),
        cjk_pack: None,
        lgc_pack: None,
        departures: Vec::new(),
        claim_conformance: false,
        forms: FormAnswers::default(),
        derivations: config.derivations(target),
        supplies: config.supplies(target),
        preservations: config.preservations(target),
        annotation_flags: config.annotation_flags,
        stopped: config.stopped(target),
        resolutions: config.resolutions(target),
        tool_outputs: ToolOutputs::new(),
        external_data: BTreeMap::new(),
        clock: Clock::At(
            std::time::SystemTime::UNIX_EPOCH
                .checked_add(std::time::Duration::from_secs(1_700_000_000))
                .expect("a time"),
        ),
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
    );
    match converted {
        Err(refusal) => format!("refused: {refusal}"),
        Ok(converted) => {
            let mut out = converted.conversion.to_json().render();
            for declined in &converted.report.refused {
                write!(out, "\ndeclined {}: {}", declined.subject, declined.detail)
                    .expect("a string takes it");
            }
            for (_, output) in sinks.into_outputs() {
                write!(out, "\n{}", Reached::of(&output)).expect("a string takes it");
            }
            without_the_digests(&out)
        }
    }
}

/// The first place two texts part, with what stands around it.
fn parting(plain: &str, chained: &str) -> String {
    let at = plain
        .bytes()
        .zip(chained.bytes())
        .position(|(a, b)| a != b)
        .unwrap_or_else(|| plain.len().min(chained.len()));
    let around = |text: &str| {
        let bytes = text.as_bytes();
        let from = at.saturating_sub(160);
        let to = at.saturating_add(200).min(bytes.len());
        String::from_utf8_lossy(bytes.get(from..to).unwrap_or_default()).into_owned()
    };
    format!(
        "plain:   …{}…\nchained: …{}…",
        around(plain),
        around(chained)
    )
}

/// The two spellings of a file, by the file's name.
fn both(rule: &Rule) -> (Vec<u8>, Vec<u8>) {
    let bytes = std::fs::read(directory().join(&rule.file)).expect("the rule's file reads");
    let written = |chained| written_again(&bytes, chained).expect("the rule's file is updated");
    (written(false), written(true))
}

/// The chained spelling with the trailer's `/Root` and `/Info` naming links too, `None` where the
/// trailer the update ends with is not written that way.
fn trailer_through_links(chained: &[u8]) -> Option<Vec<u8>> {
    let document = Document::open(chained.to_vec()).expect("the chained file opens");
    let leading_to = |place: ObjectId| {
        document
            .xref()
            .object_numbers()
            .map(|number| document.defined_id(number))
            .filter(|id| *id != place && document.place_of(*id).0 == place)
            .last()
    };
    let mut out = chained.to_vec();
    let mut changed = false;
    for key in ["Root", "Info"] {
        let Some(place) = document.trailer().get(key).and_then(Object::as_reference) else {
            continue;
        };
        let Some(link) = leading_to(place) else {
            continue;
        };
        let written = format!("/{key} {} {} R", place.number, place.generation);
        let at = out
            .windows(written.len())
            .rposition(|window| window == written.as_bytes())?;
        out.splice(
            at..at.checked_add(written.len())?,
            format!("/{key} {} {} R", link.number, link.generation).into_bytes(),
        );
        changed = true;
    }
    changed.then_some(out)
}

/// What was made of a file, less the numbers of its objects: the catalog and the information
/// dictionary have the numbers the trailer names them by.
fn less_the_numbers(made: &str) -> String {
    made.lines()
        .filter(|line| {
            !line
                .trim()
                .trim_matches([',', '"'])
                .trim_end_matches(" R")
                .chars()
                .all(|c| c.is_ascii_digit() || c == ' ')
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// What the profile makes of the plain spelling and of one through links, where the two part.
fn parts(plain: Vec<u8>, chained: Vec<u8>, text: &str, target: Target) -> Option<(String, String)> {
    let through_the_trailer = trailer_through_links(&chained).expect("the trailer names a catalog");
    let plain = made_of(plain, text, target);
    let chained = made_of(chained, text, target);
    if plain != chained {
        return Some((plain, chained));
    }
    let (plain, chained) = (
        less_the_numbers(&plain),
        less_the_numbers(&made_of(through_the_trailer, text, target)),
    );
    (plain != chained).then_some((plain, chained))
}

/// The profile makes the same of every spelling of every rule's file.
fn holds(name: &str) {
    let profile = profiles::named(name).expect("a shipped profile");
    let mut parted = Vec::new();
    let mut asked = BTreeSet::new();
    for rule in rules() {
        if !asked.insert((rule.file.clone(), rule.target.to_string())) {
            continue;
        }
        let (plain, chained) = both(&rule);
        let parts = parts(plain, chained, profile.text, rule.target);
        if let Some((plain, chained)) = parts {
            parted.push(format!(
                "{} at {} ({}):\n{}",
                rule.id,
                rule.target,
                rule.file,
                parting(&plain, &chained)
            ));
        }
    }
    assert!(
        parted.is_empty(),
        "{} of {} files are converted otherwise when their values are named through chains:\n{}",
        parted.len(),
        asked.len(),
        parted.join("\n\n")
    );
}

macro_rules! profiles_hold {
    ($($test:ident: $name:literal),* $(,)?) => {
        $(#[test]
        fn $test() {
            holds($name);
        })*

        /// The profiles asked above are the ones this program ships.
        #[test]
        fn every_shipped_profile_is_asked() {
            let asked = [$($name),*];
            let shipped: Vec<&str> = SHIPPED.iter().map(|profile| profile.name).collect();
            assert_eq!(asked.as_slice(), shipped.as_slice());
        }
    };
}

profiles_hold! {
    refuse_any_loss: "refuse-any-loss",
    at_least_a_scan: "at-least-a-scan",
    as_shown: "as-shown",
    only_metadata_loss: "only-metadata-loss",
    keep_everything: "keep-everything",
    derive_attachments: "derive-attachments",
    no_data_loss: "no-data-loss",
    state_every_loss: "state-every-loss",
}

/// What the validator says of each requirement, in the order of its table.
fn judged(bytes: Vec<u8>, target: Target) -> Vec<String> {
    let document = Document::open(bytes).expect("the file opens");
    pdf_archive::check(&document, target)
        .judgements
        .iter()
        .map(|judgement| without_the_digests(&format!("{} {:?}", judgement.id, judgement.outcome)))
        .collect()
}

/// The validator finds the same at the same places in both spellings, the rule each file is for
/// among them.
#[test]
fn the_validator_judges_both_alike() {
    let mut parted = Vec::new();
    for rule in rules() {
        let (plain, chained) = both(&rule);
        let (plain, chained) = (judged(plain, rule.target), judged(chained, rule.target));
        assert!(
            plain
                .iter()
                .any(|line| line.starts_with(&format!("{} Failed", rule.id))),
            "{} fails {} at {}",
            rule.file,
            rule.id,
            rule.target
        );
        for (plain, chained) in plain.iter().zip(&chained) {
            if plain != chained {
                parted.push(format!(
                    "{} at {}: {}\n{}",
                    rule.file,
                    rule.target,
                    plain.split(' ').next().unwrap_or_default(),
                    parting(plain, chained)
                ));
            }
        }
    }
    assert!(
        parted.is_empty(),
        "{} judgements part:\n{}",
        parted.len(),
        parted.join("\n\n")
    );
}

/// The rules no file here is for, each with the reason.
const WITHOUT_A_FILE: [(&str, &str); 5] = [
    (
        "file-structure/nothing-after-the-last-end-of-file-marker",
        "the file is written again as an update, which ends with its own marker",
    ),
    (
        "file-structure/cross-reference-keyword-line-endings",
        "read off the bytes of the file's last section, which the update writes",
    ),
    (
        "file-structure/stream-length-matches-the-data",
        "read off the bytes a stream was written in, which the update writes",
    ),
    (
        "file-structure/stream-keyword-line-endings",
        "read off the bytes a stream was written in, which the update writes",
    ),
    (
        "implementation-limits/indirect-object-count",
        "a file of more than eight million objects",
    ),
];

#[test]
fn every_rule_has_its_file() {
    let held: BTreeSet<String> = rules().into_iter().map(|rule| rule.id).collect();
    let without: BTreeSet<&str> = WITHOUT_A_FILE.iter().map(|(id, _)| *id).collect();
    let missing: Vec<&str> = pdf_archive::table::requirements()
        .filter(|rule| matches!(rule.check, Check::Implemented(_)))
        .map(|rule| rule.id)
        .filter(|id| !held.contains(*id) && !without.contains(id))
        .collect();
    assert_eq!(missing, [] as [&str; 0], "rules no file is held for");
    for id in without {
        assert!(!held.contains(id), "{id} has a file after all");
    }
}
