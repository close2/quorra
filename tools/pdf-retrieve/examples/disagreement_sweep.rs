//! Where this tree's own extraction of ISO 32000-2 and `doc/md/` disagree, span by span.
//!
//! `cargo run --profile gates -p pdf-retrieve --example disagreement_sweep -- [--logical] [--spans <file>]`
//!
//! `doc/todo/48`'s step 4. The conformance gate checks this project's quotations against
//! `doc/md/`, a conversion this project did not make (ADR 0252), and four of the ways that
//! conversion loses the standard have witnesses: the errata annotations it does not carry, a table
//! row it truncates, a table whose columns it shifts, and the hyphen of a word it breaks across a
//! line (ADRs 0309, 0426). Each was found by reading one passage. This asks the question of the
//! whole document at once, with nothing inferred: both texts are cut at the same numbered
//! headings, each pair of pieces is compared word by word, and every span where they differ is
//! counted under the shape it has.
//!
//! **Neither side is the standard.** Both are programs' readings of the same glyphs, so a span
//! where they differ is a question for the PDF, and the shape says only what kind of question.
//! A difference of spacing alone is not a disagreement (ADR 0253: PDF positions glyphs rather
//! than words) and is counted apart.
//!
//! **Its standard output names clauses, shapes and counts and prints no sentence of the
//! standard**, so it may be read in the open and its numbers written down (ADR 0187). `--spans`
//! writes every span, both sides' words included, to a file the caller names; that file is the
//! standard's text and stays out of the repository like `doc/md/` itself.

#![expect(
    clippy::print_stdout,
    clippy::expect_used,
    reason = "a measurement binary whose output is its purpose"
)]
#![expect(
    clippy::too_many_lines,
    reason = "one measurement, read in the order it is done: read both texts, cut them at the \
              same headings, compare the pieces; split, the cuts would sit apart from the \
              texts they index"
)]

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::time::Instant;

use conformance::clause::ClauseIndex;
use pdf_retrieve::{Retrieval, Wanted};

/// A sequence of word edits longer than this is not aligned, and the pair of pieces is reported
/// as such rather than compared.
///
/// The comparison keeps one row of diagonals per edit, so its memory is the square of the edits:
/// this bound is about a hundred megabytes, and a piece of the standard that differs from its
/// conversion in five thousand words is not a piece whose spans are worth listing one by one.
const MAX_EDITS: usize = 5000;

/// The stand-in for the conversion's marker where it dropped an equation, as one word.
const FORMULA: &str = "\u{27e8}formula\u{27e9}";

