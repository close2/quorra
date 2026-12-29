# 11118 — A repair is said, and is not counted as a thing not drawn

Session 3466. Status: **accepted**. Context: ADRs 6213 and 3541 (the reader's repairs are said),
ISO 32000-2 §7.7.3.4; the window drive's step 89.

`quorra`'s title says how many things a page is drawn without. It counted the sentences of
`Query::Reports`, and those also carry the repairs: a page whose ancestry states no `/Resources` is
read with an empty dictionary, that is said, and every mark the page asks for is on the screen. The
title called such a page incomplete ("1 thing not drawn"), which is untrue of the picture.

**The core counts what is missing.** `Viewer::undrawn` answers the items and the pages of the
sentences that are not repairs, from a count each interpreted page keeps beside its reports. The
sentences themselves are said as before: the count is about the picture, the sentence about the file.

The alternative was for the window to tell the sentences apart by their words, which breaks when a
sentence is reworded.
