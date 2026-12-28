# 10718 — A link tells each thing it does

Status: accepted. Session 3447. Findings 3445-C03, 3445-C05. Clauses: ISO 32000-2 §12.5.6.5, §12.6.2, §12.6.4.2 to §12.6.4.8, §12.6.4.17, §12.7.6.
Amends ADR 10606.

## Context

A screen reader was told the first of a link's actions that leads anywhere. An action may name others that follow it (§12.6.2), so a link
said "leads to page 3" and went on to an address. A link that sends the form, runs a script, or opens an embedded file or an article of another file
said nothing at all, which a person cannot tell from a link that does nothing. And a file named `terms.pdf; leads to page 5` read as
two sentences of this program.

## Decision

1. A link tells every action in the order §12.6.2 gives them: an address, a page, a file, a submission with its address, an import with its file,
   an embedded file, an article, a script. An action that acts in this document alone, such as a reset, is told as that.
2. Eight are told. Where there are more, the last sentence says so. The same thing twice in a row is told once.
3. One address and nothing else stays in the platform's property for addresses. Where the link does more, the address stays there and the
   description tells everything, address included.
4. What the document names stands between quotation marks. A quotation mark inside it, or a character that looks like one, is written as its
   escape, so the name cannot end the quotation. Control characters and the length are treated as before.
5. A script is told whatever level the reader has set for scripts: "runs a script of this document where that is allowed".

## Not chosen

*Telling only that there is more.* It costs a person the click to learn what the program already knows.

## Consequences

`LinkTarget` has a value that is a list. The confined wire carries it, at most nine entries long and never one inside another, and refuses anything else.
