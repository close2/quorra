# 11187 — Text in a cell is asked of the cell's own clips

Status: accepted. Session 3478. Finding 3436-C10. Extends ADR 10506's rule for a cell to ADR 10061's record of text. Clauses: ISO 32000-2
§8.7.3.1, §8.5.4. Code: `note_clipped_text` in `crates/pdf-model/src/content/text/show.rs`.

## The question

A page kept as a picture is written with the text that is seen on it. Whether a clip takes a word was asked where the word was read, and
a tiling cell is read at one site and copied to the others. A word that the edge of the painted area hides at that site and every later
tile shows was left out.

## Decision

**Of text in a cell only the clips the cell made are asked**, its `/BBox` among them. They move with the cell, so what they take is taken at
every site; what the painted area leaves of one site says nothing of another.

A word that no tile shows, because the painted area is smaller than a cell, is therefore kept in the text. A word too many is found by
a search and is not seen; a word too few is lost.

Test: `text_in_a_cell_is_asked_of_the_cells_own_clips`.
