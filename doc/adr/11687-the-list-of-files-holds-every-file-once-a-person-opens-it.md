# 11687 — The list of files holds every file, once a person opens it

Status: accepted and built in `pdf-model`, `viewer-core` and the GTK, Qt, `quorra` and Windows windows. Session 3558.
Clauses: §7.11.4, §12.5.6.15, §14.13.4 to §14.13.9.

## Context

A file may be carried by a page, an annotation, a form or picture, a run of content or a structure element. `quorra-transform attachments` lists them all (ADR 11625). The windows listed the document's own and those of the page in view, because going through a document is forbidden on the way to its first page (ADR 1186).
So a person who opened the list was not told of a file three pages on.

## Decision

**The search is asked for when the list is seen.** A window says so to `Viewer::look_at_every_file`, which does nothing before the document's first page was shown and nothing the second time.

**It runs beside the thread that draws**, as a third kind of `Preparation` (ADRs 1543, 10232). Every window runs those already, takes their answers and stops them with their document, so no window has a second machine for this. Over ISO 32000-2's 1023 pages the first search took 0.46 s and a second 0.15 s, on a busy machine: too long to hold a window still, short enough to need no bar.
The answer raises `Event::AttachmentsChanged`, for which each window builds its list again.

**One search for the command line and the windows**: `pdf_model::attachment::everywhere`, moved down from `pdf-transform`.

**The order is the document's own files, those of the page in view, then the rest**, each file once by its stream. A file a person detached does not come back, nor does the file of an annotation that was deleted. Where the search stopped at a bound, that is said once.

**A file is saved from the list as before**, by the name its row has (ADR 4033).

`quorra_window_files_in_sight` is how a C caller says that the list is seen. One that never says so has the shorter list.

## Cost

- **A document read by a confined worker keeps the shorter list**: no message of the worker asks for the search yet.
- For the moment of the search the list is the shorter one, and nothing says that more may come.
- A search whose thread ended without an answer is not begun again while the document is open.
- What an import of pages brings is a document of its own to this, and it is searched anew.
