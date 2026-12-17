# 8333 — A format 6 `cmap` no reader consults is written with the entries it holds, a stated loss

Session 3016. Status: **accepted, built**. Owner's answer `doc/questions/A2501` (Q2501, from round
3000). Amends ADR 8159's first bullet for one font kind. Context: ADRs 7445, 7557, 8159. Clauses:
ISO 32000-2 §9.9 (Table 124) and §9.7.4.1 (Table 115); ISO 19005-2 section 6.2.11.2, ISO 19005-4
section 6.2.10.2; the OpenType specification 1.9.1's `cmap` page as ADR 8159 quotes it.

## The question

`issue7544.pdf`'s TrueType program has a (1, 0) format 6 `cmap` subtable stating `entryCount` 256
whose `length` and table end after 14 entries. ADR 8159 refused it by name: writing 14 would send
242 codes to no glyph, a value the producer did not state. The font is a `CIDFontType2` with a
`/CIDToGIDMap` stream, which Table 115 has map every CID to its glyph, so no PDF reader looks a glyph
up through this `cmap`. Q2501 asked whether that changes the answer.

## The decision

The owner: "we have different mitigation profiles. this should be in all of them, but we should
probably refuse otherwise." So:

- `pdf_font::sfnt_conformance::with_format_six_held` writes each (1, 0) format 6 subtable whose
  `entryCount` passes its bytes (its `length` cut at the end of `cmap`) with `entryCount` as the
  entries held and `length` as `10 + 2 × held`. It proves the result through `read-fonts`: every
  16-bit code reaches the glyph the source's bytes state for it among the held entries, and no other
  code reaches one. Any other subtable, record or format is left for `with_format_followed` to refuse.
- The converter (`sfnt_format::restated`) asks it only after `with_format_followed` refuses, and
  only for a program that `CIDFontType2` fonts with a `/CIDToGIDMap` stream alone embed under
  `/FontFile2`. A program a simple font or an `/Identity` CIDFont also embeds may be read through its
  `cmap`, so it stays refused, as do the metrics and `cmap` routes' copies. The held program is then
  restated as any other (its checksums summed), and if it still departs the first refusal stands.
- The restatement is the loss `unheld-cmap-entries` (`Loss::UnheldCmapEntries`). The row is
  `CONDITIONAL` on it, as `fonts/type1-programs-follow-their-format` is on `counter-control-hint`,
  so a conversion that has not authorised it is refused (`Decision::Unauthorised`).

**Which profiles carry it.** "All of them" is read as every profile that mitigates by taking a
stated loss: `as-if-printed` and `as-shown` discard it, and `state-every-loss` appends a statement
and then discards, the three that carry every other font-program loss. `no-data-loss`,
`only-metadata-loss`, `refuse-any-loss` and `keep-everything` state, each in its own first line,
that they do not discard; for them the conversion refuses, which is the owner's "refuse otherwise".
A profile reading that differs from this one is a one-line change to that profile's file.

## What is lost

The producer's statement that the codes past the held entries have glyphs. The bytes never held
those glyphs, and no PDF reader consults the subtable, so no page draws otherwise. A reader of the
program outside a PDF that looks up such a code now finds no glyph for it, and before it found
bytes from past the subtable's end.

## Consequences

`issue7544`'s program is no longer refused by name on the sfnt row when the loss is authorised. The
tests are `sfnt_format_six_tests.rs` (the restatement, another record left refused, a whole
subtable left as it is) and the converter's
`a_format_6_past_its_bytes_no_reader_consults_is_held_at_the_loss_unheld_cmap_entries` and
`a_format_6_past_its_bytes_a_simple_font_reads_stays_refused`.
