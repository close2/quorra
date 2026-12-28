# 10916 — The full report is a file one can keep and send

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3460. Clauses: ISO 32000-2 §12.8; ETSI TS 119 102-2.

## Context

**Elsewhere.** Acrobat: nothing found beyond the dialogues. People send pictures of a green tick.

**How it goes wrong.** An answer from today cannot be shown in a dispute in five years. An office that must file *checked on* has nothing to file.

**Better in a specialised tool.** The EU service: a simple report on one page, a detailed one, and a machine's one in ETSI's format, each to be
saved [D-demo, D-doc].

**Ours.** The sentences are printed on the terminal (`crates/viewer-ui/src/bin/quorra/dispatch.rs:1349`). They are more exact than most reports,
and a person at the window cannot get at them.

## Decision

1. ***Copy the full report*** and ***Save the report …*** in the panel.
2. **One page first**: file name, size and digest; the day and time of the check; the line over the page, word for word; a row for each signature;
   from which sources it was confirmed; what was *not* asked. After it, today's sentences with their clauses.
3. **As text, and as ETSI's report for machines**; `quorra` has a way to get either without a window, for a company's incoming post, with a result
   number: 0 confirmed, 1 cannot be confirmed, 2 not to be relied on.
4. **It says about itself**: *This report was made by a program on this computer. It is not signed.*
5. It holds no path and no name of the person who checked, unless they write it in.

**Systems.** None. **Beneath.** The report as data (10903); the machine's format is a mapping of our reasons onto EN 319 102-1's, which the code
already cites one by one. **Size:** 2 rounds, 1 without the machine's format.

**Scope.** In scope as text. As a PDF it would be a page composed by us; CLAUDE.md's *Authoring content from nothing* stands against it, and text
is enough.

**Left to the owner.** Is the machine's format wanted? A company may be glad of it, a person never.

## Not chosen

*A PDF report*, for the reason above. *Writing the result into the document*: a check belongs to the one who checked.
