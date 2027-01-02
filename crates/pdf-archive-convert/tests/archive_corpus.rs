//! `archive` over the veraPDF corpus: three properties, over a population of witnesses.
//!
//! `crates/pdf-transform/tests/archive.rs` states what the converter *does*, from a fixture built
//! out of the clauses. This states what it may never do, over a few hundred documents nobody here
//! wrote:
//!
//! 1. **A document the validator already finds conforming converts, and the output still
//!    conforms.** The conversion has nothing to decide, so anything it changed was a change no
//!    failed requirement asked for — which is the rule the whole verb rests on.
//! 2. **Nothing panics, and nothing comes back as an error.** A conversion either writes a file or
//!    refuses by name; `crate::Refusal` is for a source that could not be read at all, and a
//!    corpus document that reaches one is a bug in this verb rather than a fact about the file.
//! 3. **No glyph moves.** Every glyph advance the output's font dictionaries state is one the
//!    source stated. `doc/pdf-a-conversion-limits.md` section 4.9 offers three ways to make a
//!    font dictionary agree with its embedded program and calls the third — restating the
//!    dictionary — **never**, because ISO 32000-2 §9.2.4 makes those numbers what a reader
//!    positions glyphs by; a converter that took it would move every line of every page it
//!    touched and nothing in its report would say so. [`every_stated_width`] is the check, and
//!    it is absolute rather than sampled: the whole set of statements, before and after.
//!
//! **The corpus is a population, never an answer key** — `crates/pdf-archive/tests/corpus.rs` has
//! that argument in full, and `CLAUDE.md` principle 5 is where it comes from. Nothing here treats
//! veraPDF's own verdict as the expected value: the expected value is *this tree's* validator run
//! twice, before and after, which is a statement about the converter and not about the standard.
//!
//! ```sh
//! cargo test --profile gates -p pdf-transform --test archive_corpus -- --ignored --nocapture
//! ```
//!
//! `doc/veraPDF-corpus` is 239 MB and not part of a checkout, so this is `#[ignore]`d and says so
//! when the submodule is absent.

// no sandbox worker: the converter and the validator it runs twice rewrite and read the object graph; neither interprets a page or decodes an image (`tools/conformance/tests/sandbox_gates.rs`).

#![expect(
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout,
    reason = "test code whose entire product is a report a person reads, and whose two \
              properties must fail loudly when a corpus document breaks one"
)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use pdf_archive::{Flavour, Level, Target, Verdict};
use pdf_archive_convert::{
    ArchivePlan, Authorisations, CjkPack, Collection, Converted, Decision, Described, ExternalData,
    FormAnswers, Loss, PLACEMENT_ON_PAGE, PackFiles, Preservation, RedrawnFont,
};
use pdf_model::Pages;
use pdf_syntax::{Document, Limits, Object};
use pdf_transform::tool::ToolOutputs;
use pdf_transform::{Budget, MemorySinks, Policy, Source};

/// Every target, with the corpus directory whose documents were written for it.
///
/// **All six, and the four small ones are the point.** A target nothing exercises is a target
/// whose refusals nobody has seen: `PDF_A-4f` holds eleven documents and `PDF_A-2a` twenty-seven,
/// which is few enough to prove nothing statistically and enough to catch a panic, an `Err`, or a
/// conforming document this verb quietly breaks. The directory names are veraPDF's own.
const TARGETS: [(&str, Target); 6] = [
    ("PDF_A-2b", Target::Two(Level::B)),
    ("PDF_A-2u", Target::Two(Level::U)),
    ("PDF_A-2a", Target::Two(Level::A)),
    ("PDF_A-4", Target::Four(Flavour::Plain)),
    ("PDF_A-4f", Target::Four(Flavour::F)),
    ("PDF_A-4e", Target::Four(Flavour::E)),
];

/// The requirement whose refusals the sweep breaks down by reason.
///
/// ISO 19005-2 section 6.2.11.4.1 and ISO 19005-4 section 6.2.10.4.1, as `pdf_archive` names it.
const FONT_SITE: &str = "fonts/font-programs-embedded";

/// How many of a target's refused requirements the sweep prints.
///
/// Enough to see the shape of what is left and short enough to read; the tail is a long list of
/// requirements one document each failed, which ranks nothing.
const MOST_REFUSED: usize = 10;

/// Every loss authorised, which is what makes one of this sweep's two runs a list of *gaps*.
///
/// A loss nobody authorised is a question put to a user rather than something the converter
/// cannot do, and a run that left them unauthorised would rank
/// `doc/pdf-a-conversion-limits.md`'s section 3 beside its section 5 — a document waiting for an
/// answer beside one no answer reaches.
///
/// **Both runs are reported, because the two numbers answer different questions and one of them
/// silently replacing the other would misstate the converter.** The authorised run says what this
/// converter can reach; the default run says what a person who types the command and answers
/// nothing actually gets, and that is the number a release note would have to carry. ADR 0952
/// moved this sweep from the default to the authorised run and the converted count went from 98
/// to 405 at PDF/A-2b — most of which is the *question* being answered rather than a gap being
/// closed.
fn authorise_everything() -> Authorisations {
    let mut authorised = Authorisations::default();
    for loss in Loss::ALL {
        authorised.authorise(loss);
    }
    authorised
}

/// The CJK pack the walks convert with, where `QUORRA_CJK_PACK` names its directory.
///
/// The pack is a second download and no part of the tree (`doc/cjk-pack.md`), so a walk without
/// it measures what a person who has not installed it gets: every collection font refused as the
/// pack's absence. Naming the directory is how the census measures the other column.
///
/// **One pack for the whole walk**, read once: every plan holds a clone of it, so each
/// collection's program is read and held to its digest the first time any document asks rather
/// than once per document.
fn pack_from_environment() -> Option<CjkPack> {
    /// The files of the directory the variable names, read when a font first asks for one.
    #[derive(Debug)]
    struct Directory(PathBuf);
    impl PackFiles for Directory {
        fn read(&self, file: &str) -> Option<Vec<u8>> {
            std::fs::read(self.0.join(file)).ok()
        }
    }
    static PACK: std::sync::OnceLock<Option<CjkPack>> = std::sync::OnceLock::new();
    PACK.get_or_init(|| {
        let directory = std::env::var_os("QUORRA_CJK_PACK")?;
        Some(CjkPack::new(std::sync::Arc::new(Directory(PathBuf::from(
            directory,
        )))))
    })
    .clone()
}

/// The census's first line: whether the CJK pack was present, so that a count taken with it is
/// never compared with one taken without it (`doc/adr/2460`).
///
/// **A pack that was named and does not answer stops the census** rather than being printed and
/// walked past: every collection font would then be refused as the pack's absence, and the
/// counts would be the no-pack column under a line saying the pack was there (trap 5).
fn pack_line() -> String {
    let Some(pack) = pack_from_environment() else {
        return "CJK pack: absent (QUORRA_CJK_PACK is not set), so every composite font of an \
                Adobe character collection the document does not embed is refused as the \
                pack's absence"
            .to_owned();
    };
    let gaps: Vec<String> = Collection::ALL
        .into_iter()
        .filter_map(|collection| {
            pack.program(collection)
                .err()
                .map(|gap| format!("{} {gap:?}", collection.file()))
        })
        .collect();
    assert!(
        gaps.is_empty(),
        "QUORRA_CJK_PACK names a directory that is not this tree's CJK pack: {}",
        gaps.join(", ")
    );
    format!(
        "CJK pack: present (QUORRA_CJK_PACK), all {} programs held to their digests",
        Collection::ALL.len()
    )
}

/// The variable naming the directory the census of real producers' files writes every output it
/// makes into, so that a validator other than this tree's can read them (`tools/verapdf-census.py`,
/// `doc/adr/2652`).
const OUTPUTS_VARIABLE: &str = "QUORRA_CENSUS_OUTPUTS";

/// Where one sweep writes each output it makes: the directory each source's place under its
/// corpus is mirrored into, so that two sources sharing a file name keep two outputs.
#[derive(Debug, Clone, Copy)]
struct Kept<'a> {
    /// The corpus root the sources are named relative to.
    corpus: &'a Path,
    /// The directory the mirror is written under.
    into: &'a Path,
}

impl Kept<'_> {
    /// Writes one output, and beside it the requirements this tree's validator did not check, one
    /// `requirement<TAB>citation` line each: a requirement another validator fails and this one
    /// never held the file to is a gap in what was checked rather than a disagreement about it.
    fn keep(&self, source: &Path, bytes: &[u8], conversion: &pdf_archive_convert::Conversion) {
        let relative = source
            .strip_prefix(self.corpus)
            .expect("every swept source is under the corpus it was collected from");
        let output = self.into.join(relative);
        let parent = output
            .parent()
            .expect("an output joined under a directory has a parent");
        std::fs::create_dir_all(parent).expect("the outputs directory takes a subdirectory");
        std::fs::write(&output, bytes).expect("the outputs directory takes a file");
        let mut unchecked = String::new();
        for requirement in &conversion.not_checked {
            unchecked.push_str(requirement.requirement);
            unchecked.push('\t');
            unchecked.push_str(&requirement.citation);
            unchecked.push('\n');
        }
        let mut sidecar = output.into_os_string();
        sidecar.push(".unchecked.tsv");
        std::fs::write(sidecar, unchecked).expect("the outputs directory takes a file");
    }
}

