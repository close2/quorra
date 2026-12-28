# How each selling feature works in the window, and how it goes wrong

Round 3461, read on 2026-12-28; keys in square brackets are rows of [`selling-features-sources.md`](selling-features-sources.md). The proposal
for each feature is its ADR, 10950 to 10990; this page is the map the ADRs argue from. Nothing was seen running. Where a way of going wrong has no key, it is
our own conclusion from how the feature works; the same holds in the ADRs.

## Comparing two documents

Acrobat, Foxit, PDF-XChange, PDFelement and Power PDF work alike: a command, a dialogue with the old file on the left and the new one on the right, a page range, a
choice between words only and everything, then a wait, then **a new document** whose first page counts the changes and whose pages stand side by side with coloured
marks [A-compare, F-manual p. 101, X-compare, W-compare, T-compare]. Next and Previous walk through; a filter hides formatting. SumatraPDF makes no report: the two open
documents stay two panes that scroll together, and a key goes to the next change [S-compare].
**Goes wrong**: old and new the wrong way round, which is why Acrobat has arrows to swap them; a page put in shifts everything after it, so
the better ones match pages first; a scan has no words; Foxit leaves comments out of the comparison. There is nothing to undo, since neither file is touched.
**Better specialists**: ABBYY compares across formats, shows warnings while it works, remembers pairs, and saves the list of differences as a Word file with tracked changes or a table [Z-abbyycmp].
Draftable compares a Word file with a PDF [Z-draftable]. DiffPDF offers words or appearance and nothing else to decide [Z-diffpdf]. diff-pdf answers with an exit status, for scripts, and lets one
nudge one page over the other with the arrow keys [Z-diff-pdf]. SumatraPDF aligns two drawings by two points and shows old in red and new in blue [S-compare].

## Recognising text, and correcting it

Foxit notices a scan as it opens and offers the command [F-manual p. 129]; Acrobat offers it when a person tries to select text on a scan [A-ocr]. The dialogue asks pages and
language. The choice that matters is the result: the picture kept with invisible text below it, or editable text that replaces the picture [F-manual, N-ocr, W-ocr].
Correction goes word by word through doubtful places: the picture of the word, what was read, accept, next [A-suspects].
**Goes wrong**: the wrong language; crooked pages; the editable result changes how the page looks; a file that already had text gets it twice. Adobe advises a copy first [A-ocr].
**Better specialists**: OCRmyPDF keeps the original pictures, straightens, turns pages, skips pages that have text, writes PDF/A, and names what its engine cannot do: it does not know
the language, may read two columns as one, and may report nonsense as text [Z-ocrmypdf]. It says of itself that it should run only on files one trusts [Z-ocrsec]; that is our opening.
SumatraPDF uses the engine of the system and recognises while one reads, without writing anything until asked [S-ocr].

## Forms

**Making**: Acrobat and Foxit find lines and boxes and lay fields over them, then a person corrects names and kinds [A-form]; PDF-XChange and PDFelement do so too [X-forms, W-form].
**Collecting**: Acrobat gathers answers into a portfolio and exports a table [A-formdata]; PDFelement reads the same places out of many files into a table [W-data].
**The other way round**: PDF-XChange fills one form many times from a table, matching columns with fields by name [X-fill].
**Sending and following** goes through the maker's cloud, with a tracker of who has answered [A-formshare]. **Goes wrong**: fields found where none are, names such as Text1, a
table with one column for each spelling of a name.

## Redaction, and what is hidden

Everywhere it has two steps: mark, then apply. Acrobat marks by dragging or by finding words and patterns, with a list to tick; applying asks whether hidden information should go too, and saves
a new file [A-redact]. Before that, everything can be undone; after the save, nothing. Removing hidden information is a list of kinds with counts: remove all, or choose [A-sanitize].
**Goes wrong**: marked but never applied, so a black box lies over text that is still there; metadata, bookmarks and attached files still name the person; Power PDF warns that
the same name in the same folder overwrites the only original [T-redact]; blurred text that can be guessed, which PDF-XChange offers as a look [X-redact]. Foxit turns a whole page into a picture where
objects overlap [F-manual p. 371]. An assistant's proposals are limited per year by contract [N-price] and leave the machine.

## Comments and review

A pane lists every comment, sorted by page, author, date or kind, with filters, replies and a state [A-track, N-comments]. The summary is a document of its own: PDF-XChange groups by six properties and can leave replies out [X-summary].
Shared review: Acrobat puts the file in its cloud and people comment in a browser without an account [A-share]. Foxit does without a cloud: a shared folder, looked at every few
minutes, with a tracker [F-manual p. 288]. Power PDF does it across an office network [T-home]. **Goes wrong**: two people write into copies, and somebody has to merge them; Nitro has a
command for that [N-comments].
**Better specialists**: Zotero makes notes from all highlights of a document, each with a link back to its page [Z-zotero]; Skim lists notes beside the page and takes snapshots of a figure [Z-skim];
Bluebeam sums marks as a table [B-price].

## To other formats, from other formats, the printer

