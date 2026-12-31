# 11173 — The row of tools crosses the C interface as places, and WinUI makes the controls

Status: accepted, 2026-12-29. Builds ADRs 10751, 10752, 10757 and 11164 for the window behind the C interface. Context:
`doc/questions/A2948`. Code: `crates/viewer-ffi/src/tools.rs`, `src/abi/tool_calls.rs`, `hosts/windows/Quorra.App/Tools.cs`.
Built by ADRs 11204, 11232; what each leaves open stands in it.

## The question

`viewer_host::tools` says what stands in the row and in the bar of a task, what is lit, what goes first when the window is narrow and what a
typed page means (ADR 11164). What of it does a C caller get, and what does it decide for itself?

## Decision

1. **Lists of places.** `quorra_tools_count` and `quorra_tools_place` give the row, the bar of a task, what is behind its *more*, and the foot.
   A place is a kind and a row of the menus, so a button's words, picture and state are read as a menu's are.
2. **The caller measures, the library decides.** `quorra_tools_fit` takes each place's width and says which stay.
3. **One question after every call**: `quorra_window_tools_moved`. Only where it says yes are the fields read again.
4. **A refused page or size stays in its field** with the sentence as its help, and the status line says it too.
5. **Pictures cross as path data**, which XAML and SVG read alike, filled by the nonzero rule. WinUI draws them in the button's own ink, so
   they follow the theme and high contrast.
6. **A button that can stand as on is a toggle button**, which is how a screen reader learns it is pressed. The library says which can.
7. **A second press within the system's double-click time keeps a tool in the hand.** It is counted from the presses themselves, because
   WinUI does not promise whether a double tap comes before or after the second click.
8. **A click on a button leaves the keyboard with the page**; Tab still reaches the button.
9. **Escape goes back one step a press**, as in Qt and GTK: the thing begun, the tool, the bar. The C window put down what it held and
   nothing else before.

## What it costs

Twelve functions and one structure. The foot is read by nobody yet: only GNOME's form has one, and it is in the list so that a C caller
there would not find the row alone.

## Not chosen

*A `CommandBar` of WinUI*: it has its own idea of what goes behind its dots, and the order here is the library's, the page's number last.
*Pictures as pixels*: one size and one colour each.
