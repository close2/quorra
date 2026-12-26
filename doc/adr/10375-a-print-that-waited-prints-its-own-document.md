# 10375 — A print that waited prints its own document, and what waited behind it comes after

Status: accepted. Session 3360. Review 3359's C03. Builds on ADRs 4363, 9930 and 10372.

Code: `Order::after_the_print`, the `Event::Printing` of `native_window.rs` and of quorra's `dispatch.rs`.

## Context

A print operation is one document's, and while it stands that document stays in front, so an open waits for its end.
Control+P may itself wait for a page's read. A tab chosen after it moved the window at once; the job was then granted
for the document that had been left, and the change of tab, carried out next, put another one under the job.

## Decision

**A print that is granted brings its own document's tab to the front.** What is drawn for the paper and what the window
shows are one document.

**What waited behind the print waits for the job to end**, and is then carried out in its order. The tab that was chosen
comes to the front then.

## What it costs

A tab a person chose goes away and comes back when the job is over. They see the document that is being printed
meanwhile, with its print dialogue.

## What was not chosen

**Dropping the print, and saying so.** The person asked for the print of a document that is still open.

## What shows it

`crates/viewer-ffi/src/window/in_order_tests.rs`.
