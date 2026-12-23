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

## `at-least-a-scan` is the lowest bar

It is not an imitation of printing. A company that cannot archive a letter prints it, scans the print and files the scan. The archive
must keep at least what that scan would keep; if the converter can keep more, it does. So the profile converts wherever a
mitigation exists, its file differs from `as-shown` in few places, and each of those places is listed with its reason in
`crates/pdf-archive-convert/tests/profiles.rs`.

It was called `as-if-printed`. That name still works wherever a profile is named, and the program says the new one once.

## The last resort is a picture

The page is drawn as this program shows it and archived as an image. A profile grants it at `fonts/font-programs-embedded`,
as the loss `page-as-image`. Today it reaches a page that shows a font no route can carry, and a page whose content stream
fails a rule.

**Owed**: the picture for every other problem that sits on a page, as a step a profile can name at any problem; and the
picture of a whole document whose problem sits on no page. Until then such a problem is a `stop` in every profile.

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

`on-failure` names a second step for an object the first cannot answer. `try` names the steps in order instead, and the first
that works for the object is taken. A problem nobody answered takes `[profile] default`. A key no code reads is not written in
a shipped profile.

## One problem, worked through: a name that is too long

ISO 19005-2 section 6.1.13 allows a name at most 127 bytes. A name in PDF can be a private key, a resource's name in a content
stream, a font's name, an ink's name, or the type of a structure element.

| | mitigation | what is lost | what can break | today |
|---|---|---|---|---|
| 1 | Write PDF/A-4, which has no such limit | nothing of the document | the archive asked for part 2 | built: `[profile] or-else-to = "4"`, or `--or-else-to 4`. No shipped profile sets it |
| 2 | Drop the entry, if it is a private one no clause defines | private data | the program that wrote it no longer finds it | owed |
| 3 | Shorten the name everywhere, write the full names on an appended page | the full name in its place | each use must change together: the dictionary, the content streams, both of a font's names, every colour space with the ink, the role map. An ink must not become `Cyan`, `All` or `None`. A press finds the ink by its new name only | owed |
| 4 | Shorten it everywhere, full names in the report and the file's history | as 3, and a reader of the pages is not told | as 3 | owed |
| 5 | Cut it to 127 bytes | the end of the name | the cut can split a character, so it falls before one. Two names can become the same bytes and one object take the other's place, so the second gets a number | owed, for an operator who accepts it; no shipped profile will choose it |
| 6 | The page as a picture | the page's text as text, its tags, the ink | it does not reach a name outside any page, or a structure type | built for a name in a content stream and for a font's name: `at-least-a-scan` and `state-every-loss` |
| 7 | `stop` | the archive | | every other case, in every profile |
