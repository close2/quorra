# 9496 — A field's fully qualified name is its decoded text

Status: accepted. Session 3162. Answers review 2335's J09. Clauses: ISO 32000-2 §12.7.4.2, §7.9.2.2.

## Context

`pdf_syntax::serialize::form_fields` joined each `/T` by its raw bytes, and `merge` compared those
bytes for §12.7.4.2's collision test. Table 226 makes `/T` a text string and §7.9.2.2 makes its
bytes one of three representations of its characters, so `(Name)` and `<FEFF004E0061006D0065>` were
two names, and two sources disagreeing about that one field's value merged without a refusal.

## Decision

`FormField::name`, `SignedField::name` and the cut set are `String`s: each partial name decoded
through `Document::text_string` (which logs an undecodable byte where it is read) and joined by
periods. `pdf-transform`'s form subset decodes the same way, so the warnings name what a person
reads. `pdf-transform/tests/merge.rs`'s `one_field_name_in_two_encodings_is_one_name` refused nothing
before and refuses both the UTF-16BE and the UTF-8 spelling now.

## Consequences

A public field type changes from `Vec<u8>` to `String`; its readers in `pdf-transform` and
`viewer-core` print it directly rather than decoding the joined bytes, which decoded a UTF-16BE
child under a PDFDocEncoding parent wrongly.
