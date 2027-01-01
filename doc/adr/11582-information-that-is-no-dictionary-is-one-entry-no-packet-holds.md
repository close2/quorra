# 11582 — Information that is no dictionary is one entry no packet holds

Status: accepted, 2026-12-31; built in `prepare/metadata.rs`. Clauses: ISO 32000-2 §7.5.5 Table 15 and §14.3.3;
ISO 19005-4 section 6.1.3. Tests: `tests/archive/carried_information.rs`.

## The problem

PDF/A-4 keeps no document information unless a page piece needs it, so its entries move into the metadata
packet. An `/Info` that is a number, a string or an array has no entries to move, and the conversion stopped
there, or wrote every page as a picture. No window shows a word of such an object.

## What can be done, by what each costs

1. **Move the entries of a stream's dictionary.** A stream has them: nothing is lost.
2. **State the object on an appended page.** Its value stays readable.
3. **Leave it out, named.** What goes is a value ISO 32000-2 gives no meaning.
4. A picture of every page, or no file.

## Decision

The first always. Otherwise the object is answered as one entry the packet cannot hold, by the row's own
`unreadable` steps: `as-shown` and `at-least-a-scan` drop it by name, `state-every-loss` states it, and the
profiles that say no information is lost refuse it.
