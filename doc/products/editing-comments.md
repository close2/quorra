# Annotations, drawing, and building a form

Status: **study**, read on 2026-12-28. Keys in square brackets are in [editing-sources.md](editing-sources.md).

## The kinds

| kind | clause of ISO 32000-2 | who | ours |
|---|---|---|---|
| highlight, underline, strike out, squiggly | 12.5.6.10 | all four in SumatraPDF [O-sumatra], Bluebeam [B-text] | two in the windows, all four in the core and the C interface |
| note, answer, state | 12.5.6.4, 12.5.6.3 | Acrobat, Bluebeam's list [B-list], SumatraPDF | core only |
| text above the page | 12.5.6.6 | everybody, Firefox included [O-firefox] | key `t` |
| callout | 12.5.6.6 | Acrobat, in three movable parts [A-callout] | no |
| insert here, replace this | 12.5.6.11 | Acrobat [A-instext] [A-reptext], Bluebeam [B-text], PDF-XChange by typing over a selection [X-correct] | no |
| line, arrow | 12.5.6.7 | Acrobat [A-draw] | no |
| rectangle, circle | 12.5.6.8 | Acrobat [A-draw] | no |
| polygon, connected lines, cloud | 12.5.6.9 | Acrobat [A-draw] | no |
| drawn by hand, and an eraser | 12.5.6.13 | Acrobat, Firefox | no |
| stamp | 12.5.6.12 | Acrobat, from a picture or a PDF [A-stamp]; PDF-XChange, from a selection [X-stamp] | no |
| file on a page | 12.5.6.15 | Acrobat | yes, Ctrl+Shift+D |
| redaction mark | 12.5.6.23 | yes: *Black Out…* | 11410 |

PDF-XChange's correction tool [X-correct] is the most natural thing found in this file: a person simply types over the text, as in a word processor, and what
appears is not a change but a proposal, a stroke through the old and a mark with the new. It joins editing and commenting in one gesture.

## Style, defaults, tool sets

Acrobat keeps the look of one mark as the default for its kind [A-props]. PDF-XChange has a palette of named styles [X-styles]. SumatraPDF saves a mark's look
under a name and lets it have a key [O-sumatra]. **Bluebeam's tool chest** [B-chest] [B-modes] is the strongest: any mark on a page can be put into a set; the last ones used
are kept by themselves; the first nine of *My tools* have the keys 1 to 9; and a tool has two modes, *properties* (the look only) and *drawing* (a true copy).

## The list

Bluebeam's list has columns a person chooses, filters kept under a name, a summary to send on [B-list]. SumatraPDF's is small and good: a search box, the text that
was marked where there is no comment, follows the page one reads, sorted by page, kind, person, date or state, out as PDF, CSV or Markdown [O-sumatra]. Its
state goes into an entry of its own that others may not read; the standard has annotation states for it.

## Several at once

Shift and a click adds; the last one chosen is the **anchor**, shown in red, and the others move to it, not to an average [F-manual]. Align, centre, distribute,
same width [A-align] [F-manual] [N-fields] [T-align]. Grid, guides pulled from the rulers, snapping with a distance [X-grid] [S-grid] [S-guides]; Nitro and Foxit show green or
dashed lines by themselves while one drags [N-text] [F-manual]. Groups [A-group] [S-group], locks [S-lock].

## Building a form

| step | how | who |
|---|---|---|
| put a field | a button for each kind, a click on the page, then its name | PDF-XChange [X-forms], Foxit, Acrobat |
| find fields | the program looks at lines and boxes and proposes | Acrobat, Tungsten [T-fields] |
| many of one | *Create multiple copies*, down and across with a preview; **the same name is the same value** | Acrobat [A-fields] |
| sum | choose *sum* and the fields; or a short formula; or a script | Acrobat [A-calc], PDF-XChange [X-calc] |
| order of sums | a list with *Up* and *Down* | Acrobat [A-calc] |
| tab order | by structure, row, column, or by hand; numbers shown on the page | Acrobat [A-tab]; PDF-XChange in a list [X-tab] |

What goes wrong: the tab order in the design view is not the one a person meets when filling [U-tab].

## Where we stand

Every edit of an annotation is an object of its own, written by an update and undone from one log (`crates/pdf-model/src/view/markup.rs:424`, `:540`,
`view/comments.rs:139`, `:206`, `:246`, `:590`, `:737`, `:795`). The windows move and size one annotation with four grips (`crates/viewer-host/src/annotating.rs:210`),
and offer two colours nobody can change (`crates/viewer-host/src/keys.rs:697`). A person's name is a setting (`crates/viewer-host/src/preferences.rs:46`). Notes, answers
and states work in the core and no window sends them. Forms are filled, calculated and tabbed as their authors wrote them; none is made.
