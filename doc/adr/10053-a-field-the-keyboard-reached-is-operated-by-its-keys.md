# 10053 — A field the keyboard reached is operated by its keys

Status: accepted. Session 3289. Review 2375's F04. Clauses: ISO 32000-2 §12.5.1, §12.7.5.2, §12.7.5.4, Table 233 bit 27.
Extends ADRs 1357 and 1786.
Code: `crates/viewer-host/src/form.rs` (`pressed`, `Pressed`), `keys.rs` (`Decided`).

## Context

Tab reaches every field, and only a push button could then be used. A check box, a radio set and a choice field needed a mouse.

## Decision

The standard gives the tab key to the reaching and names no key for the using, so the keys are this program's choice. They are the ones
both toolkits give the same controls:

| field | key | what it does |
|---|---|---|
| push button | Space, Enter | presses it |
| check box, radio button | Space | turns it, as a click does |
| radio set | an arrow | selects the next button, round the ends |
| choice field | up, down | selects the next option, held at the ends; a list that takes several is shown instead, because an arrow would drop what was chosen |
| choice field | Space | shows the options |

**One function decides, for every window and for the C interface.** It is asked before the key table, and answers nothing where the focus is on
no field that the key operates, so Space still turns the page and an arrow still scrolls it. A read-only field is reached and not operated.
Where a toolkit's own control stands over the field, the toolkit's keys are the control's.

## What shows it

`crates/viewer-host/tests/field_keys.rs`; `window/headless/typing_and_its_field.rs` in `viewer-ui`.
