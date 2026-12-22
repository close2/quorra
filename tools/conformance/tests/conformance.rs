//! The conformance gate: citations checked against the standard, and the ledger kept honest.
//!
//! Runs with the rest of the workspace's tests and needs the standard's conversion in
//! `doc/md/`, which is **not tracked in the clear**: it is in the private submodule `doc/specs`,
//! which a developer checks out (ADR 5429). None of these has a skip path, and unlike the pdf.js corpus
//! that is deliberate — a missing corpus costs a ratchet, a missing standard costs every citation
//! in the tree its only check, and a gate that went quiet about that would be worse than one that
//! fails.
//!
//! Three of the four failures below have been seen for real, which is why they are here:
//! `§8.9.6.5` and `§11.4.5.6` were cited for a year and name nothing; three of five sampled
//! quotations were paraphrases wearing quotation marks; and 146 citations existed beside no
//! record of what any of those clauses required.

#![expect(
    clippy::print_stdout,
    reason = "the gate reports the coverage summary it ratchets, which is the point of \
              running it"
)]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use conformance::clause::ClauseIndex;
use conformance::ledger::{self, Ledger, Status};
use conformance::quote;

#[path = "../test-support/standard_pdf.rs"]
mod standard_pdf;
use standard_pdf::{STANDARD_PDF, StandardPdf};

/// How many blockquotes `doc/md/` holds and this project's own reading of the standard's PDF does
/// not.
///
/// **This number may only fall** (ADR 9806, the owner's A2643). Each is a quotation that copied the
/// conversion's markup — a list's `- `, an entity, a table's `|` — where the PDF prints something
/// else, and it falls by rewriting the quotation in the standard's own characters. A new quotation
/// is written from the PDF.
const HELD_BY_THE_CONVERSION_ALONE_CEILING: usize = 28;

/// How many subclauses nobody has read against this code.
///
/// **This number may only fall.** It is the project's honest count of unasked questions, and
/// it started at nearly all of them: the ledger was generated with every row `unreviewed`
/// except clause 13's, which principle 5 excludes by name, and the clauses the source already
/// cited (ADR 0016).
///
/// Lowering it means reading a clause family against the code and recording what is there —
/// 20 to 60 minutes for a family, and the only instrument in this tree that can find a
/// requirement nobody has thought about. Neither gate that renders a page can: a corpus
/// ranks what documents ask for, and a demand curve cannot rank a requirement no file
/// exercises.
/// **Zero**, which is what it was written to reach (ADR 0061): every one of
/// the standard's 823 technical subclauses has been read against this code and carries a status
/// and a note. The ratchet stays because the ledger grows — a row added by a future edition of
/// the standard, or by `bin/ledger` finding a subclause this file lacks, arrives `unreviewed`
/// and fails here immediately.
const UNREVIEWED_CEILING: usize = 0;

/// How many `implemented` rows name a whole test *file* rather than a test.
///
/// **This number may only fall**, and it exists because of two rows found wrong in exactly the
/// same way. §8.7.3.1's said "`/BBox` clips the cell" and §8.7.2's said
/// the pattern base "is what `base` holds while a form is being run"; both were written from
/// the clause, both were true of no code, and neither could have been caught here — a row that
/// names `tests/tiling.rs` names a file that passes whatever it contains.
///
/// A row naming `file.rs::a_test` is a claim something would fail if it stopped being true. A
/// row naming `file.rs` is a claim nothing checks. The gate cannot tell whether a named test
/// *covers* the clause, so this is a count rather than a rule; what it does is keep the
/// population where a false claim can hide from growing, and say how large it is.
///
/// **It reached 0 without one row merely renamed.** §7.10's ten
/// rows all named `tests/shadings.rs` and the sampled-function row was wrong twice over — "all
/// five of Table 39's sample widths" where the table lists **eight**, and a `/Order` read
/// nowhere at all (ADR 0098). §7.5's nine found §7.5.6's "most recent copy" rule not reaching a
/// deletion, so the reader resurrected objects their file had removed (ADR 0100). Clause 8's
/// seventeen found the `DeviceCMYK` silence still recorded in four places after `CLAUDE.md`
/// disproved it, and three rows with no test that could fail — §8.7.4.5.2 among
/// them, `implemented` while `shadings.rs`'s fourteen tests contained not one `/ShadingType 1`
/// (ADR 0101). The last twenty-three closed it (ADR 0102).
///
/// **At zero the assertion below is `==`, and that is the point**: a new `implemented` row
/// arriving with a file for evidence now fails the build rather than raising a number.
const FILE_ONLY_EVIDENCE_CEILING: usize = 0;

/// How many `implemented` rows are held by no fixture — every test they name is a corpus
/// witness, an ignored walk, a census or a whole file ([`ledger::Problem::OnlyWalks`]).
///
/// **This number may only fall.** Such a row's evidence is the robustness instrument: a walk
/// passes when nothing crashed and the floors held, and a corpus witness on a machine without
/// the checkout returns having read nothing. Under the owner's A100 the requirement still counts
/// as executed — it runs, under the control that a corpus is present — so the status stands and
/// what is owed is a fixture whose expected value the clause derives (principle 5). The count is
/// `cargo run -p conformance --bin ledger`'s `held by` line; ADR 1497 is the argument.
///
/// **At zero**, a new `implemented` row whose every test reads a corpus fails the build rather
/// than raising a number (ADR 1509).
const ONLY_WALKS_CEILING: usize = 0;

