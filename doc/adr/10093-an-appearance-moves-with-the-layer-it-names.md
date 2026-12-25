# 10093 — An appearance moves with the layer it names

Status: accepted. 2026-12-25. Review 3295, as audited by review 3304 (findings C02, C07). Clauses:
ISO 32000-2 §8.10.2 (Table 93), §8.11.3.2, §8.11.3.3, §12.5.5, §12.7.5.2.3, §12.7.5.2.4, §12.8.2.4 (and §7.8.3).

## Context

ADR 9959 decision 5 ranks a locked field whose widget's `/OC` the default configuration now shows
otherwise as a changed field. But §12.5.5 makes an appearance stream a form `XObject`, and Table 93
has a form whose `/OC` is hidden skipped whole, "as if there were no Do operator to invoke it" — so
an appearance moves with the layer *it* names as the widget does with *its* own, and that was not
judged. Two further gaps went with it: which appearance a widget actually shows — reached through
`/AS`, the field value, and chains of references — has to be found first, and a widget hidden in
both configurations was seen in neither, whatever its appearance's layer did.

## Decision

1. **The appearance a widget shows is found** (`appearance_of`): the `/N` of its `/AP`, or that
   dictionary's entry for the state `/AS` names. Where the file states no `/AS`, a check box or a
   radio button shows the state its value names (§12.7.5.2.3, §12.7.5.2.4, ADR 9798), and `Off` where there is no
   such state; a push-button (Table 229's bit 17) shows none. The reference is followed as far as
   `Document::resolve` follows one (`last_named`, 64 deep).

2. **A field whose appearance names a group that moved, in its own `/OC`, is changed**
   (`Effect::Moved`), as one is whose widget does: the whole appearance came or went. Where that `/OC`
   is a membership dictionary it is undecided, by ADR 9959's point 5.

3. **Where only what the appearance draws names such a group, the field is undecided**
   (`Effect::Unknown`): marked content through `/Properties` (§8.11.3.2), a form or an image through an
   `/OC` of its own. Whether the page runs that name, and what is seen of it, is not worked out here.

4. **A form that states no `/Resources` takes the page's** (§7.8.3), and which of the page's names
   it uses is not worked out either. Where the form runs an operator that names such a resource —
   `BDC`, `Do`, `gs`, `scn`, `SCN`, `Tf`, or an inline image, whose data could hide what follows it
   from this reading — and the page's resources lead to a group that moved, or the page cannot be
   told (no `/P`, or the page's `/Annots` does not name the widget), the field is undecided. A form
   that runs none of them asks for nothing.

5. **A widget hidden in both configurations is not said to have changed** (C07). An appearance under a widget
   whose own group is off in either configuration, or whose `/OC` is a membership dictionary
   (`OCMD`), is undecided rather than changed, since whoever shows that layer sees the difference:
   `shows_in_both` answers no for a membership
   dictionary, of whose rule nothing is worked out.

## Not chosen

Interpreting the appearance to see which of its marks a layer hides. That would be a second reader of
content beside the one the window draws with, and would have to follow every change of it; undecided is the honest answer where the lists alone do not settle it.

## Consequences

Each object the appearances lead to is read once, however many of them lead to it (`Led`). Tests:
`what_a_lock_covers.rs` — `a_locked_field_whose_layer_went_off_is_changed`,
`a_locked_field_whose_appearances_layer_went_off_is_changed`, `a_locked_field_nobody_saw_is_undecided`,
`a_locked_field_may_be_hidden_by_a_layer_of_its_page`.

Extends ADR 9959 decision 5, and stands beside ADR 3486 (an appearance's own `/OC` asked as a `Do`
would ask it) and ADR 9960 (an annotation a layer or a flag keeps from view is judged as shown).
