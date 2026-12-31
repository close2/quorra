# 10753 — One command has one name, and turning the view is not turning the page

Status: accepted (`doc/questions/A2948`), in the smaller plan. Session 3458. Clauses: ISO 32000-2 §7.7.3.3 (`Rotate`). Follows ADR 10750; touches the labels ADR 4140 set.
Built by ADRs 11172, 11248, 11249; what each leaves open stands in it.

## Context

**Elsewhere.** *Rotate* turns the view in the browsers and Okular, the page of the file in Preview, and either of them in Foxit, PDF-XChange, Power
PDF and Acrobat, in two places with the same verb. Nitro says *Temporarily Rotate View*, SumatraPDF *in PDF* beside the one that writes. *Save As,
Duplicate, Export, Optimize, Extract* all write a file. ([`menus-compared.md`](../products/menus-compared.md).)

**How it goes wrong.** By the names alone nobody can tell which turning is kept, whether a covered name is gone (Nitro has whiteout and redaction in
one list, *Erase*), or whether a "signature" is a picture.

**Better in a specialised tool.** Not found.

**Ours.** *Pages panel* opens a panel of which pages are one tab. *Signed revision*, *Hold an annotation*, *Restriction levels* are our own words from
inside. There is no turning of the view; turning pages exists only in `quorra-transform` (`crates/quorra-transform/src/bin/quorra-transform.rs:437`).

## Decision

1. ***Rotate View*** turns what is on the screen, never the file, is forgotten at closing, and stands in *View*. ***Rotate Pages*** changes `/Rotate`
   of the pages chosen, can be undone, asks for a save, and stands in *Pages*. After the first, the message line says once: *Only the view is turned.
   To turn the page in the file: Rotate Pages.*
2. **A verb that takes something away says whether it is gone**: *Delete* (gone at a clean copy, 10842), *Redact…* (gone, 10954), *Hide* (still
   there). There is no *Whiteout*; the search leads to *Redact…*.
3. **A picture is no signature**: *Sign…* and *Put My Handwriting Here…* (10925).
4. **One name in every window, menu, tip, key list, message and manual.** It comes from the one table; only a system's own fixed word may differ
   (*Settings…*, *Show in Finder*). A test holds the maps' names to the table once they are built.
5. **Our inner words go**: *Signed revision* → *Show the Signed Version*; *Hold an annotation* → *Move or Resize*; *Restriction levels* → *What This
   Document May Do*; *Free text annotation* → *Text Box*; *Pages panel* → *Side Panel*; *Fit the form's fields* → *Fit Fields*.
6. **"…" stands where something is still asked; "▸" where a menu opens.** Names are verbs with their object, five words at most, each word with a
   capital.

**Systems.** Apple and KDE ask for capitals in menu entries. For GNOME and Windows the pages read here were not searched for it. One spelling is kept
for all; translations follow their own language. A command that can do nothing now is dimmed with its reason as the tip; a GTK menu has no tips, so there
it stays usable and says the reason when it is chosen (ADR 11148).

**Beneath.** Turning the view: one number in the view state of `viewer-core`, added to `/Rotate` at the page's transform. **Size:** 1 round for the
view's turning and the names.

**Scope.** None: *rotate* is assembling, already in scope.

**Left to the owner.** Nothing.

## Not chosen

*Turning the page alone*, as Preview: a scanned page read sideways once would change the file. *Turning the view and offering to keep it*: a question
after each turn.
