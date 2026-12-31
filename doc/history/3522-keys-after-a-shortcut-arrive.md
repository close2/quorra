# 3522 — Keys typed at once after a shortcut arrive

2026-12-31, `pdf-viewer-lane3`, branch `round-3522`, on `3593180fc`.

- **A word typed at once after Ctrl and F is whole in the find field and is what Enter looks for** ([ADR 11457](../adr/11457-a-word-typed-at-once-after-its-key-is-whole-in-its-field.md)). The drive was not too quick: the window
  searched for "quin" while "quince" stood in the field, and with its queue full it lost the word. The page's number field and the list of commands had faults of the same kind in GTK and in Qt, and are mended with it.
- **A closing confined GTK window counts the person's changes itself** (3401-N01's second half, [ADR 11196](../adr/11196-what-a-person-did-is-counted-in-the-window.md)): a worker that denies unsaved work no longer silences the sentence.
- **The tests of `viewer-gtk`, and one of `viewer-ui`, keep their files in directories that go with the test**, also when it fails.
- **`fuzz/seeds.sh <target>` seeds that target** ([ADR 11458](../adr/11458-a-target-named-alone-is-a-target.md)).
- **A finding on the way**: a search bar told to appear without any transition keeps its row while closed. The errands' pictures showed it; a test holds it now.

**Gates.** On a machine shared with other rounds. Formatting, clippy with every target and warnings as errors on `viewer-gtk`, `viewer-qt`, `viewer-ui` and `conformance`, rustdoc on the three windows, and the Windows lint: clean.
Libraries and programs under a virtual screen: `viewer-qt` 135 of 135, `viewer-ui` 342 of 342, `viewer-gtk` 318 of 319. The one left waited two minutes for the shared graphics device and passed when run again alone. The three
crates' runs left no file in their temporary directory. Without the change, the six tests that hold it fail. Conformance: 609 of 610 without `records`, which ran after this paragraph; the one named three stages of the
teaching walks, which were read whole against the files, needed no correction, and are stamped, and it passes. The drive's `errands`: 32 work and 7 are not offered in GTK, and the same in Qt. `errand-find-key` with the drive's own timing: 20 of 20,
where a build without the change lost 8 of 20. With every key in the queue at once, all four fields are whole in all three windows. Not run: every walk and the clocks.
