# 10836 — A scanned page is mended word by word on its own picture

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3459. Clauses: ISO 32000-2 §8.9.5, §9.3.6, §14.9.4. Needs recognition, which is round 3461's. Stands on 10800, 10810.

## Context

**Elsewhere.** Acrobat recognises as soon as *Edit* is opened on a scan, for the whole document, and turns pictures into text and pieces; a copy is
advised [A-scan]; doubtful words are walked through [A-suspects]. PDF-XChange lays unseen text under the picture; its larger edition replaces it by
*editable text and images*, else it is ten steps by hand [X-scan].

**How it goes wrong.** The page becomes another one: letters of a font that looks a little alike, pieces of picture between, wrong words where nobody
looks. The old page is gone.

**Better in a specialised tool.** *Not found.*

**Ours.** No recognition. Cutting a picture sample by sample, and unseen text, are there (`crates/pdf-transform/src/redact/images.rs`).

## Decision

1. **The picture stays.** *Edit page text* on a page that is only a picture says *This page is a picture* with *Recognise this page*; that is one
   page, not the document.
2. **The words lie unseen over the picture** (text mode 3, §9.3.6), as 3461 will have them. Words the recogniser doubts get a thin line, and can be
   typed right: that changes what is found and read aloud, not what is seen.
3. **Changing a word that is seen**: 10800's caret on that word. When it is kept, **only that word's place** is covered with the paper beside it,
   taken from the picture, and the new word stands there in the nearest face, in the ink's colour, at the measured size, as 10801's fourth step, with
   the same dotted line.
4. **It is seen as what it is**: the sentence says *1 word replaced on a picture*. No noise is put in to make it look old.
5. **The other way**, a page made anew as text, is a conversion (3461, 3462) and gives a new file.
6. The old word stays in the picture's data until a clean copy, or at once if one asks, by the redactor.

**Systems.** None.

**Beneath.** Recognition, in a worker of its own, is the larger part and not counted. **Size:** 3 rounds after it.

**Scope.** As 10800, and more delicate: a scan is often evidence. The person sees the notice of 10843's kind once.

**Left to the owner.** Whether 3 should exist. Correcting what is read aloud (2) stands without it.

## Not chosen

*Recognising the whole file unasked.* *Drawing new letters from the scan's own letters*: that is making a scan say what it did not, so well that
nobody sees it.
