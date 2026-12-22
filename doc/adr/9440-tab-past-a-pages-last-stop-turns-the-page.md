# 9440 — Tab past a page's last stop turns to the next page that has one

> **Amended by ADR 9606**: past the neighbouring page the walk reads every page from one walk of the page
> tree.

Status: accepted. Session 3155. Answers review 2375's F12. Clauses: ISO 32000-2 §12.5.1, Table 31's
`/Tabs`, Table 197's `/Bl`, `/PC`, `/PO` and `/Fo`.

## Context

§12.5.1 says that a processor "may permit the user to navigate through the annotations on a page
by using the keyboard", and Table 31's `/Tabs` orders them on a page. Neither says what follows a
page's last annotation. The standard is silent here, so this is a choice.

The choice was to wrap within the shown page. Its cost was not written down: a form that spans
pages could not be filled by Tab alone. Tab from page 1's last field went back to its first, and
turning the page cost the focus, so the person had to press Tab again on page 2.

## Decision

`viewer_core`'s `move_focus` goes on, past a page's last stop, to the first stop of the next page
that has one, and shift-tab goes back to the previous such page's last stop. Past the last page the
walk starts again at the first. It wraps within the page only where no other page has a stop.

The turn is an ordinary turn to that page. The field left commits by the tab and loses the focus
(`/Bl`), the page closes (`/PC`), the next opens (`/PO`), and the new stop gains the focus (`/Fo`),
in that order. The new page's stops are read after its events have run, because a page-open
script may change what it shows. The order within each page is unchanged: `pdf_model::tab_order`.

## Cost

A press of Tab may now turn the page. A person tabbing through one page's annotations to read them
finds the page turned after the last one, where the walk used to wrap. Finding the next page that
has a stop computes the tab order of each page passed over. It runs only at a page's edge, and only
until a page with a stop is found.