/// The directory [`OUTPUTS_VARIABLE`] names, which must be absent or empty: an output a previous
/// run left there would otherwise be read as this run's.
fn outputs_from_environment() -> Option<PathBuf> {
    let directory = PathBuf::from(std::env::var_os(OUTPUTS_VARIABLE)?);
    let empty = match std::fs::read_dir(&directory) {
        Ok(mut entries) => entries.next().is_none(),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => true,
        Err(error) => panic!("{OUTPUTS_VARIABLE} names {}: {error}", directory.display()),
    };
    assert!(
        empty,
        "{OUTPUTS_VARIABLE} names {}, which is not empty; a census writes into an empty directory",
        directory.display()
    );
    Some(directory)
}

/// veraPDF's own `--flavour` word for a target, which names the directory its outputs go in.
fn flavour_word(target: Target) -> String {
    target
        .to_string()
        .trim_start_matches("PDF/A-")
        .to_ascii_lowercase()
}

/// Takes the machine's faces away from this process before the first conversion. Every profile embeds
/// first the face the window drew (ADR 10018), so what converts, and at which loss, would otherwise
/// depend on the fonts of the machine the gate runs on. Without them each font is drawn, and
/// embedded, from what this program ships, and the counts are the same everywhere.
fn only_the_faces_this_program_ships() {
    pdf_font::substitute::no_machine_fonts();
}

/// The corpus root, or `None` where the submodule is not checked out.
fn corpus() -> Option<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/veraPDF-corpus");
    root.is_dir().then_some(root)
}

/// Every PDF under one of the corpus's directories, in a stable order.
fn documents(root: &Path, part: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    collect(&root.join(part), &mut out);
    out.sort();
    out
}

/// One directory, recursively.
fn collect(directory: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, out);
        } else if path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("pdf"))
        {
            out.push(path);
        }
    }
}

/// What one target's sweep found.
#[derive(Debug, Default)]
struct Tally {
    /// Documents the validator found conforming before the conversion.
    conforming: usize,
    /// Of those, how many converted into a file that still conforms.
    stayed: usize,
    /// Documents the validator found failing that this verb nonetheless converted.
    converted: usize,
    /// Documents refused by name.
    refused: usize,
    /// Documents whose bytes this tree does not open at all, which is not this verb's business.
    unreadable: usize,
    /// For each requirement that stopped a conversion, how many documents it stopped.
    ///
    /// **The next slice's work list, counted rather than guessed.** A refusal is by name, so the
    /// name is what says where the converter's remaining gaps are and how much each is worth;
    /// `CLAUDE.md`'s rule about derived facts is why this is printed by the sweep rather than
    /// written down anywhere.
    refusals: BTreeMap<&'static str, usize>,
    /// For the font-embedding site, which refusal sentence stopped each document.
    ///
    /// **The one site whose refusals a count alone does not rank.** Every other requirement
    /// refuses for one reason, so the name is the diagnosis; `fonts/font-programs-embedded`
    /// refuses for several — §9.9's Table 124 admitting no key for the pairing of this
    /// dictionary's `/Subtype` with the face's format, a composite font whose CIDs index a
    /// program that is not here, a font stating no descriptor to embed into — and which of them
    /// a document met is what says whether a build closes it. Printed by the sweep rather than
    /// written down anywhere, which is `CLAUDE.md`'s rule about derived facts.
    font_refusals: BTreeMap<&'static str, Vec<String>>,
    /// For each requirement decided over a finding the validator said the ecosystem tolerates,
    /// the documents it was decided in, and how many of them were tolerated at every place.
    ///
    /// ADR 7789: a tolerance moves no decision, so it moves none of the counts above; this is
    /// where the sweep says how much of what it decided was decided over one.
    tolerated: BTreeMap<&'static str, (usize, usize)>,
    /// How each stream that keeps its data outside the file says where those bytes are.
    ///
    /// ISO 19005-2 section 6.1.7.1 and ISO 19005-4 section 6.1.6.1 are answered by embedding the
    /// bytes, and who may resolve them depends on which form of §7.11 the producer used: a
    /// name beside the document is a file this program reads under `doc/adr/1155`'s rule, and
    /// §7.11.5's URL is a fetch it does not perform. **Counted rather than written down**,
    /// because which form the world's files use is the fact that decides whether the built
    /// resolution reaches any of them (`doc/adr/1199`).
    external: BTreeMap<&'static str, usize>,
}

/// Every glyph advance a document's font dictionaries state, in one comparable list.
///
/// ISO 32000-2 §9.6.2.1's `/Widths` for a simple font and §9.7.4.3's `/W` and `/DW` for a
/// `CIDFont` — plus §9.8.1's `/MissingWidth`, which is what a simple font's unlisted codes are —
/// gathered over every object the cross-reference table reaches. Sorted rather than keyed by
/// object, because what is being asserted is that the *set of statements* is the same and not
/// that the serializer chose the same numbering.
///
/// **Only a dictionary whose `/Type` is `Font` or `FontDescriptor` is looked at**, because `/W`
/// is not only a `CIDFont`'s: §7.5.8.2 gives a cross-reference stream one too, and the
/// serializer writes a cross-reference stream where a source wrote a table.
///
/// `only` limits the list to the objects it names, for a source some of whose fonts a photographed
/// page or a font redrawn took out of the file with it (`reached_after_photographing`), and for an
/// archive holding fonts written for those (`written_for`).
fn every_stated_width(document: &Document, only: Option<&BTreeSet<u32>>) -> Vec<String> {
    let mut stated = Vec::new();
    for number in document.xref().object_numbers().collect::<Vec<_>>() {
        if only.is_some_and(|only| !only.contains(&number)) {
            continue;
        }
        let object = document.get(document.defined_id(number));
        let Some(dict) = object.as_dict() else {
            continue;
        };
        let kind = document.get_key(dict, "Type");
        let kind = kind.as_name().map(|name| name.as_bytes().to_vec());
        if !matches!(kind.as_deref(), Some(b"Font" | b"FontDescriptor")) {
            continue;
        }
        for key in ["Widths", "W", "DW", "DW2", "W2", "MissingWidth"] {
            let value = document.get_key(dict, key);
            if !value.is_null() {
                let mut value = by_value(document.resolve(&value));
                // Table 109 assigns no code to entries past LastChar. The length remedy can
                // remove that ignored tail; every width that positions a glyph still binds.
                if key == "Widths"
                    && let Object::Array(items) = &mut value
                    && let (Some(first), Some(last)) = (
                        document.get_key(dict, "FirstChar").as_integer(),
                        document.get_key(dict, "LastChar").as_integer(),
                    )
                    && let Some(count) = last.checked_sub(first).and_then(|n| n.checked_add(1))
                    && let Ok(count) = usize::try_from(count)
                {
                    let mut kept = items.to_vec();
                    kept.truncate(count);
                    *items = kept.into();
                }
                // §9.7.4.3's `/W` is a list of independent statements, each one CID range's
                // widths, so it is compared statement by statement: a CID the conversion gives a
                // width of its own (`doc/adr/2622`) adds one and moves none.
                if key == "W"
                    && let Object::Array(items) = &value
                {
                    stated.extend(width_statements(items));
                } else {
                    stated.push(format!("{key}={value:?}"));
                }
            }
        }
    }
    stated.sort_unstable();
    stated
}

/// `width` with every integer outside 32 bits as the real of its value, in the spelling part 2's
/// section 6.1.13 leaves it (ADR 10628): the number is the same one, and no text moves.
fn by_value(width: Object) -> Object {
    match width {
        Object::Integer(stated) if i32::try_from(stated).is_err() =>
        {
            #[expect(
                clippy::cast_precision_loss,
                reason = "both sides of the comparison are rounded the same way"
            )]
            Object::Real(stated as f64)
        }
        Object::Array(items) => Object::Array(
            items
                .iter()
                .cloned()
                .map(by_value)
                .collect::<Vec<_>>()
                .into(),
        ),
        other => other,
    }
}

/// The statements of one `/W` array (ISO 32000-2 §9.7.4.3): `c [w1 … wn]` or `c_first c_last w`,
/// each written on its own; an incomplete tail is kept as one statement, so it still binds.
fn width_statements(items: &[Object]) -> Vec<String> {
    let mut statements = Vec::new();
    let mut rest = items;
    while !rest.is_empty() {
        let length = match rest.get(1) {
            Some(Object::Array(_)) => 2,
            _ => 3.min(rest.len()),
        };
        let (statement, after) = rest.split_at(length);
        statements.push(format!("W={statement:?}"));
        rest = after;
    }
    statements
}

