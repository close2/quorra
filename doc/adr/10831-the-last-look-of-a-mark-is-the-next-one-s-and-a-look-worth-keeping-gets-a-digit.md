# 10831 — The last look of a mark is the next one's, and a look worth keeping gets a digit

Status: proposed, with `doc/questions/Q2948` for the owner's word on the plan. Session 3459. Clauses: ISO 32000-2 §12.5.2 (`/C`, `/BS`, `/F`), §12.5.3, §12.5.4, §12.5.6.2 (`/CA`).

## Context

**Elsewhere.** Acrobat: *Properties*, a dialogue, a tick *Make properties default* for that kind [A-props]. PDF-XChange: a pane of named styles for
each kind [X-styles]. SumatraPDF: *Save annotation preset*, a name, and one may give it a key [O-sumatra]. **Bluebeam**: the tool chest: recent ones
are kept by themselves, sets with names, those of *My tools* on number keys by their place, each as a look or a true copy, changed by a double click
[B-chest] [B-modes]; and a painter that takes a look to other marks [B-menu].

**How it goes wrong.** One changes a colour and it is the default for ever, or never.

**Better in a specialised tool.** Bluebeam's is the specialised tool, and best of all found.

**Ours.** Two colours written in the code (`crates/viewer-host/src/keys.rs:604`, `:607`); free text has one look. Nothing to choose. `/CA`, borders
and colours are drawn and kept when a mark is moved.

## Decision

1. **A held mark's bar** has colour, width, how strong, line ends, fill, text size: what its kind has. A change is seen at once and undone like any
   other.
2. **The last look is the next one's**, for each kind, as with a pen one has just filled. It lasts over the session; *back to the plain one* is in the
   bar.
3. **Nine places** in the bar of 10828, on keys 1 to 9 while a tool or a mark is in hand. *Keep* (or a drag of the mark onto a place) fills one: kind,
   look, and with a second tick its words and size, that is Bluebeam's *drawing mode*, called *an exact copy*.
4. **More than nine** is a panel *My tools* with sets and names, which can be written to a file and read from one, for a group that marks alike.
5. **Copy the look**: Ctrl+Alt+C, Ctrl+Alt+V, on several at once (10833).
6. **Meaning**: a place may have a name, *Question*, *Wrong figure*, which goes into the mark's subject (Table 172) and can be filtered by in 10832.
7. **Locking** a mark is a tick in its menu: the clause's flags, kept by us, and undone by the same tick.

**Systems.** None.

**Beneath.** The builders take a look as a value; keeping it is the preferences' file. **Size:** 2 rounds, 1 for sets.

**Scope.** In scope.

**Left to the owner.** Nothing.

## Not chosen

*A dialogue of properties*: what it holds fits in a bar. *Named styles whose change changes old marks*: a mark is what was said then.
