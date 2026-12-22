//! The walks under `doc/teaching/` name only files, symbols and records that exist.
//!
//! Each document is a walk a student follows — [`WALKS`] lists them: a content stream's bytes to a
//! pixel, a form field from its `/AcroForm` entry to the update a save appends, a word from its
//! `Tj` to a clipboard, a document from its profile to a PDF/A file and its report, a signature
//! from its field's bytes to the sentences a window prints, and a glyph from a string's byte to
//! the three rasterisers — and every
//! stage of one names the crate, the module and the decision that stands there. A walk that names a
//! file the tree no longer has teaches the wrong tree, and nothing else would notice: the prose is
//! read by people and by no compiler. This gate is the floor under it — it holds *names* true. It
//! cannot hold a sentence true, which is why each diagram in a walk ends with a maintenance note
//! saying which files it depends on and each walk's last section says what a round that changes one
//! of them owes (ADR 2003).
//!
//! What is checked, in the order the checks run:
//!
//! 1. every word that starts with `crates/`, `raster/`, `doc/` or `tools/`, and every word that
//!    contains a `/` and ends in a file extension this tree writes, names a file or a directory;
//! 2. every path, `::` and name pair names a file that contains `name` as a whole word, which is what
//!    keeps a function the document points at from being renamed away unseen;
//! 3. every `ADR NNNN` names a record in `doc/adr/`, and `raster ADR NNNN` one in `raster/doc/adr/`;
//! 4. every Mermaid diagram is followed, before the next heading, by a maintenance note, and the
//!    walk has as many diagrams as it has stages and one for the whole;
//! 5. `doc/HANDOVER.md` and `doc/crate-map.md` each point at every walk;
//! 6. every `§` names a clause ISO 32000-2 has, and every blockquote is ISO 32000-2's text,
//!    verbatim, in the clause the walk cited last before it — the rule `conformance.rs` holds over
//!    the Rust sources, held over the walks' prose too (review 2321, W58);
//! 7. every `Type::member` pair whose type the tree defines names a member the type's definition
//!    or one of its `impl` blocks states, so a method or a variant renamed away is seen the way a
//!    file moved away is (W59). A type the tree does not define is another crate's and is passed
//!    over, which is why [`FOREIGN_TYPES`] lists the ones the walks name: a name that is neither
//!    is a fault, so a type renamed away cannot pass as somebody else's.
//!
//! 8. every stage of a walk that has been re-read whole since review 2321 holds a stamp of the
//!    files its maintenance note names, and fails when one of them changes until the stage is read
//!    again and stamped ([`stamps`], A2193, ADR 5966).
//!
//! The checks are a function of a text and a root, so that the calibration at the bottom can run
//! them over a text with one planted fault of each kind and see each reported.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use conformance::citation::scan_prose;
use conformance::clause::ClauseIndex;

#[path = "teaching/stamps.rs"]
mod stamps;

/// The walks under test, relative to the repository root, each with the diagrams it owes: one for
/// the whole walk and one for each stage — seven stages from bytes to pixel (ADR 2002), six from a
/// field's declaration to its save (ADR 2062), five from a word's `Tj` to a clipboard (ADR 2078),
/// five from a profile to a PDF/A file's report (ADR 2554), five from a signature's field to the
/// window's sentences (ADR 2574), five from a string's byte to the rasterisers (ADR 2614). A walk
/// with fewer has dropped a stage's
/// diagram or merged two stages.
const WALKS: [(&str, usize); 6] = [
    ("doc/teaching/how-a-page-lands-on-the-screen.md", 8),
    ("doc/teaching/how-a-form-field-is-filled.md", 7),
    ("doc/teaching/how-text-is-selected-and-copied.md", 6),
    ("doc/teaching/how-a-document-becomes-pdfa.md", 6),
    ("doc/teaching/how-a-signature-is-verified.md", 6),
    ("doc/teaching/how-a-glyph-reaches-the-screen.md", 6),
];

