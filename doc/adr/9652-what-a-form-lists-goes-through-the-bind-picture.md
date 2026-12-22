# 9652 — What a form lists goes through the bind picture both ways

Session 3195. Status: **accepted**, built in `crates/xfa-form/src/{datasets,merge}.rs`, `merge/properties.rs`, `crates/pdf-model/src/xfa/generated/drawing/picture.rs`. Context: what round 3190 left beside ADRs 9617 and 9619; XFA 3.3 pages 176, 198, 212 and 527.

ADR 9617 converts a data value into canonical format as it enters the form. Three readers of the same data did not.

- **Items.** `bindItems` kept a member's text as written and compared it with the converted value, so no item was chosen.
  An item's value is converted by the field's bind picture, or by the `transform` for its own data element's name. Where no
  `labelRef` is stated the converted value is the label, since page 212 uses the value strings.
- **Several choices.** Each `value` of a multiple-selection list is converted by the picture of the data element the list
  binds.
- **The save.** Page 176 uses the picture "in the reverse direction" when the data is saved. Only typed text went through
  it. A choice, each of several, a check button's value and an exclusion group's in both formats go through it now; in the
  long format each button's own, or its data element's. A value the picture does not match is written as it is (page 527).
- **A picture that does not decode is charged.** ADR 9619's budget counted a raster once it was decoded, so a page of
  pictures that each end early was decoded without a bound. A decoder says how many samples it made room for, and those are
  charged whether or not it finished; a refusal by the header is charged nothing. A GIF is charged what its images drew
  where that is more than its screen.
