# 2949 — XFA's rich text laid out, and chapter 27's reader shared

2026-12-15, `pdf-viewer-lane7`, branch `round-2949` on `main` `7ded17cd9`. ADRs 7797 and 7798; ADRs
7799 to 7804 and Q2450 are unused.

- **The reader moved** (ADR 7797): `pdf_model::rich_text`'s `markup` and `style` are now
  `xfa_form::rich_text`, re-exported at their old paths, so every `pdf-model` reader and the public
  `pdf_model::rich_text` items keep their paths. `parse_noting` returns `markup::ReadPast`, mapped to the
  two `model/rich-text-*` repair classes by `pdf_model::rich_text::repair_class`; references go through
  `xfa_form::xml::unescape_noting`. Ledger §12.7.4.3 names the files at their new paths.
- **Rich text laid out** (ADR 7798, `xfa_form::layout::rich`): `xml::Tree::markup` keeps each
  `exData`'s content as written (pages 218, 220); a `draw`'s `exData` of `text/html` is
  `Fixed::Rich(markup)` and a field's is `Container::rich_default`, page 182's default. Runs set in the
  markup's typeface, size, weight, posture and colour over the object's font (pages 43, 45); paragraphs
  by `text-align`, margins, `text-indent`, `line-height`, body `text-valign` and page 61's spacing;
  lines broken by ADR 7581's algorithm (`text::break_measured`) measuring each run in its own font.
  Declined by name: a decoration, a raised run, spaced, scaled or stretched glyphs, pair kerning, tabs,
  lists, justified rich lines, body margins above or below, an embedded object, malformed markup, an
  `exData` of another content type in a field, and rich text from a field's data.
- **Tests**: `layout::tests::rich`'s five — page 45's Example 2.13 and page 220's Example 5.6 run
  through the layout, paragraphs' alignment, size, colour and spacing, mixed-font line breaking, and
  the declines; the rich-text-draw decline test removed. Looked at (trap 1): page one of
  `xfa_bug1735738` and `xfa_bug1722029` rendered on the CPU backend from a scratch probe (deleted):
  bold headings, mixed weights and wrapped paragraphs in place.
- **Census** (section 5's command, before on `main`, after in `final.sh`): rich text's one decline
  (51 documents, 2389 times) splits into named constructions; no document's decision changed (60
  documents, 4 generated before and after, the rest as they were). Rich text's most common holds are
  now an embedded object (`xfa:embed`, 30 documents), underline (28) and tabs (19); `kerning-mode:pair`
  is said once, as kerning, not also as an unapplied property.
- **Not done**: UAX #14 beyond LB18 (budget); the declined constructions above, in the census's order.
  Ledger: Annex K's rows `implemented` before and after; §12.7.4.3 `implemented` before and after.

**Gates.** `final.sh` (`-p` xfa-form, xfa-barcode, pdf-model and their 32 other reverse dependencies;
fuzz, public types changed; pdf-model's walks under `--profile gates`; the census), second run on the
final source: fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (9597 run, 9597 passed; audit-diff: 0
failed, 0 expected), doc 0, conf 100, fuzz 0, corpus 0, raster_golden 0, drawn_while_read 0, audit_diff
0, census 0; start and end stamps equal. conf's one failure: this paragraph's placeholder. The first run
failed doc (a private link) and conf (ISO 32000 citations in the moved files, three walks' stamps after
`doc/crate-map.md` changed — re-read whole, unchanged, stamped); fixed before the second. This paragraph
written, conf rerun on the final source: conf 0.