/// The prefixes that make a word a path from the repository root.
const ROOT_PREFIXES: [&str; 4] = ["crates/", "raster/", "doc/", "tools/"];

/// The extensions that make a word containing a `/` a file the document claims exists.
const FILE_EXTENSIONS: [&str; 4] = [".rs", ".md", ".wgsl", ".toml"];

/// The types a walk names that another crate defines: a `Type::member` pair of one of these is
/// about that crate's interface, which this tree cannot hold true.
const FOREIGN_TYPES: [&str; 1] = ["QGuiApplication"];

/// The directories whose Rust sources define the types a walk names.
const SOURCE_ROOTS: [&str; 3] = ["crates", "raster/crates", "tools"];

/// Where the repository root is, relative to this crate's manifest.
fn repository_root() -> PathBuf {
    // `CARGO_MANIFEST_DIR` is `<root>/tools/conformance`, so two levels up is the root. A crate
    // in the workspace always has two ancestors; falling back to the manifest directory itself
    // would only make every check below report a missing file, which is the honest failure.
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest
        .parent()
        .and_then(Path::parent)
        .unwrap_or(manifest)
        .to_path_buf()
}

/// The words of `text` that could name a path: runs of the characters a path, a `::` pair or an
/// ADR-free file name is written in, with sentence punctuation trimmed off the ends.
fn words(text: &str) -> Vec<&str> {
    text.split(|character: char| {
        !(character.is_ascii_alphanumeric() || matches!(character, '_' | '.' | '/' | ':' | '-'))
    })
    .map(|word| word.trim_matches(|character: char| matches!(character, '.' | ':' | '-' | ',')))
    .filter(|word| !word.is_empty())
    .collect()
}

/// Whether `word` is a claim about a file or a directory rather than prose.
fn claims_a_path(word: &str) -> bool {
    let path = word.split("::").next().unwrap_or(word);
    ROOT_PREFIXES.iter().any(|prefix| path.starts_with(prefix))
        || (path.contains('/') && FILE_EXTENSIONS.iter().any(|ext| path.ends_with(ext)))
}

/// The place `path` is, trying the repository root and then the two directories whose crates the
/// document names without their parent (`pdf-syntax/src/file.rs` in a diagram label).
fn located(root: &Path, path: &str) -> Option<PathBuf> {
    [
        root.join(path),
        root.join("crates").join(path),
        root.join("raster/crates").join(path),
    ]
    .into_iter()
    .find(|candidate| candidate.exists())
}

/// Whether `name` occurs in `source` as a whole word, so that `fill` is not found inside `fills`.
fn contains_word(source: &str, name: &str) -> bool {
    source.match_indices(name).any(|(at, _)| {
        let before = source[..at].chars().next_back();
        let after = source[at.saturating_add(name.len())..].chars().next();
        let part_of_a_word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
        !part_of_a_word(before) && !part_of_a_word(after)
    })
}

/// Faults in the paths, and in the pairs of a path, `::` and a name.
fn path_faults(root: &Path, text: &str) -> Vec<String> {
    let mut faults = Vec::new();
    for word in words(text).into_iter().filter(|word| claims_a_path(word)) {
        let (path, name) = match word.split_once("::") {
            Some((path, name)) => (path, Some(name)),
            None => (word, None),
        };
        let Some(found) = located(root, path) else {
            faults.push(format!("`{path}` names no file or directory"));
            continue;
        };
        let Some(name) = name.filter(|name| !name.is_empty()) else {
            continue;
        };
        match fs::read_to_string(&found) {
            Ok(source) if contains_word(&source, name) => {}
            Ok(_) => faults.push(format!("`{path}` does not contain `{name}`")),
            Err(problem) => faults.push(format!(
                "`{path}` is named with `{name}` but cannot be read as a file: {problem}"
            )),
        }
    }
    faults
}

