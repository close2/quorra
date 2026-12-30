# 11307 — Notices has one entry for each thing, its answer first

Status: accepted, its table replaced by ADR 11337, 2026-12-30. Amends point 10 of ADR [11213](11213-one-line-above-the-page-its-kinds-and-the-list-that-keeps-them.md) and point 4 of ADR
[11304](11304-a-window-speaks-in-the-readers-words-and-the-terminal-in-the-standards.md). Code: `crates/viewer-core/src/told.rs`, `crates/viewer-host/src/message_line/told.rs`,
`crates/viewer-host/src/message_line/kept.rs`.

## The question

A signed form put one block into *Notices*: some thirty sentences joined by semicolons, in small letters, about bytes and digests, and in the middle of it whether the signature fits. The own window had the same as
thirty entries. Each sentence was right and nobody could read them. What does a person find there, and what may a short answer claim?

## Decision

1. **One entry for each thing.** A signature is one, a time stamp is one, the form, the damage, the attached files, a page. An entry has a sentence that names the thing, then a few words of what it means for the reader,
   then the facts: one a line, a capital in front and a full stop behind.
2. **The facts are folded** under *Details* where the toolkit has a fold (Qt, GTK), and stand after the short part where there is none (the own window, a caller of the C interface). *Copy* gives all of an entry.
3. **The core says where a thing begins, and never what a window writes.** `Viewer::report` answers the sentences of the report cut by `Topic`, in the order the terminal has them. A window that looked for the
   first words of a sentence to find a signature could be led by a name in a file.
4. **The line above the page and its entry are one thing.** The entry takes the place of the bare line, and the line's button leads to it. With several signatures the line speaks of the worst, and leads to that one.
5. **What is said of all the signatures is said once**, after the last of them: what this program can know of a signer, and that a date is the signer's own word.
6. **The terminal is as it was.**

## How a short answer follows from the facts

The short part of a signature is made of three things the check hands over, `Stands`, the name with its source, and the date, and of nothing else.

| `Stands` | what the check found | the answer |
|---|---|---|
| `Confirmed` | as the next row, and `Verdict::Valid`: a path to an authority the reader named | *It fits the file.* An authority you trust vouches for the signer. |
| `SignerNotConfirmed` | the digest is that of the bytes, the signature verifies under its key, the range leaves nothing out, and nothing appended counts as a change | *It fits the file.* |
| `ChangedSince` | the same of the signed bytes, and something was appended that changes the document or was not compared | *It was made, and later something was added to the file.* |
| `Undecided` | the digest or the signature could not be computed | *Whether it fits the file cannot be told.* |
| `Broken` | another digest, a signature that is not under that key, or a range that leaves bytes out | *It does not fit the file.* |

- `Broken` holds three findings, so its words name all three with *or*. Which it is stands in the facts.
- `ChangedSince` does not say that the document was changed: a comparison that could not be made ends there too.
- *Signed by* is said only at `Confirmed`. Otherwise it is *signed in the name of*, and the words say whether the name is the certificate's or was typed into the file (Table 255's `/Name`).
- The date is *dated*, never *on*: it is the `signing-time` attribute, or else `/M`, and both are the signer's own clock.
- A time stamp is an authority's word about a moment, and a usage rights signature the word of whoever granted the rights. Each says that it is nobody's signature under what the document says.
- The word *valid* is in none of them, as ADR 10900 has it.

A form, a damaged file or an unmet requirement takes its two sentences from the line above the page, where one stands. Each other thing has a sentence of its own that its facts imply.

## What it costs

One signature is said in the words of two places, the line and the entry, and a new kind of `Stands` must be worded in both; the compiler asks for it. The one block could be searched as a text and the fold cannot until it is
open. Over the C interface an entry that belongs to a line stands under that line's sentence, since a caller finds it by that, and its own first sentence is the first of its words. No function of the interface changed.

## Not chosen

*A field for the topics in `Event::Reported`*: a hundred places make that event and one of them has topics. *The own window with a fold*: its card is a text on paper and has no parts to press; a list that
has them is another piece of work. *Leaving the facts out*: they are the only place outside a terminal where somebody who doubts the answer can look.
