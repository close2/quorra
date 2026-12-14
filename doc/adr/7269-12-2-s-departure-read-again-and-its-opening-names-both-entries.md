# 7269 — §12.2's departure read again, and its opening names both entries it rests on

Session 2883, a clause round. Status: **accepted**. Row: §12.2 (`departed`). Context: ADRs 1145, 1622
and 6189, which decided the departure; ADR 7221, the one later ADR `cargo run -q -p conformance --bin
departures` lists; the owner's `doc/questions/A2234`; ADRs 1429 and 2308 for `/CenterWindow`.

## The reading

Table 147's `/HideMenubar` is "[a] flag specifying whether to hide the interactive PDF processor's
menu bar when the document is active", and `/CenterWindow` "[a] flag specifying whether to position
the document's window in the centre of the screen". Neither carries a modal verb; the clause's
"controlling the way the document shall be presented on the screen" makes each an instruction to obey.

A2234 chose option 1: the command menus go at a document's request, and the menu of the reader's
restriction levels stays, under `CLAUDE.md` principle 3's "it shall always be possible to turn them
off". ADR 6189 built it. ADR 7221 gives `quorra-confined` the levels at run time on its permissions
card, opened by a key, which no entry of Table 147 names. It confirms rather than moves the argument:
in every window the levels sit where no document flag reaches.

## Decision

1. **The departure holds as argued**, on principle 3 and A2234, and nothing since has moved it.
2. **The note's opening named one entry, and the row rests on two.** The note itself kept
   `/CenterWindow` unobeyed where the platform places every window (GTK 4 anywhere, Qt under
   Wayland, said in the title: ADRs 1429, 2308), and ADR 1622's table already listed it. The opening
   now names both. It also says that `quorra` and `quorra-confined` have no menu bar to hide, and
   that `quorra-confined` answers none of the window entries, which is unbuilt rather than departed.
3. The re-reading sentences, the account of two failed CI runs and a sentence repeating the opening
   are gone from the note, as `CLAUDE.md`'s "a comment carries the current reason" asks.
4. **Reopened by** an owner answer that puts the levels within a document's reach, or a toolkit that
   lets a program place its own window under GTK 4 or Wayland.

## Consequences

- One stale doc comment, `quorra`'s `report_unobeyable_chrome`, now says what the native windows do
  since ADR 6189: they hide the command menus and keep the levels' menu.
- No behaviour changes.
