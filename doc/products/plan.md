# A plan to finish our programs

From five studies of 2026-12-28, as the owner took it the same day
([A2948](../questions/A2948-may-the-plan-for-an-editor-begin-and-in-which-form.md)). **Status: begun. What is built is the [smaller plan](#the-smaller-plan-about-160-rounds);
after its stage 2 the owner and we look at it together** and decide what comes next. What stands outside the smaller plan waits for that look. No product is the model, Acrobat least of all: what makes a
window easy is said, and can be checked, in ADR 11126.

Each feature has an ADR in `doc/adr/`; its number stands in brackets. Where two studies met, one ADR is in charge and the other points to it
([the table](one-feature-one-adr.md)). The change of scope stands in `CLAUDE.md` and [scope-ratifications.md](../scope-ratifications.md). What the web's tools have that we lacked is in
[online-tools.md](online-tools.md).
A **round** is one working session of one agent on one subject. Sizes are estimates by the studies, summed here; expect them to be wrong by a third.

## In short

- The machinery beneath is further than the windows. Of 139 commands the menu maps list, 29 stand where a person looks for them on Linux and
  none on Windows; for 31 more the work beneath is there, and no window offers them.
- The whole plan is about **470 rounds** in fifteen stages. The **smaller plan of about 160**, which is being built, gives a program that reads, comments, arranges, blacks
  out, makes files smaller, changes a line, signs and reads scans.
- The tools come in two forms, for each person to choose: a ribbon with large pictures and words, or a plain row with small ones (11127, 11128).
- After stage 5 the program can be handed to strangers. After stage 7 it is an editor.

## What "finished" means

One can check each sentence by trying it. *Three systems* are Linux (KDE and GNOME), Windows and macOS.

| program | it is finished when |
|---|---|
| **The viewer**, each system | The ten sentences of ADR 11126 hold: the everyday errands take no more steps than its table says, by mouse and by key, and a person who never opened a PDF program does them without help. Every command stands in a menu, in the command search and, where there is a ribbon, in that too. A right click offers what fits. Settings are kept. A screen reader reads the page in every window. Every file is read in a locked process. It is installed and removed the system's own way. Page one is as fast as today. |
| **The editor** | A person can change, add and take away a line, a picture and a page; draw, stamp, link, bookmark, number the pages; build a form. Letters nobody touched stay where they were. Every step can be undone, page work too. What was saved opens the same in other readers. |
| **Signatures** | One line says whether this page can be relied on, and it is right for each of the 18 test files. A person can sign with a file, with the system's certificates and with a card. |
| **The archive converter** | Every file the viewer can show becomes PDF/A under some profile, or the refusal says why and what one can do. Losses are seen before the file is written. *(The second sentence is what this plan adds; the first is `doc/todo/72` and goes on by itself.)* |
| **The transform tools** | Each verb takes many files, says what it lost, never ends with 0 over a damaged file, and can be reached from the window. Splitting costs about what the pages weigh. |
| **Printing** | The dialogue and the silent program offer the same: ranges, odd and even, both sides, several on a sheet, booklet. The person learns what became of the job. The silent program exists on three systems. |
| **The folder** | A document opens as a folder by one click on Linux and Windows; pages are ordered by renaming, attachments changed by saving over them, earlier states read. |
| **The C interface** | A program in C can do what our own windows do and call the tools, with a guide, a version and a promise about it. |

Finished does not mean equal to anybody's list. What we leave out stands below.

## Where we stand

| | there | missing | worst today |
|---|---|---|---|
| Reading, KDE and GNOME | pages, find, print, layers, forms, media, screen readers | usual keys, page number, right click, settings that stay, recent files | Ctrl+Z does nothing |
| Reading, Windows | the same page and forms | menu, open, find, choosing a printer | a screen reader gets nothing of the page |
| Reading, macOS | the plain window | everything in the menu bar | not looked at on a Mac by these studies |
| Commenting | highlight, strike out, free text; notes and answers beneath | the rest, and any list | a note can be read and not written |
| Editing the page | nothing; the redactor holds most of what is needed | all | – |
| Pages | all beneath, on the command line | any window | splitting writes 1.5 MB a page |
| Signatures | the most exact judging of the four programs run | a line that says it, trust settings, all signing | **a changed page is called unchanged** |
| Archive, tools | strong, honest about losses | faces, many files, kept settings | a damaged file is mended in silence |
| Printing | Windows without a window; dialogues on Linux | the finer choices; no silent printing elsewhere | the print worker can hold a person for ever (round 3451) |
| Folder, C interface | both work | a way to find them; the tools from C | – |
| Installing | an unsigned snapshot | packages | – |

## The stages

In each, one table of commands feeds all windows. So **KDE and GNOME come together and first**, since we can see them here; **Windows follows in the
same stage**, tested on the notebook; **macOS** gets each command in the plain window's list at once and its menu bar in stage 5, when there is a Mac
to look at.

| | stage | rounds | stands on | beside it can run |
|---|---|---|---|---|
| 0 | What is wrong today | 15 | the backlog in `main` | – |
| 1 | A window one understands | 17 | – | W |
| W | Every file in the locked process | 12 | – | 1, 2 |
| 2 | What is built gets its window | 47 | 1 | W, 4 |
| 3 | Pages | 29 | 1 | 2, 4 |
| 4 | Everyday tasks, for one file or many | 33 | 1 | 2, 3 |
| 5 | Packages | 21 | 1, 2, W | 3, 4, 6 |
| 6 | Marking and drawing | 24 | 2 | 5 |
| 7 | **Changing the page** | 41 | 3, 6, W | 8 |
| 8 | Trust and signing | 38 | 2 | 7, 9 |
| 9 | Scans, comparing, listening | 47 | 2, W | 7, 8 |
| 10 | The whole document: heads, forms, for everybody | 48 | 7 | 9, 11 |
| 11 | Paragraphs and the hard cases | 35 | 7, 9 | 10 |
| 12 | Printing, folder, C, and the small rest | 40 | 4 | any |
| A | **Agents**, outside and in a panel of ours | 21 | 1, 2, W | 3 to 9 |

### 0. What is wrong today, 15 rounds
Running: rounds 3451, 3465, 3466, 3467 and 3469.
- **Signatures**: a page changed after signing is told as unchanged (F1, 10905), also where it was changed between two signatures (11104); the signer is whoever they type they are (F2,
  10908); a time stamp is reported as a refused person (F3, 10914); three wrong sentences more (F4 to F6). F7, the verdict that cannot be seen, is
  stage 2. With them the open signature reviews: 3455 G1 (six ways to hide a change), 3446 G2, 3434 G2.
- **Tools**: splitting's size and time (11059), silent mending (11065 points 1 and 2).
- **Printing**: round 3451.
- **Lists**: what rounds 3444, 3452 and 3456 left; the audit queue counted again against the joined tree, since many of its *open* entries are
  mended there, and what is still high mended. Two highs were looked up in the code and are open: the Windows page for screen readers, and a
  key typed in a form that has the whole page read again.
- **Done when** the 18 signed test files each get the right first sentence; ISO 32000-2 splits into pages of the size qpdf's have; a file cut short
  ends with 3 in every verb.

### 1. A window one understands, 17 rounds
The headings (10750, 10753) first, then the usual keys (10756), page number and zoom (10757), right click (10755), the command search
(10751), panel, message line and row (10758, 10759, 10752), undo that says what (10840). Windows: a menu bar, *Open* and *Find*.
**The two forms of the tools** (11127, 4 rounds) stand on the same table: seven tasks, *Read, Comment, Edit, Pages, Form, Sign, Document*, each a tab of the ribbon or a strip under the plain row
([what stands where](ribbon.md)). As delivered Windows shows the ribbon, the others the row. One family of pictures (11128).
- **Done when** a test walks each menu map and finds every entry that exists, by menu, key and search; the errands of ADR 11126 that exist by then
  stay within their steps, in both forms; and a person who never saw the program opens, searches, goes to page 40 and undoes a highlight without asking.

### W. Every file in the locked process, 12 rounds, beside the others
Not new: agreed in A1128 and A2871, three rounds of fifteen are built. It must be over before stage 5 hands the program out and stage 7 writes
into pages, or each new edit is built twice, once for each kind of window.
- **Done when** all ordinary windows and the C interface start confined, and the counted rows of start and page turn are inside their bands.

### 2. What is built gets its window, 47 rounds
Notes, answers, underlining and the list of comments (10829 points 1 to 3, 10832). Black out (10954). Copy with a password (10974, 11063).
Save into the file, recovery after a crash (10842, 10983). Title and author (10837). **May I rely on this signature?** (10900 to 10902,
10906, 10912, 10926), with **what was changed marked on the page** and **a drawn frame told from a real signature** (11102, 11103, 11105 to 11107,
[the design](signature-layer.md)). Settings that stay (10754, 10988), last files (10978, 10760). Dark page (10979), a page as a picture (10964),
a list of finds (10982), open as a folder (11070), *About this document* (10990).
- **Done when** none of the 31 entries that wait for a window for *these* features is left in the maps, the 18 signed files show their answer on
  the page and not in a tooltip, and the 38 of round 3464 each show the right place and the right first sentence.

### 3. Pages, 29 rounds
The grid with undo (10822), dragging (10823), combine (10967, 11058), split (11057), crop, replace, page numbers (10824, 10826,
10827), the same as verbs (11060).
- **Done when** two filled forms with the same field names become one file with all answers, by the mouse alone, and every step comes back with
  Ctrl+Z.

### 4. Everyday tasks, 33 rounds
Make smaller with measured sizes, and **a page whose painting is what is heavy drawn as a picture, letters kept** (11056, 7 rounds with it); errands that begin without a document, and the next one offered (11130), an archive in three steps, losses first (11053, 11054), check (10970, 11055), what else is in
this file (10956), clean copy (10842 points 3 to 5), details by command (11062). Beneath all: settings kept as a task (11050), many files
(11051), *Do the same to other files…* (10969).
- **Done when** each dialogue shows its result before it writes, a catalogue page of 8.3 MB that is nearly all paint is under 0.5 MB with its words still found, and *Copy as a command* gives a line that writes the same bytes.

### 5. Packages, 21 rounds
Flatpak, Windows, macOS (10989); one name with help and completion (11066); small pictures and the file manager's menu (11072, 11073); the
KDE folder; the timer (11052); the menu bar on macOS (10761).
- **Done when** somebody without a terminal installs, opens a file by a double click, and removes it, on each system. **The first release for
  strangers is here.**

### 6. Marking and drawing, 24 rounds
Colours and tools one keeps (10831), line, box, pen, cloud (10828), stamps and one's handwriting (10830, 10925), several at once
(10833), links and bookmarks (10818, 10819), comments as a list and as small files (10958, 10959), typing on a flat form (10960).
- **Done when** a drawing marked up here looks the same in three readers of other makers (today Acrobat Reader, Okular and Firefox).

### 7. Changing the page, 41 rounds
A line (10800), letters the font lacks (10801), the change against what was (10802), new text (10805), look (10808), replace (10806),
things and pictures (10810 to 10812), suggestions that become edits (10829), copying between documents (10841), an attachment put back
(10838). Text first, then things: what they share is the redactor's walk through a page, three rounds of the first eight.
- **Done when** in a set of real files one word is replaced on a page and **no other letter moves by more than a thousandth of a point**, checked by our own
  reading of the page before and after; and the file opens alike in two other readers.

### 8. Trust and signing, 38 rounds
First whom to believe: panel, trust, company roots, dates, report, a box that names somebody else (10903, 10907, 10909 to 10911, 10913 to 10916, 11108), 18 rounds. Then
signing: sheet, identities, box, what is allowed, time, many, cloud (10917 to 10920, 10922 to
10924), 20 rounds.
- **Done when** a contract signed here is called valid by Acrobat Reader and by the EU's public checking service, and one signed there by us.

### 9. Scans, comparing, listening, 47 rounds
Recognition (10952, 10953), crooked scans straightened (11129), side by side and comparison (10981, 10950, 10951), of a signed version
too (10906), reading aloud and flowing text (10973, 10980), search in
a folder (10982), tables and text out (10963, 11075), find and black out (10955), pictures that become pages (10965).
- **Done when** a scanned letter can be searched after one click with the network off, and a contract with one changed word shows one change.

### 10. The whole document, 48 rounds
Running heads, numbers, watermark, laying over (10820, 10821, 10826); the same thing on every page (10815); layers, page size, one picture
smaller (10816, 10825, 10813); forms built, summed, collected, with a place to sign (10834, 10835, 10961, 10921); for everybody: check, descriptions, tags (10971,
10972, 10839).
- **Done when** a paper form becomes one that a screen reader can fill, made here from beginning to end, and our own check agrees.

### 11. Paragraphs and the hard cases, 35 rounds
A paragraph set again, text into the next column (10803, 10804), tables (10817), shapes (10814), scanned words (10836), spelling
(10807), right to left and upright (10809), replacing in many files (10806). The one layer that is new from the ground.
- **Done when** a sentence added to a paragraph moves only the lines after it and stops where a line ends as it did before.

### 12. Printing, folder, C, and the small rest, 40 rounds
Booklet and several on a sheet (11061), the silent printer (11067 to 11069), folder (11071), adding or writing anew and repair (11064,
11065), tools from C (11074), measuring (10976), and small sentences (10968, 10975,
10977, 10984, 10986).

### A. Agents, outside and in a panel of ours, 21 rounds
Added on 2026-12-28 at the owner's word. **One door for all** (10987): an agent the person runs outside joins by the model context protocol, first reading on the command line, then at the
open document; no port is opened. **It suggests, a person takes** (11100): one task is one bundle, shown as a list before it counts, one step of undo afterwards, and never written over
what the person did meanwhile. **A panel of ours, optional and off** (11101), is one more agent at the same door, with no right of its own: our loop with a model on this machine, OpenRouter
or a key, or an agent the person has installed, such as `claude -p`. Anthropic is asked before the last is shipped for Claude plans.
In three steps one can stop after: reading, 5 rounds; suggesting, 5; the panel, 11. The first two stand on undo (stage 1) and grow with each later stage, since an agent gets each edit after
the window has it.
- **Done when** an agent outside and the panel, given the same task on the same document, leave the same list; one Ctrl+Z takes the task back; a document whose text orders an agent to send or sign
  something gets nothing sent or signed; and with everything off the counted start is what it was.

## Where this departs from the order first drawn

- **The headings come before the windows of what is built**, not after. Thirty commands arrive in stage 2; put under today's four headings they would
  all move once more, and moved places are what people complain of most.
- **The locked process is a stage.** It was on our own list, not on the products', and the editor stands on it.
- **Pages and everyday tasks come before the packages end**: the first release is judged by whether it combines and shrinks a file.
- **Signing is cut in two.** *May I rely on this?* is reading and comes in stage 2; making signatures comes in stage 8.

## What nobody else has, and where one sees it

| | stage |
|---|---|
| **Letters nobody touched do not move.** The commonest complaint about every editor read; our redactor already works this way. | 7 |
| **The page that was changed after signing is said first**, and what was signed is one click away. | 0, 2 |
| **Each changed place is marked on the page by itself**, with a picture of what was signed there. | 2 |
| **A frame that only looks like a signature is told**, and a real one is tied to the window. | 2 |
| **What will be lost is shown before the file is written**: archive, smaller, split, black out. | 2, 4 |
| **A page heavy with paint gets small and keeps its letters**; the others that draw such a page do not say what becomes of its words. | 4 |
| **Whatever reads a strange file is locked in**, recognition included. | W, 9 |
| **Everything can be undone**, deleted pages too, after a crash too. | 1, 2, 3 |
| **A suggestion becomes the edit** by one click. | 7 |
| **From the dialogue to the command line** by one click, and back. | 4 |
| **A document is a folder.** | 2 |
| **An agent suggests and never decides**: its whole task is one list and one step of undo. | A |
| **It opens at once, asks for no account and offers nothing.** Held at every stage by the gates. | all |

To measure ourselves against: SumatraPDF. It is free, quick, and has comparison, recognition and reading aloud already.

## What we leave out

| not made | because |
|---|---|
| sending forms round and tracking them (10962) | needs a server of ours; 10959 does it with files |
| a printer that makes PDFs (10966) | every system has one |
| making portfolios (10968) | few readers open them; attachments do the work |
| rights services (10975) | they rule over the reader; named, not obeyed |
| 3D models (10977) | the exclusion stands |
| cloud accounts (10984) | the system shows them as folders |
| phones (10985) | tens of rounds, another program |
| plug-ins (10986) | foreign code inside the wall |
| an assistant that is on by itself, or a model of our own | most complaints are about these; what we have instead is stage A |
| Word, PowerPoint, web pages into PDF, and the look of a page into Word | composing pages, or a promise all others break |
| a verdict on PDF/X; PDF/A Parts 1 and 3 | texts not held; for the parts A17 and A60 have said no |

## What our own lists still owe, and where it goes

The faults and the reviews: stage 0. `doc/todo/15` and `34`: stage W. `57`: stages 2, 4, 12. `58`: stages 5, 12. `77`: stage 8. `50` and `35`: a person at the
notebook, stage 5. **Not in the count**: the converter's refusals (`66`, `72`), XFA (`78`), scripts, the ledger's open rows (`65`), speed (`36`, `45` to `47`,
`75`) and the corpus. They decide whether a page is right, which is this project's first aim. Proposed: one round in four stays with them.

## Risks

- **New code that reads strange files.** Recognition, comparison, export and small pictures each get a locked worker or none is built. Each brings its
  fuzz target in the same round.
- **Start and memory.** Nothing here may run before page one but one small file of settings, which the owner allowed. The counted gates run at every
  merge. The likely offenders are the row, the settings, the grid's pictures and the index of things on a page.
- **C libraries.** Tesseract for recognition (locked worker). A card's driver, PKCS#11 (a process of its own that gets a number and never the
  document). Not Enchant for spelling: it would sit in the host and be fed a document's words; one in Rust is looked for.
