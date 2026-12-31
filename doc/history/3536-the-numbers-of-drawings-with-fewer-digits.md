# 3536 — The numbers of drawings with fewer digits

2026-12-31, `pdf-viewer-lane5`, branch `round-3536`, on `04b406af9` with `284433c6a` merged. Two of the owner's answers, `doc/questions/A2980` and `doc/questions/A2952`.

- **Two files at the start.** `CLAUDE.md`'s exception to *Nothing eager* now allows an organisation's file beside the person's, in the answer's words and bounds, and
  [ADR 11348](../adr/11348-an-organisation-s-file-gives-defaults-and-fixes-some.md) says it is answered.
- **`optimize --paths shorten`**, off unless asked. No point moves by more than 0.005 of a point on the finished page
  ([ADR 11561](../adr/11561-a-number-of-a-path-loses-digits-as-far-as-its-matrix-allows.md)): the matrices before each path decide its digits, a form counts where it is largest, and no error adds up. Only painted paths
  are touched ([ADR 11562](../adr/11562-only-the-numbers-of-painted-paths-are-shortened.md)). Each page is drawn before and after, and one that differs keeps its numbers and is named
  ([ADR 11563](../adr/11563-a-page-with-shorter-numbers-is-compared-and-looked-at-finer-where-dots-differ.md)). `--what` says what it would give; `--at-most` tries it first.
- **The witness.** Session 3474's 26 heavy pages: 17 become smaller, from 33.2 MB packed again to 29.1; the table is in ADR 11563. Seven keep their numbers for 2 to 137 dots. On seven of the 17
  a reader that is not ours found no point further off than 0.00495 and no other operator changed.
- **What the first run showed.** Ten pages were refused though the bound held on the three looked into: the rasteriser looks at few heights within a dot, and a thin shape is there or not by a hair. Pages that seem to
  differ are now drawn finer and averaged.
- **Left.** The window of ADR 11056. A page refused for a few dots keeps all its numbers; taking back only the paths beneath them is not built. ADR 11564 and Q3010 are unused.
- **Teaching.** Stages 1, 2 and 5 and the whole walk of `how-a-document-becomes-pdfa.md` were read again, nothing in them had moved, the running example was run, and they were stamped. The stamps of the other four
  walks were already behind on the base, for files of the windows that this round did not touch.

**Gates.** On `e8f984a72` with this round's changes: format exit 0; clippy of `pdf-transform`, `quorra-transform` and `pdf-vfs`, warnings as errors, exit 0; the workers' build exit 0; the
Windows lint exit 0; the tests of those three exit 0, 1 148 passed; rustdoc of the first two exit 0; `fuzz`'s programs and `viewer-ffi`, `pdf-archive-convert`, `pdf-projfs` and `viewer-host` compile. Conformance exit 100: 611 of
613 passed; of the two others, this paragraph was one, and the other is the stamps of the four walks above, which stay red. No walk ran but the 26 pages above.
