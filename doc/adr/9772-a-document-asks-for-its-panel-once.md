# 9772 — A document asks for its panel once, and the page leaves only for files that are shown

Session 3227. Status: **accepted**, built in `crates/viewer-qt`, `crates/viewer-gtk`, `crates/viewer-ffi` and `crates/viewer-ui`.
Context: an audit of the windows; ISO 32000-2 Tables 29, 147 and 158 and §12.3.5; ADRs 526, 1252 and 5333.

**Which panel.** ADR 5333 gave the GTK window `viewer_host::Tab::at_opening`: Table 29's `/PageMode`, else a collection's files unless
its `/View` hides them, else no panel. The Qt window, the C library and `quorra` still asked the older question, so Qt opened every
document with its panel up, and none of them opened a collection on its files. **All of them ask `at_opening`**, which
now names the files for a collection that has the whole window, where each window forced them after every build of its panels. A window leaving full
screen asks Table 147's `/NonFullScreenPageMode` alone, because that entry states what is shown then. The entry decides whether
the panel is up as well as which one it is: `UseNone` shows none, and a mode that names a panel shows it whatever the reader had. The
confined windows run no presentation, so they have no full screen to leave.

**When.** Qt's window read the answer whenever its furniture was applied, so any later command put a person back on the document's
tab. **The answer is taken once**, at an opening and at the end of full screen; after it the panel is the reader's.

**The page beside the files.** Table 158 dedicates "[t]he entire window region" to the files under `/Direction` `N`. The page was taken
out when the panels were built, and the panel could then be put away as well, which left an empty window. **The page is out only while
the files panel's half is on the screen**, decided in one place for both changes, in the confined GTK window too.

**No find bar in full screen.** Qt's find shortcuts are an action's, which the key table does not see. The action now asks, because
Table 29's `FullScreen` leaves no other window visible.

**Cost.** A person who relied on Qt opening every document with the panel presses `o` once a document. A document brought to the front
for the first time in `quorra` that asks for no panel closes the one that was open, as it does in the GTK window.
