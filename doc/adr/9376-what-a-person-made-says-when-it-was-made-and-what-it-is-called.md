# 9376 — What a person made says when it was made, and what it is called

Session 3147. Status: **accepted**. Context: ISO 32000-2 Table 166 (`/NM`, `/M`), Table 172
(`/CreationDate`), Annex O; ADRs 0196, 1160, 7989; review 2379 finding N07. Code:
`crates/pdf-model/src/view/writing.rs` (`write_additions`, `unique_name`, `Update::stamp_creation`).
Test: `pdf-model` `saving::what_a_person_made_says_when_it_was_made_and_what_it_is_called`.

## Context

ADR 0196 left Table 166's `/M` and Table 172's `/CreationDate` out because no part of the program
had a clock. ADR 1160 gave the save one, and `/M` was written from it; `/CreationDate` never was.
An annotation a person made carried `/M` alone, so the two dates could not tell "made" from
"changed" once a later session retyped it. It carried no `/NM` either, so Annex O's `comment`
fragment and a script's `getAnnot` could not reach it.

## Decision

On the save that first writes an annotation a person made (not one an import placed, ADR 7989):

- a markup annotation (Table 171) gets `/CreationDate` at the instant the host stated, the same
  instant written as its `/M`. The host states one instant, the save's; the annotation was made
  before it in the same sitting, and no earlier instant is known. A later retyping writes `/M`
  again and carries `/CreationDate` as it is.
- every such annotation gets `/NM` `annotation-<number>-<generation>`, from the object number it
  was allocated. No other object holds that number, so no other name this program makes collides
  with it. Where an annotation the page already shows, or one an import placed there, states the
  same text, the entry is left out: it is optional, and two holders would make both ambiguous.
  An annotation that states its own `/NM` keeps it.

## Consequences

Each annotation a person makes is a few dozen bytes longer. Where no host stated a time, nothing
dated is written, as before.
