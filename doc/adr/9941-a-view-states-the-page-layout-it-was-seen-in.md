# 9941 — A view states the page layout it was seen in

Status: accepted. Session 3264. The second open note of review 3263. Depends on ADR 9821. Code: `Viewing::layout` (`viewer-core`),
`viewer-confined`'s `view_fields.rs`.

## Context

An edit made with the pointer is made again under the view it was made in, because its point is a place in the window. A view stated
page, magnification, scroll and rotation, and no page layout. A script that sets `layout` moves every page after the first, and the
scripts of a button are not run again. The point then named another page.

## Decision

**A view states the layout it was seen in, and going to a view sets it.** The viewer's own history of views leaves it out, so that
going back does not undo a layout the reader has chosen since. The C interface's structure has no such field, and a view given through
it leaves the layout as it is.
