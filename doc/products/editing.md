# Changing a PDF: what other programs let a person do, and what is missing here

Status: **study**, read on 2026-12-28. Nothing in it is a decision; the proposals are ADRs 10800 to 10843, all `proposed`.

| file | what it holds |
|---|---|
| this one | how a person gets into editing, what goes wrong most, the table *feature by window by missing*, what stands on what |
| [editing-text.md](editing-text.md) | a line, a paragraph, columns, fonts, replace, spelling, lists, scripts, scanned pages |
| [editing-objects.md](editing-objects.md) | pictures, shapes, layers, tables, links, bookmarks, running heads, watermarks, metadata, tags |
| [editing-pages.md](editing-pages.md) | pages, undo, saving, signed documents |
| [editing-comments.md](editing-comments.md) | annotations, drawing, stamps, styles, lists of comments, form design |
| [editing-sources.md](editing-sources.md) | every page read, with its address and its key in square brackets |

Menus as such are the study of round 3458, signing 3460's, filling forms, recognition, redaction and comparison 3461's, our other tools 3462's.
Products are described from their manuals; none was run. Where a manual does not say something, this study says *not found*.

## How a person gets in

There are three patterns, and which one a program has decides how it feels.

| pattern | who | what a person sees |
|---|---|---|
| one *Edit* door | Acrobat [A-text], Nitro [N-text], PDF Expert [R-text], PDFelement [W-guide] | a mode; boxes appear round text and pictures, a pane with the tools beside them |
| a tool for each kind | Foxit [F-manual], PDF-XChange [X-text], FlexiPDF [S-edit], Bluebeam [B-menu] | *Edit text*, *Edit objects* and the page commands are separate buttons; the pointer says which one is on |
| a second program inside | Tungsten's *Advanced edit* [T-adv] | the document is converted; tags and layers go, a copy is advised first, an end step writes it back |

The third is the plainest warning in the study: a program that turns a page into a text document has to turn it back, and says itself that flow,
formatting and spacing can suffer. The first is what a person who opens a PDF to mend one word looks for.

Under all three lies a split that people are not told about: what is *on* the page and what lies *above* it. Nitro is the only maker found that
explains it, with a page of its own and a different pointer over each [N-layers]. Its *Type text* tool writes above the page unless Ctrl is held.

## What goes wrong most

1. **Text that nobody touched moves.** One letter replaced by the same letter changes the spacing of the whole box [U-same]; a line falls by one or two
   millimetres [U-drop]; letters jump over each other until a hidden spacing value is set to nought [U-kerning]. The cause is one design: the program
   reads the paragraph, throws the producer's positions away and sets it again. One user asks for exactly the opposite, a tool that changes the text and
   puts it back "without touching the formatting at all" [U-drop].
2. **The font is in the file and still cannot be used.** Acrobat needs the font *installed*; embedded but not installed, only colour and size can be
   changed [A-text]. Bluebeam asks for another font [B-text], Foxit's object tool needs it installed [F-manual], Nitro takes a similar one by itself and
   asks the person to check [N-text], Affinity never looks at the embedded one [U-affinity].
3. **Undo has holes.** Deleting pages (Foxit [F-manual], Tungsten [T-pages]) and flattening layers (Acrobat [A-flatten]) cannot be taken back; one
   release of Acrobat recorded nothing at all [U-undo].
4. **What was cut is still there.** Cropping hides [A-crop] [X-crop]; people find out by the size of the file and are told to print to pictures [U-crop].
5. **Tags break far from the edit** [U-tags], and moving an item in the reading order moves the marks themselves [U-order].
6. **Running heads are only running heads to the program that wrote them** [U-header] [U-browser].

## Feature by window by missing

*Ours* is read from the code in this tree. GTK, Qt, the plain window (`quorra`) and the confined windows answer to one table of commands
(`crates/viewer-host/src/menu.rs:182`), so one column stands for them. The Windows program (`hosts/windows/Quorra.App`) goes through the C interface.
*Core* means it exists below the windows and no window offers it; *batch* means `quorra-transform` alone.

