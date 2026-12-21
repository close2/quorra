# 9205 — An import reads each page's names once

Session 3125. Status: **accepted, built** (`pdf-model`'s `view/markup.rs`: `targets`, `target`,
`names_shown_on`). Review 2471's M07. Context: ADRs 4176, 8357; ISO 32000-2 §12.5.2 (Table 166 `/NM`),
§12.7.8.3.4.

## The question

Table 166's `/NM` is checked for every imported annotation against the names placed earlier in the
import and against the page. Each check scanned a list of the earlier names and read the whole page
again — every `/Annots` entry resolved and its dictionary cloned — so k imported annotations on a page
of n cost k² + k·n. The document is the hostile side, and a page of a few hundred thousand
annotations met by an ordinary import multiplied into billions of resolutions.

## The decision

- The names placed are a set, keyed by page and name.
- Each page's names are read once per imported file into an index from name to the annotation that
  states it first (`names_shown_on`), on the first annotation that targets the page. Every target of
  one file is decided against the page as it stands before that file changes it, so the index stays
  true for the whole file; the next file reads it afresh after the first file's replacements.
- The first holder of a name is kept, as the scan's `find` kept it.

## What it costs

A map per page targeted. Measured by the test below on this machine: 2 000 imported onto a page of
20 000, 64.8 s before and 0.29 s after. Test: `forms_suite`'s
`forms_data::an_import_onto_a_crowded_page_reads_its_names_once`, which bounds it at 5 s.