/// How many `Type0` fonts `document` holds whose `/Encoding` is an embedded `CMap` stream
/// (ISO 32000-2 §9.7.5.3) rather than a predefined name, among those `beside` does not name.
fn embedded_encodings(document: &Document, beside: &BTreeSet<u32>) -> usize {
    document
        .xref()
        .object_numbers()
        .collect::<Vec<_>>()
        .into_iter()
        .filter(|number| !beside.contains(number))
        .filter(|number| {
            let object = document.get(pdf_syntax::ObjectId::new(*number, 0));
            object.as_dict().is_some_and(|dict| {
                document
                    .get_key(dict, "Subtype")
                    .as_name()
                    .map(|name| name.as_bytes().to_vec())
                    == Some(b"Type0".to_vec())
                    && matches!(
                        document.resolve(&document.get_key(dict, "Encoding")),
                        Object::Stream(_)
                    )
            })
        })
        .count()
}

/// The objects of the fonts `redrawn` names that hold widths or an encoding in the archive: each
/// one's `Type0` dictionary, its `CIDFont` and its descriptor, which §9.7.4, §9.7.6.1 and §9.8 have
/// carry the name the report gives it.
fn written_for(held: &Document, redrawn: &[RedrawnFont]) -> BTreeSet<u32> {
    let named = |name: &[u8]| {
        redrawn.iter().any(|font| {
            name.strip_prefix(font.written.as_bytes())
                .is_some_and(|rest| rest.is_empty() || rest.starts_with(b"-"))
        })
    };
    held.xref()
        .object_numbers()
        .filter(|&number| {
            let object = held.get(held.defined_id(number));
            object.as_dict().is_some_and(|dict| {
                ["BaseFont", "FontName"].iter().any(|key| {
                    held.get_key(dict, key)
                        .as_name()
                        .is_some_and(|name| named(name.as_bytes()))
                })
            })
        })
        .collect()
}

/// The fonts that hold the text laid invisible under a page's picture (ADR 9981), by the name their
/// descriptor carries.
fn under_a_picture(held: &Document) -> BTreeSet<u32> {
    held.xref()
        .object_numbers()
        .filter(|&number| {
            let object = held.get(held.defined_id(number));
            object.as_dict().is_some_and(|dict| {
                held.get_key(dict, "FontDescriptor")
                    .as_dict()
                    .is_some_and(|descriptor| {
                        held.get_key(descriptor, "FontName")
                            .as_name()
                            .is_some_and(|name| name.as_bytes() == b"TextUnderThePicture")
                    })
            })
        })
        .collect()
}

/// Property 3 for one converted document: every width the source states is still stated, and
/// the only additions are the `/Widths` of fonts the report says were given a descriptor.
fn no_width_is_rewritten(kept: &[u8], output: Vec<u8>, report: &Converted, path: &Path) {
    let held = Document::open_with_limits(output, Limits::DEFAULT)
        .expect("the converted document re-opens");
    let source =
        Document::open_with_limits(kept.to_vec(), Limits::DEFAULT).expect("the source re-opens");
    let described = report
        .conversion
        .substituted
        .iter()
        .filter(|font| font.described.is_some_and(Described::wrote_widths))
        .count();
    let photographed: Vec<usize> = report
        .conversion
        .photographed
        .iter()
        .map(|page| page.page.saturating_sub(1))
        .collect();
    // A page photographed as the window draws it (`doc/adr/2516`) keeps neither its content nor its
    // resources, and a font entry no content stream names that section 6.2.2's exemption removed
    // (ADR 3410) is not in the file either, so a font only those reached leaves the file; every
    // other width binds. A font redrawn (ADR 9901) leaves the same way, and the one written for it
    // states its widths under CIDs of its own: that those place the text where the source's do is
    // held by the drawing the conversion compares before it takes the font.
    let removed: Vec<(pdf_syntax::ObjectId, String, bool)> = report
        .conversion
        .removed_unreferenced_resources
        .iter()
        .filter_map(|entry| removed_font_entry(entry))
        .collect();
    let fonts = &report.conversion.redrawn.fonts;
    let redrawn: BTreeSet<pdf_syntax::ObjectId> =
        fonts.iter().filter_map(|font| font.object).collect();
    let reached = (!photographed.is_empty() || !removed.is_empty() || !redrawn.is_empty())
        .then(|| reached_after_photographing(&source, &photographed, &removed, &redrawn));
    let mut written = written_for(&held, fonts);
    // A picture's text lies in a font of its own, whose widths place each character where the
    // page showed it and move nothing the source wrote.
    if !photographed.is_empty() {
        written.extend(under_a_picture(&held));
    }
    let beside: BTreeSet<u32> = held
        .xref()
        .object_numbers()
        .filter(|number| !written.contains(number))
        .collect();
    let added = added_statements(
        &every_stated_width(&source, reached.as_ref()),
        &every_stated_width(&held, Some(&beside)),
    )
    .unwrap_or_else(|| {
        panic!(
            "{}: a width the file states was rewritten, which moves the text",
            path.display()
        )
    });
    // A `Type0` font whose shown CID 0 is sent to a fresh CID gains an embedded `CMap` and one
    // `/W` statement, that CID's (`doc/adr/2622`).
    let left = redrawn.iter().map(|id| id.number).collect();
    let fresh =
        embedded_encodings(&held, &written).saturating_sub(embedded_encodings(&source, &left));
    let (simple, composite): (Vec<_>, Vec<_>) =
        added.iter().partition(|it| it.starts_with("Widths="));
    assert!(
        simple.len() <= described
            && composite.len() <= fresh
            && composite.iter().all(|it| it.starts_with("W=")),
        "{}: widths were added beyond the {described} described font(s) and the {fresh} fresh \
         CID(s): {added:?}",
        path.display()
    );
}

/// A `/Font` entry the report says section 6.2.2's exemption removed — `/F1 in object 6 0, its
/// /Font dictionary`, or with no category where the object is the font resource dictionary itself
/// — as the object it was written in, the entry's name, and whether that object is the font
/// resource dictionary itself.
fn removed_font_entry(entry: &str) -> Option<(pdf_syntax::ObjectId, String, bool)> {
    let (name, rest) = entry.strip_prefix('/')?.split_once(" in object ")?;
    let (place, category) = match rest.split_once(", its /") {
        Some((place, category)) => (place, Some(category)),
        None => (rest, None),
    };
    if category.is_some_and(|category| category != "Font dictionary") {
        return None;
    }
    let (number, generation) = place.split_once(' ')?;
    Some((
        pdf_syntax::ObjectId::new(number.parse().ok()?, generation.parse().ok()?),
        name.to_owned(),
        category.is_none(),
    ))
}

/// Removes the entry `name` from every `/Font` dictionary written directly inside `value`, and
/// from `value` itself where it is the font resource dictionary.
fn without_font_entry(value: &mut Object, name: &str, itself: bool) {
    let Object::Dictionary(dict) = value else {
        return;
    };
    if itself {
        dict.remove(name);
    }
    let inner: Vec<(pdf_syntax::Name, Object)> = dict
        .iter()
        .filter(|(_, value)| matches!(value, Object::Dictionary(_)))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    for (key, mut value) in inner {
        let font = key.as_bytes() == b"Font";
        without_font_entry(&mut value, name, font);
        dict.insert(key, value);
    }
}

/// The object numbers the source's catalog and information dictionary lead to once the pages at
/// `photographed` (from zero) have lost the keys the converter takes from a photographed page, and
/// the `removed` font entries are gone, and so are the fonts
/// `redrawn` names, with whatever only they reach.
///
/// An explicit stack, each object read once, because the graph is the file's to shape.
fn reached_after_photographing(
    source: &Document,
    photographed: &[usize],
    removed: &[(pdf_syntax::ObjectId, String, bool)],
    redrawn: &BTreeSet<pdf_syntax::ObjectId>,
) -> BTreeSet<u32> {
    let pages = Pages::new(source);
    let taken: BTreeSet<pdf_syntax::ObjectId> = photographed
        .iter()
        .filter_map(|&index| pages.get(index)?.id)
        .collect();
    let mut pending: Vec<Object> = ["Root", "Info"]
        .into_iter()
        .filter_map(|key| source.trailer().get(key).cloned())
        .collect();
    let mut seen = BTreeSet::new();
    while let Some(object) = pending.pop() {
        match object {
            Object::Reference(id) => {
                if redrawn.contains(&id) || !seen.insert(id) {
                    continue;
                }
                let mut value = source.get(id);
                if taken.contains(&id)
                    && let Object::Dictionary(page) = &mut value
                {
                    for key in ["Contents", "Resources", "Group"] {
                        page.remove(key);
                    }
                }
                for (_, name, itself) in removed.iter().filter(|(at, ..)| *at == id) {
                    without_font_entry(&mut value, name, *itself);
                }
                pending.push(value);
            }
            Object::Dictionary(dict) => pending.extend(dict.iter().map(|(_, value)| value.clone())),
            Object::Array(items) => pending.extend(items.iter().cloned()),
            Object::Stream(stream) => pending.push(Object::Dictionary(stream.dict.clone())),
            _ => {}
        }
    }
    seen.into_iter().map(|id| id.number).collect()
}

