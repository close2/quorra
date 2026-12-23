# Review 3247 — Train S, read as changes

2026-12-23. A read-only audit of the first two rounds of train S before they land: round 3233 (`4ca297248`, ADRs 9813 to 9818,
a named loss is a warning and four answers of the converter) and round 3227 (`4c5c290ea`, ADRs 9765 to 9772, the panels show the
document in front and a search ends). It was worked in the worktree `pdf-viewer-audit3247`. Nothing was built or run; every
finding rests on the code read, and each names the test a fix round writes first.

Findings: [findings.json](3247-train-s-read-as-changes-audit/findings.json). **0 high, 2 medium, 4 low.**

| id | severity | what | new with |
|---|---|---|---|
| 3247-C01 | medium | `quorra`, continuous layouts: a word found at a page's top turns the page back, and "next" finds it again for ever | 3227 |
| 3247-C02 | medium | Qt and GTK: no outline on leaving full screen, though the document asks for it | 3227 in Qt; older in GTK |
| 3247-C03 | low | the files panel keeps another page's file after an undo and a page turn | 3227 |
| 3247-C04 | low | confined GTK and Windows: the outline loses its place on turns to pages with files | 3227 |
| 3247-C05 | low | a walk cut at its bound is written in the history as "no page reaches one" | 3233 |
| 3247-C06 | low | a font that leaves with its photographed page still costs `unshown-damaged-program` | 3233 |

**Nothing holds train S.** C01 is the one to fix first: a reader meets it with an ordinary file.

## The questions, answered

1. **A loss taken and not said, or said and not taken.** The losses round 3233 adds reach the report, the history and the exit
   code in the paths read. Two edges fail: C05 says something untrue, C06 names a loss that costs nothing.
2. **Callers of the exit code.** No caller read takes a warning for a failure or the reverse.
3. **Conformance and drawing of the output.** Nothing found: the default colour space keeps the colours where the profile may move,
   and the replaced profile is said. This was read and not run through a validator.
4. **Panels after a document is closed, replaced or switched.** The sequences walked by hand end right: a parked search resumes or
   is dropped with its document, and no answer fills another document's list. C03 is the one stale list, and an undo makes it.
5. **The same in each host.** C02 (Qt and GTK against `quorra` and the C library) and C04 (confined GTK and Windows against the
   in-process windows).
6. **The wire.** Version, tags and field order agree between the two halves, and so do the C and C# constants.
7. **A hostile file.** The bounds read are stated, C05 apart. Comparing layers walks every group of `/Order` at each command, which
   is linear. A clean file pays nothing new on the launch path that the reading could see; no count was taken.
8. **Automatic merges.** None seen that is clean and wrong, in the functions both rounds and the earlier trains touched.
9. **Tests and words.** The tests read would fail without their fixes. Words that are not so: the exception in C01, and
   `reaching.rs`'s comment in C05.

## Looked wrong, and holds

- A document with `/View /H` that opens "in the whole window": that rule answers no there, so the opening panel is right.
- `quorra`'s search loop looks endless while a page is unread; the wait for the read guards it.
- A window closed or switched behind a page turn: the order of the two events is kept, and the panels follow the document in front.
- The warning for a signed source, and the drawing under `DefaultRGB` and `DefaultCMYK`.

## Not settled

- C06 was followed by reading only, across four files; its test comes before its fix.
- Whether the confined GTK window shares C02.
- `(en\255US)` is joined to `enUS`: the literal reading of the owner's A2645, and unlikely in a real file. Not filed.
- A loss may be named twice in the window's text. Not filed: it is true both times.

## Fix groups, in order

| group | findings | owns |
|---|---|---|
| F1 | C01 | `crates/viewer-ui/src/bin/quorra/find.rs` and its tests |
| F2 | C02 | `viewer-qt/src/host/presentation.rs`, `viewer-gtk/src/host/{window,presentation}.rs`, their opening-panel tests |
| F3 | C03 | `viewer-core/src/viewer/{navigation,editing}.rs` and `tests/the_files_of_the_page_in_view.rs` |
| F4 | C04 | `viewer-gtk/src/confined.rs`, `confined/panels.rs`, `viewer-ffi/src/window/{owed,shown}.rs` and header, `hosts/windows/Quorra.App/Panels.cs` |
| F5 | C05, C06 | `pdf-archive-convert/src/{drawn_twice,unshown_programs,prepare}.rs`, `fenced/reaching.rs` and tests |

No two groups share a file, so they can run beside each other. F1 stays apart from F3 only if C01 is fixed in the window and not in
the core.

## What was read, and what was not

Read whole: ADRs 9765 to 9772 and 9813 to 9818, both records, every source diff of both rounds, round 3233's new modules and six
new test files, and the functions around round 3227's changes in the core and the hosts. The shipped profiles' diffs were read,
some of their longer lines only in part.

Not read: the teaching, documentation and `quorra.h` diffs; round 3233's small changes to older tests; round 3227's C programs,
header tests and `collection_initial_document`; `the_layers_say…` only in part. No subagent was used.
