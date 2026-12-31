# 11105 — A change is as loud as what it does to a reader, and some words are never said

Status: accepted (`doc/questions/A2948`), in the smaller plan. Session 3464. Clauses: ISO 32000-2 §12.8.1, §12.8.2.2, Table 257.
Built by ADRs 11437, 11440; what each leaves open stands in it.

Takes the place of the table in ADR 10905, point 2.

## Context

**Elsewhere.** One warning for everything: LibreOffice calls each permitted filling-in *partially signed* (seen). Reader counts *other changes* [A-forum3].

**How it goes wrong.** Who is warned of nothing three times does not read the fourth. And a kind that the standard permits may hide the worst: a comment
laid over a sum, or a value unlike its picture, which our own list ranks as an ordinary filling-in.

**Ours.** Kinds of objects (`crates/pdf-signature/src/revision.rs`), without a rank for the reader.

## Decision

1. **Three grades.**

| grade | what | sign |
|---|---|---|
| **quiet**: in the card only | the same written again, tables of the file, material for checking later, date, time stamp, a further signature, permitted filling-in | the line stays green |
| **told** | a comment that covers nothing, a page written anew with the same look, the title, an attachment | square, i |
| **loud** | text, picture, font, layer, page; anything covering signed content; hidden text; a script; a value unlike its picture; anything unnamed | triangle, ! |

2. **Red is for two things only**: a sum that does not fit, and a change the author's own rule forbids (ADR 10907).
3. **The grade follows from what is drawn and said, not from the kind of object.** A permitted kind that covers something is loud.
4. **Never said**: who changed it. *Nothing was changed* of a page, unless every comparison of ADR 11103 ran. *Valid*, in the line. *Only these places*. *Safe* or
   *genuine*. *Fake* or *forged*. That unmarked places are good where a signature is broken.
5. **A broken one says why the layer is empty**: *Nobody can tell where.*
6. **The document's own words** (a comment's text, a link's description) appear in a card only after *the document says*, so that they never speak with our voice.
7. **All words live in one table**, handed over as kinds and numbers, for translation and for the agents of ADR 10987.

**Systems.** None. **Beneath.** A grade beside each place. **Size:** 1 round.

**Scope.** In scope. **Left to the owner.** An attachment as *told*, a script as *loud* though it never runs here.

## Not chosen

*Four or more grades*: nobody learns them. *A setting for what counts*: the person who needs the warning would not find it, and the layer as a whole can be turned off.
