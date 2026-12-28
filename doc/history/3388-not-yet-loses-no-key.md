# 3388 — Behind a pipe, "not yet" loses no key and refuses no print for good

2026-12-27, `pdf-viewer-audit3388`, `round-3388` at `07d9a8fc5`. A reading-and-fixing round on review 3386 and on 3381-N01 and N02.
[ADR 10459](../adr/10459-not-yet-is-told-apart-from-nothing.md) and [ADR 10458](../adr/10458-an-answer-is-lent-or-owned-and-pixels-are-always-lent.md) are
corrected in place, since neither had landed; ADRs 10490 to 10497 and Q2885 are unused.

- **A host has to say what it knows (3386-C04).** `Answering::ask` is required and `query` is its default.
- **A press nobody can decide yet is told from a sentence (C02, in part).** `Decided::NotYet`. Keeping the press and deciding it again needs the moment an answer
  arrives, which no window in this process has; it is named for the round that builds the seat.
- **A key pressed before its control was known does not stand as the page's (C03)**, and the focus without the fields decides nothing (C09, a test).
- **A print waits for its count instead of ending (C01).** GTK, Qt, `quorra` and the C window each keep the grant and hold the job again; the viewer of the C interface lets
  its caller ask again. At the level `print` nothing is counted (C05).
- **A click behind a read asks about the pages shown (3381-N01)**, and not about every page from the first.
- **A removal, a preview, a trusted-list refresh and a revocation fetch say "not yet" (3381-N02)** where they would have said "there is none".
- **Words**: a timer over a silence (C06), the C half of ADR 10458's second reason (C07), and who may make a `RenderToken` (C08, seven comments).
- **What changes for a person today.** Nothing that is seen. A print at `--print-losses=print` starts without reading each page once beforehand.

**Gates.** None of the build round's gates ran: a reading-and-fixing round has the shared check slot only. There: the tests of the crates touched, chosen by name, green
but for one of `viewer-confined` that opens a document the slot has not got; every new or extended test but the timers' red with its mend taken out; clippy clean without
`--all-targets`.
The windows' own waiting is by reading, since a viewer in this process always answers. No counted row was taken.
On the tree that joins the waiting trains (round 3456): clippy over the workspace with warnings as errors exit 0, the Windows
lint exit 0, the fuzz targets exit 0; the tests of eighteen crates, 13 956 run, three red ones mended there and green, and the 226 of GTK that want a
display green under one. No walk ran there.

Co-Authored-By: Claude Code <noreply@anthropic.com>
