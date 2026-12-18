# 8533 — The `/DefaultCMYK` overprint witness is planted in every scope, and the guard behind the default stays

Status: accepted. Session 3041. Context: ISO 32000-2 §8.6.5.6, §7.8.3, §8.7.3.1 and Table 74; ISO 19005-4 section
6.2.4.2 (cited, not quoted); ADR 2518 section 5, ADR 2541, ADR 2749, ADR 6741, ADR 6774; `doc/todo/72` section 4.
Code: `crates/pdf-archive/src/table/graphics.rs` (`the_default_reaches_the_mark_in_the_scope_whose_resources_state_it`);
`crates/pdf-archive-convert/src/supplied_cmyk.rs` (unchanged).

## 1. What was asked, and what was already true

`doc/todo/72` section 4 still said the output check could not see a `DeviceCMYK` mark a `/DefaultCMYK` makes
`ICCBased`, and that taking the gap would let ADR 2518's guard go. ADR 2541 had taken the gap: the survey resolves the
three defaults once per content stream from the resources that stream reads (`survey/operators.rs`), each mark records
`IccCmykPaint::through_default`, and `no_overprint_mode_one_under_icc_cmyk` reports it. What it had not done is plant
the paragraph's witness on veraPDF, nor test the scopes other than a form's.

## 2. The witness, at every scope

Eight PDF/A-4 candidates were written by hand, each over an sRGB output intent and a CMYK ICC profile, with
`/G0 << /OP true /op true /OPM 1 >>` and `/G0 gs 0 0 0 1 k 0 0 10 10 re f`. veraPDF 1.30.3, part 4, and `pdf-archive`'s `one` example at part 4:

| the default stated in | veraPDF | this tree |
|---|---|---|
| the page's resources (the paragraph's witness) | 6.2.4.2 t2 | 6.2.4.2 |
| a form's own resources | 6.2.4.2 t2 | 6.2.4.2 |
| a tiling pattern's own resources | 6.2.4.2 t2 | 6.2.4.2 |
| an annotation appearance's own resources | 6.2.4.2 t2 | 6.2.4.2 |
| the page's, around a pattern stating its own | 6.2.4.3 t3 | no 6.2.4.2 |
| the page's, around a form stating its own | 6.2.4.3 t3 | no 6.2.4.2 |
| no default | 6.2.4.3 t3 | no 6.2.4.2 |

§8.6.5.6 reads the default from the current resource dictionary, so it reaches a mark exactly where the stream that
paints it reads that dictionary; a pattern cell reads only its own (Table 74 gives it no fallback, ADR 1059), and a form
stating `Resources` reads only those. The two agree at every row. The new unit test holds five of the six rows with a default, and ADR
2541's holds the form's.

One case differs and stays: a form with **no** `Resources` under a page default. Both fail section 6.2.2's
explicitly-associated sentence there. veraPDF then reads the default as not in force and fails 6.2.4.3 test 3; this tree
reads part 4 by the base standard's §7.8.3 fallback (`survey::DefaultSpace`: `TechNote 0010` A028 names parts 2 and 3
only) and reports 6.2.4.2. Both refuse the file; the disagreement is which colour sentence, and A028's scope is the
reason it is not moved toward veraPDF's.

## 3. The guard stays

The guard in `supplied_cmyk.rs` no longer stands in for a blind check (ADR 2541 narrowed it), and removing it would no
longer let a failing file through where the walk read everything: the output check would refuse what the default
leaves. It stays for two reasons the check cannot carry. **A walk a bound stopped** under-reports by design
(`Survey::stopped_short`), and `no_overprint_mode_one_under_icc_cmyk` reads only the marks recorded, so the guard's
first arm is the only thing between an unread mode-1 mark and a "conforms". **Where every mark was read**, its other arms
decide before writing which of ADR 6741's two refusals applies — states no rewrite reaches, or the loss
`overprint-mode` unauthorised, which ADR 6774 turns into the flag that writes the file — where a written default would
end in the output check's undifferentiated `output-fails`. `overprint_mode_one_behind_the_default_keeps_the_refusal`
stays. `doc/todo/72` section 4's paragraph is replaced by this reading.
