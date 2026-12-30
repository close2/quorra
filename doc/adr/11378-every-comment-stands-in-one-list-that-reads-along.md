# 11378 — Every comment stands in one list that reads along

Status: accepted, 2026-12-30. Builds points 1, 2 and 7 of ADR 10832. Clauses: ISO 32000-2 §12.5.3, §12.5.6.2, §12.5.6.3, §12.5.6.10. Code: `crates/viewer-host/src/comment_list.rs`,
`crates/viewer-core/src/comments.rs`, `crates/pdf-model/src/popup/listed.rs`, `crates/viewer-gtk/src/host/comments.rs`, `crates/viewer-qt/cpp/comments.cpp`, `crates/viewer-ui/src/chrome/comments.rs`.

## The question

A document that ten people wrote in is read by its comments, and a reader wants all of them in one place, wants to know which stand open, and does not want to look for each on the page. Three windows
draw such a list with three sets of tools. What is it made of, who reads it, and what may a file do to it?

## Decision

1. **A panel *Comments*, third in the row, before the panels most documents have nothing for.** It holds a heading for each page that has comments and a row for each comment: a strip in its colour,
   who and when, what it says, the marked words pale beneath it, the states it was given and the answers under what they answer. A mark that says nothing is shown by the words it lies over. What has
   neither words nor marked words says what kind of thing it is.
2. **One list, three drawings.** `viewer_host::comment_list` holds the rows, what is chosen, what is typed and what each act does, and hands a window the changes. A window draws the rows it shows and
   asks for no others.
3. **Nothing is read before the list is seen, and nothing on the way to page one.** A thread reads page by page from a copy of the document's own handles, the page in view first and then outwards. The window
   looks ten times a second while something is on its way. It stops when a person turns to another panel and goes on when they come back. After an edit the pages it moved are read again and no other.
4. **It reads along until a person scrolls it.** The page turned to is brought to the top of the list. A person who scrolls has said that they are reading the list, so the switch *Hold still* goes
   in by itself, where they can see it and take it out.
5. **A row pressed goes to its place**, which is ringed for seven tenths of a second, once. The arrows go through the list and the page follows; Enter opens the box of ADR 11354; Space ticks off.
6. **What the document hides is not listed.** §12.5.3's Hidden and NoView say that a person is not to see the annotation, and a list would show it. An answer that sets a state is the exception:
   §12.5.6.3's state says something about another comment, writers hide the annotation that carries it, and a list without it would call a finished comment open.
7. **Bounds, each said where it is met**: 10 000 comments of one page, 100 000 of a document, 64 MiB of words; 600 characters of a comment and twenty answers in a row, the rest in the box. The line over
   the list says how many pages are read and what is left out.
8. **A stranger's words stay in their row.** Characters that control are replaced, a name is cut and set apart by direction (UAX #9), a date that is none is not shown, and answers that answer in a
   ring are listed once.

A hundred thousand and 64 MiB are choices: a reviewed book of five thousand pages with ten comments on each is half the first and a small part of the second.

## The windows

- **Qt draws the rows in a tree view of one level that scrolls by the row**, because that is the view that asks how tall a row is only when it shows it. A list view asks every row after every change, and
  with fifty thousand rows arriving in handfuls it never finished.
- **The own window keeps the height of every row**, measured once as the row arrives, and holds the first row in sight still when rows come above it.
- **The confined windows dim the panel with the reason**: their protocol carries a page's popups and not a document's comments.
- **The Windows window has no such panel.** `QUORRA_TAB_*` is a published list of numbers, so `viewer_ffi::TABS` is a list of its own, and the menu's row says why it does nothing there. That window
  needs a seventh tab, a call for the rows by number, one for the changes and the status, and one for the search.

## Not chosen

- **The panel's own rows (`viewer_host::panel::Row`).** They are built whole before they are shown.
- **Reading the document when it opens.** It would cost every reader for the few who turn to the list.
