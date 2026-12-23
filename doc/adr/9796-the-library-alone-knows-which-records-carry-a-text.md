# 9796 — The library alone knows which records carry a text

Status: accepted. Session 3230. Review 2396 finding I01. Code: `hosts/windows/Quorra.App/Library.cs`
(`ReadTextOfAnyKind`), `hosts/windows/Quorra.App/QuorraWindow.cs`, `crates/viewer-ffi/include/quorra.h`.

## Context

The Windows application kept its own list of the owed kinds whose text it reads. `OPEN_FILE`, `OPEN_URI` and
the choice list were added to the library and not to it. An allowed link, a launched file and a clip were
therefore handed to the shell as an empty string, and did nothing.

## Decision

The application asks for the text of every record. `quorra_owed_text` answers `QUORRA_WRONG_KIND` for a kind
that has none, and the application reads that as the empty string. Any other refusal still throws. The
header names every kind that carries a text, and a test compares it with the library.

## What this costs

One call more for each record without a text.

## Tests

`the_header_names_every_kind_that_carries_a_text` and
`the_windows_application_keeps_no_list_of_the_kinds_with_a_text`, in `window/owed.rs`. The second reads the
C# source, because no machine of this round can run it.
