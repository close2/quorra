# 9647 — An emptied element empties what it holds, and what holds it

Session 3195. Status: **accepted**, built in `crates/pdf-model/src/xfa/redaction.rs` (`Emptied`). Context: review 3194's O02; XFA 3.3 pages 196–197 and 202.

An exclusion group in the long format binds a data group whose children are its buttons' values (page 197). Two bindings
were compared by equality, so a kept field bound to `sex.male` did not share data with a redacted `sex`, and lost its value
without a word.

- Two bindings share data where one's element is the other's, holds it or lies in it; an attribute lies in its element.
- **Fields without a widget are asked too.** The kept fields were those the document shows. A field of the template with no
  widget holds its value in the `form` packet all the same, so every field and exclusion group the merge bound is asked. A
  button of a redacted group is part of it and is not a kept field.
- A kept field that shares data sends the resource whole, named, as one binding the same element did.
