# Q2806 — May the page a scroll is moving toward be read before the scroll reaches it?

Source: review 3303 (`doc/reviews/3303-performance-evaluated.md`), finding 3303-P04.

## The question

`doc/questions/A1203` allowed the next page to be read while the reader looks at this one, on two
conditions among others: *idle-time*, and *cancelled on any incoming command*. ADR 4227 built them
as written: `quorra` asks for the read only where its loop is about to wait with nothing owed, and
`Viewer::handle` cancels the read before it acts, whatever the command.

A scroll down a continuous arrangement is a run of commands with no idle between them. So through
the whole gesture the next page is never read ahead: every wheel tick, and every pointer move,
cancels the read, and it is not started again until a frame has gone up and the loop rests. The
page is then read at the tick that uncovers it. Since ADR 8365 that read is off the loop's thread,
and while it is out the window presents no frame and every later scroll waits behind it
(ADR 2360 item 4). What a person sees is the scroll stopping at each page boundary for the length
of that page's interpretation.

Review 3303 proposes two changes. The first needs no answer: the view goes on moving over the pages
already read while a read is out. The second touches the two conditions:

1. a read ahead is **not cancelled by a command that leaves its page wanted** — a pointer move, a
   scroll toward the page, a selection, a key that does not change the document — and is still
   cancelled by one that makes it unwanted or wrong (a turn elsewhere, an edit, a layer switched, a
   close);
2. during a scroll, the read of the page **after the last one on the screen, in the direction of
   travel**, may start without waiting for the loop to rest.

## Why it cannot be settled without the owner

Both conditions are the owner's words in A1203, and ADR 4227 records "cancelled on any incoming
command" as "taken as written". Loosening either is a change to an answer, not a reading of it.
The cost the conditions guard against is real: a read ahead takes one core and memory inside the
document memo's budget beside a gesture that also wants the cores.

## What the tree does meanwhile

Nothing changes. The conditions stand as built; finding 3303-P04's first half (the view moves
while a read is out) is not blocked by this question.

## Recommendation

**Yes to both, inside the bounds A1203 already set**: one page, one thread, inside the memo's
budget, never before page one's frame, evicting nothing. The read a scroll cancels today is the
one read that scroll is about to need, so cancelling it buys nothing and costs the stall. The
measurement a build round writes first is a counted row: over a scripted scroll of a continuous
document, the number of ticks that find the page they uncover unread (today every page boundary;
after, none while the person scrolls slower than a page is read).
