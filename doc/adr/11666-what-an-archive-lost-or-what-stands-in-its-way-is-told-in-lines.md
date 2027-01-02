# 11666 — What an archive lost, or what stands in its way, is told in lines

Status: accepted and built. Session 3556. Says for ADR 11053 how a window learns what the command line prints, as ADR 11585 does for a smaller copy.
Code: `crates/pdf-archive-convert/src/facts.rs`, `facts/in_short.rs`, `facts/placed.rs`.
Clauses: ISO 19005-2 section 6.7.3.3; ISO 19005-4 Annex A.2.

## Context

The conversion runs in `quorra-transform-worker`, and its report is written for an operator: a site, a clause, the words of a rule. ADR 11053 has a person see
what will be lost in their own words with its page, and where the conversion stops, a question with the answers that place admits.

## Decision

**`archive --report=facts` prints one fact on a line**, its parts parted by tabs: a loss with how often and on which pages; a site that stands in the way with its
losses, its pages and the converter's sentence; an answer that site admits. One file writes the lines and reads them.

**Each loss has words for a person beside its word for a profile**: what stands in the way, what is lost (one, and many with the count), and what that means. They
are in one table, which a test holds to whole sentences without the standard's names.

**An answer is offered only where a yes is all it needs**: to take the losses of the place, a page at the end that shows what may not stay, a picture of the page,
pictures of all pages. A place that needs a program or a fact only the document's owner knows is said and not asked. Where the converter refuses over a loss, the
sentence of the refusal names it, and only that loss is offered: another would be given for nothing. Pictures of all pages are not offered where the target asks for
a description for reading aloud or for an attached file, which no picture brings.

**Answers go back as a profile**: the text of the profile that was chosen, with each answered site's tables taken out and one written in their place. Nothing else
of it changes, so a tool it names is the tool it named.

## Not chosen

- *The JSON report read by the window*: a reader of it in five windows, and still no words for a person.
- *Every loss of a site's remedies offered at every refusal*: seen on real files, a person gives up a halftone for a damaged header, and it stops as before.