fn main() -> std::process::ExitCode {
    let mut logical = false;
    let mut spans_to = None;
    let mut arguments = std::env::args().skip(1);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--logical" => logical = true,
            "--spans" => spans_to = arguments.next(),
            other => {
                println!("unknown argument {other}: --logical, --spans <file>");
                return std::process::ExitCode::FAILURE;
            }
        }
    }

    let root = conformance::workspace_root();
    let markdown_path = root.join(conformance::STANDARD);
    let markdown_text = std::fs::read_to_string(&markdown_path)
        .expect("doc/md/ is unpacked; see doc/environment.md");
    let index = ClauseIndex::parse(markdown_text.clone());
    let md = markdown_words(&markdown_text);

    let started = Instant::now();
    let retrieval = Retrieval::open(&root.join("doc/ISO_32000-2_sponsored_EC3.pdf"))
        .expect("the PDF is committed");
    let wanted = Wanted {
        drop_artifacts: true,
        logical,
        ..Wanted::default()
    };
    let mut pdf = Vec::new();
    let mut page_starts = Vec::with_capacity(retrieval.page_count());
    for page in 0..retrieval.page_count() {
        page_starts.push(pdf.len());
        let text = retrieval
            .page(page, &wanted)
            .map_or_default(|read| read.text);
        pdf_words(&text, page, &mut pdf);
    }
    println!(
        "extraction ({} order, artifacts dropped): {} pages, {} words in {:?}",
        if logical { "logical" } else { "content" },
        retrieval.page_count(),
        pdf.len(),
        started.elapsed()
    );
    println!(
        "doc/md/: {} words, {} headings",
        md.len(),
        index.headings().len()
    );

    // The cuts. A heading of the conversion is looked for in the extraction from the page the
    // outline puts it on, so a table of contents or a cross-reference that spells the same number
    // and title is never taken for it.
    let squeezed_pdf = Squeezed::of(&pdf);
    let mut cuts: Vec<Cut> = Vec::new();
    let mut unfound = Vec::new();
    let mut annexes = 0_usize;
    for heading in index.headings() {
        let number = heading.number.to_string();
        // The conversion sets `## Annex A` after the annex's own subclauses (`conformance::clause`
        // says so), so a letter alone is not a place both texts can be cut.
        if heading.number.annex().is_some() && heading.number.depth() == 1 {
            annexes = annexes.saturating_add(1);
            continue;
        }
        let Some(section) = pdf_model::retrieval::section(retrieval.sections(), &number) else {
            unfound.push(number);
            continue;
        };
        let Some(md_start) = md.iter().position(|word| word.at >= heading.line) else {
            continue;
        };
        let needle: String = std::iter::once(number.as_str())
            .chain(heading.title.split_whitespace())
            .map(folded)
            .collect();
        let floor = cuts.last().map_or(0, |cut| cut.pdf);
        let from = page_starts
            .get(section.first_page)
            .copied()
            .unwrap_or(0)
            .max(floor);
        let to = page_starts
            .get(section.last_page.saturating_add(2))
            .copied()
            .unwrap_or(pdf.len());
        match squeezed_pdf.find(&needle, from, to) {
            Some(at) if cuts.last().is_none_or(|cut| md_start > cut.md) => cuts.push(Cut {
                clause: number,
                md: md_start,
                pdf: at,
            }),
            _ => unfound.push(number),
        }
    }
    println!(
        "{} headings cut both texts; {} did not and join the piece before them; {annexes} annex letters not tried",
        cuts.len(),
        unfound.len()
    );

    let mut pieces = Vec::with_capacity(cuts.len());
    for (position, cut) in cuts.iter().enumerate() {
        let next = cuts.get(position.saturating_add(1));
        let md_piece = md
            .get(cut.md..next.map_or(md.len(), |next| next.md))
            .unwrap_or_default();
        let pdf_piece = pdf
            .get(cut.pdf..next.map_or(pdf.len(), |next| next.pdf))
            .unwrap_or_default();
        pieces.push((cut.clause.as_str(), md_piece, pdf_piece));
    }
    // What each piece and its two neighbours say, squeezed: a cut the two texts place a paragraph
    // apart moves words across it, and that is a move rather than a loss.
    // Every word the extraction writes inside a line, by spelling: the evidence a hyphen at a line
    // break is weighed against.
    let mut spellings: HashMap<String, usize> = HashMap::new();
    for word in pdf.iter().filter(|word| !word.ends_line) {
        {
            let count = spellings.entry(bare(&word.text)).or_default();
            *count = count.saturating_add(1);
        }
    }
    let mut tally = Tally::default();
    let mut spans = String::new();
    for (position, (clause, md_piece, pdf_piece)) in pieces.iter().enumerate() {
        let context = Context {
            md: around(&pieces, position, |piece| piece.1),
            pdf: around(&pieces, position, |piece| piece.2),
            spellings: &spellings,
        };
        compare(
            clause, md_piece, pdf_piece, &context, &mut tally, &mut spans,
        );
    }

    tally.print();
    if !unfound.is_empty() {
        println!("\nheadings that cut nothing: {unfound:?}");
    }
    if let Some(path) = spans_to {
        std::fs::write(&path, spans).expect("the spans file is writable");
        println!(
            "\nevery span, with both sides' words: {path} (the standard's text; not for the repository)"
        );
    }
    std::process::ExitCode::SUCCESS
}

/// One piece of each text, under the clause whose heading opens it.
type Piece<'a> = (&'a str, &'a [Word], &'a [Word]);

/// Piece `position` and its two neighbours on one side, squeezed.
fn around<'a>(pieces: &[Piece<'a>], position: usize, side: fn(&Piece<'a>) -> &'a [Word]) -> String {
    (position.saturating_sub(1)..=position.saturating_add(1))
        .filter_map(|at| pieces.get(at))
        .flat_map(|piece| side(piece).iter().map(|word| word.text.as_str()))
        .collect()
}

/// A piece's text with its neighbours', squeezed, on each side, and how often the whole
/// extraction spells each word inside a line.
struct Context<'a> {
    md: String,
    pdf: String,
    spellings: &'a HashMap<String, usize>,
}

