# 10172 — A string whose codes were not read is counted, so that a run taken back takes it back

Status: accepted, 2026-12-25. Context: ISO 32000-2 §9.3.1, §11.4.7 and §11.6.5.1; ADRs 10020, 10058 and 10066. Code:
`crates/pdf-model/src/content/ledger.rs`, `content/run.rs`, `content/text/show.rs`, `content/transparency/group_runs.rs`. Tests:
`crates/pdf-model/tests/replaced_text_ledger.rs`.

## The question

ADR 10020 has the ledger say whether a page shows a string whose codes this reader did not read. ADR 10066 has the ledger forget
what a run of the content recorded when the interpreter takes that run back. The entries it forgets are found by their place in the
text layer. A string that was not read has no entry there, so nothing said what becomes of it.

## Decision

**The ledger counts such strings, and the mark a run goes back to holds the count.** Going back restores it, and a new run of the page
begins at none.

- A page group of four components is run twice: the second run counts its strings anew.
- What a soft mask's group shows is no text of the page (§11.6.5.1). A string unread there is taken back with the group's text, and
  Level U is no longer refused over it. One unread on the page before the mask stays counted.

A yes or no would not do. Kept, it lets the mask's string count for the page. Forgotten, it loses the page's own.

**Where a ledger is kept, the strings are read though no font is in force.** Without a font a show draws nothing, so the content reader
steps over its string (ADR 1521) and hands on an empty one. The ledger is told of text that was shown and not read, and of marks that
are not there, and an empty string is neither. Nobody who draws a window keeps a ledger, so the step stays there.

**A string whose codes cannot be told apart owes its marks too.** ADR 10058's record of what a picture lacks was made code by code, and
such a string has no codes.