/// What `after` states beyond `before`, or `None` where `after` lost one of `before`'s statements.
///
/// Both lists are sorted, so this is one merge.
fn added_statements(before: &[String], after: &[String]) -> Option<Vec<String>> {
    let mut added = Vec::new();
    let mut from = before.iter().peekable();
    for statement in after {
        if from.peek() == Some(&statement) {
            from.next();
        } else {
            added.push(statement.clone());
        }
    }
    from.next().is_none().then_some(added)
}

impl Tally {
    /// Counts what stopped one refused conversion, and — at the font site — why.
    fn note_refusals(&mut self, conversion: &pdf_archive_convert::Conversion, path: &Path) {
        for decided in &conversion.decided {
            if matches!(
                decided.decision,
                Decision::Refused(_) | Decision::Unauthorised { .. }
            ) {
                let seen = self.refusals.entry(decided.requirement).or_default();
                *seen = seen.saturating_add(1);
            }
            if decided.requirement == FONT_SITE
                && let Decision::Refused(because) = &decided.decision
            {
                self.font_refusals
                    .entry(because.sentence())
                    .or_default()
                    .push(named(path));
            }
        }
    }

    /// Counts how each of one conversion's external streams named its data.
    fn note_tolerated(&mut self, report: &Converted) {
        for decided in &report.conversion.decided {
            if let Some(tolerated) = &decided.tolerated {
                let (documents, wholly) = self.tolerated.entry(decided.requirement).or_default();
                *documents = documents.saturating_add(1);
                if tolerated.wholly {
                    *wholly = wholly.saturating_add(1);
                }
            }
        }
    }

    fn note_external(&mut self, report: &Converted) {
        for stream in &report.conversion.external_data {
            let seen = self.external.entry(how_it_names(&stream.data)).or_default();
            *seen = seen.saturating_add(1);
        }
    }
}

/// A corpus document's own file name, which is what names it in the sweep's own output.
fn named(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// As much of a refusal's sentence as ranks it, which is its first clause.
///
/// The sentences are paragraphs, because each one has to tell the person holding the document
/// what to do next; what ranks them is the fact they open with.
fn first_clause(sentence: &str) -> String {
    let cut = sentence.find(". ").unwrap_or(sentence.len()).min(160);
    sentence.chars().take(cut).collect()
}

/// How one stream says where its data is, in the words the census counts.
fn how_it_names(data: &ExternalData) -> &'static str {
    match data {
        ExternalData::Named {
            components,
            absolute,
            ..
        } if a_plain_name(components, *absolute) => {
            "a plain file name, which this program's own rule would read"
        }
        ExternalData::Named { .. } => {
            "a file specification of more than one component, or an absolute one"
        }
        ExternalData::AtUrl(_) => "a URL",
        ExternalData::NoneNamed => "no file at all, so the keys alone go",
        ExternalData::Unreadable => "a file specification this reader cannot read",
    }
}

/// `doc/adr/1155`'s rule, as a caller of this library applies it.
///
/// One path component and nothing else, so `../secrets`, `/etc/passwd` and a drive-relative name
/// are refused by the same check. The census asks it because *which form the world's producers
/// used* is what decides whether the built resolution reaches any of them; the rule itself is the
/// caller's, which is why it is stated at a caller rather than inside the conversion.
fn a_plain_name(components: &[Vec<u8>], absolute: bool) -> bool {
    !absolute
        && matches!(components, [single]
            if !single.is_empty() && single != b"." && single != b"..")
}

/// Converts every corpus document under `part` to `target` and states the three properties.
fn sweep(root: &Path, part: &str, target: Target, authorised: Authorisations) -> Tally {
    let mut tally = Tally::default();
    for path in documents(root, part) {
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        let Ok(document) = Document::open_with_limits(bytes.clone(), Limits::DEFAULT) else {
            tally.unreadable = tally.unreadable.saturating_add(1);
            continue;
        };
        let conformed = pdf_archive::check(&document, target).verdict() == Verdict::Conforms;
        drop(document);

        let kept = bytes.clone();
        let sinks = MemorySinks::new();
        let report = pdf_archive_convert::convert(
            &ArchivePlan {
                source: 0,
                names: "out.pdf".parse().expect("a pattern"),
                target,
                authorised,
                profile: None,
                press: None,
                substitute_fonts: true,
                supplied_fonts: BTreeMap::new(),
                cjk_pack: pack_from_environment(),
                lgc_pack: None,
                departures: Vec::new(),
                claim_conformance: false,
                forms: FormAnswers::default(),
                derivations: Vec::new(),
                supplies: Vec::new(),
                preservations: Vec::new(),
                annotation_flags: None,
                stopped: pdf_archive_convert::SiteAnswers::default(),
                resolutions: Vec::new(),
                tool_outputs: ToolOutputs::new(),
                external_data: BTreeMap::new(),
                clock: pdf_archive_convert::Clock::System,
                source_modified: None,
                envelope: None,
            },
            &[&Source::new(bytes)],
            &sinks,
            &Policy::default(),
            &Budget::default(),
        );
        // Property 2: a conversion refuses by name or writes a file. An `Err` here is this verb
        // failing to read a document the line above read.
        let report = report.unwrap_or_else(|refusal| {
            panic!(
                "{}: the conversion errored rather than refusing: {refusal}",
                path.display()
            )
        });
        let output = sinks.into_outputs().pop().map(|(_, bytes)| bytes);

        match (conformed, output) {
            // Property 1, both halves: nothing was decided, and what came out still conforms.
            (true, Some(output)) => {
                tally.conforming = tally.conforming.saturating_add(1);
                let conversion = &report.conversion;
                assert!(
                    conversion.decided.is_empty(),
                    "{}: already conforming, and the converter decided {:?}",
                    path.display(),
                    conversion.decided
                );
                let held = Document::open_with_limits(output, Limits::DEFAULT)
                    .expect("the converted document re-opens");
                assert_eq!(
                    pdf_archive::check(&held, target).verdict(),
                    Verdict::Conforms,
                    "{}: conformed before the conversion and not after",
                    path.display()
                );
                tally.stayed = tally.stayed.saturating_add(1);
            }
            (true, None) => panic!(
                "{}: conformed already and no file was written",
                path.display()
            ),
            (false, Some(output)) => {
                // **Property 3: no glyph moves.** `doc/pdf-a-conversion-limits.md` section 4.9
                // sets out three ways to make a font dictionary's widths agree with its
                // program's and calls the third — restating the dictionary — *never*, because
                // ISO 32000-2 §9.2.4 makes those numbers what positions the glyphs. A converter
                // that took it would move every line of every page it touched, and nothing in
                // the report would say so. So it is checked where it can be checked absolutely:
                // every width every font in the output states is the width the source stated.
                // The one addition is the `/Widths` a standard font stating none is given with its
                // descriptor, which Table 109 obliges and which states the advances it was already
                // laid out by — proved code by code before it is written (`doc/adr/2146`) — so it
                // is counted against the fonts the report says were described, and nothing else
                // may be added.
                no_width_is_rewritten(&kept, output, &report, &path);
                tally.converted = tally.converted.saturating_add(1);
            }
            (false, None) => {
                tally.refused = tally.refused.saturating_add(1);
                let conversion = &report.conversion;
                tally.note_refusals(conversion, &path);
            }
        }
        tally.note_tolerated(&report);
        tally.note_external(&report);
    }
    tally
}

/// An object is defined at the generation its `obj` line states (ISO 32000-2 section 7.3.10), which is
/// not always 0, and a width stated there is compared like any other.
#[test]
fn a_width_stated_at_a_later_generation_is_compared() {
    let document = Document::open(
        b"%PDF-1.7\n1 0 obj\n<< /Type /Catalog >>\nendobj\n\
          3 2 obj\n<< /Type /FontDescriptor /MissingWidth 250 >>\nendobj\n\
          trailer\n<< /Root 1 0 R >>\n%%EOF\n"
            .to_vec(),
    )
    .expect("the file opens");
    assert_eq!(
        every_stated_width(&document, None),
        ["MissingWidth=Integer(250)"]
    );
}