To Word: a layout that looks the same or text that flows. To Excel: a sheet for each table, page or document, with the separators for numbers stated [A-word, A-excel].
**Goes wrong**: the look is kept by text boxes that nobody can edit, or the text flows and the page falls apart.
The virtual printer makes an untagged file without bookmarks or links, which Adobe says itself, and points to its Office add-in [A-printer].

## Combining, portfolios, many files at once

Combining shows the files as tiles in order, opens one into its pages, and goes on when one file fails if told to [A-combine]. Nitro also begins from the file manager [N-combine].
A portfolio keeps the files as they are inside one [A-portfolio]. PDF Arranger is the best at pages: every page of every file in one field, moved by hand [Z-arranger].
Saved steps: a list of commands, the files or a folder, where to put the results, stop and resume, a report [A-actions, X-editor, N-batch, T-batch]. Power PDF warns that a portfolio is processed at its cover only [T-batch] and can watch a folder [T-watched].

## Checking: preflight, PDF/A, accessibility, reading aloud

Preflight runs a profile of checks, some with a repair, and writes a report as text, XML or a PDF whose layers show the places [A-preflight]. The accessibility check gives a tree: passed, failed, to be checked by a person;
each entry can be repaired, skipped or explained [A-ua, X-ua]. **Goes wrong**: automatic tags that pass the check and read nonsense.
**Better specialists**: PAC is free, checks at once, and shows what a screen reader would say in a view a sighted person can read [Z-pac]. veraPDF checks PDF/A and PDF/UA against published rules [Z-vera].
Reading aloud: one page or to the end, pause, voice and speed [A-reading, W-aloud, E-pdf]; SumatraPDF underlines the words as it goes [S-aloud]; Power PDF follows the tags and repeats a table's headings [T-aloud].

## Protecting

Password: one to open, one for permissions, which rests on each reader's obedience [A-password]. Certificate: a list of people. Rights services: the file asks a server at every opening, and the
owner can withdraw it [A-server]; Edge opens files of Microsoft's service [E-pdf]. **Goes wrong**: the password is lost and nothing helps; the server goes away and the file is gone.

## Measuring, 3D, drawings

Set the scale by drawing over a length one knows, then distance, perimeter, area [N-measure, W-measure]; snapping to lines [A-geo]; a table of all measurements [B-price, S-new].
**Goes wrong**: a scale set for page one and used on page two. 3D has its own toolbar, model tree and saved views, and is off until trusted [A-3d, F-manual p. 59].

## Reading comfort

Tabs, sessions kept by name [X-sessions], recent files with pins [X-history], night page and coloured paper [W-night, K-book], flowing text [A-reading, S-read], margins cut away [K-book], a list of results over a folder with patterns [S-find, T-folder], every
command by typing its name [Z-sioyek, S-new]. sioyek shows the figure a line speaks of in a small window, without a link in the file [Z-sioyek].
**Goes wrong**: a night page that turns photographs into negatives; flowing text that loses tables; a list of recent files on a machine that others use.

## Cloud, phones, plug-ins, assistants, companies

The assistant sits in a side pane, summarises on opening, and answers with small numbers that lead to the passage [A-ai]. **What is sent**: the text goes to the maker's servers and is limited by month [A-ailimits];
Nitro uploads the document [N-ai]; PDF-XChange sends to the service whose key the person gave, and can ask before a large message [X-ai]; Power PDF lets the company bring its own [T-home]; SumatraPDF starts a program the person already has, and only when asked [S-ai].
It is on when delivered in Acrobat and off by a setting [A-aioff]. This is what people write angry letters about [R-slow, R-why].
Companies ask for silent installation, settings that cannot be changed, a switch for each feature and for the network [A-admin, T-home, E-policy]; SumatraPDF does it with one text file beside the program [S-restrict].

## Our own strengths

Nobody means: on none of the pages read.

| Ours | Does anybody sell it? | How a person would notice it | What it answers |
|---|---|---|---|
| Opens at once | the makers say fast, without a figure; users of Foxit praise large files [R-g2] | nothing appears before the page does; the figure can be asked for | the first complaint about Acrobat [R-slow] |
| Draws as specified | nobody sells it; it shows only where others fail | notices on what was not drawn (`crates/viewer-host/src/menu.rs:232`) | text that comes out in another font [R-g2] |
| The locked renderer | Acrobat and Foxit have it, with a yellow bar that invites one to leave it [A-protected, F-manual p. 59] | today: hardly at all | OCRmyPDF's own warning [Z-ocrsec] |
| Restrictions with four levels | nobody | the list of levels, `menu.rs:231` | files that forbid copying to the person who reads them |
| Honest reports | nobody; the nearest is a preflight report | a redaction refused rather than cut wrong, `crates/pdf-transform/src/redact.rs:128` | black boxes over living text |
| Nothing leaves the machine | Xodo and Stirling PDF sell it, SumatraPDF practises it [O-xodo, O-stirling, S-ai] | no account, no assistant, a question before a form is sent | the assistant nobody asked for [R-why] |

Speed, an untouched desktop and silence about oneself are what people who leave Acrobat ask for. They are ours already, and the window does not say so: ADR 10990.
The strengths do not answer everything: a person who needs OCR on Tuesday buys the program that has it.
