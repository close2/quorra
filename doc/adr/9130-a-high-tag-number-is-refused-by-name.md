# 9130 — X.690's high-tag-number form is refused by name

Session 3116. Status: **accepted, built** (`pdf-pki`'s `der.rs` `DerError::HighTagNumber`,
`Reader::next_value`, `end_of_contents`; test `der::tests::a_high_tag_number_is_refused_by_name`).
Review 2499's G09. Context: ITU-T X.690 clause 8.1.2.4, `CLAUDE.md` principle 1.

## The question

X.690 clause 8.1.2.4 says that an identifier octet whose five tag-number bits are all ones begins the
high-tag-number form, the tag number continuing in the octets after it. The reader read the
identifier as one octet everywhere, so it took the second identifier octet as the length and
misframed the value and every sibling after it: `9F 1F 01 00` was read as tag 31 with a length of
0x1F, which ran past the input and was refused as `Truncated`.

## The decision

The form is refused by name, `DerError::HighTagNumber`, where a value is read and where an
indefinite-length value's end is found, rather than read: no structure of RFC 5652, 5280, 6960 or
3161 — everything this reader is asked about — has a tag number above 30, so a reader of the
continued form would decode tags nothing asks for. Tag number 30, the largest of the low form, still
reads. `DerError` is `#[non_exhaustive]`, so no caller's match changes.

## Cost

One variant and one test of the identifier on each path.