/// How many `inapplicable` rows do not quote, verbatim, the sentence of the standard their
/// condition rests on ([`ledger::Problem::ConditionUnquoted`]).
///
/// **This number may only fall, and the assertion is `==`.** `doc/PLAN.md` §5a makes an
/// `inapplicable` row's condition the standard's, read in its clause — a marking device, a
/// PostScript printer, a capturing application, a feature §3.15 says should be ignored — and
/// `CLAUDE.md` principle 5 says such a claim decays: §10.5's transfer functions sat under
/// "inapplicable" on a condition this tree had written for itself. A condition in prose is
/// re-read by nobody; a condition in quotation marks is re-read against `doc/md/` by every run of
/// this gate. A row that rises into the count needs its sentence, and a row that leaves it lowers
/// the ceiling to the figure printed here (ADR 1535).
const CONDITION_UNQUOTED_CEILING: usize = 0;

/// How many `partial` rows name a whole test *file* rather than a test.
///
/// **This number may only fall**, and it exists because the ratchet above was never pointed at
/// the other status that owes a test. `check_evidence` requires a `partial` row to name a `test`
/// for the same reason it requires one of an `implemented` row — the status says *some* of the
/// clause's requirements are executed, and the named test is the evidence for that half — but the
/// count above filters on [`Status::Implemented`], so 222 rows, a third of the ledger, were
/// outside it. Twenty-three of them named a file.
///
/// **The shape is why this is a ratchet rather than a reading list** (ADR 0778): §8.7.4.5.7's
/// backwards fold-over rule sat under a row whose evidence was `tests/shadings.rs`, a file that
/// passes whatever it contains — and a file holding no type 6 or type 7 fixture at all. A row
/// naming
/// `file.rs::a_test` is a claim something would fail if it stopped being true; a row naming
/// `file.rs` is a claim nothing checks, and neither status is exempt from that.
///
/// The gate cannot tell whether a named test *covers* the clause, so this is a count rather than
/// a rule: what it does is keep the population where a false claim can hide from growing, and say
/// which rows are in it.
///
/// **The weakest shape on the list is a row whose file is a *gate*'s**, and the §8.10.4
/// reference-`XObject` family was three such rows: `tests/corpus.rs` passes for every document in
/// a corpus that holds not one reference `XObject`, so it could not have failed for anything the
/// clause says. A fixture pair replaced it, and the reading that produced it found two false
/// sentences about `crate::file_spec`'s callers — which is what a reading list is for.
///
/// **And the list's second entry is a test that passes for the wrong reason**, which no count can
/// see and only the plant that calibrates a named test can: §7.6's evidence became
/// `an_unspecified_revision_is_refused_by_name`, and that test asserted the refusal's sentence
/// contained `"/R 5"` — which §7.6.4.1's crypt-filter refusal contains too, so revision 5 could be
/// accepted outright with the test green. Naming a test is where a row's claim gets read; the
/// ratchet is what makes somebody read it.
///
/// **At 0, and the last five were the aggregates.** §8.6.6, §11.7.5, §14.9
/// and §7.7 are rows *over a family*, and a family's evidence is one named test per child that
/// states requirements — which is a shape a rename cannot produce and is why they were left until
/// last. The reading that produced them found what a whole-file row hides: `/Pattern`'s underlying
/// colour space can be dropped entirely without failing a test in this tree, because §8.7.3.3's
/// fallback by operand count answers identically for every device space, and only a base that is
/// `Indexed`, `Lab`, `ICCBased` or `Separation` could tell them apart. §8.6.6.5's reverting rule —
/// a `/None` component passed to the tint transform rather than discarded — had no test at all.
///
/// **At zero the assertion below is `==`, exactly as the ratchet above it became**: a `partial`
/// row arriving with a file for evidence now fails the build rather than raising a number.
const PARTIAL_FILE_ONLY_EVIDENCE_CEILING: usize = 0;

/// How many `§` name a section of a document their line does not identify.
///
/// **This number may only fall.** A `§3a` is a section of *something* — the letter suffix is
/// proof it is not a clause of ISO 32000-2, whose numbered headings carry no letter but an
/// annex's opening one — and nothing else on the line says of what. It is the one shape in this
/// population that cannot be checked by anything, and the fix is one edit: name the document in
/// front of the sign, the way the several hundred `` `doc/todo/NN` §N `` citations beside them
/// already do.
///
/// Nearly all of it is `doc/oracle-and-corpus.md` §3a in `pdf-model`'s oracle — one document,
/// cited by its section alone, a hundred lines below the last mention of its name (ADR 0987). A
/// ceiling rather than zero because the sites are in three crates, and a ratchet rather than a
/// count because the cheapest moment to name the document is the round that writes the comment.
const UNNAMED_SECTION_CEILING: usize = 46;

