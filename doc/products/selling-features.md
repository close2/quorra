# What the products sell, and what we have of it

Round 3461, read on 2026-12-28. The pages behind each statement are in [`selling-features-sources.md`](selling-features-sources.md); a key in
square brackets names its row. How each feature works in the window, and how it goes wrong, is in
[`selling-features-how.md`](selling-features-how.md). What is said of ours was read in the code at the line given.
Menus are 3458's, editing 3459's, signing 3460's, our command-line programs 3462's.

## Product by product

### Adobe Acrobat

**Put first**: the assistant. The page of what is new (9 December 2026) is nearly all of it: edit by asking, a summary bar over a document, podcasts,
presentations, collections of documents one can question, proposals for redaction [A-new]. Older strengths come below: editing, converting, comparing, signing, protecting [A-plans].
**Editions**: Standard edits, organises, converts, fills, signs and sets passwords. Pro adds recognising text, comparing, redacting and web forms. Studio
adds the assistant and the collections. Acrobat Pro 2024 is a desktop licence for three years, paid once [A-plans, A-versions]. Prices are not in the page text;
one review gives 13 US dollars a month for Standard on a yearly contract [R-techradar], another up to 30 a month for Pro [R-g2].
**Praised**: the fullest set of features, and the program the others are measured by [R-pcworld, R-techradar].
**Left for**: slowness and memory, crashes, an installer of hundreds of megabytes, the assistant opening while one only wants to copy a line, features that
move between versions, the subscription [R-slow, R-why, R-alt]. Adobe's own answer describes how to switch the assistant off [R-slow]; it is on when delivered [A-aioff].

### Foxit PDF Editor and Reader

**Put first**: a cheaper alternative to Acrobat, then its assistant [F-editor]. **Editions**: Editor 129.99 US dollars a user and year; Editor+ 159.99, with
phones, Smart Redact and a yearly allowance of signing envelopes; a licence bought once also exists [F-price]. The Reader is free [F-reader]. **Praised**: a ribbon
people know from Office, large files without delay, OCR in the ordinary edition [R-g2, R-techradar]. **Left for**: edited text that comes out in a slightly
different font, advanced functions deep in the menus [R-g2].

### PDF-XChange Editor

**Put first**: how much is free, about 70 per cent of the functions, and a licence that is bought rather than rented [X-editor]. **Editions**: Editor 60 euro,
Editor Plus 76, with a year of updates; Plus adds better OCR, making forms and comparing [X-editor]. Windows only. **Praised**: the price, and that a reviewer
never had to change to another program [R-xchange]. **Left for**: a review finds it plain rather than pleasing [R-xchange]; more was not found. Its assistant works
only with a key the person brings [X-ai].

### Nitro

**Put first**: PDF, signing and the assistant in one contract [N-price]. **Editions**: Classic, bought for three years, Windows, without the assistant; Editor, Pro+
and Enterprise by subscription, with yearly allowances for signing and redaction [N-price]. Prices by region: not found in the page; a review gives 15 US dollars
a month [R-pcworld]. **Praised**: the Office ribbon, a trial that locks nothing [R-pcworld]. **Left for**: not found.

### Wondershare PDFelement

**Put first**: the assistant again: ask, translate, rewrite [W-home]. **Editions**: by quarter, year, two years or once; the shop shows sale prices, so a figure
from it would mislead [W-home]. **Praised**: easy to begin with, work on hundreds of files at once, making fields out of a scanned form [R-g2]. **Left for**: slow and sometimes
crashing on large files with many pictures, little connection to other stores [R-g2].

### Tungsten Power PDF

**Put first**: no subscription, and control for a company: the buyer chooses whether an assistant is installed at all, and whose [T-home]. **Editions**: Standard and the Mac edition
135 US dollars once, Advanced 185 once, Business by offer [T-home]. **Praised, left for**: not found; the review pages do not answer. It has what nobody else
lists together: comparing a PDF with a Word file, folders watched for scans, reading aloud to a sound file, searching by pattern [T-home, T-watched].

### Bluebeam

**Put first**: drawings: measuring, a list of every mark with its sums, overlaying two states of a plan, meetings on one drawing [B-price]. **Editions**: Basics 260 US dollars a
user and year; Core, where overlaying begins; Complete; Max with an assistant [B-price]. Reviews: not found.