/// Faults in the ADR numbers: one that names no record.
fn record_faults(root: &Path, text: &str) -> Vec<String> {
    let mut faults = Vec::new();
    for (at, _) in text.match_indices("ADR ") {
        let digits: String = text[at.saturating_add(4)..]
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        if digits.len() != 4 {
            continue;
        }
        let raster = text[..at].ends_with("raster ");
        let directory = if raster { "raster/doc/adr" } else { "doc/adr" };
        let prefix = format!("{digits}-");
        let found = fs::read_dir(root.join(directory)).is_ok_and(|entries| {
            entries
                .flatten()
                .any(|entry| entry.file_name().to_string_lossy().starts_with(&prefix))
        });
        if !found {
            let which = if raster { "raster ADR" } else { "ADR" };
            faults.push(format!("{which} {digits} has no record in {directory}/"));
        }
    }
    faults
}

/// Faults in the diagrams: a count below what the document owes, and a diagram with no note.
fn diagram_faults(text: &str, owed: usize) -> Vec<String> {
    let mut faults = Vec::new();
    let opens: Vec<usize> = text.match_indices("```mermaid").map(|(at, _)| at).collect();
    if opens.len() < owed {
        faults.push(format!(
            "{} diagrams, and the walk owes {owed}: one for the whole and one per stage",
            opens.len()
        ));
    }
    for (number, open) in opens.iter().enumerate() {
        let body = &text[open.saturating_add("```mermaid".len())..];
        let Some(close) = body.find("\n```") else {
            faults.push(format!(
                "diagram {} is never closed",
                number.saturating_add(1)
            ));
            continue;
        };
        let after = &body[close.saturating_add(4)..];
        let bound = [after.find("```mermaid"), after.find("\n## ")]
            .into_iter()
            .flatten()
            .min()
            .unwrap_or(after.len());
        if !after[..bound].contains("**Maintenance note.**") {
            faults.push(format!(
                "diagram {} has no **Maintenance note.** before the next diagram or heading",
                number.saturating_add(1)
            ));
        }
    }
    faults
}

/// Faults in the clause numbers and the quotations: a `§` naming no clause ISO 32000-2 has, and a
/// blockquote the clause cited last before it does not hold verbatim.
///
/// A walk quotes only ISO 32000-2 — every other text is cited and paraphrased (`doc/todo/02`
/// section 0) — so a blockquote is a quotation of the standard, and the clause it is from is the
/// one the sentence leading into it names, or the one before that where the lead-in names none
/// (`and, a paragraph later`). [`ClauseIndex::holds_quotation`] reads the clause with its
/// subclauses, through the same normalisation the Rust sources are held to.
fn standard_faults(index: &ClauseIndex, text: &str) -> Vec<String> {
    let scan = scan_prose(text);
    let mut faults: Vec<String> = scan
        .citations
        .iter()
        .filter(|citation| !index.contains(&citation.number))
        .map(|citation| {
            format!(
                "line {}: \u{a7}{} is no clause of ISO 32000-2",
                citation.line, citation.number
            )
        })
        .collect();
    let lines: Vec<&str> = text.lines().collect();
    let mut at = 0;
    while at < lines.len() {
        if !lines[at].starts_with('>') {
            at = at.saturating_add(1);
            continue;
        }
        let start = at.saturating_add(1);
        let mut quoted = Vec::new();
        while at < lines.len() && lines[at].starts_with('>') {
            quoted.push(lines[at].trim_start_matches('>').trim());
            at = at.saturating_add(1);
        }
        let quotation = quoted.join(" ");
        let Some(cited) = scan
            .citations
            .iter()
            .rev()
            .find(|citation| citation.line < start)
        else {
            faults.push(format!(
                "line {start}: a quotation with no clause cited before it"
            ));
            continue;
        };
        if !index.holds_quotation(&cited.number, &quotation) {
            faults.push(format!(
                "line {start}: \u{a7}{} does not hold the quotation \"{quotation}\"",
                cited.number
            ));
        }
    }
    faults
}