#[test]
#[ignore = "needs doc/veraPDF-corpus, which is 239 MB and not part of a checkout"]
fn a_conforming_document_stays_conforming_and_nothing_errors() {
    only_the_faces_this_program_ships();
    println!("{}", pack_line());
    let Some(root) = corpus() else {
        println!("doc/veraPDF-corpus is not here; nothing to sweep");
        return;
    };
    let mut converted = 0_usize;
    let nothing_authorised = Authorisations::default();
    let everything = authorise_everything();
    for (part, target) in TARGETS {
        // Two runs, because they answer different questions. The default one is what a person who
        // types the command and answers nothing gets; the authorised one is what this converter
        // can reach, and only its refusals rank a *gap*.
        let plain = sweep(&root, part, target, nothing_authorised);
        let tally = sweep(&root, part, target, everything);
        println!(
            "archive {target}: {} conforming, {} of them still conforming after the conversion; \
             {} failing documents converted, {} refused by name, {} unreadable",
            tally.conforming, tally.stayed, tally.converted, tally.refused, tally.unreadable
        );
        println!(
            "    answering nothing, which is what a user gets by default: {} converted, \
             {} refused",
            plain.converted, plain.refused
        );
        assert_eq!(
            plain.conforming, plain.stayed,
            "a conforming document stays conforming when no loss is authorised either"
        );
        assert_eq!(
            tally.conforming, tally.stayed,
            "every document that conformed before the conversion conforms after it"
        );
        let mut ranked: Vec<_> = tally.refusals.iter().collect();
        ranked.sort_by_key(|(id, count)| (std::cmp::Reverse(**count), **id));
        for (id, count) in ranked.iter().take(MOST_REFUSED) {
            println!("    {count:>4} refused on {id}");
        }
        for (why, documents) in &tally.font_refusals {
            println!(
                "    {:>4} refused at {FONT_SITE}, each because {}",
                documents.len(),
                first_clause(why)
            );
            println!("         {}", documents.join(", "));
        }
        for (id, (documents, wholly)) in &tally.tolerated {
            println!(
                "    {documents:>4} decided over a finding tolerated elsewhere on {id}, {wholly} \
                 of them at every place"
            );
        }
        for (form, count) in &tally.external {
            println!("    {count:>4} stream(s) keep their data outside the file, named as {form}");
        }
        converted = converted.saturating_add(tally.converted);
    }
    assert!(
        converted > 0,
        "the corpus holds documents these rewrites fix, and none was fixed"
    );
}

/// One refused document under one shipped profile: each requirement that stopped it, and why.
#[derive(Debug)]
struct Stopped {
    /// The document's own file name.
    document: String,
    /// Each requirement refused, with the kind of *no* and the first clause of its sentence.
    at: Vec<(&'static str, &'static str, String)>,
}

/// What one shipped profile reached at one target.
#[derive(Debug, Default)]
struct UnderProfile {
    /// Documents the validator found failing that converted under the profile.
    converted: usize,
    /// Documents the validator found conforming, which convert by property 1.
    conforming: usize,
    /// Documents this tree does not open at all.
    unreadable: usize,
    /// Every refused document, with what refused it.
    stopped: Vec<Stopped>,
    /// Every document the verb refused as a source rather than converting or refusing a
    /// requirement, or panicked on, with what it said.
    ///
    /// Property 2's population, collected rather than raised at the first, so that a sweep over
    /// files nobody here chose names every one: the veraPDF census asserts it empty; the census of
    /// the other corpora prints it, a `crate::Refusal` as the verb declining the source — a file
    /// only this reader's recovery reads, which a profile answers by authorising
    /// `recovered-structure` where the rebuild accepts it (ADR 2502) — and a panic as a defect
    /// (trap 5).
    failed: Vec<(String, String)>,
}

/// The kind of *no* a refused decision is, in the report's own words.
fn kind_of_no(decision: &Decision) -> Option<(&'static str, String)> {
    match decision {
        Decision::Refused(because) => Some((because.word(), first_clause(because.sentence()))),
        Decision::Unauthorised { losses, .. } => Some(("unauthorised", losses.words())),
        _ => None,
    }
}

/// What one document came to under one profile.
enum Outcome {
    /// It does not open.
    Unreadable,
    /// A file was written; `true` where the source already conformed.
    Written(bool),
    /// It was refused, and by what.
    Stopped(Stopped),
    /// The verb declined the source, or panicked, which property 2 says it may not.
    Failed(String, String),
}

/// The plan a window folds one profile's contribution into (`viewer_host::archiving`) and, where
/// given, the operator's press profile.
fn plan_under(
    target: Target,
    contribution: &pdf_archive_convert::profiles::Contribution,
    press: Option<&std::sync::Arc<[u8]>>,
) -> ArchivePlan {
    ArchivePlan {
        source: 0,
        names: "out.pdf".parse().expect("a pattern"),
        target,
        authorised: contribution.authorised,
        profile: press.cloned(),
        // A census converts under the shipped profiles alone, so no operator's press is configured.
        press: None,
        substitute_fonts: true,
        supplied_fonts: BTreeMap::new(),
        cjk_pack: pack_from_environment(),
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
    }
}

/// One document converted to `target` under one profile's contribution and, where given, the
/// operator's press profile.
fn convert_under(
    path: &Path,
    target: Target,
    contribution: &pdf_archive_convert::profiles::Contribution,
    press: Option<&std::sync::Arc<[u8]>>,
    kept: Option<Kept<'_>>,
) -> Outcome {
    let Ok(bytes) = std::fs::read(path) else {
        return Outcome::Unreadable;
    };
    let Ok(document) = Document::open_with_limits(bytes.clone(), Limits::DEFAULT) else {
        return Outcome::Unreadable;
    };
    let conformed = pdf_archive::check(&document, target).verdict() == Verdict::Conforms;
    drop(document);
    let sinks = MemorySinks::new();
    let report = pdf_archive_convert::convert(
        &plan_under(target, contribution, press),
        &[&Source::new(bytes)],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    );
    let report = match report {
        Ok(report) => report,
        Err(refusal) => {
            return Outcome::Failed(named(path), format!("the source is refused: {refusal}"));
        }
    };
    if let Some((_, written)) = sinks.into_outputs().pop() {
        if let Some(kept) = kept {
            kept.keep(path, &written, &report.conversion);
        }
        return Outcome::Written(conformed);
    }
    let conversion = &report.conversion;
    let mut at: Vec<_> = conversion
        .decided
        .iter()
        .filter_map(|decided| {
            kind_of_no(&decided.decision).map(|(kind, why)| (decided.requirement, kind, why))
        })
        .collect();
    // A signed source is refused by the signature decision, which is not a row of `decided`: the
    // verb gives it a sentence of its own (`--authorise signature-assertion` allows it), and the
    // census counts that sentence rather than a refusal with none (trap 5).
    if at.is_empty()
        && let Some(signed) = &conversion.signatures
        && let Some((kind, why)) = kind_of_no(&signed.decision)
    {
        at.push(("signatures/signature-assertion", kind, why));
    }
    // A conversion whose every decision was carried out and whose output the validator still
    // fails is refused by the second verdict (`doc/adr/0947`), which names the requirement.
    if at.is_empty()
        && let Some(achieved) = &conversion.achieved
    {
        let mut named: Vec<&'static str> = achieved
            .still_failing
            .iter()
            .chain(&achieved.regressions)
            .copied()
            .collect();
        named.sort_unstable();
        named.dedup();
        for requirement in named {
            at.push((
                requirement,
                "output-fails",
                "the output is held to the target again and still fails it".to_owned(),
            ));
        }
    }
    Outcome::Stopped(Stopped {
        document: named(path),
        at,
    })
}

/// Converts every document in `paths` to `target` under one shipped profile, folded into the
/// plan the way a window folds it (`viewer_host::archiving`), and lists every refusal.
///
/// The documents are converted in parallel and folded in their sorted order, so the census reads
/// the same whatever the thread count; a panic is caught per document and becomes a row of
/// [`UnderProfile::failed`] rather than ending the sweep.
fn sweep_under(
    paths: &[PathBuf],
    target: Target,
    shipped: &pdf_archive_convert::profiles::Shipped,
    press: Option<&std::sync::Arc<[u8]>>,
    kept: Option<Kept<'_>>,
) -> UnderProfile {
    let contribution = pdf_archive_convert::profiles::Contribution::read(shipped.text, target)
        .expect("a shipped profile reads for every target");
    // Each document on a thread of its own rather than as an item of the pool's `par_iter`: a pool
    // thread waiting on a document's nested work (a JPEG decode, a render's strips) would run the
    // next document on top of it, and the interpreter's depth bound counts one per stack (ADR 3941,
    // ADR 4251).
    let outcomes: Vec<Outcome> = pdf_model::own_threads::map(
        paths,
        rayon::current_num_threads(),
        || (),
        |(), _, path| {
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                convert_under(path, target, &contribution, press, kept)
            }))
            .unwrap_or_else(|panic| {
                let said = panic
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| panic.downcast_ref::<&str>().map(|text| (*text).to_owned()))
                    .unwrap_or_default();
                Outcome::Failed(named(path), format!("PANICKED: {}", first_clause(&said)))
            })
        },
    )
    .expect("the walk's threads start");
    let mut census = UnderProfile::default();
    for outcome in outcomes {
        match outcome {
            Outcome::Unreadable => census.unreadable = census.unreadable.saturating_add(1),
            Outcome::Written(true) => census.conforming = census.conforming.saturating_add(1),
            Outcome::Written(false) => census.converted = census.converted.saturating_add(1),
            Outcome::Stopped(stopped) => census.stopped.push(stopped),
            Outcome::Failed(document, said) => census.failed.push((document, said)),
        }
    }
    census
}

