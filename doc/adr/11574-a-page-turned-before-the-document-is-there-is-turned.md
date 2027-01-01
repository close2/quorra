# 11574 — A page turned before the document is there is turned

Status: accepted, 2026-12-31. For every window. Builds on ADRs 1811, 1827 and 2344.
Code: `crates/viewer-host/src/before_the_document.rs`, `NativeWindow::through_the_viewer`, `App::pump_what_waited`.

## The question

A window is on the screen before its document is read. In `quorra`, the GTK window, the Qt window and the window behind the C interface a key pressed then was
carried out by a viewer that held no document: nothing happened, and nothing was said. `quorra-confined` keeps what is pressed until its worker has the document (ADR 1827).

## Decision

**A move of the view waits for the document**, and is carried out in its order once the document has been taken in and has the window's size. A move is a page, a scroll, a
magnification, a turn of the view, an arrangement of the pages, or the walk through the controls.

- It is what a person expects of a window that says it is reading, and it is the rule a page turned during another page's read already has: it waits as long as the read
  takes, and is not given up.
- It comes after everything the document itself asks for as it opens, so a page the person chose stands over the one the file names.
- What the window does by itself, such as closing, opening another file or showing its settings, never waited and does not now. Escape keeps its meaning.
- An edit, a click, a save or a copy is made out of what the page shows. There is no page, so there is nothing it could mean later, and it is not kept.

## What it costs

A key held down through a long read turns as many pages as it repeated, as it does in a page's read.

## Not chosen

**To say that the document is not there yet.** The window says so already, in its bar and its title.

Tests: `a_page_turned_before_the_document_is_there_is_turned`, in `quorra` and in the GTK window.
