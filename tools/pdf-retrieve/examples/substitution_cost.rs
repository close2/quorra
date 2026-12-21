//! What it would cost to check this project's citations against the PDF instead of `doc/md/`.
//!
//! `cargo run --profile gates -p pdf-retrieve --example substitution_cost -- [--residue <file>]`
//!
//! `doc/todo/36`'s success condition is that `tools/conformance` stops needing the Markdown
//! conversion of the standard, and `doc/todo/48`'s step 5 is the migration behind it. This
//! measures it by asking the *same two questions the gate asks* of both substrates and printing
//! where they disagree (ADR 9342 is the decision it priced):
//!
//! 1. **Clause existence.** Every distinct clause this tree cites, against the conversion's
//!    headings and against the numbered items of §12.3.3's outline. A number the outline does
//!    not carry is then looked for as a line of its own in the enclosing item's pages, which is
//!    how clause 3 prints its terms.
//! 2. **Verbatim quotation.** Every rustdoc blockquote the gate checks — the same population,
//!    the same exemptions, the same comparison, [`conformance::quote::occurs_in`] over
//!    [`conformance::quote::normalise`]d text — against the conversion's text for the clause it
//!    cites and against this reader's own extraction of that clause's pages, once as the page
//!    reads and once with §14.8.2.2's artifacts dropped. A quotation only the conversion holds is
//!    sorted by which of the conversion's own markup accounts for it ([`Markup`]).
//!
//! It is a measurement and not a gate: nothing this project generates may become what the gate
//! checks the standard against while the question of whether to switch is open (ADR 0252,
//! `doc/questions/Q2643`), and the point of the number is to decide that question rather than to
//! pre-empt it.
//!
//! **Its standard output names clauses, sites and counts and prints no sentence of the standard**,
//! so it may be read in the open — which is deliberate, because the whole reason to run it is to
//! write the number down (ADR 0187). `--residue` writes, for each quotation only the conversion
//! holds, where it parts from the extraction, and that is the standard's text: it goes to a file
//! outside the repository.

#![expect(
    clippy::print_stdout,
    clippy::expect_used,
    reason = "a measurement binary whose output is its purpose"
)]
#![expect(
    clippy::too_many_lines,
    reason = "one measurement, run once, whose two halves are only meaningful side by side: \
              splitting it would hide that both questions are asked of one pair of substrates"
)]

use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

use conformance::clause::{ClauseIndex, ClauseNumber};
use pdf_retrieve::Retrieval;

