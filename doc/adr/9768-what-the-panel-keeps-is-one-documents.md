# 9768 — What the panel keeps is one document's

Session 3227. Status: **accepted**, built in `crates/viewer-ui/src/chrome.rs`, `quorra`'s `app.rs` and
`crates/viewer-qt/cpp/window.cpp`. Context: an audit of the windows; ISO 32000-2 §12.3.3, §12.3.4 and §12.3.6; ADR 9746.

`quorra` draws its own panel and keeps what it drew: the miniatures by page number, the pictures of a collection's files by file
name, the outline items a person opened by their place in the list, and how far each list is scrolled. None of the four says which
document it is of, and every document has a page one. A second document in front was shown with the first one's miniatures and
labels.

**The pictures are dropped when the lists are taken**, which is whenever another document comes to the front. They are a cache:
the panel decodes the rows on the screen and no others, so a tab brought back costs a screen of rows. Parking them would hold a
bounded set of pictures for every open tab. The Qt panel kept its pictures of files the same way and drops them with its rows. The
pictures of files are dropped too when the files move (ADR 9766), because two pages may each carry a file of one name.

**What a person did waits with the tab.** `chrome::Places` holds the items opened and the scroll of each list, and is parked with
the rest of a document's state. A document that replaces another in its tab starts with none.
