# 2883 — two departures read again: viewer preferences, and scan conversion

2026-12-14, `pdf-viewer-lane7`, `round-2883` (`main` at e710282b4), a clause round: §12.2's and
§10.7.4's departed rows, read the way rounds 2875 and 2880 read theirs. ADRs 7269 and 7270.

- **§12.2 stays `departed`, as argued, on principle 3 and A2234** (ADR 7269). Read: Table 147 in
  `doc/md/`, ADRs 1145, 1622 and 6189, ADR 7221 (the one later ADR), A2234, and for `/CenterWindow`
  ADRs 1429 and 2308. ADR 7221 puts `quorra-confined`'s levels on a card a key opens, which no table
  entry names. That confirms the argument and moves nothing. The note's opening named one partial
  entry while the row rests on two: it now names `/CenterWindow` as well, where GTK 4 and Qt under
  Wayland place every window. It also says `quorra-confined` answers none of the window entries,
  which is unbuilt there, not departed. Two failed CI runs' history and a sentence repeating the
  opening are gone. `quorra`'s `report_unobeyable_chrome` doc comment said what the native windows
  did before ADR 6189, and now says what they do.
- **§10.7.4 stays `departed`; whole-pixel drawing now takes the clause's rule** (ADR 7270). Three
  Sonnet readers took the 51 later ADRs, 17 each. None weakens departures (1) to (3), the retraced
  subpath or ADR 0556's lane, and no owner answer bears against them. One finding: `scan::aliased`
  painted a crossed pixel only where its centre was inside, filed "inside departure (1)" (ADRs
  5767, 5797). Departure (1)'s reason is coverage drawn as area, which a whole-pixel converter
  does not draw, so that was a departure nobody had argued. The converter now paints every pixel
  whose open square the shape's interior meets: centre inside, or an edge crossing the square, with
  oppositely stated equal edges cancelled first. That covers a render asked for without
  anti-aliasing, a mark past the range, and clips. Six tests in `scan_conversion_aliased.rs` derive
  their expected pixels from the clause; five fail on the old converter. Cost: +21% instructions
  per aliased draw on a 4 000-triangle probe page, and nothing changes off the aliased branch. The
  note now names the whole-pixel paths and three unstated residues (ADRs 3334/3495, 6285, 6757).
- **Left**: `quorra-confined`'s Table 147 window entries (unbuilt). Opposite edges that partly
  coincide still paint along a zero-width spike (named in `aliased.rs`). No question was filed.
- Ledger: §12.2 `departed` → `departed` (note); §10.7.4 `departed` → `departed` (note, six tests).
  The conformance pre-check found no stale teaching stamp, so none was re-stamped.

**Gates.** The round's gate script on the final code (stamps equal, ec6240cad06d9251): fmt 0, clippy 0,
bins 0, windows 0, doc 0, model_corpus 0, raster_golden 0, drawn_while_read 0, fuzz 0; nextest 100
(9656 run, 9655 passed, 85 skipped; audit-diff: failed 1, expected 0). The one failure is
`quorra-confined`'s `a_launch_takes_each_media_level_and_obeys_it`, which reports `ok` and then dies
of SIGSEGV at exit. Run alone three times it passed twice and segfaulted once, on code this round did
not change. Conformance 100 on the placeholder Gates paragraph (`records`), then 0 when rerun alone
after these figures were written in.
