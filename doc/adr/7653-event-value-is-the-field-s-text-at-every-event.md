# 7653 — `event.value` is the field's text at every event, and `Field.value` answers the number

Session 2931. Status: **accepted**. States as a choice what ADR 1591's event installation already
built — `event.value` handed as text at every event — and which no ADR had argued. Answers review
2336's S04, the other way from the fix it proposed.
Context: ISO 32000-2 §12.6.3 (Table 199); Adobe's *JavaScript for Acrobat API Reference* at
`ab3b42a7` (A193 answer 7), "event properties" (`value`) and "Field properties" (`value`); ADR 1603;
`CLAUDE.md` principle 5.
Code: `crates/pdf-script/src/engine/bridge.rs` (`begin`, `read_event`), unchanged.
Tests: `crates/pdf-script/tests/event_value.rs`.

## 1. The disagreement

`Field.value` of a text or combo-box field answers a number where its text is one (ADR 1603), and
`event.value` of the same field answers the text, so `event.value = event.value + 1` on `"5"` makes
`"51"`. Review 2336 filed the two halves of one realm disagreeing.

## 2. What the sources say

The standard says nothing of the language's types at a trigger. The reference gives `value` the type
"Various" and a meaning per event — at Field/Validate "the value that the field contains when it is
committed", at Field/Keystroke "the text in the text field before the keystroke is applied" — and
states no conversion rule. So the type is a choice, and the evidence that bears on it is what
producers' scripts assume.

## 3. The evidence, and the choice

The round built the other reading first — `event.value` typed as `Field.value` at validate,
calculate, format, focus and blur — and the script census (`script_corpus`, held documents) then
threw four more times than on `main`, in two documents, each a string method called on
`event.value`:

- `PDFBOX-4323-0.pdf`, three validate scripts of a government form: `var myString = event.value; …
  var numDigits = myString.length;` and then the characters one by one — a digit-count check its
  authors dated and amended, so run and corrected in the viewer they wrote for.
- `PDFBOX-1592-0.pdf`, a format script that Adobe's own form designer writes:
  `event.value = FCNumber_Format(event.value)`, its helper calling a string method on the value.

Both work only where `event.value` is text at Format and Validate, and the second is the reference's
own vendor's code. So `event.value` stays the field's text at every event, and the realm's two
halves differ deliberately: a script that wants the number asks `Field.value`, as the reference's
Field/Calculate example does (`event.value = f.value * 1.0725`), and `AFMakeNumber` reads text.
The tests pin text at format, validate, calculate, focus and keystroke, and a read that writes
nothing hands nothing back.

## 4. Reopening

This reading is evidence about the producer's viewer, not a clause. A corpus document whose script
depends on a number in `event.value` at one of these events reopens it, for that event.
