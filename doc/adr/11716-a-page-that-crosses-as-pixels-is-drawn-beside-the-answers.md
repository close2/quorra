# 11716 — A page that crosses as pixels is drawn beside the worker's answers

Status: accepted and built. Session 3562.
Clauses: none.

## Context

A page whose marks are more than may cross goes over as pixels, which the worker draws (ADR 0607). It drew them before it answered. A step of the wheel on such a page was answered only when the page was drawn
at the new size, so the window could not say where the page now stood, and its stand-in, the old picture at the new size, came no earlier than the new picture.

## Decision

**The worker answers first and draws on a thread of its own.** The answer says where the view stands. The page follows with a later one. One page is drawn at a time: a request that comes meanwhile waits, and a
newer one for the same page takes its place, however that one is drawn.

**The answer says that a page is still drawn, and not that it is still read.** Of a page that is being read nothing is known, and the window keeps what it was told of the page before. One that is only drawn is
known but for its picture: where it stands, its fields and its links are answered at once. Where a page stands is known while it is read, too, since its size is the page tree's. So a window puts its last picture, or
the small one it kept, where the page will be.

## Not chosen

- *Drawing in the host*: the pages that cross as pixels are the ones whose marks are past the limit of the wire.
- *Several at once*: a worker has one limit of memory, and two large pages drawn together may pass it.

## Cost

One more thread in the worker while it draws, with a stack of the size the other readers beside it have.
