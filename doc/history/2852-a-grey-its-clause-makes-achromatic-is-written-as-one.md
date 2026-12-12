# 2852 — A grey its clause makes achromatic is written as one

Lane 3, branch `round-2852` on `main` (`c34601bfd`). ADR 7021, on the owner's A2301 (option 2 of Q2301).

**The arm.** `achromatic_xyz_d50_to_srgb` (`pdf-colour/src/colour/cie.rs`) writes the median of the three
sRGB channels to all three. `CalGray`'s arm of `to_rgb_at` takes it (§8.6.5.2, quoted), and so does
`Profile::to_rgb_with` where the new `Profile::answers_grey` holds: a grey-curve route with no `A2B` table,
under every intent but the absolute one (ICC.1:2022 Annex F.2, quoted; clause 6.3.2.2 for the exception). A
one-component LUT keeps its three channels. ADR 6605's predicates are unchanged.

**Witness.** Round 2800's probe, rerun on `PDFBOX-1350-0` p1 (`/DefaultGray` → "Dot Gain 20%"). Before, each
of the 45 images was written `Rgba` at 46 200 720 bytes, 2 079 032 400 for the page, with 7 levels off the
axis. After, each is `Grey` at 11 550 180, 519 758 100 for the page, with 0 levels off the axis.

**Re-blessed** (`raster_golden.tsv`, four lines). Each page was rendered at 72 dpi before (main's build, its own
target) and after, diffed, and looked at. `calgray.pdf`: 39 929 pixels, all now grey. `issue15096.pdf`: 2
pixels. `issue15372.pdf`: 23 pixels at the anti-aliased edge of white `1 scn` text in a one-component
`ICCBased` space over blue. `bug1721218_reduced.pdf`: its list only, no pixel. On every page one channel
moves, by at most one unit.

**Tests.** `cal_grey_is_written_one_byte_exactly_where_its_levels_answer_grey` now claims that every level is
grey, and that both whites are written one byte. New tests: `calgray_writes_every_level_as_one_grey`,
`a_grey_curve_answers_a_grey_at_every_level_but_under_the_absolute_intent` and
`a_one_component_table_is_not_taken_for_a_grey_curve`.

**Ledger.** §8.6.5.2 and §8.6.5.5 stay `implemented`, each with its new tests and a sentence on ADR 7021.
§8.6.5.6 is untouched. ADR 6349 step 2's list (`CalGray` and a one-component `ICCBased` space neutral by
construction) holds again. **Teaching.** `how-a-page-lands-on-the-screen.md` Stage 3 was re-read whole. It is
still true (`to_rgb` is still §8.6's one answer), and it is stamped.

**Gates.** `final.sh` over pdf-colour and its 33 reverse dependencies, on the final source (one stamp, start
and end): fmt 0, clippy 0, bins 0, windows 0, nextest 0 (9 411 run, 9 411 passed; 0 failed against the
manifest's 0), doc 0, fuzz 0, model_corpus 0 (71 incomplete, ceiling 71), raster_golden 0 (974 held, 0
moved), drawn_while_read 0. conformance 100 on the placeholder alone. Rerun on this paragraph: 100, failing
only on `a_body_past_its_processor_time_is_named` at load 200 (it passed twice alone), then 0.
An earlier run found `a_grey_frame_is_written_one_byte_as_its_twin` still expecting four bytes for `CalGray`,
a rustdoc link to a private item and an ICC quotation the checker cannot verify (now paraphrased).

**Left, in order.** (1) An absolute-intent grey profile whose `wtpt` is D50 stays four bytes at its off
levels (ADR 7021, a deliberate bound). (2) Option 3's one-byte palette layout remains unpriced (Q2301).