fn main() {
    let mut residue_to = None;
    let mut arguments = std::env::args().skip(1);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--residue" => residue_to = arguments.next(),
            other => {
                println!("unknown argument {other}: --residue <file>");
                return;
            }
        }
    }
    let root = conformance::workspace_root();
    let started = Instant::now();
    let markdown = ClauseIndex::read(&root.join(conformance::STANDARD))
        .expect("doc/md/ is unpacked; see doc/environment.md");
    println!(
        "doc/md/: {} headings in {:?}",
        markdown.headings().len(),
        started.elapsed()
    );

    let started = Instant::now();
    let retrieval = Retrieval::open(&root.join("doc/ISO_32000-2_sponsored_EC3.pdf"))
        .expect("the PDF is committed");
    // The PDF-side substrate for question 1: the outline's own numbers. Nothing is interpreted
    // to build it, which is why it is 40 ms against the conversion's 24 MB of Markdown.
    let numbered: BTreeMap<String, &str> = retrieval
        .sections()
        .iter()
        .filter_map(|section| {
            section
                .number
                .as_deref()
                .map(|number| (number.to_owned(), section.title.as_str()))
        })
        .collect();
    println!(
        "the PDF's outline: {} numbered items of {} in {:?}",
        numbered.len(),
        retrieval.sections().len(),
        started.elapsed()
    );

    let scanned = conformance::scan_tree(&root).expect("the source tree is readable");
    let citations = conformance::citations(&scanned);
    let distinct: BTreeSet<String> = citations
        .iter()
        .map(|(_, citation)| citation.number.to_string())
        .collect();
    let missing_from_outline: Vec<&String> = distinct
        .iter()
        .filter(|number| !numbered.contains_key(*number))
        .collect();
    let missing_from_markdown: Vec<&String> = distinct
        .iter()
        .filter(|number| {
            number
                .parse::<ClauseNumber>()
                .is_ok_and(|parsed| !markdown.contains(&parsed))
        })
        .collect();
    println!(
        "\n{} citations over {} distinct clauses",
        citations.len(),
        distinct.len()
    );
    println!("  {} not in doc/md/", missing_from_markdown.len());
    println!(
        "  {} not in the outline: {:?}",
        missing_from_outline.len(),
        missing_from_outline
    );

    // Question 2. Every page interpreted **once** per mode, because a per-section retrieval
    // re-reads the pages its neighbours share and 988 sections over 1023 pages is several times
    // the document. Two modes, because which extraction the gate would read is part of the
    // decision: as the page reads, and with §14.8.2.2's artifacts dropped.
    let as_read = extract(&retrieval, &pdf_retrieve::Wanted::default());
    let without_artifacts = extract(
        &retrieval,
        &pdf_retrieve::Wanted {
            drop_artifacts: true,
            ..pdf_retrieve::Wanted::default()
        },
    );
    let pages = &as_read;

    // A clause the outline does not number may still be printed: clause 3's terms are entries
    // of one outline item rather than items of their own. Each is looked for as a line of the
    // enclosing outline item's pages that is the number and nothing else.
    for number in &missing_from_outline {
        let enclosing = number.split('.').next().unwrap_or_default();
        let printed = pdf_model::retrieval::section(retrieval.sections(), enclosing)
            .and_then(|section| pages.get(section.first_page..=section.last_page))
            .is_some_and(|text| {
                text.iter()
                    .flat_map(|page| page.lines())
                    .any(|line| line.trim() == number.as_str())
            });
        println!(
            "  {number}: {} as a line of its own in clause {enclosing}'s pages",
            if printed { "printed" } else { "not printed" }
        );
    }

    let mut residue = String::new();
    for (mode, pages) in [
        ("as the page reads", &as_read),
        ("with the artifacts dropped", &without_artifacts),
    ] {
        let tally = compare(&scanned, &markdown, &retrieval, pages, &mut residue);
        println!("\nthe extraction {mode}:");
        tally.print();
    }
    if let Some(path) = residue_to {
        std::fs::write(&path, residue).expect("the residue file is writable");
        println!("the residue, with where each one parts from the extraction, is in {path}");
    }
}

/// Every page's text, read once with `wanted`, and how long that took.
fn extract(retrieval: &Retrieval, wanted: &pdf_retrieve::Wanted) -> Vec<String> {
    let started = Instant::now();
    let pages: Vec<String> = (0..retrieval.page_count())
        .map(|index| {
            retrieval
                .page(index, wanted)
                .map_or_default(|read| read.text)
        })
        .collect();
    let bytes: usize = pages.iter().map(String::len).sum();
    println!(
        "\nextracting all {} pages (artifacts dropped: {}): {:?}, {bytes} bytes",
        pages.len(),
        wanted.drop_artifacts,
        started.elapsed()
    );
    pages
}

