# Review 3350 — The mended copy and its neighbours, read again

2026-12-26. A read-only audit of rounds 3349 (ADRs 10326 to 10331), 3334 (ADRs 10238 and 10241), 3339 (ADRs 10270 to 10274), 3342 (ADRs 10286 to
10289) and 3333 (ADRs 10226 to 10232), read at `7447200be`. It was worked in the worktree `pdf-viewer-audit3350`. Nothing was built or run: every
finding rests on the code read, and each names the test a fix round writes first. A test named here has not been seen red.

Findings: [findings.json](3350-the-mended-copy-and-its-neighbours-read-again-audit/findings.json). **1 high, 3 medium, 1 low.**

| id | severity | what | group |
|---|---|---|---|
| 3350-C01 | high | In the whole copy of a file cut short, a new object takes a number the kept part still refers to, and the annotation is written over | G1 |
| 3350-C02 | medium | A file with usage rights in an indirect `/Perms` and a rebuilt table can no longer be saved at all | G1 |
| 3350-C04 | medium | On a page made from the document's own template a note, text box, markup or attached file is dropped in silence | G2 |
| 3350-C05 | medium | The archive verb numbers its new objects the same way, so a lost object's reference names one of them | G1 |
| 3350-C03 | low | An update says a page read in part was written, and wrote only its `/Annots` array | G1 |

## Whether the train may carry it

Not before C01 is mended. C01 is older than round 3349: it stands since the whole copy of a rebuilt file was first offered (ADR 10241). The original
file is untouched, but the unsaved mark comes off and the person's note is in no file. C02 is new in round 3349; it refuses out loud and loses
nothing until the window closes. C03, C04 and C05 can follow; C05 has
C01's cause and is mended with it if the number is chosen in `next_object_number`.

## C01, how it comes about

- A file cut short has no trailer, so the table is found by searching and states no `/Size`. The next number is the highest object found and one.
- In a file numbered in order, the first object lost has exactly that number, and the kept part still names it.
- Smallest case: `1` catalog, `2` page tree, `3` page with `/Annots 4 0 R`, end of file. The person adds a text box.
  1. The annotation is allocated as `4 0`.
  2. `write_additions` puts the annotation under 4.
  3. It reads the page's `/Annots`, a reference to 4, asks the update for 4 and is given the annotation, which is no array, so the list is empty.
  4. It puts `[4 0 R]` under 4. The annotation is gone, and the array holds itself.
  5. The copy's check asks whether 4 is reached. It is. The copy is accepted and the unsaved mark comes off.
- The same with other entries: `/Kids [3 0 R 4 0 R]` makes the annotation a kid of the page tree; `/Contents [… 5 0 R]` draws the annotation's appearance
  as page content; a catalog with `/AcroForm 4 0 R` has a form made for the text box's font under 4 and then the text box written over it.
- What the standard says of the lost object is §7.3.10: a reference to an undefined object "shall be treated as a reference to the null object".
- The archive verb has the same cause (C05): its walk asks the objects it adds before the source, in the source's numbering.
- Not met by a linearised file or by a file cut inside an update, where an earlier trailer states a `/Size` past the lost numbers.

## 1. The mended copy: what was walked

May the new check refuse an ordinary file? Each edit was followed to the objects it replaces, and from the catalog to those objects.

| edit | reached by | result |
|---|---|---|
| text typed into a field, and one whose `/V` is on a `/Parent` | the page's `/Annots`, or the form's `/Fields` | held |
| a note added, retyped, then deleted | nothing is written for one added and deleted | held |
| a new appearance stream | always a new number, named by the widget written with it | held |
| an imported `/AP`, a popup | its annotation | held |
| an annotation hidden by a script, then deleted | freed objects are left out of the check | held |
| structure elements, XFA datasets, metadata | the catalog | held |
| `/AcroForm`, `/DR`, `/Font`, the name tree, a file attached and detached | the catalog, as the update has it | held |
| an edit undone | the replay leaves none of it | held |
| pages an import added, with and without an object | the tree they are spliced into; a page that cannot be is counted and the copy refused | held |
| usage rights withdrawn | nothing, once the copy drops `/Perms` | **C02** |
| an annotation on a page whose `/Annots` was lost | itself | **C01** |