### The free ones

- **SumatraPDF** is the surprise of the study. The 3.7 pre-release runs on Windows, macOS, Linux and in a browser, and it compares, recognises text with the system's own engine, reads
  aloud, shows a page as flowing text, searches folders, finds and redacts, and answers assistants on the same machine [S-new, S-compare, S-ocr, S-mcp]. Free of charge.
- **Microsoft Edge**: reading aloud, ink, protected files of Microsoft 365, policies for a company [E-pdf, E-policy]. **Chrome**: an assistant that reads the open tab,
  after signing in [C-gemini]. **Firefox**: text, drawing, pictures with a description, highlights, a stored signature [M-pdf].
- **Apple Preview**: fills forms from one's contacts, combines, sets passwords, makes files smaller; one of the reviews tells owners of a Mac to look no further [Q-preview, R-pcworld].
- **Okular**: reviewing, a table selection, speaking a page, colours of the page changed, white margins cut off [K-book]. **Papers**: reading, searching, printing [G-papers].
- **Stirling PDF**: many tools in a browser on one's own server, joined into pipelines [O-stirling]. **PDF Arranger**: pages by hand and nothing else [Z-arranger].

## The table

**There** means a person can do it in our window today. **Partly** means that the machinery exists and the window does not offer it, or that half of it is offered.
For the products a mark means that the page read shows it: **y** yes, **p** in a dearer edition or a part, **–** not found on the pages read, which is not the same as absent.
A is Acrobat, F Foxit, X PDF-XChange, N Nitro, W PDFelement, T Power PDF, S SumatraPDF.

