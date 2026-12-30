# 11442 — The last files cross the C interface as a list with a second button

Status: accepted, 2026-12-30. Follows [11402](11402-the-last-files-are-one-small-file-written-after-a-yes.md) and [11419](11419-the-settings-cross-the-c-interface-as-the-list-they-are.md) for the window behind the C interface.
Code: `viewer_ffi::window::lists`, `viewer_ffi::settings`, `hosts/windows/Quorra.App/Lists.cs`, `Settings.cs`.

## Decision

- ***Open Recent…* is one of the lists the library hands over**, as the layers and the settings are. `QUORRA_ACT_OPEN_RECENT` asks for it.
- **A list may have a second button.** `QUORRA_LIST_OTHER` is its word, *Forget This File* here, and `quorra_window_list_other` presses it for the chosen row. The list is then read again and stays open. The answer of the first button is as it was, so a caller that knows no second button loses nothing but it.
- **A file that is gone is a row of its own kind**, `QUORRA_LISTED_GONE`. It cannot be opened, and can be forgotten.
- ***Settings…* needs no document.** `quorra_settings_list_read`, `_give` and `_back` do on the settings themselves what a window does on its own. The rows are the same function's, so the two dialogues cannot differ.
- **What was typed on the command line reaches the keeper of the last files.** `--private` and `--remember-files=` hold behind the C interface as they do in the other windows, and what is typed is not written down.

## Not chosen

*A structure for each file, with its time and folder*: the library already says when and where in words, in the window's language. *A window without a document as a kind of window*: every call that names a page would have to say what it does without one.
