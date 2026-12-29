# 11167 — *Highlight* comes with the marking on GNOME

Status: accepted. Session 3475. Amends ADR [11164](11164-the-row-and-its-bars-are-one-description-and-two-toolkits.md), point 7. Follows ADR 11126, sentence 2.

## Context

ADR 11126 gives *highlight words already marked* one step. In the Qt window it is one: the button is in the row. GNOME's header bar has no room for it, so there it stood in the bar of *Comment*, and
who worked with the mouse chose the task, then *Comment*, then *Highlight*.

## Decision

**While words are marked, *Highlight* stands at the foot of the page, beside the page's number, and otherwise not.** One marks words to copy or to colour them, so it is there when it can be used, with
its picture alone, as in the Qt window's row (ADR 11128, point 6). The foot is as tall with it as without, so the page does not move; the window's sentence, which is in the middle of the foot, gives up the room.

`viewer_host::tools::Layout::for_marked_words` says what comes, empty where the row has the button. In the bar of *Comment* it stays, with the other three.

## Not chosen

*A small bar over the marked words*: the plan has it for a later round, and it covers the page. *Always at the foot, faint*: three quarters of the time a riddle. *In the header bar in place of
*Open…**: things that change places are not found.
