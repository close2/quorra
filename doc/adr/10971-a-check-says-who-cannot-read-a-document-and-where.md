# 10971 — A check says who cannot read a document, and where

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3461. Clauses: ISO 14289-1, ISO 14289-2; ISO 32000-2 §14.8, §14.9. Keys in square brackets are rows of
`doc/products/selling-features-sources.md`.

## Context

**In the products.** Acrobat's check gives a tree: passed, skipped, to be checked by a person, failed; the context menu of each offers Fix, Skip,
Explain, Check again [A-ua]. PDF-XChange lists the same kinds [X-ua]. It goes wrong when passed is taken for readable.

**In special tools.** PAC is free, German public money pays for it, it checks against PDF/UA and WCAG at once and shows the document as a screen
reader would say it, in a view for people who see [Z-pac].

**In ours.** Rules are read for our own writers, so that a file is not said to be accessible when it is no longer (`crates/pdf-model/src/pdfua.rs:66`
onward); neither a window nor a command asks them as a check. The tree that a screen reader gets is built
(`crates/viewer-accessibility/src/tree.rs:363`).

## Decision

Yes. We have both halves and join them.

1. **Check… > For everybody** lists what was found by who meets it: **somebody who hears the page**, **somebody who enlarges it**, **somebody without
   a mouse**. Below each, the finds and their places.
2. What no program can judge is a list of its own with a question each: is this the order one reads in?
3. **Show as heard**: the panel shows the text exactly as a screen reader gets it, with headings, lists, tables and the descriptions of pictures, and
   the place on the page lights up. This is PAC's best idea, and our tree is the real one that we give to screen readers.
4. Reading aloud (ADR 10973) follows the same order.

**Beneath the window.** The PDF/UA rules need one door that answers all of them; contrast needs the drawn page. PDF/UA-1 is held as is part 2
(`doc/md/`).

**Scope.** None of `CLAUDE.md` needs to change.

**Size.** Four rounds.

## Not chosen

- A percentage or a seal: a document is readable to somebody or is not.
- Checks by an assistant, which PAC now has [Z-pac].
