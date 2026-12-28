# iLovePDF and its like: what they offer that our plan lacked

By round 3468, 2026-12-28, at the owner's word (`doc/questions/A2948`: "I also think we are missing some cool features from love pdf"). Read in their own pages that day, without an account; nothing was
uploaded: iLovePDF's terms forbid automated use, so what it does with a file is told by its pages and by the owner, who tried it. Keys in square brackets are the sources at the foot.

## Why people like them

Not for a function nobody else has. Three things, all of which a program on the machine can do better:

1. **The errand comes first and the file second.** The first page is thirty tiles, each a verb with one sentence [i-home]. One presses *Compress PDF*, gives the file, presses the button. In a window like ours one opens
   a file and then looks for the errand.
2. **One question at a time**, with a choice already made: *Extreme, Recommended, Less* [i-compress].
3. **Afterwards the next errand is offered**, with the result already in it; Sejda calls it *Continue with next tool* [s-flows].

What they cannot do: keep the file at home (iLovePDF keeps it up to two hours, PDF24 one hour, by their own words [i-faq] [p-compress]); show what will be lost before it is; take a step back; work without a limit
on size and number unless one pays [i-price] [s-compress]. iLovePDF's desktop program works on the machine and is paid for, all but its reader [i-desktop].

## iLovePDF, tool by tool

| tool | what it asks or does | ours |
|---|---|---|
| Merge | order by dragging; files with passwords too; sorting by name | 10967 |
| Split | by ranges, every *n*, by largest size; *smart*: a kind of document or a sentence says where to cut (paid) | 11057; the sentence is an agent's work (stage A) |
| Remove, extract, organise, rotate pages | thumbnails, one frame colour for each file | 10822, 10823 |
| Scan to PDF | the telephone takes the picture and sends it to the browser | 10965 takes the picture; the telephone's own way brings it |
| **Compress** | three levels. The owner found that it draws a page with very many painting instructions as a picture | **11056, amended** |
| Repair | *partially or completely*, not said which | 11065 says what was mended |
| OCR | language; paid: harder scans. **Turn the pages the right way, straighten, flatten curved pages**; colour kept, black and white, or grey | 10952; **straightening is new: 11129** |
| Word, PowerPoint, Excel, web page to PDF | a web page by its address, screen width, one long page, without advertisements | not made: composing (10965) |
| pictures to PDF | side, size, margin, one file | 10965; no margin, since the picture is the page |
| PDF to JPG | each page, **or all pictures in it** | 10964; the pictures: *Save All Pictures…* joins it there |
| PDF to Word, PowerPoint, Excel | by another maker's engine; scans need OCR, paid | 10963: tables and text, no look-alike |
| PDF to PDF/A | parts 1 to 3; the desktop program checks too | 11053, 11055 |
| Edit | text, pictures, shapes, pen; changing text that stands there | 10800 to 10811, 10828 |
| Page numbers | facing pages, *first page is a cover*, from which page, *Page {n} of {p}* | 10820 has all |
| Watermark | words or a picture, nine places or repeated, over or under the page | 10821 |
| Crop | one frame for this page or all | 10824 |
| Forms | finds the fields, or by hand | 10960, 10834 |
| Unlock, protect | password; what may be done | 10974, 11063 |
| Sign | drawn; by certificate (paid); **ask others to sign**, with order, reminders, record | 10917, 10925; asking others needs a server: 10962 |
| Redact | words, pages, telephone and card numbers; paid: names, addresses, numbers of persons | 10954, 10955 |
| Compare | words, or both pages over each other in colour; scrolled together; list of changes | 10950, 10951 |
| Summarise, translate, **to Markdown** | by a model on its servers | stage A; Markdown from the tags: 10963 |
| **Workflows** | tools in a row, kept (one free) | 11050, 10969 |
| desktop: **a right click on a file** compresses or converts without opening a window; many files at once | | 11072, 11051 |

## Where the others differ

