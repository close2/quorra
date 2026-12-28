# 10418 — What was put in place of a damaged colour space is said on the page

Status: accepted. Session 3376. Findings 2344-I07, I06, I08 and 2333-K03, K04, K05. Extends ADR 5958 (a refusal reaches the page)
and ADR 6213 (a tolerance is said on the page) to the colour readers.

Code: `Told` and `Refusals` (`crates/pdf-colour/src/refusal.rs`), `Reading::repaired` (`crates/pdf-colour/src/colour.rs`), the eight new
classes in `crates/pdf-colour/src/repair.rs`, `note_refused_named` (`crates/pdf-model/src/content/colour.rs`).

## Context

A profile without its tone curves, a colour table that ends early and a white point nobody wrote were each read past without a word,
and the page called itself complete. The colour layer had a way to tell the page what it *refused*, and none to tell it what it had
*replaced*.

## Decision

**One channel carries both.** What a colour space's reading tells its page is a list of `Told`: a refusal, or a repair class. A refusal
makes the page incomplete, as ADR 5958 has it. A repair is recorded at the object it was made on and said in the page's report, and the
page stays complete, as ADR 6213 has it.

**What the standard itself has a reader do is neither.** §8.6.5.5 has the alternate substituted for a profile of a later version than
Table 66's. A page drawn so is drawn as specified, and nothing is said. A profile that is damaged is another matter: Table 65 says what
to draw in its place, and the file is still at fault, so that is a repair.

**A profile the document's own budget did not decode is not called damaged.** The cut is already recorded, and says nothing of the bytes.

## What it costs

- An image's space reaches its reader without the reference that named it, so its repairs are recorded at the file and not at the object.
  The page is told of them all the same.
- A page answered from the document's memo is told of a repair only where the memo kept it.
- An archive check reads the log, so a page with one of these repairs gains a breach of the base standard in its verdict.