/// Clauses this tree cites while their rows still say nobody has read them.
///
/// **The rule is that a clause the code cites may not be `unreviewed`** — code that names a
/// clause has read it closely enough to name it, and leaving the row empty is how 146
/// citations came to exist beside no record of what any of them required. This list is the
/// debt that rule found on its first run, and it is a ratchet in both directions: a clause
/// not on it fails the gate immediately, and a clause on it that *has* been reviewed must be
/// deleted from it.
///
/// It is a list rather than a count because the alternative was worse. Making the first run
/// green would have meant filling thirty-six rows in one sitting, and a row filled to make a
/// gate pass is exactly the rubber stamp the ledger exists to prevent — this project's own
/// habit says a clause-family review costs 20 to 60 minutes and produces findings, which is
/// not something to do thirty-six of against the clock.
/// Empty (ADR 0043), and worth keeping as a ratchet rather than
/// deleting: a clause the code cites and nobody has read is the cheapest debt this project
/// can accrue, and an empty list fails loudly the moment one appears.
const REVIEW_OWED: &[&str] = &[];

/// Every `§` in the tree names a clause ISO 32000-2 has.
///
/// The cheapest check here and the one with the best record: two of the thirty-six distinct
/// clause numbers this tree cited were wrong, and both had been copied into further comments
/// and into two written reports before anything looked.
#[test]
fn every_citation_names_a_clause_that_exists() {
    let root = conformance::workspace_root();
    let index = ClauseIndex::read(&root.join(conformance::STANDARD)).expect("the standard");
    let scanned = conformance::scan_tree(&root).expect("the tree's sources");

    let mut wrong = String::new();
    let mut citations = 0usize;
    // The sections of this project's own documents, which are not citations of the standard
    // (ADR 0987). Per document, and separately the ones no line names a document for.
    let mut sections: BTreeMap<String, usize> = BTreeMap::new();
    let mut resolved = 0usize;
    let mut unattributed = 0usize;
    for (path, scan) in &scanned {
        for section in &scan.sections {
            if section
                .would_resolve_as()
                .is_some_and(|number| index.contains(&number))
            {
                resolved = resolved.saturating_add(1);
            }
            match &section.document {
                Some(document) => {
                    let count: &mut usize = sections.entry(document.clone()).or_default();
                    *count = count.saturating_add(1);
                }
                None => unattributed = unattributed.saturating_add(1),
            }
        }
        for citation in &scan.citations {
            citations = citations.saturating_add(1);
            if !index.contains(&citation.number) {
                let _ = writeln!(
                    wrong,
                    "{}:{}: §{} is not a clause of ISO 32000-2",
                    path.display(),
                    citation.line,
                    citation.number
                );
            }
        }
        for malformed in &scan.malformed {
            let _ = writeln!(
                wrong,
                "{}:{}: `§{}` is not a citation this checker can read",
                path.display(),
                malformed.line,
                malformed.text
            );
        }
        for foreign in &scan.foreign {
            let _ = writeln!(
                wrong,
                "{}:{}: a `§` after {}, which is not ISO 32000-2. Write \"{} section N\": a `§` \
                 here is checked against this standard's clauses and would pass by landing on \
                 one.",
                path.display(),
                foreign.line,
                foreign.document,
                foreign.document
            );
        }
    }

    // The inventory is printed before the verdict, and for two reasons. It is what the citation
    // count below has to be read against — a section moved into this population leaves the
    // citation count as a reclassification rather than a tree that stopped citing the standard
    // (ADR 0987) — and a gate failing on one line should still say what it
    // read on all the others.
    let total: usize = sections
        .values()
        .sum::<usize>()
        .saturating_add(unattributed);
    println!(
        "{total} `\u{a7}` naming a section of one of this project's own documents rather than a \
         clause, {resolved} of which resolve against ISO 32000-2 and were counted as citations \
         of it until the classification existed:"
    );
    for (document, count) in &sections {
        println!("  {count:4} {document}");
    }
    println!(
        "  {unattributed:4} (no document named on the line, and the number proves it is not a \
         clause)"
    );

    assert!(
        citations > 100,
        "only {citations} citations found: the scan is not reaching the tree"
    );
    assert!(wrong.is_empty(), "\n{wrong}");
    println!("{citations} citations, all naming clauses the standard has");
    assert!(
        unattributed <= UNNAMED_SECTION_CEILING,
        "{unattributed} `\u{a7}` name a section of a document nothing on their line identifies, \
         over a ceiling of {UNNAMED_SECTION_CEILING}. Name the document in front of the sign: \
         nothing can check `\u{a7}3a`, and only its letter suffix says it is not clause 3."
    );
}

