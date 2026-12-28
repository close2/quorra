# 10835 — Sums are set by pointing at the fields, and the order of keys by clicking through them

Status: accepted (`doc/questions/A2948`); built in stage 10. Session 3459. Clauses: ISO 32000-2 §12.5.1, §12.6.3, §12.7.3 (`/CO`), §7.7.3.3 (`/Tabs`). Stands on 10834.

## Context

**Elsewhere.** Field properties, *Calculate*: *value is the* sum, average or the like, *Pick* opens a list of names; or a short formula; or a script.
An order of calculation in a list with *Up* and *Down* [A-calc]. PDF-XChange: *value calculation*, the fields in a dialogue [X-calc]. Tab order: by
structure, row, column, by hand; numbers on the fields; dragging in a list [A-tab] [X-tab].

**How it goes wrong.** A person tabs through in the design view and it is right, sends the form, and it is not [U-tab]. The names in the list mean
nothing after an hour.

**Better in a specialised tool.** A spreadsheet: `=`, then one clicks the cells. No PDF program was found that does it.

**Ours.** The order of calculation and of keys is obeyed; the scripts such forms carry run at the level a reader sets, off by default. So a form built
here with a script **does not add up here** unless a person allows it.

## Decision

1. **Hold a field, type `=`**: the field shows its formula, a click on another field puts it in, dragging round several gives `sum(…)`. `+ - * /`,
   brackets, `sum`, `min`, `max`, `average`. The fields that take part light up, each in a colour, as in a spreadsheet.
2. **It is written as the scripts every reader knows for these cases** (the simple calculation and the short formula in the form Acrobat writes them),
   so it works elsewhere; and we recognise exactly those forms without running a script, so it works here at every level. Any other script stays a
   script.
3. **The order of calculation** follows from the formulas; `/CO` is written from it. A circle is refused with the two fields shown.
4. **The order of keys**: *by rows* is the default, computed anew while the form is built and then **written out in the order of the page's
   annotations and as `/Tabs`**, so every reader finds the same. *Set the order* shows numbers; one clicks the fields in the order wanted, from any
   field on.
5. *Try it* (10834) uses the same code a reader uses, so what one tries is what one gets.

**Systems.** None.

**Beneath.** Reading the simple scripts as formulas is worth having for **filling** alone (3461). **Size:** 3 rounds.

**Scope.** Writing a script: `CLAUDE.md` speaks of running them, not of writing. ISO 21757-1 defines the names used. Say it in the same sentence as
10834.

**Answered** (`doc/questions/A2948`). Only in the few forms every reader knows.

## Not chosen

*An editor for scripts*: for the few, and a text file does it. *A list with Up and Down*: clicking through is faster and shows it.
