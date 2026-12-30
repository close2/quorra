# 11403 — A private window is started by a word and says so in its title

Status: accepted, 2026-12-30. Builds ADR 10978 point 4's last sentence.
Code: `viewer_host::kept_settings::PRIVATE`, `viewer_host::remembered::Files`.

## Decision

1. **`--private` starts one.** It reads and writes no list, asks nothing, offers no page, and tells the desktop's list nothing (ADR 11406). The entries about the list are dimmed there with the reason.
2. **It is told apart by its title**, which ends in *private window* in every window, and by the sentence in the window without a document (ADR 11405).
3. *Reopen Closed Tab* works in it: what it needs is in the window and goes with it.
4. **What was not saved is still kept against a crash** (ADR 11291). That is the person's work and not a trace of what they read, it goes when it is saved or thrown away, and it has a switch of its own.

## Not chosen

*An entry that opens a private window*: it needs a new window without a document, which is ADR 10760's *New Window* and not here. *Another colour*: the title is read aloud and shown in the list of windows, a colour is neither.
