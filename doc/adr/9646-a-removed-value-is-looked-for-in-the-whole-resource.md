# 9646 — A removed value is looked for in the whole XFA resource

Session 3195. Status: **accepted**, built in `crates/pdf-model/src/xfa/redaction.rs` and `redaction/sought.rs`. Context: review 3194's O01 and its siblings; ISO 32000-2 §12.5.6.23.

The splice empties the three places that are the field's own. The value may stand in others, and the report said gone.

- **Read for every removed value, after the splice**: `form` packet text the template does not state and no field holds (a
  `draw` filled from the data); a second `value` beside the first; data and attributes no field shows; `variables` and
  `message` beside the `script`, `caption` and `assist` already read; every comment and processing instruction; and every
  packet this module does not splice, `xfdf` and `xmpmeta` for two, in the array and in the stream form alike. One that
  holds a value sends the resource whole, named by the field and the place.
- **A packet that cannot be read as text** is refused too: what it holds is not known.
- **Not read**: the `config` and the `localeSet` packets, which hold the processor's options and a locale's words. A
  value "2" or "May" would else refuse every form.
- **A value is found as whole words** (`Sought`), as it is stated and never as a part of a longer word, by one index of
  the values, so the search is linear in the text whatever the number of fields removed.
- **Cost**: a short value that stands elsewhere by chance ("1", "Yes") sends the resource whole. That loses the form's
  dynamic half and never a trace; the reverse error is the one §12.5.6.23 forbids.
