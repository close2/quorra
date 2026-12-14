# 7381 — A code cut short under `Identity-H` is given a code of its own by a split codespace

Session 2897. Status: **accepted** and built, by the owner's answer `doc/questions/A2379` (option (b)).
Context: ADR 7232 (a code cut short refused by name), ADR 3237 (an invalid code given a codespace range
of exactly its bytes), ADR 2622 (a shown CID 0 sent to a fresh CID by a restated `Identity-H`).
Clauses: ISO 32000-2 §9.7.5.3, §9.7.6.2, §9.7.6.3, §9.7.4.2; ISO 19005-2 sections 6.2.11.4.1 and
6.2.11.8, ISO 19005-4 sections 6.2.10.4.1 and 6.2.10.9 (paraphrased, ADR 0187).
Code: `crates/pdf-archive-convert/src/fonts/embedded_cmap.rs` (`cid_cmap_stream`'s `cut`,
`two_byte_runs`), `src/fonts/fresh_cid.rs` (`planned_split`), `src/fonts/cid_notdef_glyph.rs`
(`cut_bytes`, `CODE_CUT_SHORT`), `src/fonts/truetype_cmap.rs` (`re_split`, its history sentence),
`src/decision.rs` (`Loss::UnshownCodesReSplit`, `narrower_or_stated`), `src/decision/fonts.rs`
(`CONDITIONAL`); `doc/profiles/as-shown.toml`, `as-if-printed.toml`, `state-every-loss.toml`.
Tests: `tests/archive/cid_notdef_glyph.rs`'s
`a_string_ending_partway_through_a_code_is_given_a_code_of_its_own_at_the_loss` and
`a_cut_short_byte_beginning_a_shown_code_keeps_the_refusal`.

## Context

`6-2-11-4-1-t02-fail-e` and `6-2-10-4-1-t02-fail-e` show `(#)` under `Identity-H`. §9.7.6.3 takes the
two-byte range `#` begins, finds no second byte, and draws the invalid code as CID 0, the CIDFont's
`.notdef` (§9.7.4.2). ADR 7232 refused both: a range of exactly the code's bytes would sit beside a
longer range its byte begins. The owner allowed the construction Q2379 laid out, only where no string a
page shows holds a code the byte begins, and under a loss.

## Decision

1. **The encoding is restated with the byte split out.** Under `Identity-H` a code no range matched is
   one byte long and cut short. The embedded `CMap` (§9.7.5.3) keeps the two-byte codespace for every
   other first byte, in runs, and states each cut-short byte as a one-byte range. §9.7.6.2 matches a
   range on the bytes read so far, so that byte is a whole code from now on. A `cidchar` sends it to the
   fresh CID ADR 2622 places past every CID the font uses, drawing what CID 0 drew at CID 0's width;
   `<0000>` goes there too where it is shown. Every other two-byte code keeps the CID `Identity-H` gave it.
2. **Only where no shown code begins with the byte.** `cut_bytes` refuses where a two-byte code a page
   shows begins with it, and the proof splits every shown string again with both encodings and requires
   every code to keep its value and length. That is the owner's condition, checked twice.
3. **The loss `unshown-codes-re-split`.** The 256 codes each byte began, which no page shows, no longer
   read as the producer's encoding read them, so a later fill or annotation in the font cannot reach
   them. The two `.notdef` rows carry it as a per-document conditional. `as-shown`, `as-if-printed` and
   `state-every-loss` grant it, as they grant `cid-to-gid-map-as-read`: every mark stays. The report
   names the loss, and `xmpMM:History` names each font and its ranges (`<2300> to <23FF>`).
4. **Another encoding keeps ADR 7232's refusal**, and the sentence now says which condition failed.

## Consequences

Both witnesses convert under both shipped profiles. veraPDF passes all four outputs, and the page draws
pixel for pixel as before (`quorra-transform render`, 150 dpi). A cut-short code under an embedded
`CMap` of the producer's own is still refused: splitting a range the producer stated is not built here.
