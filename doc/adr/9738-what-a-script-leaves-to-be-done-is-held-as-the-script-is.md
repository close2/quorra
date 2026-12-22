# 9738 — What a script leaves to be done is held as the script is

Session 3221. Status: **accepted**, built in `crates/pdf-model/src/view/{actions,field_name,field_tree}.rs`, `scripts/edits.rs` and
`submission.rs`. Context: review 3208's B22; RFC 0008 section 6.8; ISO 32000-2 §12.7.6.2, §12.7.6.3; ADRs 1602, 1603, 3469.

A script's run is held to 100 ms and a sequence of scripts to one second. The edits a run leaves were applied in a loop that asked
no clock, on the thread that owns the view. One reset cost a copy of the whole field table and two walks of it, or one walk for
each field it named; a run may leave thousands, over a form of any size.

- **A series of resets is performed as one.** §12.7.6.3 sets each value to its default, and a second reset with nothing written
  between finds that done. The one performed reaches every field any of the series names.
- **A list of names is resolved at once.** Each name is a binary search of the ordered table and the runs found are walked once.
  A list of field references is one walk down `/Kids`. The submit-form action selects its fields the same way, so it asks the same
  two questions.
- **A reset borrows the document's table**, and asks about the fields that hold a typing in progress or a chosen file rather than
  every field.
- **The loop is held to the sequence budget**, from its own start. The first edit is always applied. Where the budget is spent the
  rest are not, and the report says how many of how many. A sequence asks its own clock before its next script, so what it can take
  in all is its budget and the one run in hand.
- **An XFA form's calculated values are applied whole**, whatever the clock says. An activation answers at most one value for each
  node of its form, so the loop is the form's own size, and its values are one state of the form: stopping part way on a busy
  machine would leave fields of the new state beside fields of the old. The scripts that calculate them stay held.
- **A clock and not a count**, for a script's edits. A value costs its field, a reset the whole table, a font the form's
  resources and a destination the document's names, so no one count is a fair price of them all. Honest work is far
  inside it: over a form of 4096 fields the open sequence took 0.29 s with a value for each and 0.24 s with 256 resets, against
  0.22 to 0.40 s with next to nothing to apply, on a machine with four times its processors' load.

What a merge cannot join stays a product: a script that writes a value between every two resets pays for each. The budget holds it.