/// The one composite font a witness's page shows, loaded as this reader loads it.
fn the_composite_font(document: &Document) -> pdf_font::LoadedFont {
    let mut fonts = document.xref().object_numbers().filter_map(|number| {
        let object = document.get(document.defined_id(number));
        let dict = object.as_dict()?.clone();
        let subtype = document.get_key(&dict, "Subtype");
        (subtype.as_name()?.as_bytes() == b"Type0").then_some(dict)
    });
    let dict = fonts.next().expect("the witness shows a composite font");
    assert!(
        fonts.next().is_none(),
        "the witness shows one composite font"
    );
    pdf_font::LoadedFont::load(document, &dict, "witness").expect("the font loads")
}

/// The one `/FontFile2` program a witness embeds, decoded, and the `/FontName` its descriptor
/// states.
fn the_true_type_program(document: &Document) -> Option<(Vec<u8>, String)> {
    document.xref().object_numbers().find_map(|number| {
        let object = document.get(document.defined_id(number));
        let descriptor = object.as_dict()?;
        let Object::Stream(program) = document.get_key(descriptor, "FontFile2") else {
            return None;
        };
        let name = document.get_key(descriptor, "FontName");
        let name = String::from_utf8_lossy(name.as_name()?.as_bytes()).into_owned();
        Some((document.decoded_stream_data(&program)?.to_vec(), name))
    })
}

/// An sfnt's tables by tag, `head`'s `checkSumAdjustment` read as zero: what a face *is*, apart
/// from the directory and the checksums a rebuilt file states afresh.
fn tables_of(program: &[u8]) -> BTreeMap<[u8; 4], Vec<u8>> {
    let bytes = |at: usize, width: usize| {
        program
            .get(at..at.saturating_add(width))
            .expect("the directory is inside the program")
    };
    let field = |at: usize, width: usize| {
        bytes(at, width)
            .iter()
            .fold(0_usize, |value, byte| value << 8 | usize::from(*byte))
    };
    (0..field(4, 2))
        .map(|index| {
            let entry = index.saturating_mul(16).saturating_add(12);
            let tag: [u8; 4] = bytes(entry, 4).try_into().expect("four bytes");
            let at = field(entry.saturating_add(8), 4);
            let mut data = bytes(at, field(entry.saturating_add(12), 4)).to_vec();
            if &tag == b"head" {
                data[8..12].fill(0);
            }
            (tag, data)
        })
        .collect()
}

/// **A composite font refiled by re-keying its CIDs, or by writing its face out of a collection,
/// draws every code as the source drew it** (ADRs 2342, 2343).
///
/// The three witnesses `doc/history/1746` left refused: `bug1186827`, a `CIDFontType2` over a
/// name-keyed CFF whose `/CIDToGIDMap` is a stream, and `issue13193` and `issue9262_reduced`, each
/// a `ttcf` collection under `/FontFile2`. For every code of the `Identity-H` codespace the
/// output's font reaches the same glyph index, at the same advance, with the same outline as the
/// source's — the whole codespace and not only the codes a page shows, because the re-keying is
/// of the font and not of one page's text. A collection's faces can share their outlines
/// (`Cambria` and `CambriaMath` do), so the face written out is also held table by table to the
/// face this reader chose from the source (ADR 0141), and each code's advance in the program to
/// the source's.
#[test]
#[ignore = "needs doc/pdf.js, which is not part of a checkout"]
fn a_refiled_composite_font_draws_every_code_as_its_source_did() {
    only_the_faces_this_program_ships();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/pdf.js/test/pdfs");
    if !root.is_dir() {
        println!("doc/pdf.js is not here; nothing to compare");
        return;
    }
    let shipped =
        pdf_archive_convert::profiles::named("at-least-a-scan").expect("a shipped profile");
    for name in ["bug1186827", "issue13193", "issue9262_reduced"] {
        let bytes = std::fs::read(root.join(format!("{name}.pdf"))).expect("the witness reads");
        let source = Document::open_with_limits(bytes.clone(), Limits::DEFAULT).expect("opens");
        let before = the_composite_font(&source);
        for target in REAL_TARGETS {
            let contribution =
                pdf_archive_convert::profiles::Contribution::read(shipped.text, target)
                    .expect("a shipped profile reads for every target");
            let sinks = MemorySinks::new();
            pdf_archive_convert::convert(
                &plan_under(target, &contribution, None),
                &[&Source::new(bytes.clone())],
                &sinks,
                &Policy::default(),
                &Budget::default(),
            )
            .expect("the conversion applies");
            let (_, output) = sinks
                .into_outputs()
                .pop()
                .unwrap_or_else(|| panic!("{name} converts to {target}"));
            let output = Document::open_with_limits(output, Limits::DEFAULT).expect("opens");
            let after = the_composite_font(&output);
            if let Some((collection, wanted)) = the_true_type_program(&source)
                && collection.starts_with(b"ttcf")
            {
                let (written, _) = the_true_type_program(&output).expect("a FontFile2 is written");
                let chosen = pdf_font::collection::extract(&collection, Some(&wanted))
                    .expect("the source embeds a collection");
                assert_eq!(
                    tables_of(&written),
                    tables_of(&chosen),
                    "{name} at {target}: the program written is not the face this reader draws"
                );
            }
            for value in 0..=u16::MAX {
                let bytes = value.to_be_bytes();
                let (was, is) = (before.decode(&bytes), after.decode(&bytes));
                assert_eq!(was.len(), 1, "{name}: code {value} is one code");
                assert_eq!(is.len(), 1, "{name} at {target}: code {value} is one code");
                let (was, is) = (was[0], is[0]);
                assert_eq!(
                    before.glyph_index(was),
                    after.glyph_index(is),
                    "{name} at {target}: code {value} reaches another glyph"
                );
                assert_eq!(
                    before.advance(was).to_bits(),
                    after.advance(is).to_bits(),
                    "{name} at {target}: code {value} advances by another width"
                );
                assert_eq!(
                    before.program_advance(was).map(f32::to_bits),
                    after.program_advance(is).map(f32::to_bits),
                    "{name} at {target}: code {value} has another advance in the program"
                );
                assert_eq!(
                    before.outline(was).map(|path| path.commands().to_vec()),
                    after.outline(is).map(|path| path.commands().to_vec()),
                    "{name} at {target}: code {value} draws another outline"
                );
            }
        }
    }
}

/// Converts every document under `part` to `target` under one shipped profile.
fn profile_sweep(
    root: &Path,
    part: &str,
    target: Target,
    shipped: &pdf_archive_convert::profiles::Shipped,
) -> UnderProfile {
    sweep_under(&documents(root, part), target, shipped, None, None)
}

/// Prints one census: its counts, then every refusing requirement by how many documents it
/// stopped, with their names.
fn print_refusals(label: &str, census: &UnderProfile) {
    println!(
        "{label}: {} failing documents converted, {} conforming, {} refused, {} unreadable",
        census.converted,
        census.conforming,
        census.stopped.len(),
        census.unreadable
    );
    let mut by_reason: BTreeMap<(&str, &str, &str), Vec<&str>> = BTreeMap::new();
    for stopped in &census.stopped {
        for (site, kind, why) in &stopped.at {
            by_reason
                .entry((site, kind, why.as_str()))
                .or_default()
                .push(&stopped.document);
        }
        if stopped.at.is_empty() {
            by_reason
                .entry(("-", "no-decision", "-"))
                .or_default()
                .push(&stopped.document);
        }
    }
    let mut ranked: Vec<_> = by_reason.into_iter().collect();
    ranked.sort_by_key(|(key, documents)| (std::cmp::Reverse(documents.len()), *key));
    for ((site, kind, why), documents) in ranked {
        println!("    {:>4} {kind:<14} {site}: {why}", documents.len());
        println!("         {}", documents.join(", "));
    }
    for (document, said) in &census.failed {
        println!("    {document}: {said}");
    }
}

