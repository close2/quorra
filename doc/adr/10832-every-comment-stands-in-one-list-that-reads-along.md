# 10832 — Every comment stands in one list that reads along

Status: accepted (`doc/questions/A2948`), in the smaller plan. Session 3459. Clauses: ISO 32000-2 §12.5.6.2, §12.5.6.3, §12.7.8.3.
Built by ADRs 11378 to 11380, 11489; what each leaves open stands in it.

## Context

**Elsewhere.** Acrobat and Foxit: a pane of comments with a search and filters [A-comments] [F-manual]. Bluebeam: a table under the page, columns one
chooses, filters kept by name, a summary, out and in as FDF and its own kind [B-list]. **SumatraPDF**: a small window: a search box that also takes
*by whom*, *of which kind*, *with words*; the marked words where there is no comment; it scrolls with the page; sort by page, kind, person, date,
state; out as PDF, CSV or Markdown [O-sumatra].

**How it goes wrong.** A highlight without a comment is an empty row. A list of the whole document takes the place of the page.

**Better in a specialised tool.** Bluebeam for a hundred people on one drawing. For one reader SumatraPDF's is better than any large maker's: the
marked words make it an extract.

**Ours.** Six panels, none for comments (`crates/viewer-host/src/panel.rs:2162`). Popups, notes and answers can be asked for
(`crates/viewer-core/src/query.rs:499`). Nothing goes out as a list.

## Decision

1. **A new list in the panel, *Comments*** (its place is ADR 10758's), in all windows: rows by page; each has the colour, the person, when, the
   comment, **and the marked words**, pale, always. Answers stand under what they answer.
2. **It reads along**: the first of the page in view is at the top, until a person scrolls the list; a pin holds it.
3. **One box to search**, words and *by*, *kind*, *open* offered as one types. What is filtered out is pale on the page as well, on a tick.
4. **In the row**: answer, done, change, delete; arrows go through them, the page follows; the mark on the page flashes once.
5. **Several** by Shift: colour, state, delete, one step of undo.
6. **Writing the list out** is ADR 10958, **comments from and to other people's files** ADR 10959. A PDF with the comments beside its pages is dropped:
   it would be a page composed by us, and 10958's list does the work.
7. **It is built when it is opened**, page by page, never on the way to page one.

**Systems.** Each toolkit's own list; the plain window's panel draws its own.

**Beneath.** A query for the annotations of a page with marked words: selection's reader gives them.
**Size:** 3 rounds; writing out and reading in are counted in ADRs 10958 and 10959.

**Scope.** In scope.

**Left to the owner.** Nothing.

**In charge.** This ADR for the list of comments; ADR 10829 for what is done at the words; ADR 10957 says why both come early and adds nothing to
build.

## Not chosen

*Columns a person builds*: Bluebeam's users need them; a table written out has all of them. *Comments kept on a server*: another product.
