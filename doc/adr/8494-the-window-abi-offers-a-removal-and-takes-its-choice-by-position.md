# 8494 — The window ABI offers a removal and takes its choice by position

Session 3036. Status: **accepted and built**. Context: ADR 4147, ADR 8430 (the window ABI attaches a
chosen file), ADR 8493 (one construction of the list). Clauses: ISO 32000-2 §7.11.4, §7.7.4. Held by
`viewer-ffi` `window::annotating_tests::an_attached_file_is_removed_through_the_window_as_in_process`;
the C# compiled by `tools/dotnet-check.sh`.

## What was missing

The Windows host had no way to remove an attached file: `quorra_detach` is the session ABI's, and
nothing on `quorra_window` listed what could be removed.

## The decision

- **The window keeps the list it offered.** `quorra_window_offer_detach` builds it with
  `attaching::detachable` — every window's construction — keeps it, and writes its count; an empty
  one is said with the toolkit windows' sentence. `quorra_window_detachable_name` reads one name by
  the two-call idiom.
- **The choice comes back as a position.** `quorra_window_detach(index)` removes the name at that
  position of the kept list and closes the offer, so what is removed is exactly what the person was
  shown, and no name crosses the boundary twice. `QUORRA_NO_ANSWER` where nothing is offered,
  `QUORRA_OUT_OF_RANGE` past the names. Three entry points (469; signatures 451).
- **The Windows host**: a "Remove an attached file…" button beside the attach button, shown with
  the menu, opening a `ContentDialog` with a `ComboBox` of the offered names.

## What is unverified

The XAML: the C# compiles against the real SDK references, but nothing here shows the dialogue.
That is the CI `build (Windows)` job's and a person's.
