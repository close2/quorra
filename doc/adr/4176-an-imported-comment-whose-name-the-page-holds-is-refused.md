# 4176 — An imported comment whose name the page holds is refused, until it can replace

> **Amended by ADR 8357**: the refusal by name is retired; an imported annotation whose `/NM` the page holds replaces it, asked at the reader's level for annotating.

Session 2435. Status: **accepted**. Context: `doc/questions/A1347` (Q1347 option 3 now, option 1
later, the owner, 2026-11-29); review 2379 finding N05; ISO 32000-2 Table 166 `/NM`, §12.7.8.3.4,
§7.5.6.

## The decision

Table 166's `/NM` is "a text string uniquely identifying it among all the annotations on its page".
`ViewState::place_annotations` (FDF's `/Annots` and XFDF's `<annots>` alike, both read into
`FormsData`) refuses by name, in `Imported::refused`, an imported annotation whose `/NM` the
target page already holds: among the page's own `/Annots`, among annotations added earlier this
viewing session, or earlier in the same import. A popup whose parent is refused is refused with
it, as before.

## What it waits for

The owner's target is option 1: the colliding import **replaces** the annotation it names, as a
reported §7.5.6 modification passed through the restriction policy. That needs annotation
deletion and replacement, which review 2379's N05 names unbuilt; once it exists, the refusal in
`markup.rs` becomes that replacement.

## Cost

Importing the same comment file twice adds nothing the second time and says so, three lines for
three comments. A reader who wanted the second copy has to rename it in the file.
