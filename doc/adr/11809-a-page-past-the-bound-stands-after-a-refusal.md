# 11809 — A page past the bound stands until it is drawn again

Status: accepted. Clauses: none.

## Context

A page larger than `MAX_PIXELS` is refused, or sent as a list for the window to draw its part of, whichever the host asked for. A host may change its mind
between two drawings. The side that reads what a worker sends checked each page against the choice of now. A page that had been asked for as a list and
was told again after the change looked like a worker that sends more pixels than it may, and the worker was ended for good.

## Decision

A page past the bound that was asked for as a list stays one that may come until it is drawn again. The bound itself is as it was: a worker that sends
such a page where none was asked for is still ended.
