# 3480 — A confined window asks once, and is sent what changed

Turning a page, moving the pointer or typing a letter in a confined window is one wait for its worker instead of eight to eleven, and a letter no longer sends the page.

2026-12-29, `pdf-viewer-lane5`, branch `round-3480`. The findings 3401-N01, 3377-N02 to N04, 3379-N1 and 3363-N02.

- **The window counts what a person did itself.** A worker that says a document is unchanged no longer silences the close. In the winit window; it says so at the close,
  as before, and has no dialogue. [ADR 11196](../adr/11196-what-a-person-did-is-counted-in-the-window.md).
- **What a window asks after a command goes down behind it**, in one write, and the answers are read when they are asked for.
  [ADR 11197](../adr/11197-what-a-window-asks-after-a-command-goes-down-with-it.md).
- **A turn back is answered with the page's name**: 988 KiB to 0.35 on `ISO_32000-2_sponsored_EC3.pdf`. For pages that cross as marks.
  [ADR 11198](../adr/11198-a-turn-back-is-answered-with-the-name-of-the-page.md).
- **A letter on a page of pixels sends the boxes it changed**: 2767 KiB to 5.5 on `bug1815476.pdf`. [ADR 11199](../adr/11199-a-letter-crosses-as-the-pixels-it-changed.md).
- **The fuzzer of the worker's answers has a seed for every question.** The seeder could not have run at all: the greeting, two commands and a request for a font had
  moved under it. It writes seeds for its five documents again, and a test is red for a message that moves without it.
  [ADR 11200](../adr/11200-the-seeder-s-messages-are-read-at-every-run-of-the-tests.md).
- **3363-N02 did not hold any more**: the list of signatures names one that a later revision took out, since ADR 10384. A test holds it.
- **Not done.** The GTK window: its files were another round's, and it waits question by question as before, and still believes its worker at the close. A pointer's
  move asks all eleven, in one wait. A page of pixels turned back onto crosses whole. 3429-C04 was read in the C interface only: a text typed is compared and set
  inside one call there, so no queue was found that it could miss; no test says so, and in Qt it stands.

**Gates.** Every test of `viewer-confined`, `viewer-host`, `viewer-core`, `viewer-ui` and `confined-transport`: 2811 passed, 9 skipped. Clippy with every target on those and
`viewer-gtk`, rustdoc, formatting, `cargo check` of the fuzz targets and the Windows lint: exit 0. `viewer-ui --test confined_path`, three runs on one build: **red on five
rows**, which count the host's own instructions and stand 640 to 1300 above their bands: `back_host` on the BPC and the WTPDF, `frame_host` on `bug1815476`, `xfa_filled` and
the large file. It is the price of naming a question twice (ADR 11197); only bands that go down were this round's to move, and those are moved, six of them because the joined tree was as low
before. After they moved the harness was not built again: the three runs' figures were held to the new file by a script. Conformance: 608 of 609, red on the stamps of teaching stages other rounds
changed. No fuzzing was run, no window was looked at, and `viewer-gtk`'s own tests were not run.
