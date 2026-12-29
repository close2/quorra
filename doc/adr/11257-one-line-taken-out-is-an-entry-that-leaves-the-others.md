# 11257 — One line taken out by itself is an entry of its own, and is refused where something rests on it

Status: accepted, 2026-12-29. Builds points 3 and 4 of ADR [10840](10840-the-past-is-a-list-in-plain-words-and-everything-is-in-it.md). Follows ADRs 9822 and 10167.
Code: `crates/viewer-core/src/open/past.rs`, `crates/viewer-core/src/open/edits.rs`. Clauses: ISO 32000-2 §7.5.6, §12.6.3.

## The question

The list offers *Back to here* and *Take out this one*. What do the two do to the log, and what names a line when the list may have moved on, or when the edits were made again in another worker?

## Decision

1. **A line is named by a count**: how many edits the person had made up to it and with it, and how many acts of the document followed the last of them. A script's answer that arrives in the middle of what was undone moves the
   places of the log and not these counts; a worker that was started again and was sent the same edits counts the same.
2. ***Back to here* moves the cursor** and nothing else. What is above it is taken back and waits, as after so many undos.
3. **Taking one out is an entry at the end**, `TakeOut`, and the replay leaves out what it names. So it is undone like anything else, the line stays in the list as one taken out, and nothing of the log is
   rewritten.
4. **The numbers of what came after do not change.** An object added later keeps its number although the one before it is gone: later entries name it by that number.
5. **It is refused where something later rests on it**, and the list says what: a later entry about the same field, the same annotation or the same file, or about an object it added. Where a script of the
   document has set fields after a field was filled (§12.6.3), it is refused too: what the script read is not known. What the document did itself, and form data taken in, may have reached every field, and
   is only taken back with all that is above it.
6. **A refusal is an answer** (`Event::HeldInPlace`, with the reason) and not silence; the list carries the same reason beforehand, so that a window can dim the button.

## The cost

A script that read a field through another way than a later change is not seen where it changed nothing. Two edits that only a person sees as one, a mark and a note beside it, are not known to belong together.

## Not chosen

*Doing the opposite of the edit at the end*: it needs an opposite for each kind, and a value put back over a later one is wrong. *Rewriting the log without the entry*: the taking out could not be undone.