/// Where one numbered heading falls in each text, as word positions.
struct Cut {
    clause: String,
    md: usize,
    pdf: usize,
}

/// One word of either text, with what is needed to say where it came from.
struct Word {
    /// The word as compared: [`folded`].
    text: String,
    /// The conversion's 1-based line, or the extraction's 0-based page.
    at: usize,
    /// Whether the extraction ended a line after this word.
    ends_line: bool,
    /// Whether the conversion set this word in a table row.
    in_table: bool,
}

/// The shapes a span can have, in the order a report lists them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Shape {
    /// The two sides differ in spacing alone: not a disagreement.
    Spacing,
    /// The same words with a different dash.
    Dash,
    /// The same words with a different quotation mark, a dash perhaps beside it.
    QuotationMark,
    /// A running head or foot of the page the conversion kept as text.
    Furniture,
    /// The text of an annotation the conversion set inline, which a page's content does not
    /// draw: the sponsored edition's `Goto errata` links.
    Annotation,
    /// The extraction has a hyphen the conversion lost, where the extraction ends a line on it,
    /// and the extraction writes the word with its hyphen inside a line elsewhere and never
    /// without: a compound's hyphen, which the conversion lost.
    HyphenCompound,
    /// The same at a line break, where the extraction writes the word joined inside a line
    /// elsewhere and never hyphenated: a hyphen the typesetter added to break the word, which
    /// the conversion was right to take out.
    HyphenDiscretionary,
    /// The same at a line break, where the rest of the extraction does not decide it: the word
    /// is written both ways elsewhere, or not at all.
    HyphenUndecided,
    /// The same, inside a line.
    HyphenInLine,
    /// The conversion has a hyphen the extraction lacks.
    HyphenAdded,
    /// The conversion's marker for an equation it did not decode.
    Formula,
    /// Words the extraction has and the conversion does not, inside one of its table rows.
    TruncatedRow,
    /// Words the extraction has and the conversion does not, outside a table.
    Dropped,
    /// Words the conversion has and the extraction does not.
    Added,
    /// Words both sides have, at different places in the piece: a shifted column or a reordering.
    Moved,
    /// Different words at the same place.
    Substituted,
}

impl Shape {
    fn name(self) -> &'static str {
        match self {
            Self::Spacing => "spacing only (not a disagreement)",
            Self::Dash => "dash",
            Self::QuotationMark => "quotation mark",
            Self::Furniture => "page furniture the conversion keeps",
            Self::Annotation => "annotation text the conversion sets inline",
            Self::HyphenCompound => "line-break hyphen lost: a compound's",
            Self::HyphenDiscretionary => "line-break hyphen dropped: a break's",
            Self::HyphenUndecided => "line-break hyphen dropped: undecided",
            Self::HyphenInLine => "hyphen lost inside a line",
            Self::HyphenAdded => "hyphen the conversion adds",
            Self::Formula => "equation the conversion dropped",
            Self::TruncatedRow => "words missing from a table row",
            Self::Dropped => "words missing outside a table",
            Self::Added => "words only the conversion has",
            Self::Moved => "words moved (shifted columns, reordering)",
            Self::Substituted => "words substituted",
        }
    }
}

/// The counts, by shape and by clause.
#[derive(Default)]
struct Tally {
    spans: BTreeMap<Shape, usize>,
    words: BTreeMap<Shape, usize>,
    clauses: BTreeMap<Shape, BTreeMap<String, usize>>,
    pieces: usize,
    unaligned: Vec<(String, usize, usize)>,
}

impl Tally {
    fn add(&mut self, shape: Shape, clause: &str, words: usize) {
        {
            let count = self.spans.entry(shape).or_default();
            *count = count.saturating_add(1);
        }
        {
            let count = self.words.entry(shape).or_default();
            *count = count.saturating_add(words);
        }
        let count = self
            .clauses
            .entry(shape)
            .or_default()
            .entry(clause.to_owned())
            .or_default();
        *count = count.saturating_add(1);
    }

