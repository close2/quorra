# 10818 — A link is drawn over text already marked, and every link stands in one list

Status: proposed, with `doc/questions/Q2948` for the owner's word on the plan. Session 3459. Clauses: ISO 32000-2 §12.3.2, §12.5.6.5, §12.6.4.2, §12.6.4.8, §14.7.5.3.

## Context

**Elsewhere.** A link tool, a rectangle dragged, a dialogue for the look and the target [A-link] [X-links] [N-link]. In Acrobat one goes to the target
view and presses *Set link* [A-linkto]; the look of one can be made the default. Nitro and PDF-XChange turn written addresses into links [N-weblinks].
PDF-XChange lists all of them, sorted and filtered, to find the broken ones [X-linkpane].

**How it goes wrong.** The rectangle is drawn by eye and is a little off; after text is edited it stays where it was; page numbers in a contents list
shift and links do not.

**Better in a specialised tool.** Word processors and mail programs: mark the words, Ctrl+K, paste an address. The rectangle comes from the words.

**Ours.** Links are followed, named and shown (`crates/pdf-model/src/view/markup.rs:424` writes a mark over the same quadrilaterals a link would
need). None is made or changed.

## Decision

1. **Mark words, Ctrl+K** (*Link…* in the Edit heading and the menu of a selection). A small box at the words: *address*, or *page*, or *choose a
   place*. An address in the clipboard is filled in. The area is the words', over two lines as well (`/QuadPoints`).
2. ***Choose a place*** turns the window into a pointer at the target: one goes there, clicks the line, and is back where one was. That is Acrobat's
   *Set link* without the dialogue standing in the way. It is also offered for bookmarks (10819).
3. **Over a picture or nothing** a link is dragged as a rectangle, with 10833's snapping.
4. **No frame by default**: a new link looks like the links near it, else it is blue text left as it is. Colour and frame are in the bar and are kept
   as the default (10831).
5. **Links panel** as a filter of the Things panel (10810) for the whole document: words, target, page. *Broken* filters those whose target is not in
   the file. No address is fetched to test it.
6. ***Make links of addresses…*** shows them in 10802's list first.
7. In a tagged file the link gets its element with the words in it (§14.7.5.3), without being asked.
8. When 10800 moves words a link lies on, the link's area moves with them and the sentence says so.

**Systems.** Cmd+K on macOS.

**Beneath.** Objects beside the page. **Size:** 2 rounds, 1 for the panel.

**Scope.** An annotation a user adds: in scope as it stands.

**Left to the owner.** Nothing.

## Not chosen

*Link actions beyond a place, a page of another file and an address*: they are obeyed where they are, under the reader's levels; making a script is
not for a link box.
