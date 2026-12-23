# 9678 — The press's route draws no more than two pages ahead of its spool, and its spool has a budget

Status: accepted. Review 3200 finding P04. Principle 3: explicit memory budgets.

## Context

Pages are drawn on one thread and spooled on another, with an unbounded channel between them. An A4 page at 600 dots an
inch is about 35 million pixels, so 140 MB as RGBA. Converting and deflating one takes longer than drawing a plain one,
so a long job held as many drawn pages as the drawing was ahead, up to the whole document.

## Decision

A page takes a place in the job's `Backlog` when it is handed over, and gives it back when the spool has let go of its
pixels. `PressPrint::wait` asks for the next page only while fewer than two places are taken. Two is the least that
keeps both threads at work.

The place is a value that travels with the page and is given back by being dropped. A spool thread that ends, however it
ends, drops its queue, so a window waiting for room is told rather than left waiting.

The wait for room is inside `wait`'s own time limit. Every window already turns its loop on that, and Qt's loop, which
asks again at once when it is told to wait, does not spin.

## Consequences

At most four drawn pages exist at once: one drawing, two waiting or spooling, and the copy the spool converts.

## The spool

The finished spool is held in memory until it is sent. It is compressed, and it is bounded at two gibibytes
(`viewer_host::spool::MOST`), a choice. An A4 page of this standard's text, drawn at 600 dots an inch, taken to four
components and deflated at level 1, comes to 2.0 MiB of its 133. A Letter page of synthetic noise at 300 dots an inch,
enlarged to 600 as a photograph is, comes to 66 MiB of its 128. So a job of a hundred pages is about 200 MiB of text and
about 6.4 GiB of photographs. The budget holds a thousand pages of the first and thirty of the second.

The page that would pass it ends the job with nothing sent, and the last word gives the figure and says to print fewer
pages at a time. Without a bound the same job took the window down, or, past ten thousand million bytes, wrote
cross-reference offsets longer than the ten digits ISO 32000-2 §7.5.4 gives them.

A spool kept in a file would take the hundred photographs. It is not done here: it puts a page the reader may have
decrypted on a disk, which is a choice of its own.
