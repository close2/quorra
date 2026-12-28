# 11057 — A document is split with the files to come in sight

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3462.
Clauses: ISO 32000-2 §12.3.3, §7.7.3. Keys in square brackets are rows of `doc/products/tools-sources.md`.

## Context

**Elsewhere.** Acrobat: in *Organize pages*, *Split* by number of pages, by size or by top level bookmarks, for several files at once, with a place and a
naming rule under *Output options* [a-split]. PDFsam has a page for each way, by pages, bookmarks (with a pattern the bookmark must match) and size
(*run*). Sejda splits where a text on the page changes, and scanned double pages in half [sejda-desktop]. SumatraPDF takes groups of ranges [su-cli].

**How it goes wrong.** One sees the names after the files are there. Bookmarks deeper down split where nobody wanted it.

**Better in a specialised tool.** PDFsam's paid program marks the cuts between page pictures [pdfsam-visual], and Stirling's page editor puts a *split
here* between two pages [st-editor].

**Ours.** By ranges, every *n* pages, at bookmarks of a level, with names from number, page and title
(`crates/quorra-transform/src/bin/quorra-transform.rs:3203`). Links, tags and layers of the piece are kept (`crates/pdf-transform/src/split.rs`). Not by
size, not by text, not in a window.

## Decision

1. ***Document > Split…*** opens the page grid of ADR 10822 with **cuts between the pages**; a click between two pages puts one or takes it away.
2. **Above it the ways to put all at once**: every *n* pages; at bookmarks of level *n*; at most *n* MB; where the page says…; two pages on one scan.
3. **At the side the list of files to be made**, with name, pages and size, changing with each cut. A name can be typed over; its pattern stands above.
4. *Where the page says…*: draw a frame round *Invoice 4711* on one page; each page where the words in that place change begins a file and gives it its
   name. The frame shows on every page.
5. *Save into…* asks for a folder; names that exist are shown red in the list before anything is written.
6. **Command line**: `--max-size 10MB`, `--where 'x y w h'`, `--groups '1-12;13-40'`, and `%w` for the words found; `--list` prints the files to be made.

**Systems.** None but the folder's dialogue.

**Beneath.** Size needs a trial of each piece; words in a frame are what selection reads today. Two pages on one scan is two pages with one content and two
crop boxes (§7.7.3.3), nothing drawn again.

**Scope.** Splitting is named as in scope. The two crop boxes are an entry a reader already honours.

**Size.** 2 rounds for the verbs, 2 for the window after 10822.

**Left to the owner.** Nothing.

**In charge.** This ADR for *Split…*, in the window and by command. What a piece holds is ADR 11059.

## Not chosen

- *Splitting at empty pages by default*: an empty back side is a page. It is one of the choices under *where the page says*.
- *A program of its own for page work*: PDF Arranger's users save, close and open again.
