# 7406 — A substitution keeps what a person acts on

Session 2900, an audit round. Status: **accepted**. Row: §14.9.3 (`implemented`).
Context: review 2325's Y06, re-confirmed by audit 2481; ADRs 0394 and 1381.

## The finding

`tree::elements` published no descendant of an element whose `/Alt` or `/E` substituted it. That
is right for text. It also hid a `Form`, `Link` or `Annot` below it. `viewer-core` counts that
element's annotation as named, so the widget was not offered as an unreached widget either, and a
field under a `P` or `Figure` carrying `/Alt` could be reached by no route on the bus.

## The decision

1. **An interactive descendant of a substituted element is published, as that element's child,
   after what the substitution says.** "Interactive" means the element names an annotation or a
   field's control (`tree::is_interactive`). §14.9.3 makes `/Alt` "a complete (or whole) word or
   phrase substitution for the current element": a description replaces what the content *says*,
   and it cannot replace a check box a person ticks. ADR 1381's rule is that nothing in §14.7 lets
   a reader withhold what the page lets a person do.
2. **The text between them stays unpublished.** The span the substitution spoke for is not
   spoken twice, and the released element's own children publish under it by the usual rules.
3. **An `Artifact` on the way still silences** (§14.8.4.8.7: a processor "should normally ignore"
   what descends from one). Only a chain of substitution cuts releases an element.
4. **Released elements come after the substituted element's own runs, in structure order.** They
   have no place among its content items, because that content is not published, so its `/K`
   interleaving cannot place them.

## The cost

A link inside a paragraph with `/Alt` publishes its own text under the paragraph that already
said the whole phrase, so that link text is heard twice. Leaving the link out was the other choice,
and it is worse.
