# What each tool still owes before it is finished

By round 3462, 2026-12-28. *Fault* is something wrong today, *gap* something a person will look for, *open* what our own lists and refusals name. An item with no
ADR behind it is in the file named.

## Faults, to be put right whatever is decided

| Tool | Fault | Where |
|---|---|---|
| `split` | each piece carries fonts of a form it does not have: 1.5 MB for one page | ADR 11059 |
| `split` | everything is worked out again for each piece; 7903 lines of warnings | ADR 11059 |
| `split`, `pages`, `merge` | a file cut short is mended and nobody is told, status 0 (all three run; `render` and `optimize` said something, with 3) | ADR 11065 |
| `quorra-retrieve` | pages from 0, where all other programs count from 1; status 0 for a file that fails the check | ADRs 11075, 11055 |

## `quorra-transform`

- **Gaps**: many files (11051), steps kept in a file (11050), pictures made coarser and an account of the room (11056), fields of one name (11058), page changes
  that only the library has (11060, 11064), details (11062), a password asked for and taken off (11063), help, completion and progress (11066).
- **Open**, `doc/todo/57`: a password for each input; what a piece does not carry of metadata, threads, collection, permissions, requirements; a process
  limit off Unix and the 4 GiB ceiling; redacted, archived and linearised files read by foreign readers in the gates.
- **Refused as not built**: `downsample=`; two shapes of page trees (`crates/pdf-transform/src/page_tree.rs`).

## The archive converter

- **Gaps**: the losses before saving (11053), the pages that change (11054). No new mitigation is proposed here.
- **Open**: `grep -rl NotBuiltYet crates/pdf-archive-convert/src` names the modules with a refusal that says *not built yet*, and
  `quorra-transform archive --remedy-sites --to 2b` counts them. `doc/todo/72` §4 has the groups of veraPDF's corpus still refused.
- **Open**: Parts 1 and 3 are no targets, since their texts are not held. A receiver who asks for Part 1 or 3 is turned away; every product read here writes them.

## The check

- **Gaps**: a name, plain words, many files, the file's own claim, a status (11055), a place in the window (10970). Accessibility answered only inside our writers.

## `quorra-print`

- **Gaps**: names listed, odd, even, backwards, mono, turning, a typed size, the document's own wishes (11067); lists and one job (11068); booklet and poster (11061);
  Linux and macOS (11069).
- **Open**: the later phase its own refusal names, straight to a network printer and to a queue in the printer's language (`options.rs:281`).

## The document as a folder

- **Gaps**: nobody can find it (11070); order by name, saving over an attachment, older states (11071).
- **Open**, `doc/todo/58`: the KDE plugin is installed by nothing and the place of its worker is undecided; one folder at a time there; never opened by hand in
  Dolphin; an inserted page's fields, bookmarks and layers are not joined; a portfolio is a flat list; the cost of long documents. Windows: no password.

## The C interface

- **Gaps**: the tools (11074), a version number, a guide.

## All

No packages, manual pages, menu entries, small pictures (10989, 11066, 11072, 11073).

## The lists that are done

`doc/todo/66`, `79` and `81` keep nothing that a person would miss: of the first, one mechanism for metadata; of the last, one reading of a clause and the table of
losses that stay.
