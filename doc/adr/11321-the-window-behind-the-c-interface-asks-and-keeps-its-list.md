# 11321 — The window behind the C interface asks where a save goes, and keeps what is not saved

Status: accepted, 2026-12-30. Gives `quorra_window` ADRs [11288](11288-where-a-save-goes-is-asked-once.md), [11290](11290-the-first-save-says-what-stays-in-the-file.md) and
[11291](11291-the-list-of-what-is-not-saved.md) to 11293. Code: `viewer_ffi::window`, `viewer_ffi::settings`.

## Decision

1. **Nothing is decided a second time.** The question, its two answers, the line about the earlier text and the offer of a kept list are lines above the page, which the interface has carried since ADR 11272. So
   no call and no structure is new for them: a caller that shows the line has them all. The line may now have three answers.
2. **`--save=` is a word of the interface again**, for a handle that keeps its settings; one that keeps none still hands it back as not taken, because it would be forgotten.
3. **The list is written by the one codec there is**, that of the wire to a confined worker, so `viewer-ffi` depends on `viewer-confined`. A second form of the same commands would be a second thing to keep right.
   Reading it back is what a locked window's worker does with the same bytes; they are the person's own file, and it is read as strictly.
4. **On Windows the list lies in `%LOCALAPPDATA%\quorra\unsaved`**, which takes the access list of the person's own profile: the person, the system and the administrators, and nobody else. No list is set of our own:
   one that left out the last two would keep nothing from them, since they may take any file, and would break a backup. The check of the window reads the access list of the file and fails on any other name.
5. **Hidden fields are never in it, and a document with a password has none until the person says so** (ADR 11292). Both are `viewer_host::left_unsaved`'s and are not asked of a caller.
6. **`NativeWindow::saves_into_the_file` is gone**, and with it the rows the C interface left out of the menus. Every window has the same menus.

## What it costs

`viewer_ffi.dll` holds the wire's encoder and decoder. Nothing of it runs before page one: the list is looked for after it.