    fn print(&self) {
        println!("\n{} pieces compared", self.pieces);
        println!(
            "{:<44} {:>7} {:>8} {:>8}",
            "shape", "spans", "words", "clauses"
        );
        for (shape, spans) in &self.spans {
            println!(
                "{:<44} {:>7} {:>8} {:>8}",
                shape.name(),
                spans,
                self.words.get(shape).copied().unwrap_or(0),
                self.clauses.get(shape).map_or(0, BTreeMap::len)
            );
        }
        for (shape, clauses) in &self.clauses {
            if *shape == Shape::Spacing {
                continue;
            }
            let mut most: Vec<(&String, &usize)> = clauses.iter().collect();
            most.sort_by(|left, right| right.1.cmp(left.1).then(left.0.cmp(right.0)));
            let listed: Vec<String> = most
                .iter()
                .take(12)
                .map(|(clause, count)| format!("{clause} {count}"))
                .collect();
            println!("\n{}: {}", shape.name(), listed.join(", "));
        }
        if !self.unaligned.is_empty() {
            println!(
                "\npieces past {MAX_EDITS} word edits, not aligned (clause, conversion words, extraction words): {:?}",
                self.unaligned
            );
        }
    }
}

/// Compares one piece of each text and tallies every span where they differ.
fn compare(
    clause: &str,
    md: &[Word],
    pdf: &[Word],
    context: &Context<'_>,
    tally: &mut Tally,
    spans: &mut String,
) {
    tally.pieces = tally.pieces.saturating_add(1);
    let mut ids: HashMap<&str, u32> = HashMap::new();
    let mut left = Vec::with_capacity(md.len());
    let mut right = Vec::with_capacity(pdf.len());
    for (words, out) in [(md, &mut left), (pdf, &mut right)] {
        for word in words {
            let next = u32::try_from(ids.len()).unwrap_or(u32::MAX);
            out.push(*ids.entry(word.text.as_str()).or_insert(next));
        }
    }
    let Some(script) = diff(&left, &right) else {
        tally
            .unaligned
            .push((clause.to_owned(), md.len(), pdf.len()));
        return;
    };

    // The hunks: each maximal run of edits between two equal words.
    let mut hunks: Vec<(Vec<&Word>, Vec<&Word>, usize)> = Vec::new();
    let (mut i, mut j) = (0_usize, 0_usize);
    let mut open: Option<(Vec<&Word>, Vec<&Word>, usize)> = None;
    for edit in script {
        match edit {
            Edit::Same => {
                hunks.extend(open.take());
                i = i.saturating_add(1);
                j = j.saturating_add(1);
            }
            Edit::Md => {
                let hunk = open.get_or_insert_with(|| (Vec::new(), Vec::new(), i));
                hunk.0.extend(md.get(i));
                i = i.saturating_add(1);
            }
            Edit::Pdf => {
                let hunk = open.get_or_insert_with(|| (Vec::new(), Vec::new(), i));
                hunk.1.extend(pdf.get(j));
                j = j.saturating_add(1);
            }
        }
    }
    hunks.extend(open);

    // Every word one side has and the other lacks, anywhere in the piece: a run whose words
    // are all in the other side's pool was moved rather than lost.
    let mut md_pool: HashMap<&str, usize> = HashMap::new();
    let mut pdf_pool: HashMap<&str, usize> = HashMap::new();
    for (md_side, pdf_side, _) in &hunks {
        for word in md_side {
            {
                let count = md_pool.entry(word.text.as_str()).or_default();
                *count = count.saturating_add(1);
            }
        }
        for word in pdf_side {
            {
                let count = pdf_pool.entry(word.text.as_str()).or_default();
                *count = count.saturating_add(1);
            }
        }
    }
    let within = |side: &[&Word], pool: &HashMap<&str, usize>| {
        !side.is_empty()
            && side
                .iter()
                .all(|word| pool.contains_key(word.text.as_str()))
    };
    for (md_side, pdf_side, md_at) in hunks {
        let elsewhere = (pdf_side.is_empty() && within(&md_side, &pdf_pool))
            || (md_side.is_empty() && within(&pdf_side, &md_pool));
        let left = squeeze(&md_side);
        let right = squeeze(&pdf_side);
        let near = md_side
            .first()
            .copied()
            .or_else(|| md.get(md_at.saturating_sub(1)))
            .or_else(|| md.get(md_at));
        let shape = shape_of(
            &Sides {
                left: &left,
                right: &right,
                md_side: &md_side,
                pdf_side: &pdf_side,
            },
            near,
            elsewhere,
            context,
        );
        tally.add(shape, clause, md_side.len().max(pdf_side.len()));
        if shape != Shape::Spacing {
            let _ = writeln!(
                spans,
                "{clause}\t{:?}\tline {}\tpage {}\t{}\t{}",
                shape,
                near.map_or(0, |word| word.at),
                pdf_side.first().map_or(0, |word| word.at.saturating_add(1)),
                shown(&md_side),
                shown(&pdf_side)
            );
        }
    }
}

