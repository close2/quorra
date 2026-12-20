# 9031 — A JPEG 2000 image is priced by its codestream's components where those outnumber its colour

Session 3104. Status: **accepted, built** (`pdf-sandbox`'s `decode.rs`: `jpx_within_budget`,
`jpx_codestream_components`; test `hostile_codecs::a_codestream_of_more_components_than_its_palette_is_priced_by_its_components`).
Review 2313's S08. Context: ADRs 0233, 1333, 4319; ISO/IEC 15444-1 A.5.1, I.5.3.4; ISO 32000-2 §7.4.9.

## The question

The JPX sample budget (`MAX_SAMPLES`, and a whole decode's own allowance) multiplied the grid by the
colour space's channel count plus alpha. What the codec allocates is one plane for every component
`SIZ` states (A.5.1's `Csiz`), before any palette is resolved. Are the two ever different?

## What was found

hayro-jpeg2000 checks the codestream's component count against the colour space and either repairs
the space to one, three or four channels or refuses "too many channels" — **except where a palette box
(I.5.3.4's `pclr`) is stated**, when the check is skipped and the colour space counts the palette's
columns. A JP2 of a three-column palette over a 2048 × 2048 codestream of 64 components was priced at
2^22 × 3 samples, inside the budget, and decoded all 64 planes in the test process: 2^28 samples,
four times the budget (the new test, red before the change). A palette also turns off the codec's
reduced-resolution decode, so stepping down levels never helped. In the confined worker the
address-space limit would have ended the decode; the budget exists to refuse first and by name.

## The decision

- **Price by the larger of the two.** `declared_channels` is the colour space's channels plus alpha,
  raised to `Csiz` where the codestream states more; `jpx_codestream_components` reads `Csiz` from
  the codestream (bare, or the first `jp2c` box) by the same walk `jpx_tiles_within_the_index` uses.
  A header it cannot read prices nothing extra and is left to the codec, as before.
- **Upward only.** A palette of three columns over one index component stays priced at three, which
  is what the decode produces; an ordinary image's count is the codec's own repaired count, so no
  image the budget admitted before is priced higher unless its codestream states more components
  than it shows.
- **The sentence names the priced count**, so the refusal reads "in 64 channels".

## Cost

One header read per decode, a few dozen bytes into data the codec reads anyway.
