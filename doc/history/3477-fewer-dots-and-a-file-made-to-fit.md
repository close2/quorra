# 3477 — Pictures with fewer dots, and a file made to fit a size

2026-12-29, `pdf-viewer-lane5`, branch `round-3477`, on session 3474's `9ff202b7b`.

Point 7 of ADR 11056 and its `--at-most`: `quorra-transform optimize --images downsample=…` and `optimize --at-most 10MB`. No window, no `--paths shorten`.

- **`--images downsample=150,above=225,quality=80,grey`** (ADR 11142). The interpreter reads each page once and notes the matrix at every `Do`; the largest use of a
  picture on any page decides how many dots an inch it has. Nothing is decoded for that. A picture some use of which cannot be known stays, and the report names it with the
  reason: a form no page draws, a button's other face, a page not read to its end. So do pictures of one bit and those with a colour key. A soft mask is judged
  by its own dots and is packed without loss; `/Matte` and its picture change together; `/Decode` and the colour space stay. What comes out no smaller stays.
- **`--what`** says what four settings would give, or the one `--images` states, by doing the work and writing nothing.
- **`--at-most`** (ADR 11143). Without loss first, then 300, 200, 150 and 110 dots an inch, and stops at the first that fits. Every try is said. Where none fits
  nothing is written and the exit status is 10.
- **On real files.** 29 files of 1.5 to 20 MB at `downsample=150`: 14 had a picture above 225 dots, and those went from 75.8 to 35.9 MB. 27 of them at
  `downsample=110,quality=70,grey`: 25 changed, 114.3 to 37.1 MB. `qpdf --check` 0 for every output. The pages with the largest differences were looked at: the same pictures with
  softer edges, and grey where grey was asked. Two files made for a press kept their colours.
- **ISO 32000-2, 19.2 MB, 1003 pages.** `--at-most 16MB` tried 18.2, 16.8, 16.7, 16.6 and 15.2 MB and took 61 s; `--at-most 3MB` wrote nothing. Reading its pages for the
  places takes as long again as the rewrite.
- **Left.** `--paths shorten` waits for `doc/questions/Q2952`; the window for these settings; points 2, 3 and 5 of ADR 11056 as 3474 left them. ADRs 11144 to 11147 and Q2954 are unused.
- **A wrong clause number in the base.** `form_subset.rs` and its tests cited "12.7.4.4", which ISO 32000-2 does not have; it is Table 228's `/RV` in §12.7.4.3. No gate had said so,
  because the conformance library in this lane's target directory was compiled on 2026-12-28 from another worktree and read that tree (trap 75). `cargo clean -p conformance`
  put it right; 3474's conformance count was taken before that, so it says nothing about 3474's tree.
- **Teaching.** Ten stages of four walks were read again and stamped. Two were corrected: stage 3 of `how-a-page-lands-on-the-screen.md` has the new reading for places, and stage 5
  of `how-a-document-becomes-pdfa.md` exit status 10.

**Gates.** On `9ff202b7b` with this round's changes: format exit 0; clippy of `pdf-model`, `pdf-transform`, `quorra-transform` and `pdf-vfs`, warnings as errors, exit 0; the workers' build exit 0;
the Windows lint exit 0; the tests of those four exit 0, 5 276 passed; `pdf-archive-convert`'s exit 0, 1 965 passed; rustdoc exit 0, after a first run failed on one ambiguous link; conformance
exit 0, 609 passed, after two runs failed on the clause number above and on one stamp; `fuzz`'s programs and `viewer-ffi`, `pdf-archive-convert`, `pdf-projfs` and `viewer-host` compile. The
ignored `optimize_corpus` walk, once: exit 0, 974 documents, 956 rewritten, 955 drawn the same to the bit and one with nothing drawn, 122.7 to 90.1 MB, 12 refused by name. A comment was
reflowed after it. `pdf-model`'s `corpus`, `raster_golden` and `drawn_while_read` were not run, as the brief asked for no other walk.
