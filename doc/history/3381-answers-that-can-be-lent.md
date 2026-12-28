# 3381 — Answers that can be lent

2026-12-26, `pdf-viewer-audit3381`, `round-3381` at `4aa69515e`. A reading-and-fixing round, the first of the way to a window that reads
every file in the sandbox. ADRs 10458 to 10460.

- **Four of the five borrowed answers can be owned** ([ADR 10458](../adr/10458-an-answer-is-lent-or-owned-and-pixels-are-always-lent.md)):
  sentences, text, trusted lists, revocation locations. In this process they are still lent, and a test counts what is copied.
- **The fifth, a page's pixels, stays lent.** Whoever answers for them holds them between two paints.
- **Thirteen public functions of `viewer-host` ask through `Answering`** instead of a `Viewer`, and five helpers of `in_order.rs` with them. The rest need
  the file's identity, what is read, or the viewer itself.
- **"Not yet" is told apart from "nothing"** ([ADR 10459](../adr/10459-not-yet-is-told-apart-from-nothing.md)): a key, a markup, a script's timer and
  a print's losses are not decided out of a silence. No window can meet it today: every viewer they ask is in their process.
- **A host names its own renders** ([ADR 10460](../adr/10460-a-host-names-its-own-renders.md)).
- **Question.** None. Q2877 and ADRs 10461 to 10465 are unused.

**Gates.** None of the build round's gates ran: a reading-and-fixing round has the shared check slot only. There: the three new tests green, and
red with a copy planted in each answer, a host's token without its mark, and silence taken for "nothing"; the library tests of `viewer-host`, `viewer-confined` and
`viewer-ffi` green but for ten that want a worker program the slot does not build; clippy green on the crates touched, but for two lints of the base in
`viewer-core`'s `notes.rs`; every window type-checked. No counted row was taken.
On the tree that joins the waiting trains (round 3456): clippy over the workspace with warnings as errors exit 0, the Windows
lint exit 0, the fuzz targets exit 0; the tests of eighteen crates, 13 956 run, three red ones mended there and green, and the 226 of GTK that want a
display green under one. No walk ran there.