The tree written for pages found by searching:

- `/Resources`, `/MediaBox`, `/CropBox` and `/Rotate` are taken by the page's own reference to a parent (§7.7.3.4), then `/Parent` is the new node and `/Count` the
  number of kids. A page found twice has one number and is one kid. The search stops at its own bound, far below what `/Count` holds.
- The new node's number is counted after those already given to the person's additions, and the save's own numbers after the node's.
- A page cut short is written as the entries that could be read and is told as such. The copy does not claim its content.
- Page labels keep their index, because the kids stand in the order of the window. Destinations and outline items name page objects, whose numbers stay.
- Where `/Root` names no catalog, one is made. A file attached to such a document has no name tree and the copy is refused by name, as ADR 10327 decides.
- `preSave` and `postSave` each run once for the refused save, and again for the copy.

## 2. The list of passwords: what was walked

- **Bounds.** 1 000 lines, 127 bytes a line. One try costs the revision's own work; `/O`, `/U` and `/ID` are bounded before the first.
- **Order.** The empty password, then the lines as they stand, each as user and as owner password.
- **Non-ASCII.** At revisions 2 to 4 a line is converted to `PDFDocEncoding` and cut at 32 bytes; a line with a character that has no code is passed over and
  the next is tried. At 5 and 6 it is prepared by SASLprep and cut at 127 bytes; a prohibited character passes the line over.
- **A secret getting out.** Report, JSON, log, error, `Debug`, the archive's history and the wire to the confined process: only the line's number is said. The broker
  answers for the one path named, and the output cannot be written over the list.

Nothing was found.

## 3. One reading in every order: the sequences

| what is kept or spent | sequence tried | result |
|---|---|---|
| object cache | A asked while A is being read, then A again | the null given inside the cycle is not kept |
| a stream read for a value, then whole, and the other way | stream past the bound | null whole and a stream for a value, in both orders |
| `named_for_a_value` | value first, whole second | keeps only a stream without data, or null; the whole reading is not touched |
| object stream needing itself; two needing each other | S1 first, S2 first, a member first | the same nulls; only the repair recorded differs |
| a row of object streams past the depth | from its end, then from its middle; and reversed | gives up at the same stream; the reading is the same |
| a cycle that also passes the bound | from inside, from outside | "itself" or "too many" by order; the same null |
| `/Length` of A in S, whose own `/Length` names A | A first, S first | the same data; one order records a repair more |
| members of a stream whose expansion is kept | recovery at open, then any question | recovery runs in one fixed order and forgets what it read |
| two threads | each asks half a cycle | readings are told apart by thread; the first allocation is kept |
| decoded data, refused under 1 MiB | then asked under the document's bound | decoded; a refusal serves only a bound no larger |
| **decoded data, asked under 128 KiB** | **after a reader with 1 MiB decoded it** | **the answer changes: see below** |
| allowance for refused decodes | spent, then a stream decoded before and one not | the first is answered, the second refused; declared by `refuses_to_decode` |
| allowance spent while a stream of objects expands | the same stream again | the failure is kept, and stays true, since a spent allowance is never refilled |
| extents, damaged headers | any | one pass over the file, whatever was asked |
| notes of the page tree | page 40 first, then 0; an understated `/Count`; a cycle | only settled nodes are noted; the rest is walked again |

**The one that still changes an answer.** A bound of `decoded_within` counts the output of every filter of a chain, while a decode already held is handed out
whatever it cost, and callers check the length of the last output only. Take a field whose `/JS` is a stream under `[/FlateDecode /ASCIIHexDecode]` holding
one `AFSimple_Calculate` call of 50 000 bytes. Its outputs are 100 000 and 50 000 bytes, past the 128 KiB of `aform/site.rs`, so asked first the call is not
recognised. After `view/scripts.rs` has read the same stream under its 1 MiB, the same question finds the call. It is not filed: it takes one call of more than
43 KiB, in hexadecimal inside a compressed stream. A new caller with a bound near what it can use would meet it sooner.

