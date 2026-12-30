# 11356 — A comment's state is said in a reader's words, and has a name

Status: accepted, 2026-12-30. Builds point 3 of ADR 10829. Clauses: ISO 32000-2 §12.5.6.3, Table 174. Code: `crates/viewer-host/src/noting/reading.rs`, `crates/viewer-host/src/menu/table.rs`,
`crates/viewer-host/src/preferences.rs`.

## The question

The clause has two models of states: *Marked* and *Unmarked*, and *Accepted*, *Rejected*, *Cancelled*, *Completed* and *None*. It makes each a text annotation of its own, by the person who set it.

## Decision

1. ***Done*** is `Completed`, on the box as a tick. Taken off, it is `None`, which is what the clause has for no state.
2. The others are in the submenu *Mark As* and in the menu of a right click: *Accepted*, *Rejected*, *Cancelled*, *Undecided* (`None`), *Ticked* (`Marked`) and *Not Ticked* (`Unmarked`).
3. **The box says one line per person and model**: the last one, with the name. What another program wrote is said in the same words; a state the clause does not name is said as it is written.
4. **A state needs a name**, since the clause gives each person states of their own and an unnamed one would be nobody's. An answer may go without.
5. **The name is asked for once.** It is the settings' own. Where none is set, the first answer or state asks in the box, and never again in this run, whatever was typed.

## Not chosen

- **`Marked` for the tick.** It reads as the nearer word, but says that the comment was ticked, not that what it asks for was done, and other programs show it so.
- **The name of the login.** `doc/questions/A1346` lets no window fill one in by itself.
