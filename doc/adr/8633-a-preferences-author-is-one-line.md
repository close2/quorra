# 8633 — The annotation author's name is one line: control characters become spaces

Session 3053. Status: **accepted**. Finding 2470-V10. Context: ISO 32000-2 §12.5.2 Table 172 (`/T`); `QUORRA_OWED_PREFERENCES` in `crates/viewer-ffi/include/quorra.h`; `crates/viewer-host/src/preferences.rs`.

## What was wrong

`Preferences::set` trimmed only the ends of the author's name, and `Preferences::stated` took the command line's word as given. A name with a line feed was kept: the record a host reads back (the author, a line feed, the memo budget, a line feed, the language) then split wrongly — "Ada\nReader\n64" read as author "Ada", budget "Reader" — and every annotation this reader added carried the break in `/T`, which Table 172 calls "the text label that shall be displayed in the title bar".

## Decision

Replace rather than refuse. Every control character (Unicode `Cc`) and U+2028/U+2029 in the name becomes a space; the ends are then trimmed and an empty result is no name, as before. A refusal would need a new error variant and a sentence for something the reader can read past: the name's words are what they meant, the break is not. Both routes in, the dialogue and the command line, read the name through the one function (`label`).

## Tests

`preferences::tests::a_name_with_a_line_break_is_one_line`: "Ada\nReader" is "Ada Reader" in `author_text` and in `Command::Author`, and the record's second line is the budget; a tab, a carriage return and a line separator likewise; control characters alone are no name; the command line's word is read the same way. Fails on main (`author_text()` is "Ada\nReader").
