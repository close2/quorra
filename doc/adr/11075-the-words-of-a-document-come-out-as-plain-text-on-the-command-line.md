# 11075 — The words of a document come out as plain text on the command line

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3462.
Clauses: ISO 32000-2 §14.8.2.5, §9.10. Keys in square brackets are rows of `doc/products/tools-sources.md`.

## Context

**Elsewhere.** poppler's `pdftotext` is the one everybody has: pages, a rectangle, the layout imitated by spaces, a page break between pages, output to a pipe
[pop-text]. SumatraPDF: `text`, `markdown`, `search` with the place of each hit, `words` with their boxes, `toc`, `links`, `forms`; for assistants, too, it says
[su-cli]. mutool searches many files [mutool].

**How it goes wrong.** Columns are read across. Letters without a meaning in the file come out as nonsense and nobody says that they did.

**Better in a specialised tool.** `pdftotext` for being simple.

**Ours.** `quorra-retrieve text` (`tools/pdf-retrieve/src/main.rs:111`) answers in JSON only, with pages counted from 0 and, for each page, how many letters
had no meaning, which no other says. It reads in the order of the tags on request. No page range, no password, no plain text. The document as a folder has `text/`.

## Decision

1. **`quorra text a.pdf`** prints plain text, a page break after each page, in the order of the tags where they are, else in ours;
   `--pages`, `--where 'x y w h'`, `--layout` for columns kept by spaces. Pages count from 1 or by their labels, as in all our verbs.
2. **`--as markdown|html|json|csv`**: headings, lists and tables, from the same writer as 10963's *Save the text as…*.
3. **What could not be read is said** on the error output: *page 4: 212 letters have no meaning in this file*; status 3.
4. **`quorra find 'words' *.pdf`**: file, page, the line; with `--report=json` the box too. It is 10982's search over a folder.
5. `quorra-retrieve` keeps its answers for programs; its pages from 0 stay, said in its help.
6. **Window**: 10963.

**Systems.** On Windows the text is written as UTF-8 into pipes and files.

**Beneath.** `crates/pdf-model`'s reading of text, in the locked worker.

**Scope.** What is written is no PDF; 10963 says the rest.

**Size.** 2 rounds, 1 of them `find`.

**Left to the owner.** Nothing. The reading door for assistants is ADR 10987.

## Not chosen

- *Making `quorra-retrieve` do both*: its answers are a contract that programs read.
