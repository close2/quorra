# 10318 — A letter meant for a field is no key of the page

Status: accepted, 2026-12-26. Reviews 3323's C01 and 3320's C02, in the one window their mends did not reach. ISO 32000-2 §12.5.1, §12.7.5.3.
Code: `crates/viewer-ui/src/bin/quorra-confined/` (`exchange.rs` `acts_at_once`, `typing.rs` `field_key`, `input.rs` `press`).
Tests: `keyboard_tests.rs` there. ADR 0729's abort is narrowed.

`quorra-confined` learns from its worker where the keyboard is, and the answer comes after the keys. Three things a person typed went elsewhere.

- **`q` behind a click or a Tab closed the window**, with every edit unsaved. It was taken at once because it was no wait's key, although the
  question where the keyboard is was still out. While that question is owed, `q` now waits like any other key. The close button still acts at once.
- **A letter after the page had turned replaced the field's value.** The worker answers for the fields of the pages shown. A field on none of
  them had no value in the answer, and that was read as an empty one. The value sent was then the letter alone.
- **A letter after the focus had left was sent as a value nobody would commit**, so its scripts did not run.

## Decision

- What was typed for a field that is on no page shown, or that the focus has left, is not sent. The window says so, and the letters that follow
  are not the page's keys either, until a click, a Tab or Escape says where the keyboard is. This is what `quorra` does.
- A worker started again has no focus, and typing goes on into the field it was in (ADR 9821): the edits made again are what the letter is added to.
- **Escape ends no idle worker that holds unsaved changes.** ADR 0729's Escape is for a page that is taking too long. With the worker idle, nothing
  loading and nothing being drawn, there is nothing to end, and one Escape too many after leaving a field took every change along. It now
  says that it ended nothing. With nothing unsaved it is what it was. The confined GTK
  window's Escape has ended no idle worker since ADR 9747.
