# 9770 — A word found is a word shown

Session 3227. Status: **accepted**, built in `crates/viewer-core/src/viewer/layout.rs` and
`quorra`'s `find.rs`. Context: an audit of the windows; ISO 32000-2
Annex O, Table O.4 `search`; ADR 0256.

A step of a search turned to the page a word is on and selected the word. The turn lands at the top of the page, and where the
page was in front already nothing moved. On a page taller than the window the word was selected out of sight, and *next* did
nothing a person could see. The annex asks for "selecting the first matching word in the document" and says nothing of the
scroll, so this is a choice and not a reading.

**The core scrolls to what it selects**, once for every window, at the one place that knows the page's readback and the
magnification: where the waiting selection is made, after a view the document or a fragment asked for has been applied.

**By the least that does it, and the word's own extent beyond.** A word in view already moves nothing, because a reader's place is
theirs. A word brought in at the very edge has no surroundings to be read with. A selection larger than the window is brought in
by its top left corner.

**The page found on stays the current one.** In a continuous view the room above a word on a page's first line would reach into the
page before and make that one current, so the scroll stops at the page's top.

**The window that lays its find bar over the page brings the word clear of it.** The two toolkits give their bar a band of its own.
`quorra` draws it over the viewport's top, and the core has no notion of an obscured strip; one is not added, on the wire and in
every host, for one window. So `quorra` looks, once a word is found and no page is being read, whether the selection begins under
the bar, and scrolls it to stand its own height below. That scroll too stops at the page's top, for the same reason: past it the page
before becomes the current one, and the next step finds the same word again. So a word within the bar's height of the top of any
page stays under the bar; scrolling or closing the bar shows it.