/// One hunk's two sides, as words and squeezed.
struct Sides<'a> {
    left: &'a str,
    right: &'a str,
    md_side: &'a [&'a Word],
    pdf_side: &'a [&'a Word],
}

/// The shape of one hunk. `elsewhere` says its words are all among the other side's unmatched
/// words in the same piece.
fn shape_of(
    sides: &Sides<'_>,
    near: Option<&Word>,
    elsewhere: bool,
    context: &Context<'_>,
) -> Shape {
    let Sides {
        left,
        right,
        md_side,
        pdf_side,
    } = sides;
    if left == right {
        return Shape::Spacing;
    }
    if dashes_folded(left) == dashes_folded(right) {
        return Shape::Dash;
    }
    if typography_folded(left) == typography_folded(right) {
        return Shape::QuotationMark;
    }
    if right.is_empty() && (left.contains("\u{a9}ISO") || left.contains("ISO32000-2:2020(E)")) {
        return Shape::Furniture;
    }
    if right.is_empty() && left.contains("Gotoerrata") {
        return Shape::Annotation;
    }
    let left_bare = without_hyphens(&typography_folded(left));
    let right_bare = without_hyphens(&typography_folded(right));
    if left_bare == right_bare {
        let hyphens = |text: &str| text.chars().filter(|character| is_dash(*character)).count();
        if hyphens(right) > hyphens(left) {
            let at_break = pdf_side
                .iter()
                .any(|word| word.ends_line && word.text.chars().last().is_some_and(is_dash));
            if !at_break {
                return Shape::HyphenInLine;
            }
            // How the extraction spells the broken word where no line breaks it.
            let broken = pdf_side
                .iter()
                .position(|word| word.ends_line && word.text.chars().last().is_some_and(is_dash));
            let joined_with = broken
                .and_then(|at| Some((pdf_side.get(at)?, pdf_side.get(at.saturating_add(1))?)))
                .map(|(head, tail)| bare(&format!("{}{}", head.text, tail.text)));
            return match joined_with {
                Some(hyphenated) => {
                    let joined = without_hyphens(&hyphenated);
                    let with = context.spellings.get(&hyphenated).copied().unwrap_or(0);
                    let without = context.spellings.get(&joined).copied().unwrap_or(0);
                    match (with > 0, without > 0) {
                        (true, false) => Shape::HyphenCompound,
                        (false, true) => Shape::HyphenDiscretionary,
                        _ => Shape::HyphenUndecided,
                    }
                }
                None => Shape::HyphenUndecided,
            };
        }
        return Shape::HyphenAdded;
    }
    if md_side.iter().any(|word| word.text == FORMULA) {
        return Shape::Formula;
    }
    // A run long enough to mean something that the other side holds elsewhere in the piece.
    let moved = |run: &str, other: &str| run.chars().count() >= 8 && other.contains(run);
    if elsewhere
        || (!right.is_empty() && moved(right, &context.md))
        || (!left.is_empty() && moved(left, &context.pdf))
    {
        return Shape::Moved;
    }
    match (left.is_empty(), right.is_empty()) {
        (true, false) if near.is_some_and(|word| word.in_table) => Shape::TruncatedRow,
        (true, false) => Shape::Dropped,
        (false, true) => Shape::Added,
        _ => Shape::Substituted,
    }
}

/// One hunk side as the spans file shows it, cut short where it runs long.
fn shown(words: &[&Word]) -> String {
    let joined: Vec<&str> = words.iter().map(|word| word.text.as_str()).collect();
    let joined = joined.join(" ");
    if joined.chars().count() > 240 {
        let cut: String = joined.chars().take(240).collect();
        format!("{cut}\u{2026}")
    } else {
        joined
    }
}

fn squeeze(words: &[&Word]) -> String {
    words.iter().map(|word| word.text.as_str()).collect()
}

fn is_dash(character: char) -> bool {
    matches!(
        character,
        '-' | '\u{2010}'..='\u{2015}' | '\u{2212}' | '\u{00ad}'
    )
}

