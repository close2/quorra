# 8910 — A field's rich text travels with its value in FDF and XFDF, where it is still the value's

Session 3089. Status: **accepted, built** (`pdf-model`'s `submission.rs`: `stated_rich`, `Entry::rich`,
`Node::rich`, `without_declaration`). Review 2343 finding C06; ADRs 1635 (the layout's comparison of a
rich text string with the value), 1648 (the XFDF importer's `<value-richtext>`), 2979 (`/RV` is local to
the terminal field), 7695 (Table 246's `/Encoding` does not reach `/RV`).

## The decision

A submitted or exported field writes Table 228's `/RV` beside its `/V`: in FDF as Table 249's `/RV`, a
text string, and in XFDF as a `<value-richtext>` after the single `<value>`, under XFDF 3.0's content
model `(value? & value-richtext?)`. Importing either replaces the target's `/RV` (§12.7.8.3.2's
replacing sentence; XFDF 3.0 page 31), and both importers already read it, so the export closes a loss
that ran one way.

It travels only where three things hold, and each one that fails is said in `owed`:

- the field states `/RV` as Table 228's text string or text stream;
- it is well formed: `rich_text::well_formed_characters` answers, without a malformed repair. XFDF
  carries the markup as elements, so a string whose reading repaired it would make the XFDF ill formed,
  or would be a guess;
- its characters are the value's, by `rich_text::same_characters`, which is the comparison the layout
  makes (ADR 1635). Table 231 bit 26 makes the rich text string the value's formatted text, and a
  person's edit replaces `/V` and leaves the file's `/RV` behind. Sending that `/RV` would replace the
  target's formatting with formatting of text the field no longer holds.

The XFDF spelling leaves out a leading XML declaration. XML 1.0 section 2.8 allows one only at the start
of a document, and the `<value-richtext>` is in the middle of the XFDF. The FDF string keeps it, because
there it is the string as the field stated it.

## Rejected

- **Sending `/RV` whenever it is stated.** Simpler, but it is how an edited field's old formatting
  would overwrite the target's.
- **Composing a rich text string for an edited value** (plain text under the field's `/DS`). That is a
  string no producer wrote, and §12.7.8.3.2 replaces only the entries the FDF field states. Leaving
  `/RV` out leaves the target's own `/RV` to be judged against the new value by the layout, which is
  what ADR 1635 already does.
