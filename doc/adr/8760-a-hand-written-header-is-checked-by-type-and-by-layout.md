# 8760 — A hand-written header is checked by type and by layout, not by name only

Session 3070. Status: **accepted**. Context: review 2342's H07; the hand-written headers
`viewer-ffi/include/quorra.h` and `pdf-vfs-ffi/include/quorra_vfs.h`; principle 3 (a mismatched boundary
is how untrusted bytes reach the wrong reading).

The headers are written by hand on purpose: the reason for each shape sits beside it, for the C
programmer who reads it. The price is drift, and the two `header_and_library_agree.rs` tests paid for
part of it. They check that every export is declared once and that every `#define` has the library's
value. Nothing tied a parameter's width, signedness, pointer depth or constness to the prototype, and
nothing compared the twelve `#[repr(C)]` structures with the C compiler's layout. A `usize` changed to
`u32`, or a field reordered, passed every test.

**The construction.** `tests/abi_types_agree.rs` in each crate, with the reading shared through `#[path]`
from `viewer-ffi/tests/support/abi_agreement.rs`:

- *Prototypes.* Each `quorra_…(…);` in the header is rewritten in Rust's spelling through one fixed table.
  The table holds the `<stdint.h>` widths, `size_t`, `bool`, `float`, `char`, `void` and each typedef with
  the Rust type behind it. Each `*` becomes `*const` or `*mut` by the `const` that qualifies what it
  points at. The result must equal the `#[unsafe(no_mangle)]` function's parameter and return types,
  text for text. A type the table does not name fails loudly rather than being skipped. The one
  normalisation is Rust's `c_int` read as `i32`: the header states `int32_t` for every status, and the
  layout program exits non-zero unless `sizeof(int)` is 4.
- *Layouts.* A generated C program prints `sizeof`, `_Alignof` and every field's `offsetof`. Rust prints
  `size_of`, `align_of` and `offset_of!` for the same names, which a `layout!` macro writes once. A field
  the header lacks is a compile error. One it has and Rust lacks changes the size.

**Why not generate the header** (`cbindgen`): it would remove this check's subject. But the header would
then be a derivative a person still has to read, and the written reasons are the artefact. That choice
was made before this ADR, and this ADR prices it.

Figures: 470 functions in `quorra.h` and 47 in `quorra_vfs.h`, all agreeing; 11 structures plus
`quorra_vfs_attributes`. A drift was shown to fail, then reverted: `quorra_window_status`'s `size_t cap`
written as `uint32_t` named both spellings, and `quorra_frame.origin_x` as `double` gave
`quorra_frame 48 8` against `40 8`.
