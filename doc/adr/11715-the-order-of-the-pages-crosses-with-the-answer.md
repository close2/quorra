# 11715 — The order of the pages crosses with the answer

Status: accepted and built for the ordinary window of GTK over workers. Session 3562.
Clauses: ISO 32000-2 §7.7.3.

## Context

A person moves, turns, adds and takes out pages of an open document (ADR 11658 and after). What a window keeps by page, which is its small pictures, its lists, its finds and the place of a changed signature,
has to follow. In one process the window asks the viewer for `pages_put_in` and has it at once. Over a worker nothing answered it, so a window there kept what belonged to the page that had been at that place.

## Decision

**The worker says the order with the answer that changed it**, and the seat numbers it. `Seat::pages_put_in` gives a number that changes when the pages do. Until the worker has answered a change it gives
nothing: a window that heard the old order would take it for the new one.

**What was asked by page is asked again after the pages have moved.** The seat drops the answers of before, for the lists, the small pictures, the finds and the comments alike.

**A saved file has an order of its own**, `Seat::pages_as_saved`. A save goes down alone, so what is answered behind it is of that file, while the person may have moved more pages since. What is said of a
saved file, its changed signatures for one, is read by that order.

**A worker that dies loses no order.** The edits that are made again in the next worker carry the moves among them, and the new worker says the order as the old one did.

## Cost

One small list crosses after each change of the pages. Nothing crosses where nobody moves a page.
