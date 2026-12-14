# 2861 — An annotation selecting no appearance written drawing nothing, and veraPDF's #14 located

Lane 4, `round-2861` on `main` (`a107c2696`), two parts; ADRs 7093, 7094; `A2328`. Resumed after an
account limit stopped the first run, whose part 1 code was in the worktree.

**A2328, option c (ADR 7093).** An annotation whose appearance dictionary selects no stream is
written as what the window shows: nothing. That covers a subdictionary with no `/AS`, an `/AS`
naming no state it holds, and no `N` where the viewer constructs no mark for the subtype. It keeps
`/Contents`, popup and structure. Its `/AP` becomes `<< /N s >>`, with `s` an empty form over
`/Rect`. The unselected states, and any `/D` or `/R` beside a missing `N`, go under the new loss
`unselected-appearance`, and `xmpMM:History` names each annotation with what it held. Button
widgets are excluded (section 6.3.3). Both shipped profiles take the loss through
`normal-appearance-shape = discard`, since both promise what was shown, and nothing was. Q2328's
three witnesses were refused before; at 2b under both profiles all six outputs now pass veraPDF.

**Source #14 (ADR 7094).** veraPDF's 6.6.2.3.1-2 failure on `xmpMM:Ingredients` is veraPDF's
defect. Section 6.6.2.3 lets an extension schema describe a property the predefined `xmpMM`
schema lacks, typed as a `Bag` of a described structure. veraPDF registers the custom type in a
copy of xmpMM's predefined validator container. That copy keeps the original's array validators,
which look item types up in the original container. Hand edits of object 631, one change at a
time, showed it: field, value, count, Bag/Seq, case and type-namespace changes all still fail. A
single struct of the same type passes, and so does the same `Bag` in a non-predefined namespace.
ADR 7030's passing stream was never reached by veraPDF. Ours stays as it is.

**Tests.** `tests/archive/unselected_appearance.rs` (five; Table 166, Table 170 and §12.5.5 cited
verbatim). The first gate run failed four older tests. The predicate read a stream `/N` as a
subdictionary of states, since a stream's `as_dict` is its dictionary, so it now matches
`Object::Dictionary`. `an_appearance_dictionary_with_nothing_to_fall_back_to_is_refused`'s fixture
was fail-b's shape, so it gained a `/C` and keeps its refusal where a border is constructed.
**Ledger.** None `unreviewed` before or after; §12.5.5 and §12.5.2 gained `sites.rs`, §12.5.5 a test.
**Docs.** `pdf-a-mitigations.md`, `pdf-a-conversion-limits.md` §4.4, `pdfa-remedies.md`. **Teaching.**
`how-a-document-becomes-pdfa.md`: the whole walk and Stages 1-5 re-read whole and stamped; Stage 3
gained the new removal, the rest was still true.

**Gates.** `final.sh`, `pdf-archive-convert` and its 14 reverse dependencies: fmt, clippy, bins, windows, doc,
fuzz, audit_diff, archive_validator_corpus, archive_corpus 0; nextest 0 (3 529/3 529); conformance 100 on
the placeholder record alone, then rerun on this one.

**Left, in order.** Nothing of this brief. veraPDF's container copy is theirs to fix.