/// Every Rust source under [`SOURCE_ROOTS`], read once: the population a `Type::member` pair is
/// looked up in.
fn rust_sources(root: &Path) -> std::io::Result<Vec<String>> {
    let roots: Vec<PathBuf> = SOURCE_ROOTS.iter().map(|dir| root.join(dir)).collect();
    conformance::citation::rust_sources(&roots)?
        .iter()
        .map(fs::read_to_string)
        .collect()
}

/// The identifiers in `text` that start with a capital letter, which is how a type is spelled.
fn type_names(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter(|word| word.chars().next().is_some_and(|c| c.is_ascii_uppercase()))
}

/// Which sources define each type, and which hold an `impl` block naming it, read in one pass so
/// that a walk's hundred pairs cost one reading of the tree rather than one each.
#[derive(Default)]
struct TypeIndex {
    /// Type name to the sources stating `struct`, `enum`, `trait`, `type` or `union` of it.
    defined: BTreeMap<String, Vec<usize>>,
    /// Type name to the sources with a line opening `impl` that names it.
    implemented: BTreeMap<String, Vec<usize>>,
}

impl TypeIndex {
    fn of(sources: &[String]) -> Self {
        let mut index = Self::default();
        for (at, source) in sources.iter().enumerate() {
            for line in source.lines() {
                let line = line.trim_start();
                let line = line.strip_prefix("pub ").unwrap_or(line);
                let line = line
                    .strip_prefix("pub(crate) ")
                    .or_else(|| line.strip_prefix("pub(super) "))
                    .unwrap_or(line);
                for keyword in ["struct ", "enum ", "trait ", "type ", "union "] {
                    if let Some(name) = line.strip_prefix(keyword).and_then(|rest| {
                        type_names(rest)
                            .next()
                            .filter(|name| rest.starts_with(name))
                    }) {
                        let files = index.defined.entry(name.to_owned()).or_default();
                        if files.last() != Some(&at) {
                            files.push(at);
                        }
                    }
                }
                if line.starts_with("impl") {
                    for name in type_names(line) {
                        let files = index.implemented.entry(name.to_owned()).or_default();
                        if files.last() != Some(&at) {
                            files.push(at);
                        }
                    }
                }
            }
        }
        index
    }
}

/// Faults in the `Type::member` pairs: a type nothing defines that is not [`FOREIGN_TYPES`]', and a
/// member that neither the type's definition nor any of its `impl` blocks' files states.
///
/// The pair is the last two segments of a `::` path, so `pdf_syntax::Document::open` is read as
/// `Document::open`; a path that names a file is the path check's.
fn pair_faults(sources: &[String], types: &TypeIndex, text: &str) -> Vec<String> {
    let mut faults = Vec::new();
    for word in words(text).into_iter().filter(|word| !claims_a_path(word)) {
        let segments: Vec<&str> = word.split("::").collect();
        let [.., kind, member] = segments.as_slice() else {
            continue;
        };
        let is_type = kind.chars().next().is_some_and(|c| c.is_ascii_uppercase());
        if !is_type || member.is_empty() || *kind == "Self" || FOREIGN_TYPES.contains(kind) {
            continue;
        }
        let Some(defined) = types.defined.get(*kind) else {
            faults.push(format!("`{kind}::{member}`: no source defines `{kind}`"));
            continue;
        };
        let implemented = types.implemented.get(*kind).map_or(&[][..], Vec::as_slice);
        let stated = defined
            .iter()
            .chain(implemented)
            .any(|&at| contains_word(&sources[at], member));
        if !stated {
            faults.push(format!(
                "`{kind}::{member}`: neither `{kind}`'s definition nor its impls state `{member}`"
            ));
        }
    }
    faults.sort();
    faults.dedup();
    faults
}

/// What the checks read besides the walk: the tree's root, the standard, and the tree's sources.
struct Tree {
    root: PathBuf,
    index: ClauseIndex,
    sources: Vec<String>,
    types: TypeIndex,
}

