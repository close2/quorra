# 8661 — The header names only what it declares, and says what the library does

Session 3058. Status: **accepted**. Finding 2470-V08. Context: review 2342 H07 (the agreement tests compared names and constants only); ADR 4243 (the read ahead at rest); `crates/viewer-ffi/include/quorra.h`.

Each of the finding's four statements was compared with the library and held.

- **(a)** `quorra_event_bytes` (`Events::bytes`) answers a SAVED, a FRESH_COPY, an EXTRACTED, an embedded MEDIA clip, a POSTER's movie
  and a SUBMIT's body. The header listed four of the six, and the Rust doc of the entry point two; both state all six now.
- **(b)** `quorra_events_bytes` is no function. It stood in the header at four places and in four doc comments of `kinds.rs`; every one
  says `quorra_event_bytes` now.
- **(c)** `quorra_window_idle`: only a call that hands the core a command cancels the read (`Viewer::handle`, `read_ahead.rs`), and
  `quorra_window_tick` takes the read in and `quorra_window_interval` only asks. The header and the Rust doc say that.
- **(d)** `ReaderKind` has ten values over `ReaderWord`'s eleven: `Proxy` (ADR 4501) has no kind. The comment said "nine"; it now says the
  first ten, and that the eleventh has none. Whether the C ABI gains a `QUORRA_READER_PROXY` is a feature, not a count, and is not decided here.

The same sweep found two more wrong names in the header, `quorra_window_key` (the key entry point is `quorra_window_press`, whose Space
pauses a clip) and `quorra_status` (no such type; a status is a `QUORRA_*` code).

**Test.** `header_and_library_agree::every_function_or_type_a_header_comment_names_is_declared` reads the comments' `quorra_…` names
against the declarations; it names `quorra_events_bytes`, `quorra_status` and `quorra_window_key` on the old header. A family written
with a trailing underscore (`quorra_panel_*`) names no one function and is skipped.
