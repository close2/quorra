# 3034 — Characters lent by an installed face, and four defects the templates state

2026-12-18, `pdf-viewer-lane7`, branch `round-3034` on `main` `96ce60b4a`. ADRs 8477 and 8478;
ADRs 8479 to 8484 and Q2535 are unused.

- **The defects round 3032 saw** (ADR 8478), each traced to its page and found in the template, so
  none is changed: Courier where a caption has no `font` (pages 229, 272, 643, 743; no page gives a
  caption its field's font); "Companion Case No.:" wrapping in Courier at its `reserve` into a field
  too short (page 644); a button caption with no `reserve` set on one line wider than the button
  (page 644); `issue13213`'s "État - Ministère" is one line (508.1 of 510.2 pt), and the fixed
  `h="4.964mm"`, `vAlign="bottom"` draw below it wraps into two lines and rises over it; "Commune"
  is a draw whose `para` states `textIndent="-18pt"` with `marginLeft="0pt"` (pages 58, 803).
  Overflow is unclipped, the choice pages 55 and 268 leave to the implementation.
- **Characters no carried face draws** (page 58; ADR 8477): after ADR 8446's lenders, the best
  installed face covering the character that this program may write (ADR 2548) lends it, held in
  `variable_text::machine_font`'s composite font, measured in its metrics and said
  (`FaceSource::Installed`). Asked on first need, at most 32 characters a form; a confined process
  asks the broker's port. U+2012 is lent by Liberation Sans Bold for an Arial bold, U+25B6 by DejaVu
  Sans. Two tests standing for "no face draws it" use U+FDD0, a noncharacter.
- **A caption whose content is not text**: already drawn (ADR 8197); an inline one is declined by
  name, and no census document is held by either. `doc/todo/78` says so.
- **Census** (before: round 3032's final run on `96ce60b4a`): linked generated whole 21 → 22, corpus
  4 → 4; "unset" holds back 0 documents (was 2). Newly generated: `issue13597`, whose ▶ draws; its
  heading and line 1 overlap; its HelveticaNeue and Franklin Gothic are not supplied and are set in
  stand-ins (page 222's note), not yet traced. `issue13611` stays held by its prototypes (Q2533).
- **Teaching**: `how-a-form-field-is-filled.md` Stage 5 and The whole walk re-read whole after
  `machine_font` became `pub(crate)`; nothing in them changed; stamped.
- Left: `issue13597`'s stand-in widths; Q2533; auto-hyphenation (ADR 8463).
  Ledger: no row moved. Owner audit files: none edited.

**Gates.** `final.sh` (`-p` xfa-form, pdf-model and their 31 other reverse dependencies; fuzz;
pdf-model's walks; the census), one run on the final source: fmt 0, clippy 0, bins 0, Windows lint
0, nextest 0 (9879 of 9879; audit-diff: 0 failed, 0 expected), doc 0, fuzz 0, corpus 0,
raster_golden 0, drawn_while_read 0, census 0 (the figures above), audit_diff 0; conf 100 (this
paragraph a placeholder). Written from the runs; conformance alone on it: conf 0 (559 of 559).