| | what iLovePDF has not |
|---|---|
| **PDF24** (free, Germany; the web and a Windows program) | **Compress has *Rasterize heavy graphics* by name**, beside *at most* so many MB, streams that are there twice, unused letters of fonts, grey pictures, and *strip structural information* [p-compress]. A tool of its own turns every page into a picture and warns that text pages usually get larger [p-raster]. Lay over, halve pages, booklet, poster, several on a sheet, header and footer, viewer settings, search in many files; **electronic invoices**: made, checked, their XML shown [p-tools] |
| **Sejda** (web and a desktop program for three systems) | alternate and mix (front and back sides), split in half, split where words change, **rename files by words on the page**, Bates, bookmarks, mirror pages, grey, **remove all notes**, straighten scans, flatten, workflows [s-tools] |
| **Smallpdf** (web, Windows) | flatten, chat with the document, questions made from it; three levels of compression, two of them paid [m-tools] [m-compress]; no word found on heavy drawings |

## What the plan takes from this

| | | where | stage | rounds |
|---|---|---|---|---|
| 1 | A page is drawn as a picture where its painting is what is heavy | 11056, amended | 4, smaller plan | 3 |
| 2 | *At most 10 MB*: one types the size a portal allows, and sees what it costs | 11056, amended: it had refused this | 4, smaller plan | in 1 |
| 3 | Errands without an open document, and the next one offered | [11130](../adr/11130-an-errand-can-begin-without-a-document-and-the-next-one-is-offered.md) | 4, smaller plan | 2 |
| 4 | Crooked scans are straightened, sideways ones turned | [11129](../adr/11129-a-crooked-scan-is-straightened-by-turning-the-page.md) | 9 | 2 |
| 5 | Fields and notes made part of the page | a tick in *Save a Clean Copy…*, 10842 | 2, smaller plan | in 10842 |
| 6 | Pictures in grey | a tick under *More* of *Make Smaller…*, 11056 | 4 | in 1 |
| 7 | All pictures of a document saved | 10964 (`images` does it on the command line) | with 10964 | – |

Not taken: *asking others to sign*, office files and web pages into PDF, look-alike Word files, for the reasons the [plan](plan.md) gives; mirrored pages, grey pages as a verb, files renamed by their words (11057 names the pieces
of a split so; a file that is not split has a file manager); electronic invoices, which are attachments one can see and save here already: making and checking them is another trade's rules. It is worth asking again when somebody misses it.

## Sources, all read 2026-12-28

| key | address |
|---|---|
| i-home, i-desktop, i-price, i-faq | <https://www.ilovepdf.com/>, <https://www.ilovepdf.com/desktop>, <https://www.ilovepdf.com/pricing>, <https://www.ilovepdf.com/help/faq> |
| i-guide, i-terms | <https://www.ilovepdf.com/help/documentation>, <https://www.ilovepdf.com/help/terms> |
| i-compress | <https://www.ilovepdf.com/compress_pdf>; which level for which size: <https://www.ilovepdf.com/blog/compress-pdf-to-specific-size>. Neither says how it treats drawings |
| the tools of the table | the page of each under <https://www.ilovepdf.com/>: `split_pdf`, `merge_pdf`, `organize-pdf`, `scan-pdf`, `ocr-pdf`, `repair-pdf`, `compare-pdf`, `pdf-forms`, `redact-pdf`, `crop-pdf`, `edit-pdf`, `sign-pdf`, `pdf_to_jpg`, `jpg_to_pdf`, `html-to-pdf`, `pdf_to_excel`, `convert-pdf-to-pdfa`, `add_pdf_page_number`, `pdf_add_watermark`, `protect-pdf`, `unlock_pdf`, `translate-pdf`, `pdf-summarize`, `pdf-to-markdown` |
| p-tools, p-compress, p-raster | <https://tools.pdf24.org/en/all-tools>, <https://tools.pdf24.org/en/compress-pdf>, <https://tools.pdf24.org/en/rasterize-pdf> |
| s-tools, s-compress, s-flows | <https://www.sejda.com/>, <https://www.sejda.com/compress-pdf>, <https://www.sejda.com/workflows> |
| m-tools, m-compress | <https://smallpdf.com/pdf-tools>, <https://smallpdf.com/compress-pdf> |

*Not found*: whether iLovePDF keeps the text of a page it draws; what PDF24 calls heavy; any product that says beforehand which pages it will draw.