/// The gate's quotation question asked of both substrates, over the gate's population.
///
/// `residue` is cleared and refilled with [`where_it_parts`]'s line for every quotation only
/// `doc/md/` holds.
fn compare(
    scanned: &[(std::path::PathBuf, conformance::citation::Scan)],
    markdown: &ClauseIndex,
    retrieval: &Retrieval,
    pages: &[String],
    residue: &mut String,
) -> Tally {
    // The gate's population, exactly: a blockquote attributed to another document is skipped
    // and an equation under a clause whose formulas the conversion dropped is unverifiable
    // there (`tests/conformance.rs`, `every_quotation_is_the_standards_own_words`).
    let mut tally = Tally::default();
    residue.clear();
    for (path, scan) in scanned {
        for quotation in &scan.quotations {
            tally.blockquotes = tally.blockquotes.saturating_add(1);
            if quotation.document.is_some() {
                tally.other_document = tally.other_document.saturating_add(1);
                continue;
            }
            let Some(number) = quotation
                .clause
                .as_ref()
                .filter(|number| markdown.contains(number))
            else {
                continue;
            };
            // The same question of the extraction: is the quotation inside the pages the outline
            // gives that clause? `ClauseIndex::holds_quotation` bounds its search by the
            // heading's line range and this bounds it by the section's pages, which is the same
            // claim in the substrate that has pages instead of lines — and a wider one, because a
            // page a clause shares with its neighbour is searched whole. Every outline item with
            // the number is asked, as the gate asks every heading: the amended §14.8.4.7.3 is a
            // second item near the end of the document.
            let wanted = number.to_string();
            let occurrences: Vec<String> = retrieval
                .sections()
                .iter()
                .filter(|section| section.number.as_deref() == Some(wanted.as_str()))
                .map(|section| {
                    conformance::quote::normalise(
                        &pages
                            .get(section.first_page..=section.last_page)
                            .unwrap_or_default()
                            .join("\n"),
                    )
                })
                .collect();
            let in_extraction = occurrences
                .iter()
                .any(|text| conformance::quote::occurs_in(text, &quotation.text));
            let text = occurrences.join(" ");
            let site = format!("{}:{}", path.display(), quotation.line);
            if quotation.text.contains('=') && markdown.dropped_a_formula(number) {
                tally.formula = tally.formula.saturating_add(1);
                if in_extraction {
                    tally.formula_in_extraction.push(site);
                }
                continue;
            }
            tally.checked = tally.checked.saturating_add(1);
            let in_markdown = markdown.holds_quotation(number, &quotation.text);
            match (in_markdown, in_extraction) {
                (true, true) => tally.both = tally.both.saturating_add(1),
                (true, false) => {
                    let class = Markup::first_that_explains(&text, &quotation.text);
                    let count = tally.markup.entry(class).or_default();
                    *count = count.saturating_add(1);
                    tally.only_markdown.push(site.clone());
                    residue.push_str(&where_it_parts(
                        class,
                        &site,
                        number,
                        &text,
                        &quotation.text,
                    ));
                }
                (false, true) => tally.only_extraction.push(site),
                (false, false) => tally.neither.push(site),
            }
        }
    }
    tally
}

/// The quotation half's counts, in the gate's own population.
#[derive(Default)]
struct Tally {
    blockquotes: usize,
    other_document: usize,
    formula: usize,
    formula_in_extraction: Vec<String>,
    checked: usize,
    both: usize,
    only_markdown: Vec<String>,
    markup: BTreeMap<Markup, usize>,
    only_extraction: Vec<String>,
    neither: Vec<String>,
}

impl Tally {
    fn print(&self) {
        println!(
            "\n{} blockquotes; {} attributed to another document, which neither substrate checks",
            self.blockquotes, self.other_document
        );
        println!(
            "  {} equations under a clause doc/md/ emptied of formulas: unverifiable there, \
             {} of them found in the extraction: {:?}",
            self.formula,
            self.formula_in_extraction.len(),
            self.formula_in_extraction
        );
        println!(
            "  {} checked, each by the gate's own comparison against both substrates:",
            self.checked
        );
        println!("    {} found in both", self.both);
        println!(
            "    {} only in doc/md/, the residue a switch would re-read: {:?}",
            self.only_markdown.len(),
            self.only_markdown
        );
        for (class, count) in &self.markup {
            println!("      {count:4} {class:?}");
        }
        println!(
            "    {} only in the extraction: {:?}",
            self.only_extraction.len(),
            self.only_extraction
        );
        println!("    {} in neither: {:?}", self.neither.len(), self.neither);
    }
}

