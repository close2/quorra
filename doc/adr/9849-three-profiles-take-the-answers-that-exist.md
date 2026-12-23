# 9849 — Three profiles take the answers that exist

Status: accepted, 2026-12-23; the built parts are `doc/profiles/as-shown.toml`, `state-every-loss.toml`,
`no-data-loss.toml` and `config.rs` (`granted_elsewhere`).
Context: `doc/pdfa-remedies.md` section 5, `doc/rfc/0014` sections 4 and 7, ADRs 2596, 2858, 3995.

## The question

Mitigations were built and no shipped profile named them, so documents were refused at rows the
converter can answer.

## Decision

**`as-shown`** takes, where nothing the window showed moves:

- `page-not-held`: a page the file states and does not hold is one no window showed;
- `on-failure = "discard"` at the three packet rows, after `preserve`: metadata is not on the page;
- `layout-from-this-viewer`, at `fonts/simple-font-states-its-widths`: the widths written are those
  the window laid the text out by. The loss is granted for the document, so the font row takes it too
  where the shipped face is what the window drew;
- `page-boundary` and `jpeg2000-colour-fallback`, by ADR 9847's reasons.

It does not take `stand-in-face`: ADR 2858 measured outputs that failed the font rows.

**`state-every-loss` and `no-data-loss`** answer `try = ["append-statement", "discard"]` at the rows
whose loss is a presentation or a behaviour: image smoothing (two rows), appearances nothing selects,
automatic layer states, `NeedAppearances` (with `construct`), overprint mode, page boundaries and the
JPEG 2000 colour specification (two rows). The second step stands where the statement page cannot
carry the loss, and the report names it. Beside a `/DefaultCMYK` the mode is written 0 at the
`DeviceCMYK` row (ADR 2749), whose own loss is another, so the page states it there by the answer of
the row that grants it (`config::granted_elsewhere`).

`NeedAppearances` grants `field-appearances` for the document, so a check box stating no appearance
and no caption converts there too, under ADR 3340, and its row is stated the same way. Its states are
written as the window draws the widget, the border and background `/MK` gives it, and drawing nothing
where `/MK` gives neither: ADR 3340 wrote nothing in both cases, and a box the window drew was lost
under every profile that granted the loss. A widget stating no `/AS` is written with `Off`, which
Table 166 requires beside a subdictionary for any stream to be selected.

**`state-every-loss`** alone answers the two language rows the same way: a language identifier is
information, which `no-data-loss` keeps or stops at.

Left as they are, each owed a mitigation first: a provenance action's removal, whose authorisation is
`metadata-property` for the whole document and would take schema properties unstated; an annotation
kept visible beside a hidden one that is stated; the forbidden subtypes; one ink's two definitions.
