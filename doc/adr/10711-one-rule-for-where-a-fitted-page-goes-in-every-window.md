# 10711 — One rule for where a fitted page goes, in every window

Status: accepted. Session 3444. Amends ADR 9605, whose decisions stand. Clauses: ISO 32000-2 §12.2, Table 147;
§12.5.6.22, Table 194. Code: `crates/print-job/src/reach.rs`, and the printing of `viewer-gtk` and `viewer-qt`.

## Context

ADR 9605 fits a page to what the printer can mark, in GTK's window only. Qt's fitted it to the whole sheet, and the
printer cut it without a word (3188-S2). GTK's margins are the upright paper's, and were used unturned on a
landscape sheet (3212-R01), so the wide strip was kept free on the wrong edge.

## Decision

1. **The rule is `print_job::reach::on_the_sheet`**, a function of the paper, the margins, the page, the scaling and
   the page's place on a shared sheet. A window supplies the margins and says what `overhangs` tells it.
2. **Margins turn with the sheet**, by `HardMargins::turned`.
3. **Where the print system does not say which way it turns the paper, each strip is the wider of the two that can
   lie there.** This is Qt with CUPS and on macOS, where `minimumMargins` answers the upright paper's. A Windows
   driver answers them turned, and they are used as they come. The page may be a few points smaller than it had
   to be, and is not cut.
4. **Half a point past an edge is no cut.** Print systems name paper in whole points and pages do not.
5. **Pages that share a sheet share the rectangle inside the margins**, in the sheet's own grid.
6. **A page on a paper of its own size is not fitted**, and where the printer cannot mark all of it Qt's window says so.

These are this program's choices; no clause states where a page goes on paper.

## Consequences

An A4 page on an A4 printer prints a few per cent smaller from Qt too. A file has no margins and is written as
before. Not yet on the rule: the Windows print worker (`crates/print-windows/src/job/arrange.rs`) and the
print without a dialogue (`crates/viewer-ui/src/chrome/print.rs`, `crates/viewer-host/src/print_route/`).
