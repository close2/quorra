# 7471 — An incomplete history entry is owed a removal, not a fence

Session 2908, an audit round. Status: **accepted**. Row:
`metadata/provenance-recorded-action-fields-four` (ISO 19005-4 section 6.7.5). Context: review
2320's L04; `doc/questions/A48`; A681; `doc/pdf-a-mitigations.md`'s entry for the row.

## What held

The row was `Because::TheFence(HISTORY_IS_WHAT_HAPPENED)` under every profile. `TheFence` tells an
operator they "ha[ve] been told the final answer". It held on main.

## What the evidence says

Section 6.7.5 requires every recorded action to state its `action` and its `when`. The fence's
reason is A48's line: completing an entry writes a provenance nobody has. That rules out completion
only. **Removing the incomplete entry invents nothing.** It is a loss, `metadata-property`, of the
kind the converter already takes for an extension schema container that misses a field the file
states nowhere (`extension_container.rs`). The catalogue entry already lists that `discard` as
available. Laying the packet out on an appended page and writing a fresh one (ADR 2676) is a second,
heavier route, and it invents nothing either. So a remedy exists, and the fence is the wrong answer.

## The decision

The row is now `Because::NotBuiltYet(HISTORY_ENTRY_NOT_CUT_YET)`: the refusal names the removal as
the remedy owed and says it is not built. The two profiles' deliberate `stop` stays. It is their
argued preference for an incomplete record over none, and that is a profile's choice to make.

**Owed, next.** The build is a packet editor in the converter's chain: `pdf_model::xmp::remove_items`
on `xmpMM:History` at the positions `recorded_action_fields` faults, read back, each removed entry
named in the report and in the conversion's own `converted` history entry. It is answered
`Answer::Loses(Loss::MetadataProperty, ...)` where a profile's `discard` grants it. It threads
through `prepare.rs`'s `Edited` chain, `rewrite.rs`'s packet writer and counts, and `lib.rs`'s
removed list. That is the converter's shared spine, so it was not started beside lane 4's open round.
