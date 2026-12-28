# Changing text on the page

Status: **study**, read on 2026-12-28. Keys in square brackets are in [editing-sources.md](editing-sources.md).

## What a person means by "change this line"

Four different wishes wear the same words, and the programs mostly serve the third for all of them.

| wish | example | what must not happen |
|---|---|---|
| mend a letter | *recieve* to *receive* | anything else moves |
| change a value | a date, a price, a name | the column or the right edge moves |
| change what is said | a sentence is longer afterwards | the paragraph runs into the next |
| write further | a new paragraph | what lies below is covered |

## By product

| product | how it is done | what it does to the rest | the font |
|---|---|---|---|
| Acrobat [A-text] [A-box] [A-format] | *Edit*, a click in the text, a blue box with handles; a click outside keeps it; undo from the menu | sets the box again and wraps in it; a wider box wraps anew | must be installed; else colour and size only; a fallback is chosen in the settings [A-font] |
| Foxit [F-manual] | *Edit text* takes a paragraph; blocks are linked or joined by *Link & join text*; a reflow mode with *Apply* and *Exit* | wraps in the linked blocks and covers what comes after the last | the object tool needs it installed |
| PDF-XChange [X-text] [X-objects] | *Edit text*; handles in yellow to size, green to turn; style copied from one place to another | paragraph settings, hyphenation; *Replace fonts* may be allowed to widen columns [X-page] | rules for replacing, missing signs from another |
| Nitro [N-text] | double click; a floating bar; guides | wraps in the paragraph box | a similar one by itself, else a general one, "verify" |
| PDFelement [W-guide] | *Edit*, then a paragraph or line mode that is first switched on in the settings | by paragraph or by line | *not found* |
| Tungsten [T-text] [T-adv] | *Edit text* for small things, *Advanced edit* for more | says that it may change the flow and the accessibility | asks before it takes another |
| FlexiPDF [S-edit] [S-merge] [S-split] | text tool; marks for spaces and breaks in pink while editing; boxes merged and split by hand | too much text is hidden, a small square says so [S-overflow] | a table of signs to correct by hand [S-remap] |
| Bluebeam [B-text] | *Edit text* changes the content itself | **does not wrap**; "minor changes" only; refused on a signed document | asks for another |
| PDF Expert [R-text] | a click takes the paragraph, with Option held a single line | *not found* | *not found* |
| Inkscape [V-inkscape] | on opening, what to do with each font: outlines, keep the name, another font, leave out | lines as separate pieces | the other way in outlines everything with the embedded glyphs [V-import] |
| LibreOffice Draw [V-draw] | *Consolidate text* joins boxes that were lines | paragraphs mended by hand after | *not found* |
| Affinity [V-affinity] | on opening, lines grouped to frames or not | *not found* | must be installed [U-affinity] |
| Preview, Firefox, SumatraPDF, PDF Arranger [O-preview] [O-firefox] [O-sumatra] [O-arranger] | page text is not changed; text is laid above the page | nothing | nothing |

**The best idea found** is not in an editor's text tool but in the replace dialogue of the engine that Ashampoo's program uses [S-reflow]: after a
replacement a person chooses *containing paragraph*, *containing line* or *new text only*, and the manual says of each what it risks. It is the four
wishes above, asked in the right words, in the wrong place.

**How it goes wrong.** [U-same], [U-drop], [U-kerning], [U-spacing] and [U-font] in the first list of [editing.md](editing.md). Inkscape shows the opposite
fault: it keeps every position, and typing then stacks letters, because the positions were kept as numbers for places in the string and not for the
letters that stood there [U-inkedit] [U-inkedit2]. Its maintainers refused to give up exact placement for easy typing. Both can be had: keep the
position of each letter that stays, and place only what is new.

## Lists, columns, pages

Acrobat sets bulleted and numbered lists: Enter adds an entry, Tab a level [A-lists]. Text that runs on into another column or page is linked by hand,
by clicking the blocks in order, which then show numbers, in Foxit and FlexiPDF [F-manual] [S-flow]. FlexiPDF keeps the link in the file if a setting is
on. Nobody was found who does it unasked. When the last block is full, Foxit covers what follows; FlexiPDF hides the rest and shows a square.

## Find and replace

Foxit replaces one or all, with whole words and case [F-manual]; Tungsten over several files [T-find]; FlexiPDF also looks for fonts, sizes, colours,
bookmarks and links [S-find]. Acrobat replaces one at a time, and a question about 2500 places in 33 pages has been answered since 2015 with *no*
[U-replaceall]. The answer given there, to redact and lay text over it, is what people do instead.

## Spelling

Acrobat checks in a dialogue, comments and fields included, with a dictionary of one's own [A-spell]; FlexiPDF by F7, page text included, and warns that
an unreadable word there means the text could not be read from the file [S-spell]; PDFelement underlines in red while one types [W-guide]; Bluebeam
checks marks and fields and *marks* mistakes in the page [B-menu].

## Right to left, and upright

Foxit has a button for the direction [F-manual], PDFelement vertical text [W-guide]. In Acrobat letters typed into added text stand apart and in the
wrong order, reported from 2012 to 2025 [U-rtl].

## Scanned pages

Acrobat recognises the page when *Edit* is opened and turns the picture into text and pieces of picture; it advises a copy, and doubtful words are walked
through one by one [A-scan] [A-suspects]. PDF-XChange lays unseen text over the picture by default, and only its larger edition replaces the picture
[X-scan].

## Where we stand

Nothing of this is in any window. Below the windows, the parts are nearly all there: every code placed on the page and its place
(`crates/pdf-transform/src/redact/text.rs:650`), a string rewritten so that what stays does not move (`:381`, `:445`), a form shared by several pages
copied before it is changed (`redact/forms.rs`), the result read again and checked (`redact/verify.rs`), a font cut to what is used and put into the file
with its licence asked (`crates/pdf-font/src/embed.rs:101`, `:287`), letters joined and set right to left (`crates/pdf-font/src/shaping/`), lines
broken (`crates/pdf-model/src/variable_text.rs`). RFC 0005 is a draft for the smallest of the four wishes; ADRs 10800 to 10809 take it further and say
where they differ.