fn dashes_folded(text: &str) -> String {
    text.chars()
        .map(|character| if is_dash(character) { '-' } else { character })
        .collect()
}

/// Every dash one dash and every quotation mark one mark: the typography the two programs spell
/// differently, with the words left alone.
fn typography_folded(text: &str) -> String {
    dashes_folded(text)
        .chars()
        .map(|character| if character == '\'' { '"' } else { character })
        .collect()
}

/// A word as its spelling is counted: lowercase, its surrounding punctuation taken off.
fn bare(word: &str) -> String {
    word.trim_matches(|character: char| !character.is_alphanumeric())
        .to_lowercase()
}

fn without_hyphens(text: &str) -> String {
    text.chars()
        .filter(|character| !is_dash(*character))
        .collect()
}

/// One word folded for comparison: the quotation marks and ligatures both programs spell their own
/// way, and nothing else. The dashes are kept, because how each side spells them is one of the
/// shapes being counted.
fn folded(word: &str) -> String {
    let mut out = String::with_capacity(word.len());
    for character in word.chars() {
        match character {
            '\u{2018}' | '\u{2019}' | '\u{201a}' | '\u{2032}' | '`' => out.push('\''),
            '\u{201c}' | '\u{201d}' | '\u{201e}' | '\u{2033}' => out.push('"'),
            '\u{fb00}' => out.push_str("ff"),
            '\u{fb01}' => out.push_str("fi"),
            '\u{fb02}' => out.push_str("fl"),
            '\u{fb03}' => out.push_str("ffi"),
            '\u{fb04}' => out.push_str("ffl"),
            '\u{2044}' => out.push('/'),
            '\u{200b}' | '\u{feff}' => {}
            character => out.push(character),
        }
    }
    out
}

/// The conversion's words, with its own markup taken off: headings' `#`, table pipes and rules,
/// list markers, emphasis, escapes and entities, and the inlined page images.
fn markdown_words(text: &str) -> Vec<Word> {
    let mut words = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let number = index.saturating_add(1);
        let trimmed = line.trim_start();
        if trimmed.starts_with("![Image]") || trimmed.starts_with("```") {
            continue;
        }
        let in_table = trimmed.starts_with('|');
        if in_table
            && trimmed
                .chars()
                .all(|character| matches!(character, '|' | '-' | ':' | ' '))
        {
            continue;
        }
        let mut body = trimmed.trim_start_matches('#').trim_start();
        if let Some(rest) = body.strip_prefix("- ") {
            body = rest;
        }
        let mut plain = String::with_capacity(body.len());
        let mut rest = body;
        while let Some(open) = rest.find("<!--") {
            plain.push_str(rest.get(..open).unwrap_or_default());
            let after = rest.get(open..).unwrap_or_default();
            let close = after
                .find("-->")
                .map_or(after.len(), |close| close.saturating_add(3));
            let comment = after.get(..close).unwrap_or_default();
            if comment.contains("formula") {
                plain.push(' ');
                plain.push_str(FORMULA);
                plain.push(' ');
            }
            rest = after.get(close..).unwrap_or_default();
        }
        plain.push_str(rest);
        let plain = plain
            .replace("&amp;", "&")
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\"")
            .replace("&apos;", "'")
            .replace("&#124;", "|")
            .replace("&#32;", " ")
            .replace("**", "");
        let mut unescaped = String::with_capacity(plain.len());
        let mut characters = plain.chars().peekable();
        while let Some(character) = characters.next() {
            // The conversion escapes an underscore and nothing else consistently: its other
            // backslashes are the standard's own, inside examples of PDF syntax.
            if character == '\\' && characters.peek() == Some(&'_') {
                continue;
            }
            if character == '|' && in_table {
                unescaped.push(' ');
            } else {
                unescaped.push(character);
            }
        }
        for word in unescaped.split_whitespace() {
            if is_bullet(word) {
                continue;
            }
            words.push(Word {
                text: folded(word),
                at: number,
                ends_line: false,
                in_table,
            });
        }
    }
    words
}

/// A list item's bullet, which each program writes its own way and neither as a word.
fn is_bullet(word: &str) -> bool {
    matches!(word, "\u{2022}" | "\u{25e6}" | "\u{25aa}" | "\u{25cf}")
}