## 4. Dates

`/ModDate`, against the form §7.9.4 gives, a year and up to eight parts more:

| input | written | said |
|---|---|---|
| `D:20261226062916+01'00` | the same, `+01'00` | nothing |
| `D:20261226062916+01'00'` | the same date | nothing |
| `D:2026` | `D:20260101000000` | nothing; month and day default to 01, the rest to zero |
| `D:20261226062916` | the same, no zone | nothing |
| `D:20261226062916Z` | `Z00'00` | nothing |
| `D:20261226062916-00'00'` | `Z00'00` | nothing |
| `D:20261226062916+` | as universal time | nothing |
| `D:20261226062916+05` | `+05'00` | nothing |
| `D:20261226062916Z05'00` | none | not read, quoted |
| `D:20261226062916+5'30` | none | not read, quoted |
| `D:20261226062916+0530` | none | not read, quoted |
| `D:20261226062916+24'00` | none | not read, quoted |
| `D:20261226062960` | none | not read, quoted |
| `D:20260230` | none | not read, quoted |
| `D:202612261` | none | not read, quoted |
| `20261226` | none | not read, quoted |
| `D:20261226 ` (a space or a zero byte after it) | none | not read, quoted |
| a UTF-16BE string of a good date | that date | nothing |
| the empty string | none | `/ModDate ""` is no date |
| a name or a number | none | `/ModDate` is no string |
| null, or no `/Info` | none | no date is stated |

`xmp:ModifyDate`, asked where `/ModDate` gives none:

| input | written | said |
|---|---|---|
| `2026` | `D:20260101000000` | no zone stated; the source is quoted |
| `2026-12-26T06:29Z` | seconds 00 | nothing |
| `2026-12-26T06:29:16.0Z` | seconds 16 | nothing |
| `2026-12-26T06:29:16.5Z` | seconds 16 | a fraction was left behind |
| `2026-12-26T06:29:16` | no zone | no zone stated |
| `2026-12-26T06:29:16+14:00` | `+14'00` | nothing |
| offset `+24:00`; hour 24; second 60; lower-case `t` or `z`; a space for `T`; a fraction with no seconds; `2026-02-30` | none | not read, quoted |
| the empty text | none | no date is stated |

"None" goes on to the packet's date with a sentence, and to the file system's where neither can be read, both quoted. Where both can be read the
dictionary's is taken. Nothing was found.

## 5. Added pages, and who asks for one

Every line of `Pages::new`, `page_count` and `page.id` outside tests in the viewer's crates:

