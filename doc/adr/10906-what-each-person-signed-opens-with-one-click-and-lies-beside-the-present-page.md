# 10906 — What each person signed opens with one click, and lies beside the present page

Status: accepted, points 1 and 2 built by ADRs 11339 and 11507, point 6 by ADR 11506, and of point 3 the way from place to place and the look in place by ADRs 11508 and 11509; the two pages beside each other (points 3 to 5) are not built (`doc/questions/A2948`), in the smaller plan. Session 3460. Clauses: ISO 32000-2 §12.8.1, §7.5.6.

Builds on ADR 3992.

## Context

**Elsewhere.** Foxit: *Click to view this version* in the panel, a tab with a name that says so [F-version]. Acrobat: menu of the signature,
*Compare Signed Version to Current Version* [A-compare]. Okular: *View Signed Version…* in the signature's
properties [O-view]. Firefox, LibreOffice: not found.

**How it goes wrong.** The way is in a right-click menu of a tree. Acrobat's comparison is its general one, a report in a new document.

**Better in a specialised tool.** Foxit's list of changes, each leading to its place [F-compare].

**Ours.** *Signed revision*, Shift+O, opens the bytes that were signed as a read-only tab, and repeated goes through all of them
(`crates/viewer-core/src/viewer/signed_revision.rs`). That is as good as Foxit's; nobody would find it.

## Decision

1. ***Show what was signed*** in the line, on each card, and in the menu of a signature on the page. Shift+O stays.
2. **The tab opens at the page and the place one was at**, is called *as Anna Berg signed it, 3 May 2027* (the name by 10908), has a frame in
   another colour round the page, and cannot be changed.
3. ***Compare*** puts both beside each other, turning and moving together; changed places are framed on both, D and Shift+D go from one to the
   next. Holding S shows the signed version in place, without this view too (ADR 11102): what blinks was changed.
4. **Above the two**: *Left: what Anna Berg signed. Right: the document now. 1 place differs.*
5. **Between two signatures the same**, from the *then:* line between two cards.
6. *Save this version* writes the signed bytes, exactly, as a file of its own. It is the producer's file.

**Systems.** None. **Beneath.** What exists, and 10905's comparison of pictures. The general comparison of two documents is ADR 10950;
this is to be its first use. **Size:** 2 rounds after 10905.

**Scope.** In scope. **Left to the owner.** Nothing.

## Not chosen

*A report as a document.* *Overlaying both in red and blue*: right for drawings, unreadable for text.
