# 7206 — §7.4.9's departure on CIEJab read again and kept on its two missing inputs

Session 2875, a clause round. Status: **accepted**. Row: §7.4.9 (`departed`). Context: ADRs 2793 and
2863, which decided the departure, ADRs 5765 and 5982, which priced and re-read it, and the ten other
ADRs `cargo run -q -p conformance --bin departures` lists as citing the clause since (3709, 4144, 5741,
6311, 6581, 6661, 6669, 7053, 7069, 7165); the owner's A348 and A828.

## The reading

§7.4.9 in `doc/md/` (ISO 32000-2 with Errata Collection 3): "PDF processors shall support the JPX
baseline set of enumerated colour spaces". T.801 M.9.2.4 lists CIEJab (19), with default or enumerated
parameters, in that set; Table M.25 defines 19 as "CIE Colour Appearance Model 97s, CIE Publication
131", and M.11.7.4.2 gives only the map between the codestream's integers and the signed J, a, b. The
producer's sentences — the data limited to the baseline except 19, and an image having "the baseline
JPX colour spaces excluding enumerated colour space 19" — address the file, not the processor, so they
do not lift the support sentence (ADR 1184).

## Decision

1. **The departure holds, for the reason ADR 5765 gave.** Drawing 19 needs CIECAM97s's inverse model,
   which no text under `doc/md/` defines (no file names CIECAM97s or Publication 131), and a choice of
   viewing conditions the `EP` field does not state. The owner declined CIE 131 in A348 and again in
   A828's "no standards purchases now". None of the twelve later ADRs adds a held text, an owner answer
   or a decode route; 5741 notes ISO 32000-1:2008 admits 19, which bears on PDF/A's check, not on
   drawing.
2. **The row's note states that reason as it stands today**, in its first sentence, which now names
   ADRs 2793, 5765 and this one, and loses the sentences that recorded its re-pricing and re-reading.
3. **Reopened by the owner's word alone**: A348 answered again with CIE 131 held, and a reading of it
   for reference viewing conditions. Either alone does not.

## Consequences

- No code changes. §7.4.9 stays `departed`; §7.4 follows (ADR 1599).