/// Every rustdoc blockquote is the standard's own words, within the clause it cites.
///
/// `CLAUDE.md` principle 5: quotation marks mean verbatim, and a load-bearing normative
/// sentence goes in as a blockquote under its clause number so that this test can find it.
/// Paraphrase is fine and often clearer — paraphrase that claims to be a quote is not.
///
/// **The PDF is asked first and `doc/md/` second** (ADR 9806): the PDF is the standard, and the
/// conversion has lost characters from it that a correct quotation carries. One only the conversion
/// holds passes and is counted, under [`HELD_BY_THE_CONVERSION_ALONE_CEILING`]; one only the PDF
/// holds passes and is printed, because the PDF is searched by the clause's pages and those are
/// shared with its neighbours. An equation is checked like any other quotation: `doc/md/` drops
/// the formulas it could not decode, and the PDF prints them.
///
/// Compared with layout, Markdown markup and typography normalised away, and with `…`
/// allowed to elide, so what is left is the words.
#[test]
fn every_quotation_is_the_standards_own_words() {
    let root = conformance::workspace_root();
    let index = ClauseIndex::read(&root.join(conformance::STANDARD)).expect("the standard");
    let started = std::time::Instant::now();
    let mut pdf = StandardPdf::read(&root.join(STANDARD_PDF)).expect("the standard's PDF");
    let (pages, clauses) = pdf.extent();
    println!(
        "{STANDARD_PDF}: {pages} pages and {clauses} numbered outline items read in {:.1} s",
        started.elapsed().as_secs_f64()
    );
    let scanned = conformance::scan_tree(&root).expect("the tree's sources");

    let mut wrong = String::new();
    let mut quotations = 0usize;
    let mut elsewhere: BTreeMap<String, usize> = BTreeMap::new();
    let mut conversion_alone: Vec<String> = Vec::new();
    let mut pdf_alone: Vec<String> = Vec::new();
    for (path, scan) in &scanned {
        for quotation in &scan.quotations {
            quotations = quotations.saturating_add(1);
            let site = format!("{}:{}", path.display(), quotation.line);
            // A blockquote attributed to another document is that document's words, not the
            // standard's, and checking it against a clause it never claimed to be from would
            // report correct writing. `citation::Quotation::document` carries the argument and
            // the rule that keeps it from being an escape hatch.
            if let Some(document) = &quotation.document {
                *elsewhere.entry(document.clone()).or_default() += 1usize;
                continue;
            }
            let Some(clause) = &quotation.clause else {
                let _ = writeln!(
                    wrong,
                    "{site}: a quotation with no clause cited before it in the same comment. \
                     An unattributed quotation is one nothing can check."
                );
                continue;
            };
            if !index.contains(clause) {
                continue; // Already a failure of the citation test; not worth saying twice.
            }
            match (
                pdf.holds_quotation(clause, &quotation.text),
                index.holds_quotation(clause, &quotation.text),
            ) {
                (true, true) => {}
                (true, false) => pdf_alone.push(format!("{site} §{clause}")),
                (false, true) => conversion_alone.push(format!("{site} §{clause}")),
                (false, false) => {
                    let _ = writeln!(
                        wrong,
                        "{site}: §{clause} does not contain\n    {}\n  as written, in \
                         {STANDARD_PDF} or in doc/md/. If it is a paraphrase, drop the blockquote \
                         and say it in prose.",
                        quote::normalise(&quotation.text)
                    );
                }
            }
        }
    }

    println!(
        "{} blockquote(s) only the standard's PDF holds, and not doc/md/ (words of a neighbouring \
         clause on a shared page would show here):",
        pdf_alone.len()
    );
    for site in &pdf_alone {
        println!("  {site}");
    }
    println!(
        "{} blockquote(s) only doc/md/ holds, against a ceiling of \
         {HELD_BY_THE_CONVERSION_ALONE_CEILING} that may only fall:",
        conversion_alone.len()
    );
    for site in &conversion_alone {
        println!("  {site}");
    }
    let borrowed: usize = elsewhere.values().sum();
    println!(
        "{borrowed} blockquote(s) attributed to a document that is not ISO 32000-2, which this \
         gate counts and cannot check:"
    );
    for (document, count) in &elsewhere {
        println!("  {count:4} {document}");
    }

    assert!(wrong.is_empty(), "\n{wrong}");
    println!(
        "{} quotations of the standard, all verbatim within the clause they cite",
        quotations.saturating_sub(borrowed)
    );
    assert!(
        conversion_alone.len() <= HELD_BY_THE_CONVERSION_ALONE_CEILING,
        "{} blockquotes are held by doc/md/ alone, over a ceiling of \
         {HELD_BY_THE_CONVERSION_ALONE_CEILING}. Write the new one in the characters the standard's \
         PDF prints:\n{}",
        conversion_alone.len(),
        conversion_alone.join("\n")
    );
}

