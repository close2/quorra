# Our tools beside the best of their kind

Written by round 3462 from pages opened on 2026-12-28 and from runs on that day; the keys in square brackets are rows of
[`tools-sources.md`](tools-sources.md), where the versions run are named too. What ours do is in [`tools-ours.md`](tools-ours.md) with file and line. *Run*
marks what was seen rather than read. An empty field in a table means that the page read does not speak of it, not that the product lacks it.

## In short

1. **The machinery is level with the best; what stands round it is not.** Our verbs keep more of a document than any tool run here, say what they lost
   and work in a locked process. But each takes one file, none remembers its settings, and none of them can be found from a window.
2. **SumatraPDF is the new measure.** Its pre-release 3.7 has a command line of about sixty commands beside the reader, on three systems, with one form
   of JSON, separate statuses for a missing file and a password, and a window for most of them [su-cli] [su-merge] [su-xcomp].
3. **One of our verbs is wasteful**: splitting the 1023 pages of ISO 32000-2 wrote five times as much as `qpdf` and took 25 times as long (below).
4. **The archive converter is the strongest of ours.** On the document tried it wrote a conforming file with its tags; Ghostscript, without the
   definition file its manual asks for, wrote one that claims to conform and does not.

## Page tools

| | ours | qpdf [qpdf-cli] | pdfcpu [pdfcpu] | cpdf [cpdf] | mutool [mutool] | pdftk [pdftk-man] | SumatraPDF 3.7 [su-cli] |
|---|---|---|---|---|---|---|---|
| Merge with ranges | yes | yes | yes | yes | yes | yes | yes |
| A password for each input | **no** | yes | | | | yes | |
| Two scanned piles joined | yes | yes | yes | | | yes | |
| Split by pages, by bookmarks | yes, yes | yes, no | yes, yes | yes, yes | | yes, no | yes, no |
| Split by size | **no** | | | yes | | | |
| Turn, delete, reorder | yes | yes | yes | yes | yes | yes | yes |
| Replace a page, notes kept | **library only** | | | | | | yes |
| Crop, resize | **no** | | yes | yes | trim | | yes |
| Several on a sheet, booklet | **no** | | yes | yes | poster | | yes |
| Laid over, stamped, numbered | **no, by scope** | overlay | yes | yes | | yes | yes |
| Page labels set | **no** | yes | | shown | | | yes |
| Title and author set | on merge only | | yes | yes | | yes | yes |
| Password taken off, put on | by a flag | yes | yes | yes | yes | yes | yes |
| Attachments | yes | yes | yes | yes | | yes | yes |
| Smaller without loss | yes | yes | yes | yes | yes | | yes |
| Pictures made coarser | **no** | re-encoded | | re-encoded | yes | | yes |
| What takes the room | **no** | | CSV | yes | HTML page | | in the window |
| Redaction that removes | yes | | | rectangle | | | yes |
| Many inputs in one run | merge only | | a folder, to validate | | | | list of jobs |
| Steps in a file | **no** | JSON | | arguments file | JavaScript | | JSON lines |
| Input from a pipe | **no** | | yes | | | yes | list of jobs |
| Progress, completion | **no** | yes, yes | yes, no | | | | |
| JSON report of what was done | yes | of the file | | some | | | yes |
| Locked process | yes | | | | | | |

**With a window.** PDFsam Basic (*run*, 6.0.11) is a list of eight tools at the left and one page for each: a table of files with size, pages, page
selection and *selected twice*, below it the settings, below that the destination. Merging asks what happens to fields of one name (*merge renaming* is
chosen beforehand), to bookmarks, whether a table of contents is wanted, whether an odd document gets a blank page. No page is ever shown; pictures of
pages are the paid program's [pdfsam-visual]. A news card for that program covers part of the first page. Sejda has the longest list and, free, three tasks
a day and 50 MB [sejda-desktop]. SumatraPDF shows every page as a tile with a strip in the colour of its file, keeps removed pages dimmed until saving,
and has undo; notes and fields of the added files become part of the page and can no longer be edited [su-merge]. Stirling has the same with one row
for each file [st-editor]. Acrobat's combine shows files or their pages [adobe-split]; that its page tool moved into a narrow side panel, one file at a
time, is a request its users voted for [uv-org], and dragging pages is reported to work one time in ten [ac-org].