| Feature | A | F | X | N | W | T | S | Ours | Where in ours | ADR |
|---|---|---|---|---|---|---|---|---|---|---|
| Compare two documents | p | y | p | y | y | y | y | missing | only a comparison of pictures for our tests, `crates/raster-compare/src/lib.rs:127` | 10950 |
| Lay two drawings over each other | p | – | – | – | – | – | y | missing | as above | 10951 |
| Recognise text in scans | p | y | p | y | y | y | y | missing | invisible text under a picture is written, for archives: `crates/pdf-archive-convert/src/fonts/photographed/text_layer.rs:1` | 10952 |
| Correct what was recognised | p | y | – | – | – | y | – | missing | | 10953 |
| Mark and apply redaction | p | p | y | y | y | p | y | there | marking and removal into a new file in every window but the confined ones; `crates/viewer-host/src/blackout.rs` | 10954, 11410 to 11413, 11449 to 11452, 11495 |
| Find words and redact them | p | p | y | – | – | p | y | partly | every place of a word; no patterns such as account numbers; `crates/viewer-host/src/blackout/every_place.rs` | 10955, 11412 |
| Remove hidden information | p | y | y | y | y | y | – | missing | | 10956 |
| Comment on a page | y | y | y | y | y | y | y | partly | highlight, strike out, free text: `menu.rs:239` to `:241`; note, reply and state in the core only, `crates/viewer-core/src/command.rs:1566` | 10957 |
| List of all comments | y | y | y | y | y | y | y | there | the panel *Comments*, `crates/viewer-host/src/comment_list.rs` | 10957, 11378 |
| Summary of comments | y | y | y | – | y | – | y | missing | | 10958 |
| Review with others | y | y | – | p | y | y | – | partly | comments of an FDF or XFDF file are read, `crates/pdf-model/src/xfdf.rs:133` | 10959 |
| Fill forms, with calculations | y | y | y | y | y | y | y | there | `crates/pdf-model/src/aform/`, `crates/pdf-model/src/variable_text.rs` | |
| Design forms, find fields | y | y | p | y | y | y | – | missing | | 10960 |
| Data of many forms into a table | y | y | y | – | y | y | – | missing | | 10961 |
| Send forms and follow answers | y | y | – | – | – | p | – | partly | a form's own submit button works, `crates/viewer-host/src/submit.rs:1` | 10962 |
| To Word, Excel, PowerPoint | y | y | y | y | y | y | p | missing | text by section as JSON: `crates/pdf-model/src/retrieval.rs:77` | 10963 |
| Pages and pictures as image files | y | y | y | y | y | y | y | partly | command line: `crates/pdf-transform/src/render.rs:110` | 10964 |
| Make a PDF from other files | y | y | y | y | y | y | p | missing | | 10965 |
| Virtual printer | y | y | p | – | – | – | – | missing | | 10966 |
| Combine files | y | y | y | y | y | y | y | partly | command line: `crates/pdf-transform/src/merge.rs:258` | 10967 |
| Portfolios | y | y | y | y | y | y | – | partly | shown, `crates/pdf-model/src/collection.rs:75`; not made | 10968 |
| Many files at once, saved steps | p | p | y | y | y | p | – | partly | one command line for each file | 10969 |
| Preflight | p | p | – | – | – | – | – | partly | PDF/A: `crates/pdf-archive/src/lib.rs:120`, asked by a command line | 10970 |
| PDF/A | y | y | y | y | y | y | – | there | `menu.rs:193`, `crates/pdf-archive-convert/src/lib.rs` | |
| Accessibility check | p | p | y | – | – | p | – | partly | checks for writers, `crates/pdf-model/src/pdfua.rs:66`; no window or command asks them | 10971 |
| Accessibility repair | p | p | y | y | – | p | – | missing | | 10972 |
| Screen readers | y | y | – | – | – | y | y | there | `crates/viewer-accessibility/src/tree.rs:363` | |
| Reading aloud | y | y | y | – | y | y | y | missing | | 10973 |
| Set a password | y | y | y | y | y | y | y | there | in every window but the confined and the Windows one, `crates/viewer-host/src/locked.rs`; command line: `protect` | 10974, 11375 |
| Rights services | y | y | – | y | – | y | – | missing | | 10975 |
| Measure | y | y | y | y | y | y | y | partly | `crates/viewer-host/src/measuring.rs:45`; one measurement, never listed | 10976 |
| 3D models | y | y | y | – | – | y | – | missing | excluded, `doc/scope-ratifications.md` | 10977 |
| Recent files, last page | y | y | y | – | y | y | y | there | after a yes, in every window but the confined ones; `crates/viewer-host/src/remembered.rs` | 10978, 11402 to 11406, 11442 to 11444 |
| Dark or coloured page | – | y | y | – | y | – | y | missing | | 10979 |
| Page as flowing text | y | y | – | – | p | – | y | missing | named as not had: `crates/pdf-model/src/view/script_model.rs:1352` | 10980 |
| Tabs, full screen, two pages | y | y | y | y | y | y | y | there | `crates/viewer-host/src/documents.rs:91`, `presentation.rs:26`, `crates/viewer-core/src/layout.rs:82` | |
| Two documents side by side | – | y | y | – | y | – | y | missing | | 10981 |
| Find in one document | y | y | y | y | y | y | y | there | whole words, same capitals, the number, and the list `crates/viewer-host/src/find_list.rs`; no pattern | 10982, 11479 to 11482 |
| Find in a folder | – | y | y | – | – | y | y | missing | | 10982 |
| Recover unsaved work | – | y | y | – | – | – | – | partly | after a worker's death only, `crates/viewer-host/src/kept_edits.rs:1` | 10983 |
| Cloud stores | y | y | y | y | y | y | – | missing | | 10984 |
| Phones and tablets | y | p | – | p | y | – | – | missing | | 10985 |
| Plug-ins | y | y | y | – | – | y | – | missing | a C interface exists, `crates/viewer-ffi/` (3462) | 10986 |
| Assistant | p | p | p | p | y | p | y | missing | | 10987 |
| Settings kept, settings by a company | y | y | y | y | – | y | y | missing | nothing is kept: `crates/viewer-host/src/preferences.rs:1` | 10988 |
| Installation packages, updates | y | y | y | y | y | y | y | partly | archives per system from `.github/workflows/snapshot.yml` | 10989 |
| A renderer locked away | p | p | – | – | – | – | – | there | `crates/pdf-sandbox/src/lockdown.rs:54` | 10990 |
| Restrictions the reader sets | – | – | – | – | – | – | – | there | `menu.rs:231`, `crates/viewer-host/src/restriction.rs:73` | 10990 |
| Being told what was not drawn | – | – | – | – | – | – | – | there | `menu.rs:232`, `crates/viewer-host/src/status.rs:12` | 10990 |

Bates numbers, headers, watermarks and crop marks are 3459's; stamps too. Bulk signing and sending for signature are 3460's.
