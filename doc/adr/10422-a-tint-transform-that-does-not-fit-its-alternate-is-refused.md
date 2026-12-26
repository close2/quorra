# 10422 — A tint transform that does not fit its alternate space is refused, and a refused `Separation` is drawn by its tint

Status: accepted. Session 3376. Finding 2333-K04. ISO 32000-2 §8.6.6.4 and §8.6.6.5.

Code: `crates/pdf-colour/src/colour/separation.rs` (`ColourSpace::standing_in_for`), `Refused::TintOutputs`
(`crates/pdf-colour/src/refusal.rs`), `Function::darkness_of_a_tint` (`crates/pdf-colour/src/function.rs`), `set_colour_space`
(`crates/pdf-model/src/content/colour.rs`).

## Context

A tint transform "shall return the corresponding colour component values", whose number depends on the alternate space. One that returned
two numbers for a `DeviceRGB` alternate had the third filled in, and one that returned four for it had the fourth dropped. Either way the
page showed a colour the file does not state, and was complete.

Refusing the space brought out a second fault. A refused space was drawn as `DeviceGray`, in which 1.0 is white. A tint of 1.0 is the
darkest a `Separation` has, so text in a spot colour at full strength vanished from the page.

## Decision

**The space is refused**, by the name of what is wrong with it, and the page is incomplete.

**A refused `Separation` is drawn as the grey `1 − tint`.** The standard names no space for this, so the grey is a choice. Its direction
is the clause's own. It holds for every refusal of a `Separation`, whatever was wrong with the space.

## What it costs

- A refused `DeviceN` still reads its first tint as a `DeviceGray` value, so full strength is white there. Which of several tints would
  say how dark the mark is has no answer in the clause.
