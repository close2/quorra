# What a profile is

This page holds the definition. Every file in this directory, `doc/pdf-a-mitigations.md`, `doc/rfc/0007` and the program's own
help point here and do not define it again.

**A problem** is one way a PDF can fail the part of ISO 19005 it is converted to. It is stated for any PDF, from the
standards. Whether a file at hand shows it decides nothing.

**A mitigation** is one way to convert the file all the same. Each says what it loses. The simplest is to drop the
information. A problem has as many mitigations as anyone can think of, and one is offered even where no shipped profile
chooses it.

**A profile** is a file that names, for every problem, the mitigation wanted, or `stop`. It is a list of rules and nothing more:
no profile turns on a mode of the converter, and none speaks where nothing failed.

**What the archive shows is what the screen shows.** Where a file asks for one thing on screen and another on paper, every
shipped profile takes the screen. A mitigation that favours the press is offered, named as such, for a profile somebody
writes for printing: `press-assumed` is one.

**A profile says how much may be lost at most, never what must be lost.** If a mitigation keeps more at no other cost, it
comes first.

| profile | may lose |
|---|---|
| `refuse-any-loss` | nothing |
| `only-metadata-loss` | metadata |
| `keep-everything` | nothing a reader sees: what cannot stay in its place is kept in another; PostScript and OPI meant for a printer go, named |
| `no-data-loss` | presentation; all information is kept, moved to a page, or attached |
| `as-shown` | what the window does not show of a page at rest |
| `at-least-a-scan` | the same, and at worst text as text: a page becomes a picture of itself |
| `state-every-loss` | much the same as `at-least-a-scan`, each loss stated on an appended page |

`derive-attachments` and `factur-x` each answer one problem and stop at every other. They are examples to copy.

## Fonts the file does not carry

Every profile embeds the face the window drew, where its licence and its form permit it. So two machines that hold different
fonts may write two different archives of one file. For the same letters on every machine, name the font:
`--font <base>=<path>` (ADR 10018).

## A file nobody can open

A file whose password nobody gave, one encrypted for a certificate whose key nobody gave or by a method this program does not
know, a file that is no PDF, one whose list of pages cannot be read, and a PDF without a page are refused under every shipped profile. A
profile may ask for an envelope: `[profile] unopenable-source = "envelope"` writes, at 4f alone, a one-page archive that says
what arrived and why it was not opened, with the file inside. It is no conversion. The report says that the document needs a
person, and the exit status is 5 (ADRs 10022 and 10627). A file refused for a bound of this program gets no envelope: the refusal
says that the bound is this program's.

## `at-least-a-scan` is the lowest bar

It is not an imitation of printing. A company that cannot archive a letter prints it, scans the print and files the scan. The archive
must keep at least what that scan would keep; if the converter can keep more, it does. So the profile converts wherever a
mitigation exists, its file differs from `as-shown` in few places, and each of those places is listed with its reason in
`crates/pdf-archive-convert/tests/profiles.rs`.

It was called `as-if-printed`. That name still works wherever a profile is named, and the program says the new one once.

## The last resort is a picture

The page is drawn as this program shows it and archived as an image. A profile asks for it with the step `picture:page`, at
each problem it wants it for: the losses are `page-as-image`, or `text-as-image` where the page's text could not be read
anyway. It loses the page's letters, lines and curves as shapes, and what a structure tree or a layer said of it. The text
the producer wrote stays, invisible, each character at its place under the picture (ADR 9981); nothing is recognised or guessed.

No number of pages and no size of page stops it: a large page is kept in several pictures that meet without a seam (ADR 9978).
Past 17 thousand million pixels or 512 MiB for one document the largest pages are drawn at fewer dots to the inch, and the
report and the file's history state each page's (ADR 9979). A page this program cannot draw whole is a loss of its own,
`picture-incomplete`, which a profile answers once in its `[profile]` table: `discard`, `append-statement` or, left out, a stop
(ADR 9980).

It is always the last step. The converter first decides the whole document without it, and takes pictures only of the pages
whose problem no earlier step answered. It is taken only for a problem that names it, and never where a problem says `stop`.
So a profile that takes it for one problem of a page's content says something at every other problem it can answer: the picture,
another step, or `stop`. A problem left out would refuse the document by silence, and a test finds one in a shipped profile (ADR 10017).
The report says, for each such problem, what was tried before and why that did not do.

