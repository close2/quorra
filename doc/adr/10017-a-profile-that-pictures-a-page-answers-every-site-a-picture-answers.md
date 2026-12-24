# 10017 — A profile that pictures a page answers every site a picture answers

Status: accepted, 2026-12-24. Context: ISO 19005-2 sections 6.2.4.2 to 6.2.4.5 and 6.2.10 and their twins in ISO
19005-4; ISO 32000-2 §8.6.5.6 and §11.7.4.3; the owner's words of 2026-12-22 on the last resort; ADRs 2262, 3358, 9869,
9870. Amends ADR 9869. Code: `doc/profiles/state-every-loss.toml`, `config.rs` (`answered_beside_a_picture`). Tests:
`config.rs` (`a_shipped_profile_that_pictures_a_page_says_so_at_every_site_the_picture_answers`),
`tests/archive/overprint_beside_a_default.rs`, `tests/archive/no_descendant.rs`.

## The question

Two documents that converted under `state-every-loss` were refused once an answer belonged to its site
(ADR 9869). The profile's sentence is "Convert whatever the window can show". What had it lost?

A page whose marks are blended in four components under overprint mode 1 is kept as its picture, and only beside that
picture is the `/DefaultCMYK` written that answers `DeviceCMYK` on every other page. The same default answers an ink's
alternate space, a palette's base and a transparency group's space, by the same decision, so each of those rows takes the
picture's losses though its own fault stands on no pictured page. The profile named the picture at the `DeviceCMYK` row and
said nothing at the other six. The row for a `/DescendantFonts` naming no `CIDFont` was the same case: the font row's decision
answers it, that decision can end in a picture, and the descendant row did not say so.

## Decision

**A shipped profile that keeps a page as its picture for one fault of a page's content says something at every site that step
answers.** The picture, another step, or a `stop`: silence is none of them.

- `state-every-loss` names `picture:page` at the 41 sites it was silent at, each with a line saying what the source did, and
  as the last step at the descendant row. A `stop` it argues for stands.
- A test walks the decision's own list of the sites the step is built at, for every shipped profile at every target. It
  names no site itself, so a site added later is asked about too. A profile whose only pictures are a forbidden annotation's
  marks, `as-shown`, is not asked: it promises a page's text, and no page of it lost an answer.
- An operator's older file, whose font row's `discard` once reached these rows, is told of the six as of the others, with
  the line to write.

## What else could have been done

**Ask the losses of the shared decision at the `DeviceCMYK` row only.** The ink's row would then be answered by a loss its
own site never accepted, which is what ADR 9869 ended. Rejected.
**Name the six rows and no more.** The next row a page's fault reaches would be found by the next document refused. Rejected.

## Cost

The file is longer by 41 entries. A document that failed at one of these sites and was refused is now archived with a page as
a picture, its text gone as text; the report and the file's history name the page and the row, as the file's head says.