**What goes wrong, run here.** Two forms, each with a field `name`, one holding *Ann* and one *Bob*:

| Program | What came out | Ended with |
|---|---|---|
| ours | nothing: the clash is named with both inputs | 4 |
| qpdf | both; the second is now `name+1` | 0 |
| pdfcpu | both; the second is now `1.name`; bookmarks grouped by file | 0 |
| cpdf, poppler | both under one name with two values, which §12.7.4.2 forbids | 0 |
| mutool, Ghostscript | no fields | 0, not a word |

Refusing is honest and it is the least useful of the honest answers. Renaming, said aloud, is better.

**Statuses on bad input, run here** (each program asked to split or read):

| Input | ours | qpdf | pdfcpu | cpdf | mutool | poppler | Ghostscript | veraPDF |
|---|---|---|---|---|---|---|---|---|
| ten bytes, no PDF | 2 | 2 | 1 | 2 | 1 | 99 | 1 | 7 |
| an empty file | 2 | 2 | 1 | 2 | 1 | 99 | **0** | 7 |
| no such file | 2 | 2 | 1 | 2 | 1 | 99 | 1 | 4 |
| a password needed | 2 | 2 | 1 | 1 | 1 | 99 | **0** | 8 |
| the first 60 kB of a file | **0, not a word** | 3, warned | 1 | 2 | 0, warned | 99 | 0 | 7 |

Two points against us. A file cut short was mended and split without a word, though page 1's font had lost its end (`render` on the same file did say
so). And one number stands for a missing file, a broken one and a password, which SumatraPDF and veraPDF tell apart [su-cli] [verapdf-exit].

## Speed, measured

Makers publish next to nothing: no page read gives a figure with its method. So these are ours, on a busy server (load 25 to 42 on it, four threads
allowed), one run each. Processor time is the figure to read; the wall clock is noise beyond a factor of two.

ISO 32000-2, 1023 pages, 19.2 MB:

| Task | Program | Processor | Wall | Memory | Result |
|---|---|---|---|---|---|
| A file for each page | qpdf | **5 s** | 5 s | 176 MiB | 1023 files, 318 MB |
| | ours | 359 s | 131 s | 168 MiB | 1023 files, **1595 MB**, 7903 lines of warnings |
| | pdfcpu | 293 s | stopped at 240 s | 388 MiB | 829 files |
| | cpdf | 239 s | stopped at 240 s | 417 MiB | 80 files |
| | poppler | 240 s | stopped at 240 s | 57 MiB | 21 files |
| Smaller without loss | cpdf | 22 s | 22 s | 348 MiB | **17.0 MB** |
| | qpdf | 18 s | 19 s | 181 MiB | 18.0 MB |
| | ours | **13 s** | 13 s | 161 MiB | 18.2 MB |
| | pdfcpu | 15 s | 12 s | 338 MiB | 19.1 MB |
| | mutool, all options | 239 s | stopped at 240 s | 74 MiB | none |
| 50 pages at 150 dots an inch, PNG | mutool | **7 s** | 7.5 s | 55 MiB | |
| | ours | 18 s | **6.5 s** | 73 MiB | |
| | Ghostscript | 22 s | 22 s | 50 MiB | |
| | poppler | 35 s | 35 s | 41 MiB | |

The files are not equal: qpdf's piece carries over no bookmarks or tags as pieces of the page's own, ours works them out, which is part of the time but
not of the size. The size is fonts of the form dictionary (ADR 11059). The versions on the server are its distribution's, not the newest.

## The archive converter

