# 11579 — An annotation nothing says a mark for stays, and draws nothing

Status: accepted, 2026-12-31; built in `prepare/annotations_and_attachments.rs` (`prepare_appearances`) and
`decision.rs` (`Loss::UndrawnAnnotation`). Context: ADRs 0816, 3340, 7093.
Tests: `tests/archive/undrawn_annotations.rs`.

## The question

ISO 19005-2 and 19005-4 section 6.3.3 ask an appearance dictionary of every annotation but a popup, a link and
one with no extent. ISO 32000-2 describes no artwork for a stamp (§12.5.6.12) or a caret (§12.5.6.11), and
Table 195's overlay of a redaction (§12.5.6.23) belongs to the page after the content was removed. This viewer
draws nothing for them. One such annotation refused the whole document under every profile.

## What can be done, by what each costs

1. **Refuse.** Nothing is archived.
2. **Keep it with an appearance that draws nothing.** Its text, its author, its reply chain and its overlay
   text stay. Another reader that draws a mark of its own for an annotation without an appearance draws none
   any more.
3. **Remove it.** The page looks the same and the text goes too.
4. **Draw a mark for it.** The mark would be this program's own.

## Decision

1. **The second is built, under the loss `undrawn-annotation`.** The third loses more for the same page, and
   the fourth is not ours to give.
2. `as-shown`, `at-least-a-scan` and `no-data-loss` take it; `state-every-loss` takes it and lists each on its
   page. `refuse-any-loss`, `only-metadata-loss` and `keep-everything` stop.
3. **It is a loss although the window is unchanged**, because a redaction somebody marked and did not apply is a
   thing the next reader would want to be told of. The report names each with its page and the reason.
4. **A form field's widget is excluded.** A value that cannot be laid out would be shown nowhere in the archive.
   ADR 3340's blank states cover a toggle; the rest goes to ADR 11577's last step where a profile takes it.
