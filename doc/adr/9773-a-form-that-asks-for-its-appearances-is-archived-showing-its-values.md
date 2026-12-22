# 9773 — A form that asks for its appearances is archived showing its values

Status: accepted and **built**. Supersedes ADR 1257 section 2's second bullet, *Provides none*; the
rest of ADR 1257 stands.
Context: `crates/pdf-archive-convert/src/prepare/annotations_and_attachments.rs`
(`prepare_field_appearances`, `lay_out_stored_values`), `src/prepare/value_saves.rs`, `crates/pdf-model/src/appearance.rs`
(`for_widget_in`, `regenerates`), finding 3219-C01.
Clauses: ISO 32000-2 §12.7.3 (Table 224), §12.7.2, §12.7.4.3, §12.5.5 (Table 170), §12.5.2
(Table 166's `/AS`); ISO 19005-2 section 6.4.1; ISO 19005-4 section 6.4.1.

## 1. What was wrong

ADR 1257 kept every stated `/N` on the ground that §12.7.2 makes a stream's consistency with its
field's value the producer's obligation "and the file kept it". Under `/NeedAppearances true` the
file says the opposite. Table 224's flag asks a processor "to construct appearance streams and
appearance dictionaries for all widget annotations in the document": the writer is saying that what
is stored may not match. A program that fills a form writes `/V`, sets the flag, and leaves the
template's empty stream, or the previous value's.

The window reads it so (`pdf_model::appearance::regenerates`): a text or choice field's `/Tx`
region is laid out again from `/V`. The converter removed the flag over the stored stream, so the
archive showed a blank, or an old value, where the original had shown the value. The decision was
`Stated`, which claims no loss.

## 2. The decision

Where the flag is true and the appearances are constructed, a visible widget that states a normal
appearance is asked of `pdf_model::appearance::for_widget_in`, the function a merge already freezes
the flag's answer with. It answers in one of three ways:

- the stored stream itself, for every widget the flag does not set aside (a button, a signature):
  the producer's bytes stay;
- the stored stream with the field's value laid out inside its `/Tx` marked content, the rest of its
  marks kept: written as the widget's `/N` and named in the report with its page;
- something owed: the site stays refused with the field named, as ADR 1257 section 3 has it.

Where `/N` is a subdictionary of states, the stream asked about is the one `/AS` selects, which is
the stream the window lays the value out in. One reading decides the window, the merge and the
archive, so the three cannot disagree about which widgets the flag reaches.

The region replaced may hold a `q` whose `Q` stands behind it, or the reverse: §14.6.1 pairs `BMC`
with `EMC` and §8.4.2 pairs `q` with `Q`, and a producer may interleave them (pdf.js's
`issue19389.pdf` writes `/Tx BMC q … EMC Q`). A window that meets the lone operator repairs it. An
archive may not need a repair to be read (ISO 19005 section 5.1), so the converter puts back into
the region as many of the two as it took with it.

## 3. What was weighed

Putting the operators back where the region is replaced, in `pdf-model`, would serve the window and
the merge as well, whose drawing is the same with the repair. It belongs there, and the converter's
own pass is then the one that finds nothing to do.


Keeping the producer's stream wherever the layout draws the same marks would save some producers'
bytes. It needs a comparison of two drawings, and the sentence printed for the decision would have
to say which widgets were compared equal. The layout is the one the window shows either way, so the
cost bought no difference on a page and was not taken.

## 4. The cost

A form whose value cannot be laid out whole — a font no route supplies — is now refused by the
field's name where it was archived with whatever its stream held. `construct = false` still clears
the flag alone, under `field-appearances`, whose sentence now says a stale appearance stays too.
