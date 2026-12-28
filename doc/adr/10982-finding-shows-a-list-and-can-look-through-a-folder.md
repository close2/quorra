# 10982 — Finding shows a list, and can look through a folder

Status: proposed, with `doc/questions/Q2948` for the owner's word on the plan. Session 3461. Clauses: ISO 32000-2 §O.2.2. Keys in square brackets are rows of `doc/products/selling-features-sources.md`.

## Context

**In the products.** The find bar has whole words and capitals; a larger window lists all finds with their words, in this file or a folder, in
comments or bookmarks [F-manual, T-folder]; Power PDF finds similar words and patterns and can prepare an index [T-folder]; SumatraPDF takes regular
expressions over folders [S-find]. It goes wrong when a folder holds scans: nothing is found, and nobody is told.

**In special tools.** sioyek searches one chapter or a range of pages [Z-sioyek].

**In ours.** Finding without regard to capitals, over divided words, forwards and back, a page at a time (`crates/viewer-core/src/select.rs:545`,
`crates/viewer-core/src/search.rs`, `crates/viewer-host/src/finding.rs:15`). No options and no list.

## Decision

Yes.

1. The bar gets **whole words**, **same capitals** and **pattern**, and a number: 3 of 41, counting on while pages are read.
2. **List** opens the finds by page with the words around them. Highlight all, or mark them for redaction (ADR 10955).
3. **In a folder…** opens a tab with a tree: file, page, line. It goes through the files at low priority in confined workers and shows finds as they
   come; a click opens the place.
4. Its last line says what could not be searched: files with a password, pages that are only pictures.
5. No index. If somebody searches the same folder daily, the system's own search is the place, and we can give it the text.

**By system.** The system's search: a filter on Windows, an importer on macOS, extractors on the Linux desktops; each its own small work, with 3462.

**Beneath the window.** The page readback is there. For a folder, a pool of workers without the drawing part.

**Scope.** None of `CLAUDE.md` needs to change.

**Size.** Bar and list two, folder three.

**In charge.** This ADR for finding, in a document and in a folder; ADR 10806 for replacing; ADR 11075 for the command.

## Not chosen

- An index of our own: a large copy of private files that somebody must keep and delete.
- Finding by meaning with a model.
