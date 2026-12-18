# 8568 — The accessibility tree is gathered and built only once an assistive technology has attached

Session 3045. Status: **accepted**; corrects ADR 0214's "Publishing a page costs a lock and a clone
when nobody is listening". Context: review 2481's A07 (and 2388's Y04, its untagged case), `CLAUDE.md`
principle 2 ("Nothing eager").

## The cost that was paid for nobody

Every window ran `Reading::of` — `Query::AccessibilityTree`'s walk of the structure, the field tree for
unreached widgets, an untagged page's drawn text, the labels and geometry — and `tree::build_drawn`
whenever the page or viewport changed, from the first frame after launch, and stored the result for a
client that might come. `update_if_active` then told nobody. ADR 0214's sentence was measured before
places, cells, drawn text and widgets joined the answer.

## The decision

- `Bridge::publish_drawn` builds nothing and holds no tree while `Bridge::attended()` is false.
- The four windows (`quorra`, `quorra-gtk`, the confined GTK window, `quorra-qt`) gather no reading
  while unattended, and leave `spoken` as it was, so the first frame or drain after a client arrives
  finds the page unspoken and speaks it.
- A client's first arrival finds no tree: `request_initial_tree` answers `None`, which `accesskit_unix`
  takes as "not ready yet" (`AdapterState::Pending`), and the host's next publish is the full tree
  `update_if_active` hands it. The arrival calls the host's wake, so `quorra` publishes at once; the
  two toolkit windows publish at their next drain, at most `LISTEN_MILLIS` (two seconds) later, which
  is the price of nothing being built for nobody and is paid once per window.
- On a platform with no adapter nobody can attend, so nothing is built; the trace says so.

## Measured

`viewer-core --example accessibility_cost`, the stopwatch ADRs 0325 and 0394 used, measures the query
alone, which is the smaller part of what an unattended turn paid; the figures are in the round's
history record. After the change an unattended turn pays one atomic load.

Tests: `viewer-accessibility`'s `a_bridge_nobody_attended_builds_no_tree`, `viewer-gtk`'s confined
`no_reading_is_gathered_until_an_assistive_technology_attends`.