/// Every `Table N` a comment names is a table the standard has, and its title is printed.
///
/// The clause half of a citation is checked by the test above; the table half is checked here,
/// because a table number can be wrong beside a right clause. Four comments, two tests and a
/// written report once said
/// "§9.3.6 Table 106" for the text rendering modes, which are Table 104 — Table 106 is the
/// text-*positioning* operators, two subclauses away. The clause existed, the table existed,
/// and the pair was wrong.
///
/// # The stronger rule was tried and does not hold
///
/// The obvious check is that the clause cited beside a table reference must be one the
/// standard discusses that table in. It fails 14 of this tree's references and **all
/// fourteen are correct writing**: a comment about §9.3.5 that says "Table 103 names exactly
/// four operators" is naming Table 103 truthfully, and Table 103 belongs to §9.3.1. A
/// comment routinely cites a clause and names a table from another, because a sentence about
/// one thing often needs the other. A gate with fourteen exceptions out of twenty-five is
/// not a gate.
///
/// So the assertion is the weaker true one — the number names a table that exists — and the
/// *title* is printed for every distinct table the tree cites. That listing is what would
/// have caught the original error in one glance: "Table 106 — Text-positioning operators"
/// beside a file that is entirely about rendering modes. A checker cannot read a comment's
/// intent; a person reading eleven lines can.
///
/// # And the tables this does not check are named, rather than silently dropped
///
/// A table another standard captions is not one of these (ADR 0760): `ISO/TS 32002 Table 3` is
/// where the supported ECDSA curves are, ISO 32000-2's Table 3 is the escape sequences in literal
/// strings, and a reference to the first resolved against the second would print the wrong
/// document's title beside it. `ForeignTable` is the rule and it
/// is `read_citations`'s own — the failure is `ForeignCitation`'s, one level down.
///
/// They are *printed* rather than reported: naming another standard before its table is
/// correct writing, unlike naming one before a `§`. What a checker owes is to say where it did
/// not look.
#[test]
fn every_table_reference_names_a_table_the_standard_has() {
    let root = conformance::workspace_root();
    let index = ClauseIndex::read(&root.join(conformance::STANDARD)).expect("the standard");
    let scanned = conformance::scan_tree(&root).expect("the tree's sources");

    let mut wrong = String::new();
    // Which files cite each table, so the listing below can be read as a *pairing* rather than
    // as an inventory. The title alone catches a mismatched pair in one glance —
    // "Table 128 — Entries in a Type 1 halftone dictionary" cited by a module about embedded
    // font programs — but only for a reader who already suspected that module. Printing the
    // citer beside the title is what makes the mismatch legible without adding the stronger
    // rule this test's own documentation measured and rejected.
    let mut citers: BTreeMap<u16, BTreeSet<String>> = BTreeMap::new();
    let mut cited: BTreeMap<u16, BTreeSet<String>> = BTreeMap::new();
    let mut elsewhere: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (path, scan) in &scanned {
        for reference in &scan.tables {
            let site = format!("{}:{}", path.display(), reference.line);
            match index.table_title(reference.table) {
                Some(title) => {
                    cited
                        .entry(reference.table)
                        .or_default()
                        .insert(title.to_owned());
                    citers
                        .entry(reference.table)
                        .or_default()
                        .insert(path.display().to_string());
                }
                None => {
                    let _ = writeln!(
                        wrong,
                        "{site}: ISO 32000-2 has no Table {}",
                        reference.table
                    );
                }
            }
        }
        for reference in &scan.foreign_tables {
            elsewhere
                .entry(reference.document.clone())
                .or_default()
                .insert(reference.designation.clone());
        }
    }

    assert!(wrong.is_empty(), "\n{wrong}");
    println!("{} distinct tables cited by this tree:", cited.len());
    for (number, titles) in &cited {
        for title in titles {
            println!("  Table {number} — {title}");
        }
        if let Some(files) = citers.get(number) {
            for file in files {
                println!("      cited by {file}");
            }
        }
    }
    println!("and the tables of other documents, which nothing here can check:");
    for (document, designations) in &elsewhere {
        for designation in designations {
            println!("  {document} Table {designation}");
        }
    }
}

/// Every `Table <designation>` a comment names is a table the standard captions, whether or
/// not a `u16` can hold the designation.
///
/// The test above is the same question over the *numbered* population: `read_tables` takes the
/// digits after `Table ` and stops, so `Table Annex O.3`, `Table D.2` and `Table 125a` would be
/// no reference to anything and nothing could be wrong about them. The wider population is the
/// one `spec-errata renumbered` reads (ADR 0746), and the tree cites forty-odd designations that
/// are not numbers.
///
/// The assertion is the weaker true one for the same reason the numbered test gives: that the
/// designation names a table the standard has. What is printed is the designations no `u16` can
/// carry, with their titles, because those are the ones the listing above cannot show.
#[test]
fn every_table_designation_names_a_table_the_standard_captions() {
    let root = conformance::workspace_root();
    let index = ClauseIndex::read(&root.join(conformance::STANDARD)).expect("the standard");
    let scanned = conformance::scan_tree(&root).expect("the tree's sources");

    let mut wrong = String::new();
    let mut cited: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (path, scan) in &scanned {
        for reference in &scan.designations {
            let site = format!("{}:{}", path.display(), reference.line);
            match index.designated_table_title(&reference.designation) {
                Some(title) => {
                    if reference.designation.parse::<u16>().is_err() {
                        cited
                            .entry(reference.designation.clone())
                            .or_default()
                            .insert(title.to_owned());
                    }
                }
                None => {
                    let _ = writeln!(
                        wrong,
                        "{site}: ISO 32000-2 captions no Table {}. If it is another \
                         standard's, name that standard immediately before the word; if it is \
                         a designation an erratum writes, write the designation rather than a \
                         citation of a caption no reader can find.",
                        reference.designation
                    );
                }
            }
        }
    }

    assert!(wrong.is_empty(), "\n{wrong}");
    println!(
        "{} distinct designations no `u16` can carry, all captioned by the standard:",
        cited.len()
    );
    for (designation, titles) in &cited {
        for title in titles {
            println!("  Table {designation} — {title}");
        }
    }
}

