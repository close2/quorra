# 10701 — A cut picture is charged by what is written

Status: accepted. Session 3441. Review 3440's C05, C06, C07 and C13. Clauses: ISO 32000-2 §12.5.6.23, §8.9.5, §8.9.5.3. Amends ADRs 10539
and 10680. Code: `redact/split.rs` (`written_bytes`, `is_plain_by_size`), `redact/images.rs`, `redact/inline.rs`, `redact.rs` (`image_grid`).

## Decision

1. **The bytes of the grid a picture is written on are charged to the walk's bound before they are made.** A picture of one sample is a byte
   in the file and up to a mebibyte when cut, and a page may have any number of them. A page past the bound is refused by name.
2. **Whether a picture is plain is asked by its size first, and by its samples once**, however often it is drawn. More than 65536 samples,
   or at most sixteen, need no decoding.
3. **A cut picture that asks to be smoothed gives a line of the report** (`/Interpolate`, §8.9.5.3). It is smoothed between smaller samples and may look
   different away from the mark.
4. **Bytes past the samples that a picture states are not written again.** They may be the rows a producer cropped off by its `/Height`.
