# 10405 — A kept page is placed again, and a newer reading replaces it

Status: accepted. Session 3368. Finding 3367-C09. Builds on ADRs 0777, 4228, 10138 and 10246.

Code: `KeptPage::into_placed_again`, `Kept::take`, `Kept::holds` and `Kept::read_ahead` (`crates/viewer-core/src/open/kept.rs`),
`Viewer::bring_back_kept` (`crates/viewer-core/src/viewer/read_ahead.rs`).

## Context

A page just left was kept with the magnification it was read at. After a zoom, one with a mark that depends on it was of no more
use. A scroll back up had it read ahead, and the finished read was then dropped, because a page of that number stood among the pages
just left. The page was read a second time when it came on.

## Decision

**A page whose annotations are all that depends on the magnification is not read again.** What §12.5.3's annotations are placed
from is kept with it already. On the way back they are placed again over it, as a zoom does with a page on the screen (ADR 0777).
Such a page counts as kept at any size, so nothing reads it ahead.

**Any other is read ahead, and the new reading takes the old one's place**, the page just left among them. A page is read ahead only
where what is kept of it is of no use, so the older reading buys no turn back.

## What the read ahead costs somebody who reads one page

Counted by `a_reader_of_one_page_pays_for_one_page_more_and_once`: one read of one page, with that page's operators, and its list held
inside the memo's budget. It is paid once, however long they look and whatever they point at. A document of one page pays nothing,
and nobody pays before the first frame (ADR 4227).

## What it costs

- After a zoom, a page brought back with such an annotation has its annotations drawn on the thread that turned to it. That is
  the work each step of a zoom already does there.
