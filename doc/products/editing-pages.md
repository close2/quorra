# Pages, undo, saving, and a signed document

Status: **study**, read on 2026-12-28. Keys in square brackets are in [editing-sources.md](editing-sources.md).

## Pages

| product | where | what is good | what goes wrong |
|---|---|---|---|
| Acrobat [A-move] [A-between] [A-extract] [A-replacepage] | *Organize pages*: the thumbnails take the whole document area | a blue line says where they will land; drag between two windows; replacing a page keeps links and bookmarks | extracting leaves bookmarks behind |
| Preview [O-preview] | thumbnails or contact sheet | drag to another window, or **to the desktop, and it is a new file** | no question asked; annotations go with the page |
| PDF Arranger [O-arranger] | the grid is the program | odd, even, reverse, same size; booklet; lay a page over another; undo | its own window, not a reader |
| Foxit [F-manual] | a panel and a tab | | deleting *cannot be undone* |
| PDF-XChange [X-pages] [X-insert] | thumbnails and dialogues | ranges and subsets in every dialogue | much typing |
| Tungsten [T-assembly] [T-pages] | *Document assembly* shows several documents and moves pages between them | several files at once | no undo of a deletion |
| PDFsam Visual [O-visual] | one task, one screen | split where the text at a place changes | one task at a time |
| SumatraPDF [O-sumatra] | the *Edit* menu | crop to what is selected | |

**Splitting** by a number of pages, size, or top bookmarks is common [A-split] [X-split]; by a text that changes at a place is PDFsam Visual's.

**Cropping**: drag on the page, double click for a dialogue with the five boxes [A-crop] [X-crop]; Nitro's words say that what is outside is *removed*
[N-crop], Acrobat's and PDF-XChange's say plainly that it is hidden. PDF Arranger trims white edges by itself. The commonest regret is [U-crop].

**Resizing**: PDF-XChange asks for the paper, whether contents, comments and fields grow too, and where the page is held [X-resize].

**Page labels**: a dialogue with a range, a style, a prefix and a first number [A-labels]; it changes the label and not what is printed on the page.

## Undo

Nitro and Bluebeam show the past as a list and go back several steps with one click [N-undo] [B-menu]. Foxit goes back 10 000 steps but not over a page
deletion [F-manual]. PDF-XChange has the two buttons [X-undo]; its *History* pane is about documents and places, not edits [X-history]. Nobody was found
who writes beside an entry what it did to which page.

## Saving

Nitro says it best: *Save* is quick and the file grows, *Save as* writes it anew and smaller [N-save]. PDF-XChange lets a person choose to append always,
and keeps a copy for the case that it stops [X-saving]. Preview saves as one works; people then find the original changed. That was seen in search results only, the
page would not show its text, so it is *not evidenced here*. No manual says that a file saved by appending still holds the old words.

## A document somebody signed

Acrobat: whoever signed alone may clear the signature and edit; if others signed, ask for the unsigned original [A-signed]. Bluebeam refuses its text tool on
signed and certified files [B-text]. No manual found says *before* the first change what will become of the signature. What a changed document says
afterwards is round 3460's.

## Where we stand

The batch tool deletes, moves, copies and turns pages, splits and merges (`crates/pdf-transform/src/pages.rs:183`, `split.rs`, `merge.rs:258`), and three
page edits are written *in place* for the file faces (`update.rs:179`). The windows show thumbnails and go there by a click
(`crates/viewer-gtk/src/pages.rs`), nothing more. Undo is better than anybody's: a log of everything, replayed (`crates/viewer-core/src/open/edits.rs:269`), and
edits outlive a worker that stops (`crates/viewer-seat/src/kept_edits.rs`). Saving always writes a new file beside the original
(`crates/viewer-host/src/saving.rs:430`), which is safe and is not what a person means by *Save*. A certified document asks through the reader's own levels
(`crates/pdf-model/src/restriction.rs:895`); an ordinary signature is not mentioned before an edit.