/// Which of the conversion's own markup, carried into a quotation copied from it, accounts for
/// a quotation only `doc/md/` holds.
///
/// Each class is a fold applied on top of the ones before it, and a quotation is put in the first
/// class whose folds let the gate's comparison find it in the extraction. The folds are this
/// measurement's and not a proposal for the gate: under the PDF, each such quotation is one to
/// rewrite in the standard's characters, and the class says how mechanical that rewrite is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Markup {
    /// A Markdown list item's `- `, where the PDF sets a bullet `•` or sets nothing before a
    /// lettered item such as `a)`.
    ListMarker,
    /// `&lt;`, `&gt;` or `&amp;`, the conversion's escapes for the characters the PDF prints.
    Entity,
    /// A Markdown table's `|` between two cells, which the PDF draws as a rule. After the
    /// entities, because the standard also prints a `|` as a character: §12.3.5.2 names it.
    TableCell,
    /// None of the three: a quotation that needs reading against the page.
    Unexplained,
}

impl Markup {
    fn first_that_explains(haystack: &str, quotation: &str) -> Self {
        let haystack = haystack.replace('\u{2022}', " ");
        let mut quotation = quotation.to_owned();
        for (class, fold) in [
            (
                Self::ListMarker,
                Self::without_list_markers as fn(&str) -> String,
            ),
            (Self::Entity, |text: &str| {
                text.replace("&lt;", "<")
                    .replace("&gt;", ">")
                    .replace("&amp;", "&")
            }),
            (Self::TableCell, |text: &str| text.replace('|', " ")),
        ] {
            quotation = fold(&quotation);
            if conformance::quote::occurs_in(&haystack, &quotation) {
                return class;
            }
        }
        Self::Unexplained
    }

    /// The quotation with every `-` that stands alone between spaces, or opens it, taken out:
    /// the shape a Markdown list marker has once [`conformance::citation::Quotation::text`]
    /// has joined its lines.
    fn without_list_markers(text: &str) -> String {
        text.split_whitespace()
            .filter(|word| *word != "-")
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// One residue line for the `--residue` file: the site, and the first point at which the
/// quotation stops being found in the extraction, both sides shown from there.
///
/// Diagnosis only. The verdict is [`conformance::quote::occurs_in`]'s, and this repeats its
/// space-free form coarsely (spaces gone, case folded) to say *where* the two part.
fn where_it_parts(
    class: Markup,
    site: &str,
    clause: &ClauseNumber,
    haystack: &str,
    quotation: &str,
) -> String {
    let compact = |text: &str| -> Vec<char> {
        text.to_lowercase()
            .chars()
            .filter(|character| !character.is_whitespace())
            .collect()
    };
    let haystack: String = compact(haystack).into_iter().collect();
    let quotation = compact(&conformance::quote::normalise(quotation));
    // The longest prefix found is monotone in its length, so it is a binary search.
    let (mut found, mut missing) = (0_usize, quotation.len().saturating_add(1));
    while found.saturating_add(1) < missing {
        let middle = found.saturating_add(missing.saturating_sub(found) / 2);
        let prefix: String = quotation.iter().take(middle).collect();
        if haystack.contains(&prefix) {
            found = middle;
        } else {
            missing = middle;
        }
    }
    let prefix: String = quotation.iter().take(found).collect();
    let quoted: String = quotation.iter().skip(found).take(60).collect();
    let printed: String = haystack.find(&prefix).map_or_default(|at| {
        haystack
            .get(at.saturating_add(prefix.len())..)
            .unwrap_or_default()
            .chars()
            .take(60)
            .collect()
    });
    format!(
        "{class:?} {site} §{clause}: {found} of {} characters found\n  quoted  {quoted}\n  printed {printed}\n",
        quotation.len()
    )
}
