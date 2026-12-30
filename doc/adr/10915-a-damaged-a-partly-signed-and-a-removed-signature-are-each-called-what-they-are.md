# 10915 — A damaged, a partly signed and a removed signature are each called what they are

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3460. Clauses: ISO 32000-2 §12.8.1, Table 255, §7.5.6. The table and point 1 are built by ADR 11337; point 2 waits.

## Context

**Elsewhere.** One word for all: *invalid*. LibreOffice calls an empty field an invalid signature, and a removed one *partially signed* (seen,
files 17 and 18). Foxit: *altered or corrupted* [F-valid].

**How it goes wrong.** A file cut off by a mail server and a forged one look alike. A signature that was taken out leaves no trace.

**Better in a specialised tool.** The EU service keeps a broken digest, a broken signature value and an unreadable one apart [D-doc].

**Ours.** All of it is known: gaps in the range (`crates/viewer-core/src/notes.rs:1817-1880`), a signature an update took out (seen, file 18), a
range outside the file. An empty field is not mentioned.

## Decision

| case | mark | words |
|---|---|---|
| range reaches past the file's end | red | *The file is cut off: its end is missing. Ask for it again.* |
| digest differs | red | *What was signed has been altered or damaged.* |
| the signature itself cannot be read | amber | *There is a signature here that cannot be read.* |
| a gap no digest covers | red | *Part of this file was left out of the signature, and the signer may not have known.* |
| the range ends inside a version | red | the same |
| a later version took a signature out | amber | *A signature of Signer Two was removed from this document.* · *Show it* |
| an empty field | none in the line, 11107's dashed plate beside the page | *Nobody has signed here.* |
| a picture that looks like a signature | nothing | (10925) |

1. **Altered and damaged are said together**: the check cannot tell which. *Ask the sender for it again* stands beside it, for damage is the usual
   case.
2. **A removed signature is a card**, crossed through, in its place in the story.
3. **A cleared field of one's own** says so in the same way: who opens the file next shall know.

**Systems.** None. **Beneath.** The facts exist; they need the summary of 10900. **Size:** half a round.

**Scope.** In scope. **Left to the owner.** Nothing.

## Not chosen

*Guessing at forgery*: nobody can know. *Silence about a removed signature*, which is what every other program tried has.