/// The ledger's rows are the standard's subclauses, and every claim in it is well formed.
///
/// What this establishes is that a claim is checkable: the clause exists, the row is where
/// it belongs, the code and test it names are on disk, an `out-of-scope` row names one of
/// principle 5's closed exclusions, and no clause the code cites is still `unreviewed`.
/// Whether the code implements the clause is not checkable and is not attempted.
#[test]
fn the_ledger_agrees_with_the_standard_and_with_the_tree() {
    let root = conformance::workspace_root();
    let index = ClauseIndex::read(&root.join(conformance::STANDARD)).expect("the standard");
    let scanned = conformance::scan_tree(&root).expect("the tree's sources");
    let ledger = Ledger::read(&root.join(conformance::LEDGER)).expect("the ledger");

    let problems = ledger::check(&ledger, &index, &conformance::citations(&scanned), &root);
    let problems = conditions_hold_their_ratchet(problems);
    let mut report = String::new();
    let mut owed_and_still_owed = Vec::new();
    let mut only_walks = Vec::new();
    for problem in &problems {
        if let ledger::Problem::OnlyWalks { clause, .. } = problem {
            only_walks.push(clause.to_string());
            continue;
        }
        if let ledger::Problem::CitedButUnreviewed { clause, .. } = problem
            && REVIEW_OWED.contains(&clause.to_string().as_str())
        {
            owed_and_still_owed.push(clause.to_string());
            continue;
        }
        let _ = writeln!(report, "  {problem}");
    }
    assert!(problems.is_empty() || report.is_empty(), "\n{report}");

    // The other direction, which is what makes it a ratchet rather than a list: a clause
    // that has been reviewed must leave, or the list stops meaning "owed".
    let settled: Vec<&&str> = REVIEW_OWED
        .iter()
        .filter(|clause| !owed_and_still_owed.iter().any(|owed| owed == *clause))
        .collect();
    assert!(
        settled.is_empty(),
        "REVIEW_OWED names {settled:?}, which no longer need reviewing. Delete those lines."
    );
    println!("{} cited clauses still owe a review", REVIEW_OWED.len());

    only_walks_hold_their_ratchet(&only_walks);

    let counts = ledger.counts();
    let unreviewed = counts
        .iter()
        .find(|(status, _)| *status == Status::Unreviewed)
        .map_or(0, |(_, count)| *count);

    println!("conformance ledger: {} subclauses", ledger.rows.len());
    for (status, count) in &counts {
        if *count > 0 {
            println!("  {status:<13} {count}");
        }
    }

    // The counts above are rows; this is *work*. A heading whose subclauses still owe something
    // cannot be assigned to a round — it flips when its last child flips — so the debt is the
    // unsettled rows that are not headings, and reading the first number as the second is how
    // "206 partial rows" came to mean 206 pieces of work. ADR 1035.
    let owing = ledger.owing().len();
    let unsettled = ledger.rows.iter().filter(|row| row.status.owes()).count();
    println!(
        "  {owing} of the {unsettled} unsettled rows owe a debt of their own; the other {} are \
         headings carrying their subclauses'",
        unsettled - owing
    );
    println!("{}", by_clause(&ledger));

    // Evidence that is a whole file cannot fail when a claim stops being true; see
    // `FILE_ONLY_EVIDENCE_CEILING` for the two rows that taught this.
    let file_only: Vec<String> = ledger
        .rows
        .iter()
        .filter(|row| row.status == Status::Implemented)
        .filter(|row| !row.test.iter().any(|test| test.contains("::")))
        .map(|row| row.clause.to_string())
        .collect();
    println!(
        "  {} of the implemented rows name a test file rather than a test",
        file_only.len()
    );
    assert!(
        file_only.len() == FILE_ONLY_EVIDENCE_CEILING,
        "{} implemented rows name a whole file as their evidence, against the ratchet of \
         {FILE_ONLY_EVIDENCE_CEILING}: {file_only:?}. A row that names a file names something \
         that passes whatever it contains. This number may only fall, and it has reached zero: \
         name the test that would fail if the row stopped being true, and write it if there is \
         none.",
        file_only.len()
    );

    // The same instrument, pointed at the other status that owes a test; see
    // `PARTIAL_FILE_ONLY_EVIDENCE_CEILING` for why it was outside the count above.
    let partial_file_only: Vec<String> = ledger
        .rows
        .iter()
        .filter(|row| row.status == Status::Partial)
        .filter(|row| !row.test.iter().any(|test| test.contains("::")))
        .map(|row| row.clause.to_string())
        .collect();
    println!(
        "  {} of the partial rows name a test file rather than a test: {partial_file_only:?}",
        partial_file_only.len()
    );
    assert!(
        partial_file_only.len() == PARTIAL_FILE_ONLY_EVIDENCE_CEILING,
        "{} partial rows name a whole file as their evidence, against the ratchet of \
         {PARTIAL_FILE_ONLY_EVIDENCE_CEILING}: {partial_file_only:?}. A row that names a file \
         names something that passes whatever it contains. This number may only fall, and it has \
         reached zero: name the test that would fail if the implemented half of the row stopped \
         being true, and write it if there is none.",
        partial_file_only.len()
    );

    assert_eq!(
        unreviewed, UNREVIEWED_CEILING,
        "{unreviewed} subclauses are unreviewed, against the ratchet of \
         {UNREVIEWED_CEILING}. This number may only fall, and it has reached zero: a row that \
         arrives `unreviewed` — because the standard gained a subclause, or because `bin/ledger` \
         found one this file lacks — has to be read before the build is green again."
    );
}

/// Rows whose every test is the robustness instrument are admitted by name up to a ratchet that
/// may only fall. See `ONLY_WALKS_CEILING`.
fn only_walks_hold_their_ratchet(only_walks: &[String]) {
    println!(
        "  {} implemented rows are held by no fixture, only by walks or corpus witnesses: {}",
        only_walks.len(),
        only_walks.join(" ")
    );
    assert!(
        only_walks.len() == ONLY_WALKS_CEILING,
        "{} implemented rows name no fixture, against the ratchet of {ONLY_WALKS_CEILING}: \
         {only_walks:?}. This number may only fall. A row that rose into it needs the fixture \
         whose expected value its clause derives; a row that left it lowers the ceiling to the \
         count printed here (ADR 1497).",
        only_walks.len()
    );
}