| | ours | Acrobat | pdfaPilot | PDF Tools service | Ghostscript | LibreOffice | veraPDF, Apryse |
|---|---|---|---|---|---|---|---|
| Targets | 2b 2u 2a 4 4f 4e | not found in full | to 3u at least [pp-switch] | Parts 1, 2, 3 [pdftools-conv] | 1, 2, 3 | 1b 2b 3b, from its own documents [lo-params] | check; Apryse converts too |
| Who decides what is lost | a profile, problem by problem | profiles and fixups of one's own [a-correct] | settings, on a board of tasks [pilot-toc] | the workflow | one switch with three values [gs-vector] | nobody | |
| What if it cannot | refused by name, exit 4, nothing written | listed in the report | return code and reason | not found | **by default written and still marked as PDF/A** [gs-vector] | not found | |
| Report | sentences or JSON | PDF, XML, text [a-report] | PDF, HTML, XML | not found | lines | none | five forms; XML with a style sheet [ap-pdfa] |
| In a window | target and profile | tree of profiles | one click, or boards | a program to set it up | none | a box when exporting | veraPDF: yes |
| Folder watched | no | droplets [a-droplet] | server edition | yes | no | no | no |
| Losses seen on the page before saving | no (11054) | no | not found | no | no | no | |

*Run*: the Tagged PDF Best Practice Guide, 72 pages, to PDF/A-2b, judged by veraPDF 1.30.3.

| | Time | Size | Verdict | Tags |
|---|---|---|---|---|
| ours, `--profile at-least-a-scan` | 2.4 s | 1.25 MB | conforms, no rule broken | kept |
| Ghostscript `-dPDFA=2`, without the definition file its manual asks for | 2.1 s | 0.85 MB | does not, six rules broken, ended with 0 | gone |

One document is no census, and Ghostscript was called as many scripts call it rather than as its manual says. What it does show is how that goes wrong: in
silence. Acrobat's own claims about its converter were not tried. The page about 3-Heights and callas's product pages did not answer.

## Printing without a window

| | `quorra-print` | SumatraPDF [sumatra-pr] [sumatra-cmd] | PDFtoPrinter [pdftoprinter] | Acrobat | `lp` [cups-opt] |
|---|---|---|---|---|---|
| Systems | Windows | Windows; elsewhere a file ready to print [su-cli] | Windows | Windows | Linux, macOS |
| Printer named, wrong name | said, 7 | said, with a number | **prints nothing, says nothing** | users: ignores it, takes the last [ac-prn] | said |
| Names of printers and trays listed | **no** | yes | | | yes |
| Ranges; odd, even, backwards | yes; **no** | yes; yes | yes | | yes; yes |
| Paper by page size, own size typed | yes, **no** | yes, yes | | | yes, yes |
| Mono, turned | **no** | yes | | | yes |
| Document's own wishes | not taken by command | yes, can be left out | | | |
| Many files, list, rehearsal | many | many | all three | | many |
| Waits until printed | **yes** | no, says so | | | a job number to ask with |
| Losses said, restrictions by level | **yes** | | | | |
| Locked process | **yes** | | | | |

## The document as a folder

Only one other was found, Fuse::PDF of 2007, which stores files in a PDF and not the PDF's pages as files, and saves on closing [fuse-pdf]. For previews and
small pictures in Explorer, SumatraPDF's installer and Microsoft's PowerToys are what ours would stand beside [su-inst] [win-preview]; we have neither.

## The C interface

| | ours | PDFium [pdfium-view] | MuPDF [mupdf-c] | Nutrient, Apryse [nutrient] [apr-core] | qpdf [qpdf-api] |
|---|---|---|---|---|---|
| Show, fill, print, sign, archive | yes | show, fill, print | yes, not archive | yes | no |
| Split, join, optimise | **no** | take pages in, save | yes | yes | yes, a whole job in one call |
| Threads | a viewer for each | not safe, says the header | with locks one supplies | not read | |
| A broken file | breaks a worker | is read in the caller | is read in the caller | not read | is read in the caller |
| Guides, languages | examples in C | headers; bindings by others | guide | guides for many languages | guide; pikepdf |
| A promise about versions | **none** | not found | not found | release notes | yes |

## What people complain about

Page work hidden in a side panel and for one file at a time [uv-org]; dragging that fails [ac-org]; a printer that is ignored and a reader that stays open
[ac-prn] [ac-cmd]; limits that show after the work is done, three tasks a day [sejda-desktop]; news and offers in the window (*run*, PDFsam). All of
Acrobat's complaints read here are about the window and not one about what the file then holds; that nobody notices a lost field or tag is the
quieter fault.
