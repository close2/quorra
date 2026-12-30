# 3519 — What was changed after a signature is found behind a lock

2026-12-30, `pdf-viewer-lane3`, branch `round-3519`, on `8ab0464a4`, with `1b80f46d8` joined by a merge.

- **Part three of finding what was changed after a signature: where it runs and what comes of it.** The comparison runs in a locked process of its own, `pdf-difference-worker`, with the picture decoders within, bounded in time by itself and by the window's process
  ([ADR 11435](../adr/11435-the-comparison-runs-in-a-locked-process-of-its-own.md)). It is started after page one, for a file that goes on behind a signature, and looks at the pages in view first
  ([ADR 11436](../adr/11436-the-file-is-compared-and-the-pages-in-view-first.md)).
- **The answer is data**: `pdf_difference::Report`, each change with its page, box, kind, grade and the signatures it lies between; `viewer_host::signed_changes` holds it for a window and has every sentence
  ([ADRs 11437](../adr/11437-findings-cross-the-pipe-and-the-window-grades-them.md) and [11440](../adr/11440-which-changes-are-how-loud-where-the-table-is-silent.md)).
- **A dense page gives its places** ([ADR 11438](../adr/11438-marks-and-words-are-bounded-apart-from-the-drawing.md)); a box on a ruled line covers nothing ([ADR 11439](../adr/11439-a-box-on-a-ruled-line-covers-nothing.md)); a signature taken out is a version, a grant of
  rights is none ([ADR 11441](../adr/11441-a-signature-taken-out-is-a-version-and-a-grant-of-rights-is-none.md)).
- **A finding on the way**: naming a thread is a system call the lock kills for; the worker's threads have none.
- **Not here**: any window. The confined windows need one question more in their protocol; it is not built, for nothing asks yet.

**Gates.** On a machine shared with other rounds. The merge: checked whole; the libraries of `viewer-host`, `viewer-qt` and `viewer-gtk` under a virtual screen, 1256 of 1256. The round's code: `viewer-host`, `viewer-core`,
`pdf-signature`, `inherited-descriptors`, `pdf-difference` and `pdf-difference-worker` whole, the worker programs built first, 3455 of 3455, 12 skipped. Formatting, clippy with every target and warnings as errors, rustdoc and
the Windows lint: clean. Conformance: 609 of 609 without `records`, which ran after this paragraph; twelve stages of the teaching walks were read against what changed and stamped, one of them corrected. Fuzzing
`difference_wire` for a minute from 118 seeds: 448093 runs, no crash. Counted `launch_path`: exit 101 on the two first-frame rows of question Q2949, both below their bands and as the joined tree read them without
this round (9460.182 and 3080.494); the 47 others inside. Not run: every other walk, and the clocks.
