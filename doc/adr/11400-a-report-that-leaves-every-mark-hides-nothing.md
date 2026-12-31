# 11400 — A report that leaves every mark hides nothing

Status: accepted, 2026-12-30. Clauses: ISO 32000-2 §7.8.2, §9.3.8, §11.6.2, §11.6.3, §11.7.4. Takes the place of [11395](11395-a-mark-is-the-same-where-the-same-shape-lands-with-the-same-paint.md), point 8.
Code: `hides_something` and `leaves_every_mark` in `crates/pdf-difference/src/look.rs`.

## Context

Any report of the interpreter made a page *cannot say*. A stray operator is one, and it takes nothing from the page.

## Decision

A report does no harm to the answer where **both** hold:

1. **Every mark the file states is among the marks**, with its shape, place, colour and blend mode. These are: glyphs that should knock one another out, an object painted in two parts, an overprinting group not built, a blend mode nobody knows, a form field's look drawn from its value, and an
   operator or operand that asks for nothing.
2. **Both versions make the same reports.** Where one does and the other does not, something changed that is not among the marks.

Everything else stays *cannot say*, a report added later as well, until somebody judges it. So do a colour space, a mask, a group's blending space and a page without a usable size: another in its place would look the same here and different elsewhere.
