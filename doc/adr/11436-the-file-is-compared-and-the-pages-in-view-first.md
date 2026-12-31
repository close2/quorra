# 11436 — The file is compared, and the pages in view first

Status: accepted, 2026-12-30. Clauses: ISO 32000-2 §7.5.6, §12.8.1. For [11103](11103-objects-tell-that-a-page-changed-and-pictures-words-and-strokes-tell-where.md), points 1, 2 and 7.
Code: `Viewer::file_to_compare`; `Comparison` in `crates/pdf-difference-worker/src/client.rs`; `crates/viewer-host/src/signed_changes.rs`.

## Decision

1. **It is asked for where somebody signed and the file goes on behind a signature**, and only once the document's report was answered, which is after page one was shown. For every other file nothing is started. A
   time stamp alone is no reason: nobody agreed to a text by it. Nor is anything started for a document shown as it once was, which ends where a signature does, or while pages of another file stand in it
   unsaved: a page's place in it is then not its place in the file.
2. **What is compared is the file as it was opened or last saved.** What a person changed and has not saved is in no file, and no signature speaks of it; the person knows of it, and the window marks the document as unsaved. So
   an edit neither stops the comparison nor makes its answer untrue. **A save does**: the window hands over the new file, the comparison before is stopped and its answer forgotten.
3. **One page at a time, the first of those in view before all others.** The window says which are in view after each scroll. The page being looked at is finished, which takes 20 seconds at the most, and the next is
   taken from the new list. Two versions of one page are held, and let go with the answer.
4. **Each answer is told as it comes.** Until the last, a count is *at least*.
5. **Closing the document ends the worker** with a kill, and nothing waits for it.

## Not chosen

- **To compare the unsaved state.** It would have to be written out as a file for every keystroke, to say to a person what they have just done.
- **To break off a page scrolled away from.** It would be begun again later, and most pages take well under a second.