/// **Every refusal the corpus still meets under the two shipped lower-bound profiles, by site and
/// reason** (`doc/todo/72`). The owner's rule is that every viewable document converts under a
/// profile; the sweep above authorises every loss and supplies nothing, so it ranks neither
/// profile's own answer. This lists, per profile and target, each requirement that refused a
/// document, the kind of *no* and the sentence's first clause, and the documents it stopped —
/// the population a round classifies into a remedy to build, a refusal the standard forces, and a
/// converter defect.
#[test]
#[ignore = "needs doc/veraPDF-corpus, which is 239 MB and not part of a checkout"]
fn the_shipped_profiles_list_every_refusal_by_site_and_reason() {
    only_the_faces_this_program_ships();
    println!("{}", pack_line());
    let Some(root) = corpus() else {
        println!("doc/veraPDF-corpus is not here; nothing to sweep");
        return;
    };
    for name in ["at-least-a-scan", "as-shown"] {
        let shipped = pdf_archive_convert::profiles::named(name).expect("a shipped profile");
        for (part, target) in TARGETS {
            let census = profile_sweep(&root, part, target, shipped);
            print_refusals(&format!("profile {name} {target}"), &census);
            assert!(
                census.failed.is_empty(),
                "the conversion errored or panicked rather than refusing: {:?}",
                census.failed
            );
        }
    }
}

/// The two targets a document nobody wrote for PDF/A is swept against: each part's lowest level,
/// which is what the printing profile's rule is about.
const REAL_TARGETS: [Target; 2] = [Target::Two(Level::B), Target::Four(Flavour::Plain)];

/// **What real producers' files refuse on under the two shipped profiles** (`doc/todo/72`).
///
/// The veraPDF corpus is files built to fail one clause each; the owner's rule — every viewable
/// document converts at least under the printing profile — is about the files people have. So
/// this sweeps pdf.js's test documents and `doc/corpora`'s four collections at each part's lowest
/// level, and prints what the veraPDF census prints: the counts, and every requirement that
/// refused, with its documents. A document this tree does not open is counted as unreadable — it
/// is not viewable, and no profile answers it; a document the verb declines as a source is printed
/// with the verb's sentence, and one it panics on as `PANICKED`, a converter defect (trap 5,
/// trap 11).
///
/// **Given [`OUTPUTS_VARIABLE`], it keeps every output it writes**, under
/// `<directory>/<profile>/<flavour>/<corpus>/` at the source's own place in its corpus, for
/// `tools/verapdf-census.py` to put through a second validator (`doc/adr/2652`).
#[test]
#[ignore = "needs doc/pdf.js and doc/corpora, which are not part of a checkout"]
fn the_shipped_profiles_list_what_real_producers_files_refuse_on() {
    only_the_faces_this_program_ships();
    sweep_real_producers(&["at-least-a-scan", "as-shown"]);
}

/// **What real producers' files refuse on under the two profiles that state every loss**
/// (`doc/questions/A757`, `doc/adr/2669`): the census above, over the same corpora and targets,
/// for `state-every-loss` and `no-data-loss`. Run once before and once after a change to either
/// profile, the documents that move between the two runs' lists are what the change moved.
#[test]
#[ignore = "needs doc/pdf.js and doc/corpora, which are not part of a checkout"]
fn the_stating_profiles_list_what_real_producers_files_refuse_on() {
    only_the_faces_this_program_ships();
    sweep_real_producers(&["state-every-loss", "no-data-loss"]);
}

/// The census of real producers' files under each named shipped profile, at [`REAL_TARGETS`].
fn sweep_real_producers(names: &[&str]) {
    println!("{}", pack_line());
    let doc = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc");
    let corpora: Vec<(&str, Vec<PathBuf>)> = ["pdf.js", "corpora"]
        .into_iter()
        .map(|name| (name, documents(&doc, name)))
        .filter(|(_, paths)| !paths.is_empty())
        .collect();
    if corpora.is_empty() {
        println!("neither doc/pdf.js nor doc/corpora is here; nothing to sweep");
        return;
    }
    let outputs = outputs_from_environment();
    match &outputs {
        Some(directory) => println!("outputs: kept under {}", directory.display()),
        None => println!("outputs: not kept ({OUTPUTS_VARIABLE} is not set)"),
    }
    for &name in names {
        let shipped = pdf_archive_convert::profiles::named(name).expect("a shipped profile");
        let mut by_part: Vec<Vec<UnderProfile>> = Vec::new();
        for target in REAL_TARGETS {
            let mut censuses = Vec::new();
            for (corpus, paths) in &corpora {
                let corpus_root = doc.join(corpus);
                let into = outputs
                    .as_ref()
                    .map(|root| root.join(name).join(flavour_word(target)).join(corpus));
                let kept = into.as_deref().map(|into| Kept {
                    corpus: &corpus_root,
                    into,
                });
                let census = sweep_under(paths, target, shipped, None, kept);
                print_refusals(&format!("{corpus} profile {name} {target}"), &census);
                censuses.push(census);
            }
            by_part.push(censuses);
        }
        if let [two_b, four] = by_part.as_slice() {
            for (((corpus, _), two_b), four) in corpora.iter().zip(two_b).zip(four) {
                print_either_part(&format!("{corpus} profile {name}"), two_b, four);
            }
        }
    }
}

/// Prints what `--to 2b --or-else-to 4` would write for one corpus under one profile
/// (`doc/adr/2498`): the documents written at 2b, those written at 4 only because 2b refused
/// them, and those both refuse.
fn print_either_part(label: &str, two_b: &UnderProfile, four: &UnderProfile) {
    let refused_at_four: BTreeSet<&str> = four
        .stopped
        .iter()
        .map(|stopped| stopped.document.as_str())
        .collect();
    let (refused_at_both, written_at_four): (Vec<_>, Vec<_>) = two_b
        .stopped
        .iter()
        .map(|stopped| stopped.document.as_str())
        .partition(|document| refused_at_four.contains(document));
    println!(
        "{label} either part: {} written at 2b, {} written at 4 after 2b refused, {} refused at both",
        two_b.converted.saturating_add(two_b.conforming),
        written_at_four.len(),
        refused_at_both.len()
    );
    if !written_at_four.is_empty() {
        println!("         at 4 only: {}", written_at_four.join(", "));
    }
}

/// **What the operator's press profile answers of the colour-family refusals** (`doc/adr/2130`).
///
/// No shipped profile can name a press, so the census above leaves every `DeviceCMYK` beside a
/// destination profile of another family refused. This sweeps the veraPDF corpus under the
/// printing profile with the shipped press profile supplied as `--output-intent-profile` would
/// supply an operator's, and prints the same census: the colour rows it no longer lists are the
/// ones a supply answers, and any it still lists say why not.
#[test]
#[ignore = "needs doc/veraPDF-corpus, which is 239 MB and not part of a checkout"]
fn a_supplied_press_profile_answers_the_colour_family_refusals() {
    only_the_faces_this_program_ships();
    println!("{}", pack_line());
    let Some(root) = corpus() else {
        println!("doc/veraPDF-corpus is not here; nothing to sweep");
        return;
    };
    let press: std::sync::Arc<[u8]> =
        include_bytes!("../../../data/icc/GRACoL2006_Coated1v2.icc")[..].into();
    let shipped =
        pdf_archive_convert::profiles::named("at-least-a-scan").expect("a shipped profile");
    for (part, target) in TARGETS {
        let census = sweep_under(&documents(&root, part), target, shipped, Some(&press), None);
        print_refusals(&format!("press profile at-least-a-scan {target}"), &census);
        assert!(census.failed.is_empty(), "{:?}", census.failed);
    }
}

/// What the preserve/relocation census found at one target.
///
/// **The extension `doc/adr/1123` owes** (trap 8): the appended-page census counted marks kept;
/// this counts *where* they are kept, now that there are two answers. Its calibration is
/// `tests/archive.rs`'s three fixtures — the clean relocation, the extra `Q`, the overlap — each of
/// which plants one of these outcomes and confirms it is named.
#[derive(Debug, Default)]
struct Preserved {
    /// Documents whose forbidden-annotation marks a configured `preserve` had to place somewhere.
    documents: usize,
    /// Marks put back on the producer's own page, where §12.5.5 had them (`doc/adr/1123`).
    relocated: usize,
    /// Marks a refusal sent to an appended page instead (`doc/adr/1099`'s fallback).
    appended: usize,
    /// For each refusal sentence, how many marks it sent to an appended page.
    declined: BTreeMap<String, usize>,
}

