# 11565 — A window holds a seat, and only the seat knows where the document is read

Status: accepted. Session 3537. Builds on [ADR 5069](5069-the-window-asks-a-viewer-that-may-be-behind-a-pipe.md), [ADR 10459](10459-not-yet-is-told-apart-from-nothing.md).

Code: `viewer_seat::Seat`; `viewer_host::native_window::WindowState::viewer`; `viewer_ffi`'s `Session`; `quorra`'s `App::viewer`.

## Context

Every window of this project held a `viewer_core::Viewer`, so its document was read in the window's own process. The windows that read theirs in a confined worker are two
programs beside them, in which each thing a window can do was written a second time, and about half never was. ADR 5069 separated a window's *questions* from the viewer that
answers them. The viewer itself was still named by everything that sends a command, hands a page out to be read or keeps something beside a document.

## Decision

**The crate `viewer-seat` has one type, `Seat`, which stands where the viewer stood.** `WindowState` holds one, and through it GTK, Qt and the C interface's window, and so
Windows and macOS; the C interface's bare viewer and `quorra`'s own window each hold one too. `viewer-host`'s functions that took `&Viewer` take `&Seat`.

- **An enum, `Seat::Here(Viewer)`, and no trait object.** Each method takes its viewer out with `let Self::Here(viewer) = self`, which compiles only while there is one variant.
  The day a second is added the compiler names every method that has no answer for it.
- **There is one variant.** The second, `Confined`, attaches there: it holds a thread that owns one `viewer_confined::Confined` for each document. It has no use today, so neither it nor
  the crate's edge to `viewer-confined` is here. With the edge, every window would link the worker's client before anything calls it. `viewer-confined` has `viewer-host` among its
  dev-dependencies alone, so that edge will close no cycle.
- **No `stop` and no `confinement`.** No window asks its viewer for either: a page's read is stopped at the thread that runs it, and there is one side to name. They come with the variant that
  answers them otherwise.
- **`handle` and every other method that causes something return `Vec<Event>`.** `Viewer`'s are iterators over a list already made, and collecting one keeps that list's allocation.
- **`Answering` stays**, for those of a window's decisions that the confined windows share, and `Seat` implements it. `Viewer` does too, for the tests that ask a viewer with no window around it.
- The field and the parameters are still called `viewer`: it is the viewer a window asks, wherever that lives.

## Not chosen

- **`Deref` to `Viewer`**, or a method that lends it. Two lines in place of seventy methods; and each use would have to be found again, by hand, when a second side cannot lend one.
- **A trait that both sides implement.** The sides are counted, and a trait would say that a third may come from outside.
- **The six methods of the first plan alone.** A window asks far more of its viewer than when that was written — what was done to a document, what is marked, who signed, which page is still to be
  read — and none of those is a `Query`.

## Cost

About seventy methods of one line, which say in one place what a window needs of a viewer. `launch_path` counts the same instructions and the same bytes on both sides of the change, within what one
run differs from the next; the figures are in the round's record.