/// One page of the extraction as words, each knowing whether the extraction ended a line after
/// it. A bullet the conversion writes as a list marker is not a word.
fn pdf_words(text: &str, page: usize, words: &mut Vec<Word>) {
    let mut current = String::new();
    let flush = |current: &mut String, ends_line: bool, words: &mut Vec<Word>| {
        if !current.is_empty() {
            let text = folded(current);
            if !is_bullet(&text) {
                words.push(Word {
                    text,
                    at: page,
                    ends_line,
                    in_table: false,
                });
            }
            current.clear();
        }
    };
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        if character.is_whitespace() {
            let mut ends_line = character == '\n';
            while let Some(next) = characters
                .peek()
                .copied()
                .filter(|next| next.is_whitespace())
            {
                ends_line |= next == '\n';
                characters.next();
            }
            flush(&mut current, ends_line, words);
        } else {
            current.push(character);
        }
    }
    flush(&mut current, true, words);
}

/// The extraction with its spaces taken out, and the word each byte came from.
struct Squeezed {
    text: String,
    word_at: Vec<usize>,
    byte_of_word: Vec<usize>,
}

impl Squeezed {
    fn of(words: &[Word]) -> Self {
        let mut text = String::new();
        let mut word_at = Vec::new();
        let mut byte_of_word = Vec::with_capacity(words.len());
        for (index, word) in words.iter().enumerate() {
            byte_of_word.push(text.len());
            text.push_str(&word.text);
            word_at.resize(text.len(), index);
        }
        byte_of_word.push(text.len());
        Self {
            text,
            word_at,
            byte_of_word,
        }
    }

    /// The first word at or after word `from` and before word `to` where `needle` begins.
    fn find(&self, needle: &str, from: usize, to: usize) -> Option<usize> {
        let start = self.byte_of_word.get(from).copied()?;
        let end = self
            .byte_of_word
            .get(to)
            .copied()
            .unwrap_or(self.text.len());
        let window = self.text.get(start..end)?;
        let offset = window.find(needle)?;
        self.word_at.get(start.saturating_add(offset)).copied()
    }
}

/// One step of an edit script.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Edit {
    /// The next word of each side is the same word.
    Same,
    /// The conversion's next word is only the conversion's.
    Md,
    /// The extraction's next word is only the extraction's.
    Pdf,
}

/// The shortest edit script from `left` to `right` (Myers 1986), or `None` past [`MAX_EDITS`].
///
/// The greedy forward pass keeps each step's furthest-reaching diagonals, and the script is read
/// back from them; the common prefix and suffix are taken off first, because two readings of one
/// page agree on most of it.
fn diff(left: &[u32], right: &[u32]) -> Option<Vec<Edit>> {
    let prefix = left
        .iter()
        .zip(right)
        .take_while(|(one, other)| one == other)
        .count();
    let left_rest = left.get(prefix..).unwrap_or_default();
    let right_rest = right.get(prefix..).unwrap_or_default();
    let suffix = left_rest
        .iter()
        .rev()
        .zip(right_rest.iter().rev())
        .take_while(|(one, other)| one == other)
        .count();
    let a = left_rest
        .get(..left_rest.len().saturating_sub(suffix))
        .unwrap_or_default();
    let b = right_rest
        .get(..right_rest.len().saturating_sub(suffix))
        .unwrap_or_default();

    let middle = myers(a, b)?;
    let mut script = vec![Edit::Same; prefix];
    script.extend(middle);
    script.extend(std::iter::repeat_n(Edit::Same, suffix));
    Some(script)
}

/// The furthest x reached on diagonal `k` in a row of diagonals `-d..=d`, as stored.
fn reach(row: &[usize], k: i64, d: i64) -> usize {
    usize::try_from(k.saturating_add(d))
        .ok()
        .and_then(|slot| row.get(slot).copied())
        .unwrap_or(0)
}

fn signed(value: usize) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}

