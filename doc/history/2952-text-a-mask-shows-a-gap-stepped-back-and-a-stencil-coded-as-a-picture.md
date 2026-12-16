# 2952 — Text a mask shows, a gap stepped back, and a stencil coded as a picture

An audit round, lane 6: queue Q035, review 2368's X02 to X06 and review 2369's G01. All six held on
`main` b10b18ec2 and are fixed; each fix's test was seen failing without it (X02, G01 by probe).

- **X02** (ADR 7821): a soft mask's group no longer reads text back. `ReadbackMark` is split, and the
  reader's half (`ReadingMark`) is wound back after the mask's runs; the picture's glyph counters stay.
- **X03** (ADR 7822): the word-gap space is code 32 decoded through the font's code map, and only an
  in-codespace one-byte code 32 counts (§9.3.3); Identity-H falls to the nominal quarter em.
- **X04** (ADR 7823): a backward step clear of the last run's start is a word gap, measured in text
  space from `WordGaps::run_start` and the new run's §9.4.4 reach (`ShowRun::advance`).
- **X05** (ADR 7824): a copy puts each display-order run in reading order, per code, by UAX #9's L2
  (`Order::reading_text`); `Selected::text` stays a slice of the readback.
- **X06** (ADR 7825): on a document that does not claim §14.8.1 (`Order`'s `tagged`, from
  `/MarkInfo`), find skips a line-end U+002D between a letter and a lowercase letter. The calibration
  in `a_word_a_soft_hyphen_divided_is_found_whole` now asks its hard-hyphen case under the claim.
- **G01** (ADR 7826): a `DCTDecode` stencil is refused by name (§8.9.5.1, Table 87, §8.9.6.2), and is
  reported unusable as an explicit `/Mask`. `RunLengthDecode`, named in the same sentence, is left.

Ledger: §8.9.5.1, §8.9.6.2, §9.3.3, §11.6.5.1, §14.8.1, §14.8.2.3, §14.8.2.5.3 and §14.8.2.6.2 were
`implemented` before and after. No owner audit file was edited. Teaching: the selection walk's gap, soft-mask,
copy and search sentences corrected (ADR 7824 notes the logical copy is not reordered); the 15 owed stages
and 2 whole-walk stamps were re-read and stamped.

**Gates.** The round's `final.sh` on the final source: fmt 0, clippy 0, worker bins 0, Windows lint 0, nextest
0 (9270 passed, 85 skipped; its failures equal `expected-failures-current.json`'s, none, and the audit diff
exits 0), rustdoc 0, `fuzz` check 0, `corpus`, `raster_golden` and `drawn_while_read` under `--profile gates`
0 each. Conformance exited 100 there on three tests: this record's Gates paragraph (written after the run, as
it must be, twice) and one blockquote of Table 87 in `image/dispatch.rs`'s doc comment, which is not a
clause's verbatim text and became prose. That comment edit followed the run, so afterwards fmt, clippy and
rustdoc of `pdf-model`, `images_suite`'s `dct_stencil` and conformance alone were rerun; their exits are in
the report. An earlier run of the same script found four failures this round then fixed: a mask's text
had left a redaction's code count short (`ViewState::count_mask_text`, ADR 7821), and the backward step
read a combining mark and `/ReversedChars` strings as gaps (ADR 7823).
