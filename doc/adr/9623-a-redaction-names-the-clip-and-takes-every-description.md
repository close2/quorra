# 9623 — A redaction names the clip, and takes every description it can

Status: accepted. Session 3191. Review 3185 findings K05, K06, K07. Clauses: ISO 32000-2 §7.3.8.1, §12.5.6.18,
§12.5.6.23, §12.6.2, §12.6.4.14, §14.7.2, §14.7.6.2, §14.8.5.6, §14.8.5.7. Builds on ADRs 3925, 9385, 9386.

## Decision

**A `Screen` annotation's payload is the rendition its action plays.** The walk began at the action, whose `/AN` names
the annotation, whose `/P` names the page: every page and font was reported as the clip still written. It now begins at
the `/R` of the action and of each rendition action its `/Next` leads to.

**An element's attribute objects are read as Table 355 writes them.** The array may be an object of its own, and an
attribute object may be a stream. A stream that held a description is written back as a dictionary without it, because
a stream is never direct. Its data goes too, and the report says so: no clause gives that data a meaning, so nothing
shows that it does not repeat the description.

**The new element a split writes loses them as well.** It was given the producer's `/A` whole.

**A description the class map gives is named and kept.** Its attribute objects belong to every element of the class, so
taking the entry out would change elements the region does not reach.

**A sentence the report prints holds no run of spaces.** Two literals were joined without their continuation. A third
run was in every place named from the catalog, whose path began with a space. The redaction tests hold every warning
and departure to it.

Tests: four in `redaction_leaves_no_trace.rs`, and the check of every sentence in its helper.
