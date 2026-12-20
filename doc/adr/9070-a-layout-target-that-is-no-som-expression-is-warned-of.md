# 9070 — A layout target that is no SOM expression is warned of, and the layout goes on

Session 3109. Status: **accepted**. Supersedes one entry of ADR 8253's "Declined by name": text that is no
expression of chapter 3's grammar (page 227's `som(...)` among it), where a layout target states it. The other
constructions that ADR declines are unchanged.

## What the pages state

- XFA 3.3 page 361: a break target that does not begin with `#` "is evaluated as a SOM expression", and under
  *Error Condition: Invalid break target*: "A conforming template must not supply a target specification for
  the breakBefore element that does not resolve to exactly one pageArea or contentArea. However it is
  anticipated that layout processors will encounter some templates that are not conforming in this way. It is
  recommended that in such a case the layout processor emit a warning and go to the next available pageArea or
  contentArea."
- Page 366 says the same of the `overflow` element's target, under the same heading.
- Page 323, *Warning: Invalid Leader/Trailer Target*: "If a leader or trailer target is not valid (for example
  if it does not exist or is not an appropriate object), the layout processor issues a warning message and
  continues processing without laying down the leader or trailer."
- Page 633: the deprecated `break` element's `beforeTarget` holds a `#` and an XML ID. Page
  227's `#som(expression)` belongs to `usehref`, and no page gives a break target that form.

## Decision

**What the text fixes.** Text the grammar does not read (`Construct::NotSom`: a call such as `som(...)`, a
space, a quote) names nothing, so it resolves to no area and no subform: it is the template error those three
pages name, and it goes down their path. A break or overflow target is warned of under page 361 or 366 and the
next content area or page is taken; a leader or trailer is warned of under page 323 and not laid down. A
warning holds no generated page back. A construction of the grammar the layout does not follow (`..`, `[*]`,
predicates, `[+n]`, another DOM's shortcut, a `proto` step, a property, the bound) may name a valid target, so
it stays declined by name.

**Not taken.** Reading `som(X)` as `X` would follow `usehref`'s syntax where the target's own text does not ask
for it; the pages give it no meaning there, and guessing one would be matching a producer, not the standard.

## Census

Linked corpus 27 → 28 generated whole: `xfa_bug1718735` (1602 commands), whose root subform states
`<break before="pageArea" beforeTarget="som(#pageArea)">`; it is warned of and the first page area is taken.
Page one, rendered and looked at whole, is the N-400's first page as its producer laid it out. The corpus is
unchanged (4 of 7); its one existing break-target warning gains the new wording.
