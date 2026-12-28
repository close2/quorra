# 10972 — What is missing for a screen reader can be added where one knows it

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3461. Clauses: ISO 32000-2 §14.9.2, §14.9.3, §14.8; ISO 14289-1. Keys in square brackets are rows of
`doc/products/selling-features-sources.md`.

## Context

**In the products.** A guided run: tag by itself, set title and language, find fields, ask for descriptions of pictures one by one, repair tables
[A-ua]. Nitro's guide has pages on setting tags by hand and by itself. It goes wrong when the tags made by themselves are nonsense that passes the
check.

**In ours.** Nothing in the window. A save keeps or gives up the claim of accessibility and says so (`crates/viewer-core/src/viewer/editing.rs:1303`).

## Decision

In part: what a person knows, not what a program guesses.

1. From the check's list: **title**, **language**, **a description of this picture** or **this picture is decoration**, each typed beside the picture
   and shown at once in **Show as heard**.
2. Where tags exist but the order is wrong, move an entry in that same view.
3. **No tagging by itself of a document without tags** for the time being. The window says that the file has none, that the program which made it can
   write them, and which setting that usually is.
4. Reading here is better meanwhile, without touching the file: our own order for reading aloud and flowing text is used, and is called a guess.

**Beneath the window.** Entries of the structure tree by an update: §14.9.2, §14.9.3.

**Scope.** The entries are no marks. The section on authoring speaks of marks only; the owner should say whether structure somebody states about a
producer's page is on the near side.

**Size.** Three rounds after ADR 10971.

**Left to the owner.** The question under Scope.

**In charge.** This ADR for what a person types (title, language, a picture's words); ADR 10839 for order and new tags, later and by hand.

## Not chosen

- Tags by a model or by rules, written into the file as if somebody had stated them.
- Descriptions of pictures proposed by a model: helpful, and a wrong one is heard by the one person who cannot see that it is wrong.
