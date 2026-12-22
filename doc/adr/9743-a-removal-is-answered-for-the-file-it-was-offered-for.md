# 9743 — A removal is answered for the file it was offered for

Session 3222. Status: **accepted**, built in `crates/viewer-host/src/attaching.rs`, `crates/viewer-ffi/src/window/annotating.rs`,
`crates/viewer-gtk/src/host/annotating.rs` and `crates/viewer-qt/src/host/annotating.rs`. Context: an audit of the windows;
ADRs 8494 and 9603; ISO 32000-2 §7.11.4.

"Remove an attached file…" lists the names in the front document's `/EmbeddedFiles` tree, and the choice is a name. While the
list is up another document can take the front — a tab chosen, or an arrival that finished opening — and `Edit::Detach` edits
the document in front. A file of the same name attached there was removed though nobody was shown it.

ADR 9603 gave each file's stay in a window an identity, `Sitting`, and the free text editor keeps it beside the annotation it
is for. **The list keeps it beside its names.** The answer removes the file where the same sitting is in front, and says that
nothing was removed where another is. It is the sitting and not the tab, because a link can replace the document in a tab.

The attach chooser is left as it is: it names a file of the reader's rather than one of the document's, and the file goes to
the document in front when it is chosen.
