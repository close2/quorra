# 3226 — The C interface, the Windows application and the one place a restriction is asked

2026-12-22, `pdf-viewer-audit3226`, `round-3226` at `4270a794a`. Read-only. No ADR and no owner question (Q2727
unused).

- **Subject.** `crates/viewer-ffi` with its header, `hosts/windows`, `viewer-host`'s policy, and the callers that ask it.
- **Result.** `doc/reviews/3226-the-c-interface-the-windows-application-and-the-restriction-levels-audit.md`
  and its `findings.json`: eleven findings, none high, six medium, five low, in four fix groups.
- **The one to fix first.** A restricted operation is asked about one document and its result is written beside another,
  because the act after the answer uses the document in front (J16). In `quorra` this reaches the save.
- **The other medium ones.** A print's question outlives the print (J02), a refusal under the wrong code (J03), unbounded
  reads of a file the document names (J04), questions that show its string raw (J07), and a list of runnable endings
  without the Windows ones (J08).
- **Dropped as filed.** Five of the sixteen first written were already in review 3218, and the scroll that is not finite
  and the replaced question were 3174-H25 and 3218-H08.
- **Tried and dropped.** The hard-coded refusal for a locked group (it follows the level), the text readback without a
  level (a documented reading), and a fetch whose thread cannot start (it is said, and nothing else is lost).
- **Not read whole.** Named in the review: the flattening modules, the C programs, most tests, and the GTK and Qt
  `host.rs`.

**Gates.** The round changes no code and its brief allows no build, so nothing could be gated and no finding was shown
by a run. No gate ran (0 of 0).
