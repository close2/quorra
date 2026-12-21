# 9547 — A value with no picture takes its locale's, and null and zero have theirs

Session 3177. Status: **accepted**, built in `crates/xfa-form/src/layout.rs` (`displayed_by_default`,
`null_displayed`), `picture.rs` and `picture/format.rs`. Context:
review 3169's X11 and X18; XFA 3.3 pages 157–158, 164–165, 493 and 1184–1185.

Rule 4 (page 165) displays a value whose field states no format picture by the prevailing locale's defaults: a date
and a time in their default pictures, a date-time as both joined by a T, a decimal or a float with the locale's
radix. Page 157 sends a value its picture is unsuitable for to the same defaults. Choices, each where the text leaves
one:

- **A number takes the radix alone.** Page 493's account of `numericEdit` has the default show separators; Rule 4 has
  the radix. Rule 4 speaks for every container and is the localisation chapter's own rule, so it is followed.
- **An English locale needs no packet.** Page 158 calls the root locale "essentially US English", so its radix is a
  full stop where the form carries no `localeSet`. Any other default the form does not state is declined by name and
  the value shown in canonical form; no locale database of our own is consulted for a form that names a foreign one.
- **Null.** A field holding no value is asked for its picture's null clause (page 1184) before it is left empty. An
  alternative of another category is not asked, so one this reader does not read declines nothing for an absent value.
  An empty string and an absent value are both null here, as the merge already holds them.
- **Zero.** A zero clause is for the value zero, not one spelling of it: `0.00` is handed to it as `0`.

A typed value a `draw` holds is left as written: Rule 4 is about data shown, and a `draw`'s content is the producer's.
