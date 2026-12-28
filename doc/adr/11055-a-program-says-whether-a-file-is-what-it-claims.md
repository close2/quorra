# 11055 — A program says whether a file is what it claims

Status: accepted (`doc/questions/A2948`); a verdict on Parts 1 and 3 stays out, `A17` and `A60`. Session 3462.
Clauses: ISO 19005-2 section 6.6.4; ISO 19005-4 section 6.7.3; ISO 14289-1 section 5.
Keys in square brackets are rows of `doc/products/tools-sources.md`.

## Context

**Elsewhere.** veraPDF: choose files, a folder or a zip, a profile or *by what the file says*, *Execute*, then a report as a page or as XML
[verapdf-gui]; on the command line, folders, several processes, five forms of report, and a status for each case: all conform (0), one does not (1), not
readable (7), a password (8) [verapdf-val]. Apryse gives the same as four statuses and a table [ap-pdfa]. pdfcpu checks files against the PDF format
itself, strictly or not, and their links [pdfcpu-val].

**How it goes wrong.** Rules appear as numbers. veraPDF needs Java and its memory set by hand. No tool says what it did not check.

**Better in a specialised tool.** veraPDF is the reference of the trade, and ours is held against it.

**Ours.** All rules for Parts 2 and 4 with their clauses (`crates/pdf-archive/src/lib.rs:120`), and which could not be judged
(`crates/pdf-archive/src/report.rs:234`). It is asked as `quorra-retrieve archive-check` (`tools/pdf-retrieve/src/main.rs:111`), a name nobody would look
under; it ends with 0 for a file that fails, takes one file, and falls back to Part 4 where no target is said.

## Decision

1. **Command line**: `quorra-transform check a.pdf folder/`. Without `--as 2b` it reads the claims the file makes and checks each; a file that claims
   nothing is told so and checked for being readable only.
2. **Statuses**, from the one table of ADR 11065: 0 all are what they claim; 1 usage; 2 a file could not be read; 9 at least one is not what it claims; 8 a password
   is needed; 6 we could not run.
3. **The report** as words, or JSON: for each rule broken, a sentence in plain words, the clause, the number of places and the first ten; and **the rules
   nobody could judge**, by name.
4. **Accessibility** is a claim too: `pdf_model::pdfua` answers, with what only a person can judge listed apart.
5. **Window**: ADR 10970's *Check…*, from the same report. A file that claims to be an archive shows that in the document's details, unverified until
   asked: *says it is PDF/A-2b · Check*.
6. `quorra-retrieve archive-check` stays, for whoever uses it.

**Systems.** None.

**Beneath.** `crates/pdf-archive`, `crates/quorra-transform`. The claims are in the metadata, by the clauses above.

**Scope.** None of `CLAUDE.md` needs to change. Checking is not converting; many files at once is no batch of conversions.

**Size.** 2 rounds; the window is counted in 10970.

**Left to the owner.** Nothing. Parts 1 and 3 need their texts, which are not held; until then a file claiming them is told that this program cannot say.

**In charge.** This ADR for the command; ADR 10970 for the window; ADR 11065 for the statuses.

## Not chosen

- *A program of its own*: one name with verbs is easier to find (ADR 11066).
- *A single yes or no*: with rules nobody could judge, *yes* would be more than is known.
