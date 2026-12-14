# 7453 — The `f64` reconstruction pinned, and a two-input calculator function guarded

Session 2906. Status: **accepted**. Builds the owner's `doc/questions/A2395` (both items, option 1)
on ADRs 7357 and 7358. Context: the owner's A2357 ("redaction is something where we shouldn't
depart"), A2246, ADRs 1124, 1714, 2528, 6165, 6581. ISO 32000-2 §12.5.6.23, §7.4.9, §7.10.1,
§7.10.5, §8.7.4.5.2; ISO/IEC 15444-1 E.1.1.2 (Formula E-6), E.1.1.1 (E-3), F.3.8.2, G.3.

## 1. The pin

The three `close2/hayro` pins (`hayro-jbig2`, `hayro-jpeg2000`, `hayro-ccitt`; one source, ADR 1714)
move together from `5184ea7b` to `e491c583`, the owner's push of ADR 7357's patch onto
`quorra/t88-patches`. Checked before the move: `e491c583`'s one parent is `5184ea7b`, its diff touches
`hayro-jpeg2000` alone (`j2c/` and `lib.rs`, five fixtures), and `Image::decode_exact` is unchanged —
it now calls the shared integer walk with the real-valued kind off, and still refuses a 9-7 component.
`deny.toml`'s `allow-git` comment names the two `hayro-jpeg2000` commits; the tree has no `cargo vet`
records.

## 2. The deep 9-7 refusal ended

`pdf-sandbox`'s `exact_interleaved` calls `Image::decode_reconstructed`, which reads a reversible
component exactly as before and reconstructs an irreversible one in `f64` (Formula E-6 with `r` one
half, F.3.8.2, G.3, G.1.2's shift, rounded and held to the range). `pdf-transform` needed no change:
the cleared integers go back through `pdf-jpx-write` as a reversible codestream, as ADR 6581's do.

**No departure is reported for a reconstruction.** ADR 7357 §4 planned the removal "saying on the page
that its samples were a reconstruction"; it is not built, and the reason is ADR 7357's own reading.
E.1.1.2 lets the decoder choose `r`, so every conforming reconstruction *is* the image's samples; the
tree has always written a 9-7 component at or below twenty-four bits from the `f32` path's rounded
samples with nothing said (ADR 1371), and the `f64` path meets the same test (its arithmetic under a
unit off what E-6 admits) past it. A note would also need a field on `pdf_sandbox::Raster`, the
public type the worker's protocol carries, to say something that is not a departure from either
clause.

Tests: `a_32_and_a_38_bit_9_7_jpx_component_are_reconstructed_cleared_and_written_back` (red on
`decode_exact`, green here) and `a_deep_9_7_jpx_image_in_the_region_leaves_no_sample_in_the_file`
(`redaction_is_removal.rs`). The fixture is `pdf-jpx-write`'s codestream with COD restated as the
9-7 filter and QCD as scalar expounded with a mantissa of 1024 (`tests/support/irreversible.rs`), the
construction the patch's own tests use, so the expected samples are E-6 in integers.

## 3. The guard

`redact/located/guard.rs` builds ADR 7358 §3's construction. Each region rectangle, mapped back
through each placement (`/Matrix`, then the CTM at `sh` or the pattern matrix) by an `f64` inverse, is
a parallelogram in the function's `(x, y)`; one that meets the shading's `/Domain` and has area adds
four half-plane tests, each normalised so its constant is a distance. The program is

    { 2 copy <four tests a quadrilateral, or-ed> { pop pop 0 … 0 } { <body> } ifelse }

with the producer's dictionary (`/Domain`, `/Range` and every other entry) and the body the bytes
between the program's own outer braces, comments read as §7.2.4 reads them, closed by a line end
before the outer brace. Placements are a union, as a sampled function's are (ADR 1277). Bounds, each
refused by name past it: sixty-four quadrilaterals (deepest stack 73 against §7.10.5's 100), the
reader's mebibyte and 2^16 tokens. Every operator is one `device_program` accepts, so the graphics
lane is handed the guard itself.

Tests: `a_two_input_calculator_function_under_the_region_is_guarded_in_its_own_input_space`,
`a_rotated_two_input_calculator_function_is_guarded_from_each_quadrilateral` (two `/QuadPoints`
quadrilaterals under a 30° matrix; a brace inside the producer's comment),
`a_two_input_calculator_function_with_no_guard_is_refused_by_name`, and five unit tests in the module.
The grid is sampled through `Function::eval`, the processor's evaluator; the device is checked to be
handed the program, not sampled — no device evaluator runs in `pdf-transform`'s tests.

## Consequences

- §12.5.6.23 stays `departed` on two refusals: a 38-bit component's integer 0 outside the region
  (A2246) and a script that restates an emptied field's value (ADR 7341).
- Upstream: the offer beside `LaurenzV/hayro#1970` is the owner's, drafted (A2395 item 1).