| caller | asks | right |
|---|---|---|
| `action.rs:1183`, `attachment/filing.rs:518`, `output_intent.rs:284`, `:329`, `page_label.rs:356`, `reference.rs:328`, `xfa/package.rs:194`, `page_tree_edit.rs:312` | the file | yes, of the file's own objects |
| `pdfua.rs:1389`, `pdfua/content.rs:66`, `fonts.rs:273`, `language.rs:55`, `:268`, `navigation.rs:116` | the file | yes, a file is judged |
| `content/xobject.rs:679` | another file | yes |
| `content.rs:1765`, `:2528`, `content/reader.rs:675`, `content/annotations.rs:56` | the page's object | yes, none is "no structure, no addition" |
| `view.rs:1428`, `:1561`, `view/pages.rs:68`, `:285`, `:287`, `:813`, `script_bookmarks.rs:127`, `field_tree.rs:148`, `writing/found_pages.rs:42`, `writing.rs:1191` | the file, or the second file | yes |
| `writing.rs:237`, `:541`, `:2695`, `submission.rs:1821`, `script_model.rs:1826`, `scripts/queries.rs:188`, `comments.rs:313` | what is open | yes; a reply on a page with no object is refused and said |
| `view/annotations.rs:244`, `:415`, `view/markup.rs:791`, `:941` | the page's object | yes, nothing can have been added there |
| `view/markup.rs:257` | the page's object | **C04**, a false sentence |
| `viewer-core` `open/edits.rs:116`, `:163`, `:174`, `:224` | the page's object | **C04**, silence |
| `open.rs:1590`, `:1980`, `open/deferred.rs:54`, `:60`, `notes.rs:269` | the file | yes; `Open::index_of` asks for added pages after them |
| `interact.rs:1869`, `:1993`, `:2239`, `:2253`, `viewer/answers.rs:806` | another file | yes |
| `viewer/accessibility.rs:236`, `:284`, `viewer/editing.rs:2409`, `:2422`, `viewer/geometry.rs:806` | what is open, with an optional object | yes |
| `viewer-ffi` `queries.rs:26`, `window_calls.rs:2002`, `reads.rs:33`, `window/shown.rs:84` | the viewer's count | yes |
| `viewer-host`, `viewer-ui`, `viewer-qt`, `viewer-device`, `viewer-confined` | no page: lengths of their own lists | yes |

The transform and archive crates ask the file, some eighty times. They have no view state; their lines were listed and not each opened.

Event sequences for the report on signatures, each followed through `Judging`, `prepared` and the hosts:

- Another trust policy while the report is out: its answer is dropped and the report asked for again.
- The thread ends without an answer: the report is made in place.
- A second document opens: its preparation takes the place, and the first is asked for again when its tab is in front.
- A document closed, or closed and another opened under its number: told apart by the file and not only the number.
- The confined process: `Report` starts it and `Presented`, which every host sends behind it, waits for it.
- A tab switched between a paint and the main loop's turn: the GTK window names the document at the paint and checks it again.
- An undo that takes away the page being read: one turn, and the focus is asked of the pages left.

And for scripts: an import before the first script, between two, and undone between two. The realm is told of every field anew, and drops those that went with
their page. A worker lost is told of the fields that are left.

## Doubts not filed

- An XMP date of a year alone is written as 1 January. The sentence names the missing zone and quotes the source, and not the missing month and day.
- A document date in the packet that is a structure and no text is told as "states no modification date".
- 3332-C02, the price of a page made again from a template, is open in the queue and was not judged again.

## Fix groups

No two share a source file.

- **G1, the numbers of a copy** (C01, C02, C03, C05): `crates/pdf-archive-convert/src/prepare.rs`, `crates/pdf-syntax/src/xref.rs`, `crates/pdf-syntax/src/write.rs`, `crates/pdf-model/src/view.rs`,
  `crates/pdf-model/src/view/writing.rs`, `crates/viewer-core/tests/fresh_copy.rs`.
- **G2, edits on an added page** (C04): `crates/viewer-core/src/open/edits.rs`, `crates/viewer-core/src/viewer/editing.rs`, `crates/pdf-model/src/view/markup.rs`,
  `crates/viewer-core/tests/named_pages_and_threads.rs`.

## What was read, and what was not

Read whole: round 3349's change; `writing/found_pages.rs`, `serialize/closure.rs`, `attach/dated.rs`, `document/extents.rs`, `beside_encoding.rs`,
`added_pages.rs`, `open/pages.rs`. Read as changes with the functions around them: the source of rounds 3334, 3339 and 3342, and of 3333 the parts in `pdf-model`,
`pdf-script`, `viewer-core`, the signature report and the confined worker. In the object reader: the cache, the decoding, the object streams and the page tree's notes.

How far C05 reaches was not followed: which added object comes first, and which cases the check of the output refuses.

Not read: most tests beyond their names; the Qt and C# sides; the raster and device crates; the bodies of the transform and archive callers above; the ledger and the
teaching walks. Rounds 3338, 3343, 3345 and 3346 build beside this one and their trees were not read.
