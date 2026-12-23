# What a profile is

*Draft of the one page that holds the definition. Proposed home: `doc/profiles/README.md`. Every profile file, `doc/pdf-a-mitigations.md`,
`doc/rfc/0007` and the program's help point here and do not define it again.*

**A problem** is one way a PDF can fail the part of ISO 19005 it is converted to. It is stated for any PDF, from the
standards. Whether a file at hand shows it decides nothing.

**A mitigation** is one way to convert the file all the same. Each says what it loses. The simplest is to drop the
information. A problem has as many mitigations as anyone can think of, and one is offered even where no shipped profile
chooses it.

**A profile** is a file that names, for every problem, the mitigation wanted, or `stop`. It may name several in order: the
first that works for the object is taken.

**What the archive shows is what the screen shows.** Where a file asks for one thing on screen and another on paper, every
shipped profile takes the screen. A mitigation that favours the press is offered, named as such, for a profile somebody
writes for printing.

**A profile says how much may be lost at most, never what must be lost.** If a mitigation keeps more at no other cost, it
comes first.

| profile | may lose |
|---|---|
| `refuse-any-loss` | nothing |
| `only-metadata-loss` | metadata |
| `no-data-loss` | presentation; all information is kept, moved to a page, or attached |
| `as-shown` | whatever the window does not show of a page at rest |
| `at-least-a-scan` (was `as-if-printed`) | the same, and text as text: at worst a page becomes a picture of itself |
| `state-every-loss` | the same as the one above, each loss stated on an appended page |

**`at-least-a-scan` is the lowest bar, not an imitation of printing.** A company that cannot archive a letter prints it, scans the
print and files the scan. The archive must keep at least what that scan would keep. If the converter can keep more, it does.

**The last resort is a picture**: the page, or the whole document, as this program draws it. A profile that does not want it says
`stop`. A `stop` with no mitigation behind it needs its own reason, and there are few: a password nobody has, a file with no page,
bytes that are not a PDF, a dynamic form whose real pages nobody has laid out yet.

## One problem, worked through: a name that is too long

ISO 19005-2 section 6.1.13 allows a name at most 127 bytes. A name in PDF can be a private key, a resource's name in a content
stream, a font's name, an ink's name, or the type of a structure element.

| | mitigation | what is lost | what can break | chosen by |
|---|---|---|---|---|
| 1 | Write PDF/A-4, which has no such limit | nothing of the document | the archive asked for part 2 | `keep-everything`; any profile that sets `or-else-to = "4"` |
| 2 | Drop the entry, if it is a private one no clause defines | private data, named in the history | the program that wrote it no longer finds it | every profile but `refuse-any-loss` and `keep-everything` |
| 3 | Shorten the name everywhere, write the full names on an appended page | the full name in its place | each use must change together: the dictionary, the content streams, both of a font's names, every colour space with the ink, the role map. An ink must not become `Cyan`, `All` or `None`. A press finds the ink by its new name only | `no-data-loss`, `state-every-loss`; `keep-everything` after 1 |
| 4 | Shorten it everywhere, full names in the report and the file's history | as 3, and a reader of the pages is not told | as 3 | `as-shown`, `at-least-a-scan` |
| 5 | Cut it to 127 bytes | the end of the name | the cut can split a character, so it falls before one. Two names can become the same bytes and one object take the other's place, so the second gets a number | no shipped profile; an operator who accepts it |
| 6 | The page as a picture | the page's text as text, its tags, the ink | a name outside any page, a structure type for one, is not reached by it | `at-least-a-scan` and `state-every-loss`, last |
| 7 | `stop` | the archive | | `refuse-any-loss` |

In a profile:

```toml
[site."implementation-limits/name-lengths"]
try = ["discard:private-entry", "supply:shortened-name", "picture:page"]
```
