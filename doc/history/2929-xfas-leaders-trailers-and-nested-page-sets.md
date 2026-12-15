# 2929 — XFA's leaders and trailers, and nested page sets

2026-12-15, `pdf-viewer-lane7`, branch `round-2929` on `main` `bebe14b82`. ADR 7637; ADRs 7638 to 7644 and
Q2430 are unused.

- **Instances** (`xfa_form::layout::leaders`, new): `Template` reads a `proto`'s containers after the form's,
  out of every walk of it (`container_count`, `dynamic`, `calculating`, the merge); `Template::subform_by_id`;
  the layout's own Form DOM nodes for each leader (page 339's `initial`, page 182's defaults), handed out as
  `layout::Source::Laid`.
- **Breaks** (pages 314–316): the leader ends the stretch before the break, the trailer begins the next, both
  laid down where the break does not move; a start break with a leader starts at page 288's first content area.
- **Bookends** (317–318): the subform's first and last content, in the galley, so a split brackets it.
- **Overflow** (318–325): a trailer after each cut through a subform, its space reserved before the cut
  (Example 8.40), a leader before the rest; lists spent to each `occur` maximum (none stated: unlimited, Example
  8.46), counted per asserting subform, inherited, stopped by an empty assertion.
- **Nested page sets** (309–311): `Pager` is a tree; an ordered set nested in an ordered one by its occurrences
  (Example 8.31), a qualified one entered by a break that terminates the set left (Example 8.32).
- **Template**: `Break::leader`/`trailer` replace `leader_or_trailer`; `Paging::bookend`, `overflow` (`Leaders`)
  and `overflow_target` replace `leaders`; `Occur::stated`.
- **Declined by name**: a SOM leader (322), a subform set as leader (625), an overflow target (791), a bookend
  within itself, a qualified set in an ordered one (310). Warned: a missing or non-subform leader (323).
- **Changed by page**: `what_pagination_does_not_place_is_declined_by_name` no longer lists the overflow leader
  (now warned as missing) or the nested set (now entered); it adds a SOM leader and an overflow target.
- **Tests**: ten in `layout/tests/leaders.rs` (Examples 8.36–8.43, 8.45, 8.46), three in `page_sets.rs`
  (Examples 8.31, 8.32, page 310's forbidden nesting). Calibrated: no reservation fails six (8.39–8.43, 8.46);
  no inheritance fails 8.45.
- **Docs**: ADR 7637 (one leader a cut, the innermost subform's; an unstated `occur` unlimited; a break no
  overflow; the left edge; the start break with a leader; sixteen reservations; no refit of a page broken within
  itself; no padding across sets); `doc/todo/78` §4b; the module comments.
- **Left**: `orphans` and `widows` (291); tables (327); adhesion through a subform set (357).

**Gates.** `final.sh` (`-p` xfa-form and its 32 reverse dependencies; fuzz added, public types changed; pdf-model
is not edited, so its `--profile gates` walks are not owed), stamps equal at start and end: fmt 0, clippy 0, bins 0,
Windows lint 0, nextest 0 (9428 run, 9428 passed; audit-diff: 0 failed, 0 expected), doc 0, fuzz 0, conf 100 (this
paragraph's placeholder alone: 539 of 540 passed). A first run had also failed conf's default census on six unmarked
defaults; marked, then the whole script ran again. This paragraph written, conf rerun on the final source: conf 0.
