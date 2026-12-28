# Changing what else stands in a document

Status: **study**, read on 2026-12-28. Keys in square brackets are in [editing-sources.md](editing-sources.md).

## Pictures

| product | what a person can do | how |
|---|---|---|
| Acrobat [A-image] [A-external] | flip, turn, crop, replace, align, bring forward; edit in another program | under *Edit*, a click on the picture; the other program's save comes back by itself |
| Foxit [F-manual] | the same, a picture editor of its own, X, Y and scale by number | *Edit object*, the *Format* tab |
| PDF-XChange [X-images] [X-recompress] | the same, replaced at the old size; **one place or every place the picture stands**; recompress with a preview | *Edit objects > Images*, the properties pane |
| Nitro [N-image] [N-replace] [N-arrange] | crop, replace, height, width, scale, place, turn | double click, the *Format* tab |
| Tungsten [T-objects] | turn, move, group; edit elsewhere | *Edit object*; a red circle turns |
| FlexiPDF [S-resample] | fewer pixels, another format, throw away what a clip hides | *Format > Resample* |

PDF-XChange asks the one question that matters and that the others do not mention: a picture may be one object shown on forty pages. Change it here or everywhere?

## Shapes and paths

Foxit draws, bends, clips, shears, turns by 15 degrees with Shift, and edits shadings [F-manual]. PDF-XChange has a tab for points: move, bend, close,
break apart [X-page]. FlexiPDF makes a clip from a drawn shape [S-clip]. Acrobat's pages describe no work on points: *not found*. Inkscape is the
strongest tool for this and loses the document: it takes a page into its own format [V-inkscape].

**The Content pane** of PDF-XChange [X-content] is the best answer found to things that lie under other things: a tree of everything on the page; what is
chosen in the tree lights up on the page and the other way round. FlexiPDF helps in another way: hide a layer and its things can no longer be hit
[S-layers], or lock one [S-lock].

## The same thing on every page

FlexiPDF copies a thing to a range of pages at the same place, or deletes whatever lies in that box on each of them, even or odd pages alone
[S-copyall] [S-delall]. PDF-XChange duplicates over a range [X-objects]. For the person whose running heads *are not detected* [U-header] this is the tool that would have
helped; the makers point to redaction. It is dangerous where the box holds something else on page 212, and FlexiPDF advises a copy.

## Layers

| product | make and rename | move things into | merge |
|---|---|---|---|
| Acrobat [A-layer] [A-flatten] | a file brought in becomes a layer; name, first state, printing | *not found* | yes, **not to be undone**, hidden things are thrown away |
| PDF-XChange [X-layers] | new, name, delete, a default layer for what is added | drag | by its overlay command [X-overlay] |
| Foxit [F-manual] | import | *not found* | merge and flatten, Pro only |
| Tungsten [T-layers] | one page of a file onto one page | no | *not found* |
| Nitro [N-ocg] | show and hide only | no | no |
| FreePDF [S-layers] | rename, not make | the larger edition | no |

## Tables

No editor's manual offers a row more or a column wider in page content; PDFelement *recognises* a table in order to take it out [W-guide]. Users ask for
rows and cells; the answer is to go back to Word and replace the page, which keeps links and fields [U-table1] [U-table2].

## Links

Acrobat: drag a rectangle, a dialogue for the look and the target, *use current appearance as new default* [A-link]; named places in a panel [A-dest].
PDF-XChange lists all links in a pane, sorted and filtered [X-linkpane]. Nitro makes links of every address it finds [N-weblinks].

## Bookmarks and contents

Nitro and PDF-XChange build bookmarks from the look of headings: font, size, a pattern [N-book] [X-autobook]; PDF-XChange also from a text file, and a
page of contents from bookmarks [X-toc]; it finds and replaces in their names and finds dead ones [X-thumbs].

## Running heads, numbers, Bates

One dialogue everywhere: three fields above, three below, font, margins, a page number and a date to put in, a preview, a range, settings kept under a
name [A-header] [X-header] [N-header] [T-header]. Bates numbers are the same with a counter over several files [A-bates] [N-bates]. **Every one can change or
remove only what itself wrote** [U-header]. Tungsten's numbers stop being in order after a page is deleted [T-pages].

## Watermark and background

A dialogue with a preview, text or a file, turned, seen through, above or below, some pages [A-mark] [X-mark] [X-back]. Acrobat's *update* changes the
first watermark and removes the others [A-markupd].

## Title and other facts, attached files, tags

Acrobat shows title, author, subject, keywords, and behind a button the whole metadata, to add to, replace, or keep as a pattern [A-meta]; an attached file
can be given a description [A-attach]. PDF-XChange makes, moves and deletes tags in a tree and gives untagged content a tag [X-tags]. Editing text in a tagged file
spoils tags, sometimes far away [U-tags]; moving an entry in Acrobat's order panel turned a column upside down and made it huge [U-order].

## Where we stand

Pictures come out in the batch tool and can be made smaller for the whole document (`crates/pdf-transform/src/optimize_images.rs`); fewer pixels are refused
by name (`optimize.rs:66`). Paths are cut by redaction (`crates/pdf-transform/src/redact/paths.rs`), the structure tree is kept true there
(`redact/parent_tree.rs`). Layers are shown and hidden (`crates/pdf-model/src/view/optional_content.rs:82`). Bookmarks and labels are read
(`outline.rs`, `page_label.rs`) and written only by split, merge and the archive. The four information entries a person means are written in place
for the file faces (`crates/pdf-transform/src/update.rs:202`). No window offers any of it but the layers and the attached files.
