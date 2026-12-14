# 7093 — An annotation whose appearance dictionary selects nothing is written drawing nothing

Session 2861. Status: **accepted**. Context: `doc/questions/Q2328` and the owner's answer `A2328`
(option c); `doc/questions/A48`, `A694` item 3; ADRs 3359, 3416, 3461, 6797. Clauses: ISO 32000-2
§12.5.2 (Table 166) and §12.5.5 (Table 170); ISO 19005-2 and ISO 19005-4 section 6.3.3 (paraphrased,
ADR 0187). Code: `crates/pdf-archive-convert/src/sites.rs` (`selects_no_appearance`,
`unselected_history`), `decision.rs`, `decision/annotations_and_attachments.rs`, `lib.rs`
(`Loss::UnselectedAppearance`). Tests: `tests/archive/unselected_appearance.rs`.

## Context

Three census witnesses (Isartor `6-5-3-t04-fail-d` and `fail-b`, PDF/UA-2 `8.9.2.4.10-t01-fail-a`)
were refused because their appearance dictionaries select no stream: a subdictionary with no `/AS`,
an `/AS` naming no state the subdictionary holds, and `/D` and `/R` with no `N`. Each breaks Table
166's `/AS` row or Table 170's required `N`, and in each this reader draws nothing, which §12.5.5
names as the reasonable behaviour for a state with no appearance. Choosing a state would fill an
absence, which A48 forbids.

## Decision

The owner chose (c): **write what the window shows, which is nothing.** The annotation stays, with
its `/Contents`, its popup and its place in any structure tree. Its `/AP` becomes `<< /N s >>`, `s`
an empty form XObject over its `/Rect`, and the states nothing selected, with a `/D` or `/R` beside
a missing `N`, leave the file at the new loss **`unselected-appearance`**, a stable identifier in
`Loss::ALL` and in A779's namespace. The report names it at both rows the rewrite answers
(`normal-appearance-shape`, and `appearance-dictionary-holds-only-normal` where `/D` or `/R` went
with it). `xmpMM:History` names each annotation with what its dictionary held: subtype, the states
`N` named, other entries, and the `/AS`.

**Which dictionaries.** `selects_no_appearance` holds the three shapes. A missing `N` counts only
where `pdf_model::appearance::for_annotation` constructs no visible mark for the subtype, since the
window shows that construction where there is one; that case stays refused. **A button widget is
never this case**: section 6.3.3 keeps a button widget's `N` a subdictionary, and its states are
its field's value, which ADRs 3461 and 6797 answer.

**Both shipped profiles grant the loss.** `as-shown` promises what the window draws and
`as-if-printed` what a print carried, and both showed nothing for these annotations, so neither
profile loses anything it promised to keep. The site's old comment in both profiles ("nothing says
which state") is replaced by the answer.

**What it costs.** The producer's unselected streams leave the file, so a person who could have
repaired the `/AS` by hand loses the material, and a reader that guesses a state shows something
the archive no longer can. The history entry keeps the state names so the loss stays legible.

Witnesses after: all three convert at 2b under both profiles, and veraPDF passes all six outputs.