| feature | ours: Linux windows | ours: Windows | missing | ADR |
|---|---|---|---|---|
| change a line of page text | no | no | the edit log for content, the write-back, the caret on page text | 10800 |
| letters the font lacks | no | no | the ladder; the font writer exists (`crates/pdf-font/src/embed.rs:287`) | 10801 |
| see the change before it is kept | no | no | everything | 10802 |
| set a paragraph again, lists | no; free text and fields wrap (`crates/pdf-model/src/variable_text.rs`) | same | recognising a paragraph | 10803 |
| text across columns and pages | no | no | linked frames | 10804 |
| new text on the page | above the page only: key `t` | text of an existing one | text *in* the page | 10805 |
| find and replace | find only (`crates/viewer-host/src/finding.rs`) | find only | replace | 10806 |
| spelling | no | no | a dictionary | 10807 |
| font, size, colour | no | no | a bar for it | 10808 |
| right to left, vertical | drawn, and shaped in fields | same | typing in page text | 10809 |
| pick, move, delete a thing on the page | no | no | naming of page objects | 10810 |
| picture: replace, crop, turn | batch takes pictures out | no | everything | 10811 |
| picture in another program | no | no | a watched copy | 10812 |
| picture made smaller | batch, whole document, quality only | no | one picture, fewer pixels | 10813 |
| shapes and paths | no; redaction cuts paths | no | everything | 10814 |
| the same thing on every page | no | no | matching across pages | 10815 |
| layers | show and hide | show and hide | make, rename, move into | 10816 |
| tables | no | no | recognising cells | 10817 |
| links | followed, not made | same | make, change, list | 10818 |
| bookmarks | shown, not made | same | make, move, rename | 10819 |
| running heads, numbers, Bates | no | no | everything; the amendment | 10820 |
| watermark, background | no | no | everything; the amendment | 10821 |
| pages: move, delete, turn, copy | batch (`crates/pdf-transform/src/pages.rs:183`) | no | the grid, the log | 10822 |
| pages between windows, insert, split | batch; insert and delete also in place (`crates/pdf-transform/src/update.rs:179`) | no | the drag | 10823 |
| crop | no | no | everything | 10824 |
| resize pages | no | no | everything | 10825 |
| replace a page, lay one over | replace in place (`update.rs:195`) | no | the window; laying over | 10826 |
| page labels | shown | shown | written | 10827 |
| drawn marks | no | no | builders for eight kinds | 10828 |
| marks on text, notes, answers | highlight and strike out; note, answer and state are core | the same two | five kinds in the window | 10829 |
| stamps | no | no | everything | 10830 |
| style, defaults, tool sets | two fixed colours (`crates/viewer-host/src/keys.rs:697`) | same | everything | 10831 |
| list of comments | no such panel (`crates/viewer-host/src/panel.rs:2162`) | no | a seventh panel | 10832 |
| several at once, align, snap | one annotation at a time (`crates/viewer-host/src/annotating.rs`) | same | everything | 10833 |
| design a form | no | no | everything | 10834 |
| calculation and tab order | obeyed | obeyed | written | 10835 |
| edit a scanned page | no | no | recognition first (3461) | 10836 |
| title, author, keywords | in place for the file faces (`update.rs:202`) | no | a dialogue | 10837 |
| attached files | attach, remove | attach, remove | description, open and return | 10838 |
| tags | read and audited | read | everything | 10839 |
| undo | whole log, both ways (`crates/viewer-core/src/open.rs:424`), keys `z` and `y`; **not Ctrl+Z** (`crates/viewer-host/src/keys.rs:785`) | same table | Ctrl+Z, names, a list, page work in the same log | 10840 |
| copy between documents | text only | text only | things and pages | 10841 |
| saving | into the file or beside it, by an update (`crates/viewer-host/src/saving/into.rs`) | same | over the original, a clean copy | 10842 |
| a signed document | no word before the first edit | same | the warning | 10843 |

## What stands on what

| layer | what it is | what we have of it | who needs it |
|---|---|---|---|
| A. new objects beside the page | an annotation, a field, an outline item, a page's own entries, written by §7.5.6's update | whole: every edit of ours is one | 10818, 10819, 10824, 10827 to 10832, 10834, 10835, 10837, 10838 |
| B. page tree in the session's log | move, delete, insert as edits that undo | the writer (`page_tree_edit.rs:365`), not the log | 10822, 10823, 10826 |
| C. the content stream written back | walk the operators, change one, leave every other byte | most: `crates/pdf-transform/src/redact/` does it to delete | 10800, 10808, 10810 to 10817, 10820, 10821, 10825, 10839 |
| D. fonts into the file | subset, licence, names, `/ToUnicode` | whole, used by fields and free text | 10801, 10805, 10806, 10809 |
| E. a paragraph set again | recognise, break lines, place | breaking and placing (`variable_text.rs`); not recognising | 10803, 10804, 10817, 10836 |
| F. one hand for all things | choose several, align, snap, copy | one annotation | 10833, 10841 |

**Cheap on what we have (layer A, and B's writer):** marks on text, notes, answers and states, colours and defaults, drawn marks, page labels, bookmarks,
links, the title dialogue, the crop, and the pages grid. **One new layer opens the rest:** C, and most of C is written already, for redaction. RFC 0005
calls a font writer a new capability that should wait for demand; since then one was built for fields and archives, so the draft's refusal of every
missing letter is no longer forced by cost. **Only E is truly new work**, and 10800 does not need it.

## One measurement

How often can the font in the file spell what a person wants to type? Read off the text that ten PDFs show in each embedded font (two product manuals,
eight publications of ISO and the PDF Association), in stretches of the body font. It is a small sample of English office documents and says nothing of
other scripts. A subset may hold letters that are not shown, so these are lower bounds.

| length of text in the font | small letters present, of 26 | capitals, of 26 | digits, of 10 |
|---|---|---|---|
| 50 characters (a heading) | 8.8 | 1.6 | 1.0 |
| 200 | 15.3 | 4.3 | 2.6 |
| 500 | 19.9 | 8.0 | 4.5 |
| 1500 (half a page) | 23.5 | 13.7 | 6.3 |
| 3000 (a page) | 24.7 | 16.9 | 7.6 |

So on a page of running text a small correction mostly needs no other font, a capital or a figure often does, and a heading nearly always does. A program
that refuses every missing letter would refuse most changed dates and names; a program that silently takes another font would be wrong in the headings,
where it shows most. That is the ground of ADR 10801.