fn myers(md: &[u32], pdf: &[u32]) -> Option<Vec<Edit>> {
    let (md_len, pdf_len) = (md.len(), pdf.len());
    let mut trace: Vec<Vec<usize>> = Vec::new();
    let mut finished = false;
    for step in 0..=md_len.saturating_add(pdf_len).min(MAX_EDITS) {
        let step_signed = signed(step);
        let previous = trace.last();
        let mut row = vec![0_usize; step.saturating_mul(2).saturating_add(1)];
        let mut diagonal = step_signed.saturating_neg();
        while diagonal <= step_signed {
            let down = match previous {
                None => true,
                Some(previous) => {
                    let above = step_signed.saturating_sub(1);
                    diagonal == step_signed.saturating_neg()
                        || (diagonal != step_signed
                            && reach(previous, diagonal.saturating_sub(1), above)
                                < reach(previous, diagonal.saturating_add(1), above))
                }
            };
            let mut md_at = match previous {
                None => 0,
                Some(previous) => {
                    let above = step_signed.saturating_sub(1);
                    if down {
                        reach(previous, diagonal.saturating_add(1), above)
                    } else {
                        reach(previous, diagonal.saturating_sub(1), above).saturating_add(1)
                    }
                }
            };
            let mut pdf_at =
                usize::try_from(signed(md_at).saturating_sub(diagonal)).unwrap_or(usize::MAX);
            while md_at < md_len && pdf_at < pdf_len && md.get(md_at) == pdf.get(pdf_at) {
                md_at = md_at.saturating_add(1);
                pdf_at = pdf_at.saturating_add(1);
            }
            if let Some(slot) = usize::try_from(diagonal.saturating_add(step_signed))
                .ok()
                .and_then(|slot| row.get_mut(slot))
            {
                *slot = md_at;
            }
            if md_at >= md_len && pdf_at >= pdf_len {
                finished = true;
            }
            diagonal = diagonal.saturating_add(2);
        }
        trace.push(row);
        if finished {
            break;
        }
    }
    if !finished {
        return None;
    }

    // Read the script back from the last step to the first.
    let mut script = Vec::new();
    let (mut md_at, mut pdf_at) = (md_len, pdf_len);
    for step in (1..trace.len()).rev() {
        let step_signed = signed(step);
        let above = step_signed.saturating_sub(1);
        let previous = trace.get(step.saturating_sub(1))?;
        let diagonal = signed(md_at).saturating_sub(signed(pdf_at));
        let down = diagonal == step_signed.saturating_neg()
            || (diagonal != step_signed
                && reach(previous, diagonal.saturating_sub(1), above)
                    < reach(previous, diagonal.saturating_add(1), above));
        let previous_diagonal = if down {
            diagonal.saturating_add(1)
        } else {
            diagonal.saturating_sub(1)
        };
        let previous_md_at = reach(previous, previous_diagonal, above);
        let previous_pdf_at =
            usize::try_from(signed(previous_md_at).saturating_sub(previous_diagonal)).ok()?;
        let (start_md_at, start_pdf_at) = if down {
            (previous_md_at, previous_pdf_at.saturating_add(1))
        } else {
            (previous_md_at.saturating_add(1), previous_pdf_at)
        };
        while md_at > start_md_at && pdf_at > start_pdf_at {
            script.push(Edit::Same);
            md_at = md_at.saturating_sub(1);
            pdf_at = pdf_at.saturating_sub(1);
        }
        script.push(if down { Edit::Pdf } else { Edit::Md });
        md_at = previous_md_at;
        pdf_at = previous_pdf_at;
    }
    while md_at > 0 && pdf_at > 0 {
        script.push(Edit::Same);
        md_at = md_at.saturating_sub(1);
        pdf_at = pdf_at.saturating_sub(1);
    }
    script.reverse();
    Some(script)
}

#[cfg(test)]
mod tests {
    use super::{Edit, diff};

    /// The edit script turns the one sequence into the other: every `Same` pairs equal words, and
    /// the counts of each side add up.
    #[test]
    fn a_script_rebuilds_both_sides() {
        let md = [1, 2, 3, 4, 5, 6, 7];
        let pdf = [1, 9, 3, 4, 6, 7, 8];
        let script = diff(&md, &pdf).expect("short");
        let (mut md_at, mut pdf_at) = (0_usize, 0_usize);
        for edit in script {
            match edit {
                Edit::Same => {
                    assert_eq!(md.get(md_at), pdf.get(pdf_at));
                    md_at = md_at.saturating_add(1);
                    pdf_at = pdf_at.saturating_add(1);
                }
                Edit::Md => md_at = md_at.saturating_add(1),
                Edit::Pdf => pdf_at = pdf_at.saturating_add(1),
            }
        }
        assert_eq!((md_at, pdf_at), (md.len(), pdf.len()));
    }
}
