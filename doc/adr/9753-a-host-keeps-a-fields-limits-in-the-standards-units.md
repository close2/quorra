# 9753 — A host keeps a field's limits in the standard's units, and bounds what it allocates for them

Session 3224. Status: **accepted**. Answers review 3215 (A13, A15). Extends ADR 2816.
Clauses: ISO 32000-2 §12.7.5.3 (Table 231 bit 25, Table 232 `/MaxLen`).
Code: `FLAG_MAX_LEN` in `crates/viewer-ffi/src/form.rs`; `hosts/windows/Quorra.App/TextLimits.cs`; `CombBox`,
`TextControl` and `PasswordControl` in `hosts/windows/Quorra.App/Controls.cs`.

## Context

Table 232 gives `/MaxLen` as "The maximum length of the field's text, in characters", and ADR 2816 keeps zero as a limit
like any other. `quorra_field_limits` answered zero both for that and for a field that states no limit. The Windows
window gave the number to XAML, which reads zero as no limit and counts UTF-16 units, so `/MaxLen 4` took two
characters outside the Basic Multilingual Plane.

The same number is Table 231 bit 25's count of combs. The Windows window made four objects for each of them as the page
opened, in the process that is not confined, whatever number the file gave.

## Decision

1. **A flag, `QUORRA_FIELD_MAX_LEN`, says a limit is stated.** The function's two numbers stay as they were, so a caller
   that does not read the bit sees no change.
2. **The Windows window counts Unicode characters itself.** What a person puts in is cut to the room there is, and what
   was there stays, as in the GTK and Qt windows. A password control does not say where its caret is, so XAML's own
   limit is kept too, set in units for the text now held, and it refuses most characters before the cut has to.
3. **Combs are made only where the rectangle has a device pixel for each, and never more than 8192.** Elsewhere the text
   box is shown on its own. The question is asked again at each magnification. The field's own limit is not touched.
4. **The C library hands over the file's number.** What a number bounds in a caller is the caller's to decide, and the
   header says that it has to.

## Consequences

8192 is a choice, not a clause: it is wider than any display in device pixels. A page of many wide comb fields can still
ask for 8192 positions each; the number of fields on a page is not bounded here.
Text cut in a XAML text box loses that box's undo history, since the control offers no way to refuse part of an edit.
