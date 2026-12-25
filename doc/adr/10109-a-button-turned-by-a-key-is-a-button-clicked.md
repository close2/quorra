# 10109 — A button turned by a key is a button clicked

Status: accepted. Session 3301. Review 3298's C03, C04 and C09. Clauses: ISO 32000-2 §12.5.6.19, §12.7.5.2.3, §12.7.5.2.4, Table 229 bit 26.
Amends ADR 10053.
Code: `crates/viewer-host/src/form.rs` (`turned`, `next_button`), `keys.rs`; the control handlers of `viewer-gtk`, `viewer-qt` and `viewer-ffi`.

## Context

Space and the arrows sent the new value of a check box or a radio button and stopped there, and so did a toolkit's control placed over the
widget. The widget's action never ran, which is where a form shows the fields that depend on the box. The focus stayed on the button the
arrow had left. In a set whose buttons turn on in unison, an arrow could reach the selected button's twin, which is on already, and go no
further.

## Decision

- **Turning a button is one edit, the value and the activation** (ADRs 10147, 10108), made in one function for every window and the C interface.
  A click on the page is still a press and a release, which activates by itself, so nothing is activated twice.
- The activation takes the focus, so it follows the arrow.
- **An arrow goes on to the first button that is off**, round the ends of the set. It starts from the focused button where that one is on,
  since of several twins it is where the person stands.
- An arrow that finds every button on, or one button alone, does nothing.

A selected button that may not be turned off answers Space with the reason and runs no action, as it did.

## What shows it

`crates/viewer-host/tests/field_keys.rs`.