It answers a problem that sits in a page's content or in what only that content draws with. A problem that sits nowhere on a
page (the file's structure, its metadata) is not answered by it, and a profile naming it there does not load. At the four
rows of an annotation PDF/A does not admit it holds the annotation's marks, where neither the page nor an appended one can.
At PDF/A-2a, which asks for structure, the step is passed over; at PDF/A-2u it is where a character of the page has no Unicode
value, and the report names the level that converts.

A problem that sits on no page, or a document whose own structure defeats every rebuilding, is answered by the document as
pictures: a new file of one picture a page, each drawn with its annotations, with the text under it (ADR 11577), and with the
bookmarks, page labels and links that still lead somewhere (ADR 11590). A profile takes
it once, in its `[profile]` table, with `document-as-images = "discard"` or `= "append-statement"`; left out, the document stops.
It costs every tag, layer, form field, attached file and script, so of the shipped profiles
`at-least-a-scan` alone takes it. It comes after everything else, never where a problem says `stop` or a kept signature would
go, and at neither PDF/A-2a, which asks for structure, nor PDF/A-4f, which asks for an attached file.

A `stop` with no mitigation behind it needs its own reason, and there are few: a password nobody has, a file with no page,
bytes that are not a PDF.

## How a profile is written

`[site."<problem>"]` names the problem by the identifier the report prints. `remedy` is the mitigation's kind:

| word | what it does |
|---|---|
| `stop` | the document is not converted |
| `discard` | what fails the rule goes, and the loss is named in the report |
| `append-statement` | the same, and the loss is stated on a page appended to the document |
| `preserve` | what fails the rule is kept: in place, on an appended page, or attached |
| `derive` | a declared program makes a copy the target admits |
| `supply` | the profile gives a value the file does not state |
| `discard:<loss>` | one loss of the problem is taken, by the name the report gives it; the problem's other losses stop. In `try` only |
| `picture:page` | the page is kept as a picture of itself, where no step before it worked. In `try` only, and last; at the four rows of a forbidden annotation one step may follow, for marks no picture holds |

An attached file needs a date, and it is the document's own: its `/ModDate`, or its packet's
`xmp:ModifyDate`. A date the entry cannot hold whole (a fraction of a second, no time zone) is taken for what it says, and the
history says what was left behind ([ADR 10286](../adr/10286-a-date-a-document-states-is-kept-for-what-it-says.md)). Where the document states no date
that can be read, the file system's word for when it was last written is taken, and the archive's history says so and why
([ADR 10225](../adr/10225-a-kept-file-is-dated-by-the-file-system-where-the-document-states-no-date.md)). No
profile has a key for it, because it costs the document nothing.

`on-failure` names a second step for an object the first cannot answer. `try` names the steps in order instead, and the first
that works for the object is taken. A problem nobody answered takes `[profile] default`. A key no code reads is not written in
a shipped profile.

**An answer counts only at the problem it is written at.** Accepting a loss at one problem does not accept it at another,
even where the two losses have the same name. A profile written when it did is not changed in silence: the command that reads
it names each problem that takes nothing now though another problem accepts its loss, and the line that would accept it there.
`quorra-transform archive --remedy-sites` prints the losses each problem can take.

At `fonts/font-programs-embedded` the keys `text-as-image`, `glyphs-from-to-unicode` and `unreadable-program` are an older
way to write `discard:<loss>`, and `discard` alone there also keeps the page of a font no route can carry as its picture.
They still work.

## One problem, worked through: a name that is too long

ISO 19005-2 section 6.1.13 allows a name at most 127 bytes. A name in PDF can be a private key, a resource's name in a content
stream, a font's name, an ink's name, or the type of a structure element.

| | mitigation | what is lost | what can break | today |
|---|---|---|---|---|
| 1 | Write PDF/A-4, which has no such limit | nothing of the document | the archive asked for part 2 | built: `[profile] or-else-to = "4"`, or `--or-else-to 4`. No shipped profile sets it |
| 2 | Drop the entry, if it is a private one no clause defines | private data | the program that wrote it no longer finds it | owed |
| 3 | Shorten the name everywhere, write the full names on an appended page | the full name in its place | each use changes together: the dictionary, the content streams, both of a font's names, every colour space with the ink, the role map. A press finds the ink by its new name only | built, `append-statement` ([ADR 10628](../adr/10628-a-name-a-string-and-a-number-past-a-bound-are-written-within-it.md)): `state-every-loss` |
| 4 | Shorten it everywhere, full names in the report and the file's history | as 3, and a reader of the pages is not told | as 3. A name that selects a glyph of an embedded program is not shortened, because the program holds it too | built, `discard:name-renamed`: every other profile but `refuse-any-loss` |
| 5 | Cut it to 127 bytes | the end of the name | the cut can split a character, so it falls before one. Two names can become the same bytes and one object take the other's place, so the second gets a number | built, `discard:name-cut`, for an operator who accepts it; no shipped profile chooses it |
| 6 | The page as a picture | the page's letters as shapes, its tags, the ink | it does not reach a name outside any page, or a structure type | built: `at-least-a-scan` and `state-every-loss`, where 3 and 4 do not answer |
| 7 | `stop` | the archive | | `refuse-any-loss`, and every profile for a name none of these reaches |