impl Tree {
    /// The tree as the checks read it, or what could not be read.
    fn read() -> Result<Self, String> {
        let root = repository_root();
        let index = ClauseIndex::read(&root.join(conformance::STANDARD))
            .map_err(|problem| format!("the standard: {problem}"))?;
        let sources =
            rust_sources(&root).map_err(|problem| format!("the tree's sources: {problem}"))?;
        let types = TypeIndex::of(&sources);
        Ok(Self {
            root,
            index,
            sources,
            types,
        })
    }
}

/// Everything wrong with `text` as a teaching document in `tree`.
fn faults(tree: &Tree, text: &str, owed: usize) -> Vec<String> {
    let mut all = path_faults(&tree.root, text);
    all.extend(record_faults(&tree.root, text));
    all.extend(diagram_faults(text, owed));
    all.extend(standard_faults(&tree.index, text));
    all.extend(pair_faults(&tree.sources, &tree.types, text));
    all
}

fn read(relative: &str) -> std::io::Result<String> {
    fs::read_to_string(repository_root().join(relative))
}

#[test]
fn every_name_each_walk_makes_exists() {
    let tree = Tree::read().expect("the walks' tree is readable");
    let found: Vec<String> = WALKS
        .iter()
        .flat_map(|(walk, owed)| {
            faults(
                &tree,
                &read(walk).expect("the teaching document's text"),
                *owed,
            )
            .into_iter()
            .map(move |fault| format!("{walk}: {fault}"))
        })
        .collect();
    assert!(
        found.is_empty(),
        "a walk names what the tree does not have — redraw the stage, then the sentence beside \
         it:\n{}",
        found.join("\n")
    );
}

#[test]
fn the_index_and_the_crate_map_point_at_every_walk() {
    for pointer in ["doc/HANDOVER.md", "doc/crate-map.md"] {
        let text = read(pointer).expect("the pointing document's text");
        for (walk, _) in WALKS {
            assert!(text.contains(walk), "{pointer} does not point at {walk}");
        }
    }
}

/// The gate's own calibration: a text with one fault of each kind is reported once for each, and
/// the same text with the faults mended is reported none, so a pass above means something.
///
/// The section sign is spelled by its code point, so that the citation gate reading this file
/// does not count the planted clause as one this tree cites.
#[test]
fn the_gate_sees_a_planted_fault_of_each_kind() {
    let tree = Tree::read().expect("the walks' tree is readable");
    let planted = "\
`crates/pdf-syntax/src/no_such_file.rs` is a path that is not there.\n\
`crates/pdf-syntax/src/xref.rs::no_such_function_anywhere` is a name the file lacks.\n\
ADR 9999 is a record nobody wrote.\n\
```mermaid\nflowchart LR\n    A --> B\n```\n\
No note follows that diagram.\n\
\u{a7}7.99 is a clause the standard does not have, and \u{a7}7.5.6 says:\n\n\
> The contents of a PDF file can never be updated.\n\n\
`Document::no_such_method_anywhere` is a member nothing states, and \
`NoSuchTypeAnywhere::open` a type nothing defines.\n";
    let found = faults(&tree, planted, 1);
    assert_eq!(
        found.len(),
        8,
        "the eight planted faults, and only those: {found:?}"
    );

    let mended = "\
`crates/pdf-syntax/src/xref.rs` is there, and `crates/pdf-syntax/src/xref.rs::rebuild` too.\n\
ADR 0395 is a record.\n\
```mermaid\nflowchart LR\n    A --> B\n```\n\
**Maintenance note.** Depends on nothing.\n\
\u{a7}7.5.6 says:\n\n\
> The contents of a PDF file can be updated incrementally without rewriting the entire file.\n\n\
`Document::open` is a member its type states.\n";
    let found = faults(&tree, mended, 1);
    assert!(found.is_empty(), "the mended text is clean: {found:?}");
}
