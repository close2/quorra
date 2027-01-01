# 11588 — *Make Smaller…* through the C interface

Status: accepted and built. Session 3543. The window in C# that draws it is ADR 11591.
Clauses: none.

## Decision

`QUORRA_ACT_MAKE_SMALLER` is handed back like the other acts whose dialogue is the caller's. The caller answers with `quorra_window_smaller_open`, and is owed `QUORRA_OWED_SMALLER` each time the dialogue came, went or says something else.
`quorra_window_smaller_read` gives it as it is at that moment, a handle to be freed: rows by number, with their kinds, words and parts of the bar (ADR 11587). A press and a typed size go back by the row's `id`, not by its place, which can be another by then.

`quorra_window_smaller_goes` makes the copy the caller's chooser asks for next the smaller one; `quorra_window_copy_name` and `quorra_window_save_copy` are then about it, as for a clean copy (ADR 11389). The library's timer brings the sizes, so the caller has no thread and no wait of its own.

Until the C# window draws it, that window says of the command what it says of any act it has no arm for: that it is not there yet.

## Not chosen

- *The list of ADR 11389 with more kinds*: it is a moment that is answered once, and its rows have no name that stays.
