# 7696 — XFDF carries a multiple selection as one `<value>` per item

Session 2936. Status: **accepted**. Context: review 2343's C05, ADR 1648 (XFDF's import). Reads
XFDF 3.0's `field` and `value` elements (`doc/XFDF_Spec_3.0.pdf`, page 36) and ISO 32000-2
§12.7.5.4.

## The reading

XFDF 3.0 gives `field` the content model `( field* | value* | (value? & value-richtext?) )`, and
§12.7.5.4 makes the `/V` of a choice field with several items selected "an array of text strings".
The repeated `value` is that array's spelling: one element per selected item, in order. The writer
had said that spelling was ISO 19444-1 section 6.3, which the preview this tree holds does not
reach; the XFDF 3.0 text the tree holds does state it.

## What is built

- **Import** (`xfdf::selected`): the first `<value>` of a field is a string, a second turns it into
  an array of the two, and each later one is appended. Before, each `</value>` overwrote the last.
- **Export** (`submission::values_of`): a string or a name is one `<value>`, an array of them is one
  per item. Any other shape — a signature's dictionary, of which the `value` element says
  "Signature fields do not export a value", or an array holding something that is not a string —
  writes the field with no value and is said on `Submission::owed`, since half a selection written
  would be a different selection.

## Tests

`xfdf.rs::values_of_a_multiple_selection_import_as_an_array`;
`tests/submission.rs::a_multiple_selection_crosses_xfdf_both_ways` (written by the submission,
read back by the importer).
