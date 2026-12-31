# 11406 — The desktop's own list is told only after a yes

Status: accepted, 2026-12-30. Builds ADR 10760 point 6 and ADR 10978's *By system* for GNOME and KDE.
Code: `viewer-gtk/src/recent.rs`, `viewer-qt/cpp/recent.cpp`, `viewer_host::native_window::OnTheDesktop`.

## Decision

1. **A window that remembers a file tells the desktop's list of it**, once the first page is up and the window has nothing more pressing. A window that does not, or a private one, tells it nothing.
2. **Forgetting takes it out there too**: one file with *Forget This File*, all that our list names with *Forget All Files*. What other programs put there under other names is theirs.
3. **GTK uses `GtkRecentManager`.** That is its own toolkit.
4. **Qt uses KDE's `KRecentDocument` where the desktop is KDE's and the library is there**, found by name when it is first needed. Qt has no call for it, and a build dependency on KDE's frameworks would be asked of everybody for one call. The file it writes could be written by us, but its rules
   (what is left out, how many, who owns an entry) are the desktop's settings, which the library reads. Taking a file out needs version 6.6 of the frameworks; before that the desktop keeps it.
5. **The own-drawn window tells none**: it belongs to no desktop.

GTK's file dialogue adds what is chosen in it by itself, as in every GTK program; that is the toolkit's, and this switch does not reach it.
