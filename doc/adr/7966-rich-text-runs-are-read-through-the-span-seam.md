# 7966 — The rich text reader's runs are checked through the `span` seam that already exists

Session 2970. Status: **accepted**, in `fuzz/fuzz_targets/rich_text.rs`. Context: ISO 32000-2
Table 228 and Table 177 (rich text, handed to XFA 3.3); review 2366's finding Z02; ADR 7776 (the
target, through a document); `pdf_model::span` (Adobe's `Span` objects, the reading a script holds).

## Context

Z02 asked for two properties: no panic, and "the laid-out runs' characters are a subsequence of
the markup's text". ADR 7776 built the target through a document and left the second unasserted,
because the layout's runs are private and a seam opened only for a harness is what principle 4
argues against.

## Decision

**No new public item.** `pdf_model::span::spans(markup, default_style, root_size)` is public
already, for the script bridge, and it reads the markup through the same `xfa_form::rich_text`
XHTML and CSS readers the layout is fed by, into the runs the layout cuts its lines from. The
target now reads every UTF-8 input through it as well and asserts that the runs' characters,
white space left out, are a subsequence of the markup's characters with each reference's
character offered before its `&` (XML's five, numeric references, XHTML's `&nbsp;`).

White space is left out because the reader is entitled to change it: XFA 3.3's compression turns a
line end into a space, `xfa-spacerun` a no-break space into a space, and a `br`, a paragraph end or
a tab count writes a `\r` or `\t` the markup does not spell. Tags' characters stay in the haystack,
which can only weaken the property, never make it false. Both readings of a reference are kept, so
the oracle does not have to agree with the reader about which references are well formed.

## Consequences

What the layout itself does to a run — breaking it into lines — is not covered; line breaking
writes no character of its own in this layout (it cuts, and hyphenation is not performed), so the
runs are the characters a page draws. A layout that began inserting characters (a hyphen at a
break) would need its own property, through a seam argued then.
