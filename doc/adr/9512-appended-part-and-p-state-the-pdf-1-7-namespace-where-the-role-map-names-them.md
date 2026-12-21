# 9512 — The appended `Part` and `P` state the PDF 1.7 namespace where the root's role map names them

Status: accepted. Session 3164. Review 2370 finding T10. Clauses: ISO 32000-2 §14.7.3, §14.7.4.2, §14.8.6.1,
§14.8.6.2, Table 354. Builds on ADRs 1163, 5649, 5678.

## Context

A page this conversion appends to a tagged document is described by one `Part` per preserved object holding
one `P` per line (`tagged.rs`, ADR 1163). Outside a `Document` stating a namespace they stated no `/NS`, so the
root's `/RoleMap` applied to them, and §14.7.3 makes that bind "even if the original name is one of the
standard types". A producer mapping `/P /Span` had the appended lines read as spans.

## Decision

**Where the root's `/RoleMap` names `Part` or `P`, the appended elements state an explicit namespace: a new
namespace dictionary for `http://iso.org/pdf/ssn`, the PDF 1.7 namespace §14.8.6.1 makes the default, listed in
the root's `/Namespaces`.** §14.8.6.2 maps an element in an explicit namespace by that namespace's `/RoleMapNS`,
and the dictionary written states none, so they read as `Part` and `P`; the producer's own elements are still
read through the producer's map. The namespace is the one they were already in, so Annex L stays the rule they
do not answer to, as before. A root whose map names neither keeps the shape it had: no `/NS`, no dictionary.

**Where the one `Document` the elements go inside states a namespace whose `/RoleMapNS` maps `Part` or `P`, the
page is refused by name.** Stating another namespace would put them in one the `Document` is not in, and the
producer's dictionary is not this edit's to rewrite.

**What is lost.** Nothing: one dictionary and one array member are added; every producer's object is as written
but the root, whose `/Namespaces` is written inline with the producer's members first.

Test: `pdf-archive-convert`'s `a_page_appended_under_a_role_map_of_standard_names_keeps_its_part_and_p`, which
read `Span` for the appended lines before.
