# 9767 — Panels are asked for once the core has the document

Session 3227. Status: **accepted**, built in `crates/viewer-host/src/{panel,native_window}.rs`, the GTK, Qt and C ABI windows and
`quorra`. Context: an audit of the windows; ADRs 1303, 2344 and 9603.

A panel is an answer about the document the *core* has in front. A change of tab swaps the window's own fields at once, and sends
`Command::Focus`. While a page is being read that command waits. The windows asked for the panels in between: tab B showed the
outline, the files and the layers of document A, and nothing asked again when the read ended. A click on such a row sent an object
number of A to B.

**What is owed is written down, and taken when the core has caught up.** `PanelsOwed` holds which panels are to be built. It is
emptied at the end of a pump, and not while a command waits behind a read. The read's end starts the pump that takes them. The
page mode a document opened behind still owes (ADR 1303) is about the front as well and waits with them. `quorra` keeps no panels
but copies of the lists, so there one mark, `lists_due`, does the same.

**A row acts only for the document it was built for.** `PanelsOwed` remembers the sitting the panels were built for. Until the new
ones are up a row says that its list is still the other document's, and does nothing. The panel is not emptied for the moment
between, because a panel that blinks at every change of tab is worse than one that answers late.

**A close is one pump.** `quorra` sent `Close` and then `Focus`, and between the two the core had a document of its own choice in
front. The lists would have been that one's.

**A caption is counted for the document it names**, since a turn that waited may end when its tab is behind.

The alternative was to refuse a change of tab while a read is out. A read of a heavy page takes seconds, and changing the tab is
what a person does then.
