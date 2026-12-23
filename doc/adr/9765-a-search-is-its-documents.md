# 9765 — A search is its document's

Session 3227. Status: **accepted**, built in `crates/viewer-host/src/{finding,native_window}.rs`, the three native windows and
`quorra`'s `find.rs`. Context: an audit of the windows; ADRs 1264, 9603 and 9746.

`Event::Searched` says how many pages a search has left. Every window kept that number once for all its tabs and sent
`Find::Continue` while it was above zero. The core continues the search of the document in *front*, so a search left running in
one tab kept its number above zero for ever: the window polled without rest, and what `quorra` does only at rest, a script's
timers and the presentation's clock, never ran again.

**The search waits with its tab.** `finding::Search` holds the needle and the pages left, in the state that is swapped with the
tab. An answer is counted for the document it names. A tab brought back goes on where it stood, because the core kept its place.

**One value decides whether a step is due**: `WindowState::search_step`. It answers nothing while the document in front has no
search running, and nothing while a page is being read, because a `Continue` sent then only waits behind the read. A timer that
fired once per tick in that time queued one step per tick, and the end of the read ran them all in one turn of the loop.

**A window has one step posted at a time.** GTK's idle notice and Qt's zero timer each posted the next from every pump, so two
pumps made two chains.

**A search does not outlive what was reading for it.** Another file put in the tab clears the search, because the core's plan went
with the file before. A confined window's search ends with its worker, and the window says so: the worker started in its place has
no plan. It is not started again by itself, because the page being read may be what ended the worker.

**Closing the find bar ends the search of every tab**, because the bar is the window's. A search that no bar can report is work
nobody asked for.
