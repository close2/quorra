# 9748 — The confined GTK window reads the shared keys

Session 3222. Status: **accepted**, built in `crates/viewer-gtk/src/confined.rs`. Context: an audit of the windows; ADRs 0526, 1192
and 9326; ISO 32000-2 §12.5.1.

`viewer_host::keys::meaning` says what a key means, and every window reads it except this one, which kept a list of its own. What
the table gained did not reach it: undo and redo, the tab walk, the two markup keys, fit page, the history of views. A person who
deleted an annotation here by mistake could only close without saving.

**The window asks the table.** Ahead of it stand what is running or held and takes its own key — a conversion, a held annotation, a
print, a clip — and three keys the table binds to nothing: `q`, Control with `a`, Control with `g`. The match over `WindowAct` has no
catch-all arm, so a binding added later does not compile here until this window has an answer for it.

**An act this window does not carry out is said.** Fourteen are: measuring, full screen, the six arrangements, the restriction
menu, the notices and the rest. Before, those keys did nothing and said nothing.

**The tab walk's end is the worker's answer.** The in-process window reads the focus as soon as the command returns. Here the
keyboard goes to the control over the focused field when the exchange that carried the walk is answered.

An arrow key scrolls by the table's distance, 60 logical pixels, where it was 48 device pixels.

Left: Space and Enter on a push-button the page draws itself do not press it, because the shared decision
(`viewer_host::decide`) asks a `Viewer` and this window's is across a pipe.
