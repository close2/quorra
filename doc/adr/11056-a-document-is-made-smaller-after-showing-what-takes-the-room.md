# 11056 — A document is made smaller after showing what takes the room

Status: accepted (`doc/questions/A2948`), in the smaller plan. Session 3462; the heavy page, the size to aim at and the measurements by session 3468. Built on the command line: `--what` and `--draw-heavy` of point 7, by ADR 11141;
`--images` with point 6, by ADR 11142; `--at-most`, by ADR 11143; `--paths shorten`, by ADRs 11561 to 11563. The window (points 1 to 3 and 5), by ADRs 11585 to 11588: in GTK, Qt and `quorra`. The pages to compare of point 3, by ADR 11739. Not built: *repeated shapes once* of point 2, and the way to *Split…* of point 5.
Clauses: ISO 32000-2 §8.9.5.1, §7.4.9, §8.3.3, §9.3.6. Keys in square brackets are rows of `doc/products/tools-sources.md`.

## Context

**Elsewhere.** SumatraPDF: one dialogue with the shares above and three settings below, *same quality*, 150 dots an inch, 75 [su-xcomp]. Stirling: a slider from 1 to 9, or a size to aim at [st-compress].
Acrobat: a dialogue with a page for each kind of thing [adobe-opt] [a-space]. All of these work on the pictures. **iLovePDF draws a page as a picture where its painting is what is large** (the owner tried it);
PDF24 has it as a tick, *Rasterize heavy graphics* ([`online-tools.md`](../products/online-tools.md)). Neither says which pages it will draw, or what becomes of their words.

**How it goes wrong.** Nobody knows what 5 of 9 will do until it is done. A file gets larger. A map or a drawing with a million lines does not get smaller at all, whatever one chooses.

**Ours.** Lossless rewriting: 19.2 MB became 18.2 MB in the run of session 3462. Pictures can be written with less quality; lowering their resolution is refused by name, since the size on the page is needed for it.

**Measured** (session 3468). Of 928 real files between 0.7 and 40 MB, 67 (7 %) are more than half painting instructions. Of 25 of the heaviest pages, one from each file, in MB:

| as stored | packed again | numbers shortened to 0.005 point | paths drawn at 300 dots an inch | at 200 | at 150 |
|---|---|---|---|---|---|
| 56.3 | 52.8 | 44.4 | 34.7 | 30.4 | 25.8 |

The last three take the picture (packed without loss, letters kept) only where it is the smaller. One page went from 8.3 to 0.12 MB at 150, one from 1.28 to 0.06. For 6 of the 25 the picture was *larger* even at 150, for 18 at 300, among them maps
of many coloured lines. So nobody can tell by the count of instructions alone; **both have to be weighed**. Shapes written once and used again (forms) took a further third off three of five pages, nothing off the other two.

**The letters can stay.** Paths drawn as a picture beneath the page's own letters gave the same dots as the page on 19 of 25 (under one in a thousand visibly off). On the rest a crude script had lost a clip or a colour, and words the
producer had hidden came to light. Hence point 4's check.

## Decision

1. ***Document > Make Smaller…*** shows first a bar with the shares: pictures, fonts, painting, attached files, the rest; a click on a part lists the largest ten with their page.
2. **Three choices**: *Lose nothing* (chosen); *Good for the screen and the office printer* (pictures above 225 dots an inch become 150; numbers of paths to 0.005 point, `doc/questions/A2952`; repeated shapes once); *As small as can
   be read* (110). Under *More*: the figures by kind, and *pictures in grey*.
3. **The size is measured, not guessed**: made in memory with a stop, each choice showing its size as soon as known. Under it the worst place of the document, old and new over each other (ADR 11054).
4. **A page heavy with paint** is found by weighing. Where the paths of a page still take more than 200 kB after point 2's steps, they are drawn at 200 dots an inch and packed; if that is **under half**, a line appears, not ticked: ***Draw 2
   pages as pictures: 8.4 MB becomes 0.3. Page 7 (1.7 million instructions), page 12.*** One can choose 150, 200 or 300.
   - *Only the heavy run of paths* becomes a picture, in its place in the painting order, its dots on the grid of the page; letters, photographs and clips stay the producer's.
   - *It is checked*: page before and after are drawn and compared. Where they differ, the whole page is drawn instead, with the words the file itself names laid over it unseen (text rendering mode 3), hidden ones left out.
   - *Stays*: words to search and copy, links, fields, notes, bookmarks, tags. *Lost, and said beside the tick*: lines are no longer sharp when enlarged, and cannot be taken out or edited.
   - *Not drawn*: a page our renderer reports something missing on; one with overprint, spot colours or optional content in the run.
5. ***At most … MB***: one types what a portal allows. The least loss that reaches it is found and shown in the same words; if none does, it says how near one comes and offers to split (11057). It never ticks the drawing of pages by itself.
6. A picture is only replaced where the new one is smaller. If the whole is not smaller, there is nothing to save and the dialogue says so. A picture used at several sizes counts at its largest; a mask goes with its
   picture; one-bit scans stay.
7. **Command line**: `optimize --what` prints the shares, the heavy pages and what drawing them would give, and writes nothing, also as JSON; `--images downsample=150,above=225,quality=80,grey`; `--paths shorten`; `--draw-heavy=200`;
   `--at-most 10MB`. The report names each drawn page and its loss.
8. A signed document says that the copy will carry no valid signature.

**Systems.** None. **Beneath.** The drawing walk gives each picture's matrix (§8.3.3), hence its resolution; `optimize_images.rs`, `render.rs` in `crates/pdf-transform/src/`; the redactor's walk for cutting a run out.

**Scope.** *A page drawn as a picture because its painting is what makes the file large*, `doc/scope-ratifications.md`. Everything lossy is off unless chosen.

**Size.** 7 rounds: the walk and the shares 2, the heavy page 3, the window 2. **In charge.** This ADR for a whole document; ADR 10813 for one picture on the page; one walk serves both.

## Not chosen

- *Drawing heavy pages without asking*, as the web's tools do: the loss is seen when somebody enlarges the drawing, and then the original is gone.
- *Leaving out fonts*: the page then depends on the reader's machine.
