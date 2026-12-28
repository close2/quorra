# 3468 — The plan by the owner's words: no model, two forms of the tools, and heavy pages made small

What makes a window easy is now ten sentences one can check instead of a likeness, and a page whose painting is what is large can become a picture that keeps its letters.

2026-12-28, `pdf-viewer-lane6`, branch `round-3468`, for `doc/questions/A2948`. Documents only.

- **Acrobat is not the measure.** ADR 11126 gives the order of reasons for a place and the ten sentences with their checks; reasons of the kind *because Acrobat has it* were replaced in the ADRs of the windows,
  the five menu maps and the plan.
- **A ribbon beside the plain row.** ADRs 11127 and 11128, [`ribbon.md`](../products/ribbon.md); 10750 and 10752 amended. A seventh task, *Document*, was added, because archive, checking and making smaller had no
  tab. The mock-up is in the round's scratch.
- **iLovePDF and its like.** [`online-tools.md`](../products/online-tools.md), from their public pages: iLovePDF's terms forbid automated use, so its tools were not driven and nothing was uploaded. New: ADRs 11129
  (crooked scans) and 11130 (errands without a document); 10760, 10842, 10952 and 10964 amended.
- **Make smaller.** ADR 11056 rewritten on measurements: 928 real files weighed, 25 heavy pages written smaller in four ways and drawn by our renderer. The count of instructions does not say whether a picture is
  smaller; for some pages it is the larger one. ADR 11056 had refused a size to aim at and now has it.
- **Scope.** `CLAUDE.md` and [`scope-ratifications.md`](../scope-ratifications.md) carry the sentences `A2948` took; the statuses of the plan's ADRs say which are in the smaller plan. ADRs 11059 and 11065
  are left to round 3469, which builds them.
- **Left open.** `crates/pdf-transform/src/optimize.rs` states the old test of the authoring line in a comment; the round that builds 11056 rewords it.

**Gates.** Conformance whole, built from this tree: 609 passed, 3 red, exit 101. Red were `records`, which missed this paragraph; `evidence`, over a path outside the tree in ADR 11127, now a directory where the
session worked; and `questions`, over the medium named in `A2948`, now in the words the test knows. The three were run again alone after the corrections and pass, with `adr_status` and `documents`. The programs
`quotations` and `pointers` end with 0. No other gate was run: no source changed.