/// `inapplicable` rows that do not quote their condition are admitted by name up to a ratchet
/// that may only fall. See `CONDITION_UNQUOTED_CEILING`. Returns every other problem.
fn conditions_hold_their_ratchet(problems: Vec<ledger::Problem>) -> Vec<ledger::Problem> {
    let mut unquoted = Vec::new();
    let mut rest = Vec::new();
    for problem in problems {
        match problem {
            ledger::Problem::ConditionUnquoted { clause, grounding } => {
                unquoted.push(format!("{clause} ({grounding})"));
            }
            other => rest.push(other),
        }
    }
    println!(
        "  {} inapplicable rows do not quote their condition: {}",
        unquoted.len(),
        unquoted.join(", ")
    );
    assert!(
        unquoted.len() == CONDITION_UNQUOTED_CEILING,
        "{} inapplicable rows do not quote the standard's sentence their condition rests on, \
         against the ratchet of {CONDITION_UNQUOTED_CEILING}: {unquoted:?}. This number may only \
         fall. Quote the clause's sentence verbatim in the note, or move the row if the clause \
         states no such condition; a row that left the count lowers the ceiling (ADR 1535).",
        unquoted.len()
    );
    rest
}

/// The per-clause breakdown, which is what says where the debt is rather than how much.
fn by_clause(ledger: &Ledger) -> String {
    let mut out = String::from("  clause  rows  unreviewed\n");
    for clause in ledger::NORMATIVE_CLAUSES {
        let rows: Vec<_> = ledger
            .rows
            .iter()
            .filter(|row| row.clause.clause() == Some(clause))
            .collect();
        let unreviewed = rows
            .iter()
            .filter(|row| row.status == Status::Unreviewed)
            .count();
        let _ = writeln!(out, "  {clause:>6}  {:>4}  {unreviewed:>10}", rows.len());
    }
    out
}

/// The ledger's own prose names clauses and tables the standard has.
///
/// The notes are the densest writing about ISO 32000-2 in this project — one per subclause,
/// most of them naming other clauses and numbered tables — and the citation scan reads Rust
/// sources while the ledger is TOML, so this reads the notes. Its first run found **three wrong
/// table numbers** (ADR 0072), each of them ISO 32000-1's number for a
/// table ISO 32000-2 renumbered: the namespace dictionary called Table 358, the attribute
/// object dictionary called Table 363, and an object reference's `/Obj` called Table 362. All
/// three read exactly like correct writing, which is the same shape as the `§9.3.6 Table 106`
/// the table test above describes in the code.
///
/// The clause half is a stricter check than the table half for the same reason it is in the
/// code: a wrong clause number names nothing, while a wrong table number names another table.
/// So the tables are also *printed* with their titles, as they are for the tree.
#[test]
fn the_ledgers_own_prose_names_clauses_and_tables_that_exist() {
    let root = conformance::workspace_root();
    let index = ClauseIndex::read(&root.join(conformance::STANDARD)).expect("the standard");
    let ledger = Ledger::read(&root.join(conformance::LEDGER)).expect("the ledger");

    let mut wrong = String::new();
    let mut citations = 0usize;
    let mut sections = 0usize;
    let mut tables: BTreeMap<u16, BTreeSet<String>> = BTreeMap::new();
    for row in &ledger.rows {
        let Some(note) = &row.note else { continue };
        let scan = conformance::citation::scan_prose(note);
        // A note cites this project's own documents as freely as the code does — `doc/todo/10`
        // §3's residue, `doc/todo/02` §2's line — and none of those is a citation of a clause
        // (ADR 0987). They are counted here rather than reported, for `citation::ProjectSection`'s
        // reason.
        sections = sections.saturating_add(scan.sections.len());
        for citation in &scan.citations {
            citations = citations.saturating_add(1);
            if !index.contains(&citation.number) {
                let _ = writeln!(
                    wrong,
                    "  the ledger's §{} row cites §{}, which is not a clause of ISO 32000-2",
                    row.clause, citation.number
                );
            }
        }
        for foreign in &scan.foreign {
            let _ = writeln!(
                wrong,
                "  the ledger's §{} row puts a `§` after {}, which is not ISO 32000-2",
                row.clause, foreign.document
            );
        }
        for table in &scan.tables {
            match index.table_title(table.table) {
                Some(title) => {
                    tables
                        .entry(table.table)
                        .or_default()
                        .insert(title.to_owned());
                }
                None => {
                    let _ = writeln!(
                        wrong,
                        "  the ledger's §{} row names Table {}, which the standard does not have",
                        row.clause, table.table
                    );
                }
            }
        }
        // The wider population, for the reason `every_table_designation_names_a_table_the_
        // standard_captions` gives: a note's `Table Annex O.3` and `Table D.6` are references
        // the numbered check reads as nothing at all. The ledger is where the tree's densest
        // prose about the standard lives, so it is where an unchecked designation hides best —
        // and this half found three, all of them writing an erratum's amended designation as
        // though it were a caption.
        for designation in &scan.designations {
            if index
                .designated_table_title(&designation.designation)
                .is_none()
            {
                let _ = writeln!(
                    wrong,
                    "  the ledger's §{} row names Table {}, which the standard captions nowhere",
                    row.clause, designation.designation
                );
            }
        }
    }

    assert!(wrong.is_empty(), "\n{wrong}");
    println!(
        "the ledger's notes name {citations} clauses and {} distinct tables, all of which exist, \
         and {sections} sections of this project's own documents:",
        tables.len()
    );
    // The *titles*, for the reason the tree's own table references are printed with theirs: a
    // table number that names nothing is a defect this can catch, and a table number that names
    // the *wrong* table reads exactly like a right one. §12.5.6.23's row once called the
    // redaction table "Table 193",
    // which is the watermark annotation's — a number carried over from ISO 32000-1, checked and
    // present and about something else entirely.
    for (number, titles) in &tables {
        for title in titles {
            println!("  Table {number} — {title}");
        }
    }
}