/// Preserves every forbidden annotation's marks at `target` and tallies where each ended up.
#[expect(
    clippy::too_many_lines,
    reason = "most of it is the plan, one line to a field, which a reader checks against the report below"
)]
fn preserve_sweep(root: &Path, part: &str, target: Target) -> Preserved {
    let mut census = Preserved::default();
    let sites = [
        "annotations/subtype-defined-in-iso-32000-1",
        "annotations/subtype-defined-in-iso-32000-2",
    ];
    for path in documents(root, part) {
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        if Document::open_with_limits(bytes.clone(), Limits::DEFAULT).is_err() {
            continue;
        }
        let sinks = MemorySinks::new();
        let report = pdf_archive_convert::convert(
            &ArchivePlan {
                source: 0,
                names: "out.pdf".parse().expect("a pattern"),
                target,
                authorised: authorise_everything(),
                profile: None,
                press: None,
                substitute_fonts: true,
                supplied_fonts: BTreeMap::new(),
                cjk_pack: pack_from_environment(),
                lgc_pack: None,
                departures: Vec::new(),
                claim_conformance: false,
                forms: FormAnswers::default(),
                derivations: Vec::new(),
                supplies: Vec::new(),
                annotation_flags: None,
                stopped: pdf_archive_convert::SiteAnswers::default(),
                preservations: sites
                    .iter()
                    .map(|site| Preservation {
                        site: (*site).to_owned(),
                        // The two sites this sweep names are both answered by an appended
                        // page, which is the mechanism it counts.
                        by_page: true,
                        by_attachment: false,
                        discard_undeterminable: false,
                        no_page_carries: pdf_archive_convert::RemedyKind::Stop,
                        draws_documents: true,
                        transfer_evidence: None,
                        keeps_media: false,
                        converts_attached_pdfs: false,
                        unmapped: pdf_archive_convert::Unmapped::Stop,
                        statement: None,
                        keeps_the_claim: false,
                        claim_in_history: false,
                        attaches_the_source: false,
                        unreadable: pdf_archive_convert::RemedyKind::Stop,
                        disagreeing: pdf_archive_convert::RemedyKind::Stop,
                    })
                    .collect(),
                resolutions: Vec::new(),
                tool_outputs: ToolOutputs::new(),
                external_data: BTreeMap::new(),
                clock: pdf_archive_convert::Clock::System,
                source_modified: None,
                envelope: None,
            },
            &[&Source::new(bytes)],
            &sinks,
            &Policy::default(),
            &Budget::default(),
        );
        let report = report.unwrap_or_else(|refusal| {
            panic!(
                "{}: the conversion errored rather than refusing: {refusal}",
                path.display()
            )
        });
        let conversion = &report.conversion;
        let marks: Vec<_> = conversion
            .preserved
            .iter()
            .filter(|row| sites.contains(&row.site))
            .collect();
        if marks.is_empty() {
            continue;
        }
        census.documents = census.documents.saturating_add(1);
        for row in marks {
            // A relocated row declines nothing and carries the on-page placement; a fallback names
            // its refusal. The two are exclusive, which the assertion keeps honest.
            match row.declined {
                None => {
                    assert_eq!(
                        row.placement,
                        PLACEMENT_ON_PAGE,
                        "{}: a mark that declined nothing was not relocated",
                        path.display()
                    );
                    census.relocated = census.relocated.saturating_add(1);
                }
                Some(reason) => {
                    census.appended = census.appended.saturating_add(1);
                    let seen = census.declined.entry(reason.to_owned()).or_default();
                    *seen = seen.saturating_add(1);
                }
            }
        }
    }
    census
}

#[test]
#[ignore = "needs doc/veraPDF-corpus, which is 239 MB and not part of a checkout"]
fn preserving_forbidden_annotations_relocates_where_it_can() {
    only_the_faces_this_program_ships();
    println!("{}", pack_line());
    let Some(root) = corpus() else {
        println!("doc/veraPDF-corpus is not here; nothing to sweep");
        return;
    };
    let mut relocated = 0_usize;
    for (part, target) in TARGETS {
        let census = preserve_sweep(&root, part, target);
        println!(
            "preserve {target}: {} document(s) drive the relocation remedy; {} mark(s) relocated \
             onto the producer's page, {} sent to an appended page",
            census.documents, census.relocated, census.appended
        );
        let mut ranked: Vec<_> = census.declined.iter().collect();
        ranked.sort_by_key(|(reason, count)| (std::cmp::Reverse(**count), (*reason).clone()));
        for (reason, count) in ranked {
            let head: String = reason.chars().take(60).collect();
            println!("    {count:>4} appended, because {head}…");
        }
        relocated = relocated.saturating_add(census.relocated);
    }
    println!("preserve: {relocated} appearance(s) relocated onto their producer's own page in all");
}

/// What the separation-supply census found at one target.
///
/// **A census of its own, for [`preserve_sweep`]'s reason**: the two sweeps above answer what a
/// caller gets with nothing configured and with every *loss* authorised, and a configured remedy is
/// neither. `graphics/separations-of-one-name-agree` is answered by an operator naming which of a
/// colourant's definitions their archive means (`doc/adr/1188`), so what it converts is invisible to
/// a sweep that supplies nothing.
#[derive(Debug, Default)]
struct Agreed {
    /// Documents the supply converted that refused without it.
    converted: usize,
    /// Colourants whose definitions the supply decided, over those documents.
    colourants: usize,
    /// Documents that failed the requirement and still refused with the supply in hand.
    still_refused: usize,
}

/// Converts every document under `part` with the separation supply answered, and tallies it.
fn separation_sweep(root: &Path, part: &str, target: Target, winner: &str) -> Agreed {
    let mut census = Agreed::default();
    let site = "graphics/separations-of-one-name-agree";
    for path in documents(root, part) {
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        let Ok(document) = Document::open_with_limits(bytes.clone(), Limits::DEFAULT) else {
            continue;
        };
        let fails = pdf_archive::check(&document, target)
            .failures()
            .any(|judgement| judgement.id == site);
        drop(document);
        if !fails {
            continue;
        }
        let text = format!("[site.\"{site}\"]\nremedy = \"supply\"\nwinner = \"{winner}\"\n");
        let config = pdf_archive_convert::Configuration::read(&text, target)
            .expect("the configuration reads");
        let sinks = MemorySinks::new();
        let report = pdf_archive_convert::convert(
            &ArchivePlan {
                source: 0,
                names: "out.pdf".parse().expect("a pattern"),
                target,
                authorised: authorise_everything(),
                profile: None,
                press: None,
                substitute_fonts: true,
                supplied_fonts: BTreeMap::new(),
                cjk_pack: pack_from_environment(),
                lgc_pack: None,
                departures: Vec::new(),
                claim_conformance: false,
                forms: FormAnswers::default(),
                derivations: Vec::new(),
                supplies: config.supplies(target),
                preservations: Vec::new(),
                annotation_flags: None,
                stopped: pdf_archive_convert::SiteAnswers::default(),
                resolutions: Vec::new(),
                tool_outputs: ToolOutputs::new(),
                external_data: BTreeMap::new(),
                clock: pdf_archive_convert::Clock::System,
                source_modified: None,
                envelope: None,
            },
            &[&Source::new(bytes)],
            &sinks,
            &Policy::default(),
            &Budget::default(),
        );
        let report = report.unwrap_or_else(|refusal| {
            panic!(
                "{}: the conversion errored rather than refusing: {refusal}",
                path.display()
            )
        });
        let conversion = &report.conversion;
        let decided = conversion
            .decided
            .iter()
            .find(|decided| decided.requirement == site);
        match decided.map(|decided| &decided.decision) {
            Some(Decision::Configured { .. }) => {
                census.converted = census.converted.saturating_add(1);
                census.colourants = census.colourants.saturating_add(
                    conversion
                        .supplied
                        .iter()
                        .filter(|row| row.site == site)
                        .count(),
                );
            }
            _ => census.still_refused = census.still_refused.saturating_add(1),
        }
        // Whatever the decision, the requirement must not survive a conversion that answered it:
        // an output still failing it would be a supply that wrote the wrong definitions.
        if let Some(output) = sinks.into_outputs().pop().map(|(_, bytes)| bytes) {
            let held =
                Document::open_with_limits(output, Limits::DEFAULT).expect("the output re-opens");
            assert!(
                !pdf_archive::check(&held, target)
                    .failures()
                    .any(|judgement| judgement.id == site),
                "{}: a file was written that still fails the requirement the supply answered",
                path.display()
            );
        }
    }
    census
}

#[test]
#[ignore = "needs doc/veraPDF-corpus, which is 239 MB and not part of a checkout"]
fn a_supplied_separation_winner_answers_the_documents_that_disagree() {
    only_the_faces_this_program_ships();
    println!("{}", pack_line());
    let Some(root) = corpus() else {
        println!("doc/veraPDF-corpus is not here; nothing to sweep");
        return;
    };
    // Both words, because they can pick different definitions and each has to reach every
    // document: a word that answered fewer would be one an operator could choose and lose by.
    for winner in ["first", "most-used"] {
        for (part, target) in TARGETS {
            let census = separation_sweep(&root, part, target, winner);
            if census.converted == 0 && census.still_refused == 0 {
                continue;
            }
            println!(
                "separations {target} winner={winner}: {} document(s) converted, {} colourant(s) \
                 decided, {} still refused",
                census.converted, census.colourants, census.still_refused
            );
        }
    }
}

// Temporary diagnostic for this round, removed before gates.
