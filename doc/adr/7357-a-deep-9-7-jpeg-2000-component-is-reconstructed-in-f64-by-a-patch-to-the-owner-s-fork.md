# 7357 — A deep 9-7 JPEG 2000 component is reconstructed in `f64`, by a patch to the owner's fork

Session 2894. Status: **accepted; the patch built outside the tree, its pin the owner's
(`doc/questions/Q2395`)** — pushed by the owner (A2395) and pinned in session 2906 (ADR 7453). Context: the owner's `doc/questions/A2357` (fix §12.5.6.23's remaining
refusals in rounds), ADRs 1371, 2470, 6165, 6581, 7053, 7069. ISO 32000-2 §12.5.6.23; ISO/IEC 15444-1
E.1.1.1 (Formula E-3), E.1.1.2 (Formula E-6), E-2, F.3.7, F.3.8.2 and Table F-4, G.1.2, G.3, Table A.11.
Code: `doc/patches/hayro-jpeg2000-irreversible-f64-reconstruction.patch`, one commit on the pinned
`close2/hayro` `5184ea7b`; in the tree, `pdf-sandbox`'s `jpx_own_integers` still refuses.

## 1. What the five-component refusal is now

None. `a_deep_five_component_raw_codestream_is_written_back_raw` (`pdf-transform`, `redact`) passes on
`main` `082c5610e`: a bare codestream of five components of 17 to 32 bits is decoded (ADR 7069),
cleared and written back raw (ADR 7053). The owner's starting point in A2357 is built.

## 2. A 9-7 component has no exact reading, at any depth

The refusal said an irreversible component past 24 bits "would be carried coarser than the file
states". The standard states no integers for it to be carried at all:

- E.1.1.2 reconstructs a coefficient by Formula E-6, `(q + r 2^(Mb - Nb)) Δb`, "where r is a
  reconstruction parameter, which can be arbitrarily chosen by the decoder" — with every bit-plane
  decoded the value is still anywhere in the bin `[q, q + 1) Δb` the decoder picks;
- F.3.8.2's lifting "uses lifting-based filtering (there is no rounding operation)", with Table F-4's
  irrational parameters, and G.3's transformation is real-valued;
- 3.52 defines *irreversible* as a process that "disallows lossless recovery".

So exactness is the wrong test for a 9-7 component, and it was never applied below 24 bits either:
there the tree takes the float path's samples rounded (ADR 1371, "a codec's output is the image's
samples"). What the file does state is the bin, and the test a reader can meet is **a reconstruction
whose own arithmetic adds less than a sample's unit to one E-6 admits**. `f32` fails it past 2^24 —
measured, not argued: `the_float_path_misses_a_32_bit_9_7_component_by_more_than_a_unit`.

## 3. What is built: `Image::decode_reconstructed`

The same structure as ADR 6165's exact path, beside it in `j2c/exact.rs`, with `decode_exact` unchanged
(it still refuses a 9-7 component, so no reader of it is silently given a reconstruction):

- E-6 with `r` one half — the float path's choice — times E-3's step, in `f64`. The step is a power of
  two times `1 + μb/2^11` (twelve bits) and the coefficient has at most 38 significant bits, so the
  product is exact.
- F.3.8.2 in `f64` with Table F-4's fifteen decimals, over F.3.7's periodic symmetric extension four
  samples wide (Tables F-2, F-3); G.3 in `f64`; G.1.2's shift; each sample rounded to the nearest
  integer and held to `[0, 2^Ssiz − 1]`, which the standard leaves to the decoder (it rounds and clips
  nowhere on this path). `ExactComponent::is_reconstructed` says which samples these are.
- `f64` error: magnitudes stay below 2^41 at 38 bits, its unit rounding is 2^−53, and a few dozen
  operations a sample put the error near 2^−6 of a unit — below the rounding it feeds.
- A context reused across kinds of decode empties both coefficient stores (they signal the kind);
  before, an exact decode left its store full for a following drawing decode on the same context.

Tests (in the patch, 18 of the crate's library tests pass; its `asset_suite` needs a corpus absent from a
clone, and fails the same on `5184ea7b`): 25-, 32- and 38-bit 9-7 components with no level, built from
ADR 6165's reversible fixtures by restating COD's transformation and QCD as scalar expounded with a
mantissa of 1024, equal **sample for sample** to E-6, E-3 and G.1.2 computed in integers; two
`OpenJPEG` codestreams (8-bit RGB under G.3 with five levels; 16-bit grey, tiled, offset, three levels)
within rounding of the float path; the lifting against its forward steps at every length to twelve.

## 4. What is left, in order

1. **The owner's**: push the commit to `close2/hayro` (`Q2395`), as A2246 did for ADR 6165.
2. **A round**: pin it (`hayro-jbig2`, `hayro-ccitt` with it, ADR 1714); `jpx_own_integers` calls
   `decode_reconstructed`; `pdf-transform` clears and writes a deep 9-7 component back by
   `pdf-jpx-write` as it does a reversible one, the removal saying on the page that its samples were a
   reconstruction; a test from `deep97-32.j2c`'s construction whose samples come from E-6, and
   `redaction_is_removal.rs` extended to it.
3. §12.5.6.23 stays `departed` until then, and after it on the 38-bit 0 (A2246) and the two-input
   calculator function (ADR 7358).

## Consequences

- No code in the tree changes. The ledger note gives the refusal its reason from E.1.1.2.
- Below 24 bits the tree's reading of a 9-7 component is unchanged and needs no change: `f32` is under
  a unit there, and E.1.1.2 makes any conforming reconstruction the image's samples.