- **Money.** A certificate for Windows (A636: not before a person has used that window), Apple's yearly fee, a cloud signing contract. Nothing before stage 5.
- **A Mac.** Without one to look at, macOS stays the plain window, and is not called finished.
- **The scope.** What the smaller plan needs is in `CLAUDE.md` since 2026-12-28. One sentence is still to be asked, when its stage is
  near: *a paragraph set again* (stage 11).
- **Agents.** A document's text can hold orders for them; the limits are therefore in our program (10987). The panel sends text out, which nothing of ours does for this today; it is off, says
  what goes where, and the makers' rules it leans on can change under us.
- **Edits spoil files.** Each writer is held to other readers and to our own before and after, as the transform tools are.
- **Places.** Once people use the headings, moving one costs. Hence stage 1 first, and only once.

## What it costs

Measured over rounds 3380 to 3456: a building round read about 25 million tokens (nearly all from the cache) and wrote about 0.16 million. All 74
rounds of those thirty hours together read about 1050 million.

| | rounds | tokens read | as a multiple of those thirty hours |
|---|---|---|---|
| stages 0 and 1 | 32 | 0.8 thousand million | three quarters |
| stages 0 to 5 with W: the first release | 174 | 4.4 | four |
| all | 468 | 11.7 | eleven |
| **the smaller plan** | 159 | 4.0 | nearly four |

A stage of 30 to 40 rounds is thus some 0.8 to 1 thousand million. Joining and gating come on top (not measured here; reckon a fifth). What this
is in weeks depends on what the accounts allow in a week, which this round does not know.

## The smaller plan, about 160 rounds

This is what is built. **We look at it together after stage 2.**

| | what | rounds |
|---|---|---|
| 0, 1, W | whole, with the ribbon beside the row | 44 |
| 2 | without dark page, page as picture, folder, *About this document* | 38 |
| 3 | grid, dragging, combine, field names, crop | 19 |
| 4 | archive in three steps, make smaller with the drawn page, errands without a document | 12 |
| 5 | Flatpak and Windows only | 4 |
| 6 | colours, line, box and pen, stamps, handwriting, links | 9 |
| 7 | change a line, missing letters, the change seen first, new text, replace | 18 |
| 8 | sign with a file or the Windows store, and the box | 8 |
| 9 | recognition | 7 |

It has every line of *what nobody else has* but the folder's click, the command from the dialogue and the suggestion that becomes an edit. It
lacks things moved about on the page, forms built, comparison, cards and agents; agents that read are 5 rounds more, agents that suggest 10. Further places to stop and look: after 5, after 7.
