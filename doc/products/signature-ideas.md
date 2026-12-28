# Showing what became of a signed page: every idea, and what was thought of it

By round 3464, 2026-12-28. The chosen design is [`signature-layer.md`](signature-layer.md); this page is how it was arrived at. Nothing here is built. Sources with
a tag are rows of [`signing-sources.md`](signing-sources.md); all were read on 2026-12-28.

## Is the impression right?

The project owner's impression was that viewers say at most that something changed, and that none marks the changes in a layer of its own. **Yes, as far
as we could find.** Several programs reach the changes by a command; none was found that puts them on the open page by itself.

| program | what one gets | how far from a layer that is there |
|---|---|---|
| Foxit PDF Editor, the nearest | the panel lists the changes since each signature, and a click jumps to the place; a command makes a **new document** with both versions side by side, changes marked by icons and colours [F-version, F-compare] | one must open the panel, or leave the document one is reading |
| Acrobat | *Compare Signed Version to Current Version*, in a menu of the panel [A-compare, A-xi]; it gives a list or a report of its own | two menus away; on the open page nothing. In December 2026 somebody asks what the *3 other changes* are that Reader reports, for it does not say [A-forum3] |
| PDF-XChange 11 | the changes as text in the pane, after checking [X-pane] | no place on the page |
| Okular | *View Signed Version…* in the signature's properties [O-view]; a notice its own maintainer called "arguably a bit hidden" [O-hidden] | the old version alone; one compares by eye |
| Bluebeam Revu | a status that says the document was updated since [B-valid] | no what, no where |
| Firefox, LibreOffice, Papers | a status or nothing | no what, no where |
| EU checking service (DSS) | annotations that overlap, pages that look different, changed objects in four classes [D-doc] | a report; no drawing of the places was found |
| Draftable, Litera and free tools | changes highlighted on the page [T-draft, T-revdiff] | take two files and know nothing of signatures |

Acrobat's present help page refused an automated reader, so only the extract a search gave and two older manuals speak for it. **Not found**: a research
prototype that highlights changes in signed files. The paper on shadow attacks proposes lists of forbidden objects and no view [K-ndss].

The second impression, that people trust a drawn frame, is right too and has been measured: see
[`signature-layer.md`](signature-layer.md), *Do people trust the frame?*

## The ideas

Judged by four questions: is it there without being asked for; does it say *where*; does it stay quiet when all is well; can a page imitate it?

| # | idea | taken from | judgement |
|---|---|---|---|
| 1 | **A layer over the page** that frames each changed place, tied to a strip beside the page | map layers | **chosen** |
| 2 | **What was signed, as a small picture beside the place** | a bank's *old and new amount* | **chosen**, inside 1: one sees *100* beside *900* without a click |
| 3 | **Hold a key, see the signed page in place** (it blinks) | comparing two X-rays, or star plates | **chosen**, inside 1: the quickest way to believe it |
| 4 | **A time line** of versions to drag along | version history | **runner-up**: explains a long story best, but shows nothing until it is dragged |
| 5 | Two pages side by side, moving together | comparing files | kept as the second step (ADR 10906): needs a wide window, and the eye must jump |
| 6 | A lens that shows the signed version beneath | map tools | tried; charming, but one must already know where to hold it |
| 7 | A divider to pull across the page | before-and-after photographs | like 6; the changed digit is seen only while the edge crosses it |
| 8 | Shade everything **no** signature covers | insurance maps | tried; one appended byte range and the whole page is shaded, which reads as *all false* |
| 9 | The reverse: light up what **is** covered | a highlighter | in a good file all is lit, always; and green over a page promises more than we know |
| 10 | The page fades to how each person signed it, one after another | slide shows | moves by itself, hides the page meanwhile, no use to a screen reader |
| 11 | A colour for each responsible person | track changes | **false**: a file does not say who changed it. Turned into *between which signatures* |
| 12 | A margin that names the last change of each line | *blame* in version control | the same falsehood, on a page that has no lines |
| 13 | Old text struck out and new text underlined, in the text | track changes | must set words into the producer's page; ours would be marks the document could hold too |
| 14 | A plain receipt: *Anna Berg signed 2 pages with 341 words on 3 May. Today 1 word differs.* | a till receipt | good words, no place; its sentences went into the line and the cards |
| 15 | A stamp over the page: *CHANGED* | a cancelled passport | covers the text; a page can draw one |
| 16 | Heat: the page warmer where more was changed | medical pictures | one digit in a price is the coldest and worst change |
| 17 | A mark on the small pages of the panel | file managers | **taken in**: the only overview over a thousand pages |
| 18 | A bar beside the scroll bar with a tick for each place | code editors | **taken in**: it is the narrow form of the strip |
| 19 | The page stays locked until each change was looked at | a ship's checklist | punishes the reader for somebody else's file |
| 20 | Show the **signed** version first, the present one on request | *last known good* | tempting, and wrong: what one was sent would be hidden, silently |
| 21 | A badge as in a browser's address field | browsers | the line of ADR 10900; alone it says *that*, not *where* |
| 22 | Read the change aloud, or feel it while paging | hearing aids for the eye | as a list a screen reader walks through: **taken in**. As a sound: no |
| 23 | Checking features held against the light: *this frame answers when touched* | bank notes | **taken in** for real signatures: a click dims the rest of the page |
| 24 | A person's own secret picture beside every real signature, which no page can know | *site keys* of banks | strong against a hard fake, but asks everybody to set something up; whether people notice when it is missing was not looked up |
| 25 | A code printed with the page that leads back to the file | parcel labels | writes on the producer's page |

## Why the owner's idea wins

It alone answers *that*, *where* and *what was there before* at rest, before anybody asks. It is quiet by nature, since a layer without a change is
empty. And it is the only one that also carries the second need: the same lines that tie a changed place to the window tie a real signature to it.

Its weak side is what it cannot place: a script, a title, an attachment, a broken seal. The strip's foot is for these, and one case has no place at
all: where the signed bytes themselves were altered, **nobody** can say what was changed, and the layer has to say that in words instead of being empty.

## What was tried

Thirty-eight signed and unsigned documents were made, each with one trick, and each version was compared with the present one in four ways by a small
program outside the tree. Numbers and cases are in [`signature-layer.md`](signature-layer.md), *What the experiments showed*. Ideas 1, 2, 3, 4, 5, 6
and 8 were drawn and can be used in a browser; nobody but their maker has used them yet.
