# 9614 — Inheritance is bounded in bytes

Session 3190. Status: **accepted**, built in `crates/xfa-form/src/template/prototype.rs` (`MAX_INHERITED_BYTES`).
Context: review 3173's S02; ADR 4407.

A `use` copies its prototype's text and attributes into the element that names it. `MAX_COPIED` counts the child
elements made and nothing counted the bytes, so one long prototype named by many small elements was memory without
bound. Every copy is now charged before it is made: an element's own size, its attributes, its text and its markup.
The bound is four times the most a packet holds, 128 MiB. XFA 3.3 states no limit, so this is principle 3's bound and
not a reading. The element whose copy would pass it, and each after it, is named among what the template's reader did
not follow, by the reason of bytes; it keeps what it states itself.

A copied `exData`, or one inheriting its content, lost its markup and was read as its bare text, silently. It keeps it.
