# 11074 — The tools can be called from C, as the command line calls them

Status: proposed, with `doc/questions/Q2948` for the owner's word on the plan. Session 3462.
Keys in square brackets are rows of `doc/products/tools-sources.md`.

## Context

**Elsewhere.** PDFium: about page objects, taking pages in, several on a sheet, saving, all in C headers, *not safe for threads*, says the first of
them [pdfium-view] [pdfium-ppo]. MuPDF: contexts of one's own, threads if one supplies the locks [mupdf-c]. Apryse and Nutrient sell the same with pages of
guides for a dozen languages [apr-core] [nutrient]. qpdf: a program can run a whole job from C by handing it the JSON its command line has [qpdf-api].
pikepdf shows what a good binding does: rotate all pages in four lines on its first page [pikepdf].

**How it goes wrong.** A broken file breaks the caller, for the library reads it in the caller's process. OCRmyPDF's page tells people to run it on files they
trust [ocr-watch].

**Better in a specialised tool.** qpdf's one call for a whole job.

**Ours.** A header for a viewer, printing and the archive (`crates/viewer-ffi/include/quorra.h`), one for the folder; four examples. No splitting,
joining, optimising or redacting. No promise about versions and no written guide.

## Decision

1. **One call for a task**: `quorra_task_run` takes ADR 11050's steps as text, the documents as descriptors or bytes, a function that is told how far it is, and
   answers with the report as the command line prints it, and its status. Results come as bytes or go to descriptors the caller gives.
2. **It runs in the locked worker.** A document that breaks it costs the caller a status, not its process. That is what none of the four offers, and the
   reason to use ours.
3. **A stop** from another thread. Every call may come from any thread; one task at a time for each handle.
4. **A version number for the interface**, a list of changes, and nothing taken away within one number; a test holds the header against the last release's.
5. **A guide**, *split a file in twenty lines*, for C, Python and .NET, whose examples are compiled or run by the tests; no hand-made layer for each language.
6. **Window**: the windows' own dialogues use this call, so it is never behind them.

**Systems.** The worker lies beside the library; where, is the packages' matter and can be told by the caller.

**Beneath.** `crates/viewer-ffi`, `crates/pdf-transform`'s confined runner.

**Scope.** None of `CLAUDE.md` needs to change.

**Size.** 2 rounds, 1 for the guide.

**Left to the owner.** Whether others are meant to build on us at all, and under which licence: the licence decides more about use than any call.

## Not chosen

- *A function for each option of each verb*: some hundreds, and a second place to forget one.
- *Page objects to be changed from C*, as PDFium has: that is the editor's, when there is one.