/// Every annex is on the side of the ledger the standard's own title line puts it on.
///
/// # The population question, asked of an instrument instead of the tree
///
/// [`conformance::ledger::NORMATIVE_ANNEXES`] and
/// [`conformance::ledger::INFORMATIVE_ANNEXES`] are seventeen letters written by hand, and
/// `ledger::check` reports a letter that is in *neither* — so the lists cannot lose an annex.
/// What this asks is whether a letter is in the **right** one (ADR 1029), and the standard
/// states that itself: `Annex D (normative) Character sets and
/// encodings`, `Annex B (informative) Operators in Type 4 Functions`. A transposition would move
/// an annex's requirements out of the ledger's scope in silence, which is the same defect as
/// `SOURCE_ROOTS`' one directory further out — a classification kept beside the document that
/// already states it.
///
/// Two annexes carry the word on the line *below* their heading rather than beside it, because
/// the conversion breaks the title there; both are read, and an annex whose marker cannot be
/// found at all is a loud failure rather than a pass, since a rule that shrugged at a missing
/// marker would report nothing the day the conversion changed shape.
#[test]
fn every_annex_is_classified_as_the_standard_classifies_it() {
    let root = conformance::workspace_root();
    let text = std::fs::read_to_string(root.join(conformance::STANDARD)).expect("the standard");

    let mut wrong = String::new();
    let mut read = 0usize;
    let lines: Vec<&str> = text.lines().collect();
    for (at, line) in lines.iter().enumerate() {
        let heading = line.trim_start();
        if !heading.starts_with('#') {
            continue; // A sentence naming an annex is not the annex's title line.
        }
        let Some(rest) = heading
            .trim_start_matches('#')
            .trim()
            .strip_prefix("Annex ")
        else {
            continue;
        };
        let Some(letter) = rest.chars().next().filter(char::is_ascii_uppercase) else {
            continue;
        };
        // The marker is on the heading, or on the heading the conversion broke off below it.
        let tail = rest.to_owned() + lines.get(at.saturating_add(2)).copied().unwrap_or_default();
        let normative = tail.contains("(normative)");
        let informative = tail.contains("(informative)");
        assert!(
            normative != informative,
            "Annex {letter}'s heading states neither (normative) nor (informative), so this gate \
             cannot read the standard's own classification of it: {line}"
        );
        read = read.saturating_add(1);
        let listed_normative = ledger::NORMATIVE_ANNEXES.contains(&letter);
        let listed_informative = ledger::INFORMATIVE_ANNEXES.contains(&letter);
        if normative && !listed_normative {
            let _ = writeln!(
                wrong,
                "Annex {letter} is (normative) in the standard and not in NORMATIVE_ANNEXES, so \
                 the ledger carries no row for its requirements and nothing says so"
            );
        }
        if informative && !listed_informative {
            let _ = writeln!(
                wrong,
                "Annex {letter} is (informative) in the standard and not in INFORMATIVE_ANNEXES"
            );
        }
    }

    assert!(
        read >= ledger::NORMATIVE_ANNEXES.len() + ledger::INFORMATIVE_ANNEXES.len(),
        "only {read} annex headings were found, which is fewer than the lists name: this gate is \
         not reading the standard's annexes at all"
    );
    assert!(wrong.is_empty(), "\n{wrong}");
    println!("{read} annexes, each on the side its own title line states");
}

/// `doc/todo/65`'s population is the ledger's open rows, and both sides are lists.
///
/// The map groups what is left by *why* it is not done, and states in its own opening lines that
/// its population is the ledger's `partial` and `reported` rows and only those. That is a claim
/// about two lists, so it is a gate rather than a reading: a row that closes leaves the map, a
/// row that opens joins it, and neither happens by itself. ADR 1237 found the drift — four
/// `implemented` rows in the aggregate list and six `departed` rows in buckets — and
/// [`conformance::frontier`] says which two places in the document place a row and why the prose
/// around them does not.
#[test]
fn the_frontier_map_places_every_open_row_once_and_nothing_else() {
    let root = conformance::workspace_root();
    let ledger = Ledger::read(&root.join(conformance::LEDGER)).expect("the ledger");
    let map = std::fs::read_to_string(root.join(conformance::frontier::MAP)).expect("the map");

    let disagreements = conformance::frontier::compare(&ledger, &map);
    let mut wrong = String::new();
    for disagreement in &disagreements {
        let _ = writeln!(wrong, "{disagreement}");
    }
    assert!(wrong.is_empty(), "\n{wrong}");

    let placed = conformance::frontier::placements(&map);
    println!(
        "{} open row(s), each placed once by {}",
        placed.len(),
        conformance::frontier::MAP
    );
}
