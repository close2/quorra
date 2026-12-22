# 3211 — The content interpreter and what decides a page's marks, audited

2026-12-22, worked in the worktree `pdf-viewer-audit3211`, on `d836292e2`. This is a read-only audit
of `crates/pdf-model/src/content/` and of the parts of `pdf-model` that decide what a page draws.

Review: `doc/reviews/3211-the-content-interpreter-and-what-a-page-draws-since-december-audit.md`.
Findings: `findings.json` in the directory of the same name (`3211-I01` to `I17`: 4 high, 9 medium,
4 low). The high ones:

- dictionaries and arrays nested in turn in a content stream overflow the stack, because the depth
  starts again at each array;
- a soft mask set inside a hidden layer is built empty and hides what the page paints after the layer;
- an axial, radial or function shading painted by `sh` in a tiling cell shows one tile at most;
- a field's rebuilt appearance loses the stream's own fonts where `/Font` is a reference, on screen
  and in the saved file.

What holds: the state stack, the reading of tokens through the window, groups and masks but for the
above, optional content's rules, annotation flags and §12.5.5's placement, and the image masks. The
review lists them, and what was not read: `image/jpx.rs`, `popup.rs`, most of `image/`, and the rich
text markup parser.

Findings of the earlier reviews and of the audit queue were searched before each filing, and none is
filed again. No question was filed. No ledger row moved; I03's fix corrects the note of §8.7.4.2's.

**Gates.** None ran. The brief makes this round read-only with no `cargo` command of any kind, and
it changed no code. No gate ran (0 of 0).
