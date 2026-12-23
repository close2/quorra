# Review 3239 — every conversion problem and its mitigations

2026-12-22. A read-only audit of the PDF/A converter and its nine profile files at `cecdfcbed`, against the owner's three messages
of that day. Nothing was built or run. A finding is evidence from reading, and each names the failing test a fix round writes first.

Findings: [`findings.json`](3239-every-conversion-problem-and-its-mitigations-audit/findings.json), `3239-M01` to `M24`:
**24 findings: 7 high, 14 medium, 3 low.**

ISO 19005 is cited by section and never quoted. A `§` is a clause of ISO 32000-2. Quotation marks around a sentence with no clause
hold the owner's words.

## 1. The answer

1. **The profile with the lowest bar refuses files the stricter one converts.** `as-if-printed` stops at three sites `as-shown` drops,
   because printing "would have carried" them (M01). It also removes marks the screen shows, because paper would not have had
   them (M05), and moves colours to a press (M07). All three come from reading the profile as an imitation of printing.
2. **The last resort exists and cannot be chosen.** The picture of a page answers eighteen rows, is switched on by one key at the
   font site, and overrides a `stop` written elsewhere (M02). It refuses many pages itself (M13). The whole document as pictures
   does not exist (M12).
3. **Most bare refusals can go.** Of the 233 requirements a file can fail, 23 have no answer in any shipped profile, though the
   picture catches some of them at 2b and part 4. After the builds proposed here four problems keep a `stop` with a reason: section 5.

## 2. Where the tree departs from the definition

| finding | severity | what |
|---|---|---|
| M01 | high | Halftone type, halftone origin and image alternates: `as-if-printed` stops, `as-shown` drops. |
| M02 | high | The picture has no name at a site: no profile can ask for it or refuse it there. |
| M04 | high | The profile's first line, its yardstick and its public sentence teach the misreading, as do four documents and eight comments. |
| M05 | high | Visible annotations that do not print are removed. |
| M09 | high | Seven limits and the UTF-8 rule for names have no answer a profile can give; only a few cases inside a page become a picture. |
| M11 | high | The scope text allows less than the code does and much less than the owner's second message. |
| M12 | high | No whole-document picture. |
| M03 | medium | One site's accepted loss answers other sites the profile leaves at `stop`. |
| M06 | medium | Marks no appended page can hold are discarded with the annotation. |
| M07 | medium | `press-assumed` and `grey-as-the-press-black` change what the screen shows; a profile that changes nothing is built. |
| M08 | medium | Two inks of one name: a winner is taken, which recolours the other's marks. |
| M10 | medium | No plainly lossy mitigation is offered: cut, clamp. |
| M13 | medium | The picture of a page refuses a 33rd page, a large page, a page drawn in part. |
| M14 | medium | The picture drops text that could lie under it. |
| M15 | medium | A page tree of no pages seems to be archived as a file of no page. |
| M16 | medium | Four families of refusals would lose nothing to lift. |
| M17 | medium | A transfer function can be kept on screen in the colour spaces. |
| M18 | medium | Many of the font refusals (257 sentences or sites in the sweep) have one common answer: a program written from the outlines drawn. |
| M19 | medium | `state-every-loss` and `as-shown` stop where they need not. |
| M20 | medium | The profile files do not list the problems, the choices or the costs. |
| M21 | medium | Build order is argued from numbers of files; the remedy table is out of date. |
| M22 | low | Q2691 is decided by the owner's words. |
| M23 | low | Removing PostScript is called lossless. |
| M24 | low | Profile answers that no code carries out. |

**On `press-assumed` and `grey-as-the-press-black`.** A694 item 2 and A780 gave this profile the shipped press. The newer sentence is
"all our profiles will use the for display mitigation". A mitigation that keeps the screen's colours is built for the first
(`as-shown` uses it) and for most cases of the second (`DefaultGray`). So both losses leave the shipped profiles and stay
for a profile meant for print.

## 3. as-if-printed and as-shown, every difference

Compared by a script over the parsed files. "S" is `as-shown`, "P" is `as-if-printed`.

| site | P today | S today | what to do |
|---|---|---|---|
| `[profile] page-not-held` | drop | not named | S takes it: the window shows the same pages |
| DeviceCMYK row, part 4 | drop (`press-assumed`) | not named | P loses it; both use the assumed inks |
| both DeviceGray rows | drop (black ink) | not named | P loses them; `DefaultGray`, then the picture in P |
| four forbidden-annotation rows | keep, else drop | keep, else stop | both: marks in place, else appended page. Then P the picture, S stop. **Stays, as part of the difference below** |
| `printable-and-visible` | drop, one shape kept | three shapes | P takes S's shapes |
| both missing-appearance rows | drop (`stand-in-face`) | not named | S takes it: it is what the window draws |
| halftone type, halftone origin, alternates | not named | drop | P drops them |
| `separations-of-one-name-agree` | first wins | stop | both rename the second ink |
| three XMP packet rows | keep, else drop | keep, else stop | S takes the last step: the window shows no packet |
| `font-programs-embedded` | drop (nine losses) | stop, three losses taken | **stays in part**: P alone may take a picture, and another face's letter shapes |
| `simple-font-states-its-widths` | drop | not named | S takes it: it is the window's own layout |

**What remains is two differences.** A page may lose its text and become a picture (with the text laid under it wherever it has
characters). A letter may be drawn in another face when the first cannot be embedded. Both are things a scan would not lose or
would not have, and `as-shown` may lose neither.

## 4. The catalogue, and how much of it is new

`doc/reviews/3239-every-conversion-problem-and-its-mitigations-audit/catalogue.md` has one row a requirement, 233 in all, then the problems no row states and the rows
that hold several. The mitigations worth building that no document of the tree named:

- **The screen's side of a print fault**: a distinct name for the second ink; a transfer function carried in the colour spaces; a
  profile sampled from what the window draws through a bad one.
- **Names and numbers**: one engine that renames everywhere; long values moved to streams, or to an appended page with the entry
  cut; redundant `q` and `Q` pairs removed; a CMap restated to admissible CIDs. Cut and clamp as open losses.
- **Fonts**: a program written from the outlines drawn; a copy of a glyph for its second width; a base CMap merged in.
- **The picture**: text under it (text rendering mode 3 is exempt from embedding: ISO 19005-2 section 6.2.11.4.1, ISO 19005-4 section
  6.2.10.4.1); a lower resolution before a refusal; an incomplete page drawn and its gaps named; the document as pictures; the source
  file attached beside it at 4f and 4e.
- **Annotations**: the marks drawn into the page at their own place, before an appended page.
- **Refusals about where a thing is written**: an object number for what has none; repairs of one stream run in turn; check and convert
  again where the checker's list was cut; a new packet where the old one takes no history entry.

## 5. What keeps a bare stop

| problem | why there is no mitigation |
|---|---|
| a password nobody gave | nothing can be drawn, so there is nothing to picture |
| no page in the file | A775: there is nothing a reader saw |
| bytes that do not open as a PDF | as above. At 4f they could be attached to a page that names them, for an operator who wants a record |
| a dynamic form | its pages in the file are a placeholder. This ends when `doc/todo/78` lays the form out |

Level A is not on the list. A document without tags has a mitigation, level U or B, by `or-else-to`; the profile file says so.

**No unexpected input was found that ends without a named refusal**, with two reservations. M15 is a file that should be refused and
seems not to be. And the 19 requirements nobody checks, with one outside validation, pass with a note, so a file can carry
the claim while failing one of them. Three sentences of the standard have no row at all: how many signatures of each kind a file
may hold (ISO 19005-4 section 6.5.1), what makes a signature provable (section 6.5.3), and, if no survey reads it, a Separation inside
a Colorants dictionary (ISO 19005-2 section 6.2.4.4).

## 6. How far the photograph's amendment reaches, and what to record

**Today's text** (`CLAUDE.md`, `doc/scope-ratifications.md`): a page may be photographed only where a font left text nothing in the
file names, and never where the page has readable text, tags or layers. **Today's code** goes further on four recorded answers:
A694 item 1 (any page with a font or content fault), A707 (tags), A717 (layers), A1176 (the remaining content faults). The two texts were
never brought up to those.

**What the second message adds**: "there are very few cases, where there shouldn't be a possible mitigation", and the company that
prints and archives the document. That reaches any problem, and the whole document. The owner said as much on 2026-10-15: "The pdf-a converter should be able to convert
*all* pdfs which are viewable" (`doc/todo/72`). It is plain, so no question is asked and
**Q2740 is unused**. It does not reach a picture that claims level U with no text in it: A694 refused that, and nothing newer speaks of it.

Wording for `doc/scope-ratifications.md`, in place of the present paragraph:

> **A page, or a document, archived as the picture this reader draws of it.** Where a requirement of the target cannot be met by a
> mitigation that keeps more, an archival conversion may write a page's content as one image of the window's own rendering, or
> the whole document as one such image a page. Every mark is the producer's as this reader draws it; the conversion adds none.
> The characters the file itself names for the page may be laid over the image in text rendering mode 3, which marks nothing.
> What the picture loses is named in the report and in the file's history: text, tags, layers, form fields, and any content
> this reader did not draw. It is the last step of a list, taken only by a profile that names it. It is never written
> where no page can be drawn, and never at level U without that text. Ratified 2026-10-26 (A570), widened by A694, A707, A717
> and A1176, and on 2026-12-22 by the project owner: "IMO there are very few cases, where there shouldn't be a possible
> mitigation. (but all well documented in the profile config files)".

In `CLAUDE.md` the clause *a page photographed as this reader draws it where no reader could read its text* becomes *a page or a
document archived as the picture this reader draws of it, where nothing that keeps more meets the target*.

ADR 0816's fence needs no owner either. Renaming a resource in a content stream, taking out a redundant `q` and `Q`, and writing a
number the target admits join its closed list by ADR, each proved to draw the same, as ADRs 1176, 3533, 2638 and 8453 did.

## 7. How a profile file documents each problem

One table in the converter holds, for each problem: what it is, its clause, its mitigations in order, what each loses, what can
break, and whether it is built. `--remedy-sites --document` prints a block from it, and the profile carries the block above its answer:

```toml
# problem  a name longer than 127 bytes (ISO 19005-2 section 6.1.13; part 4 has no limit)
#   1 or-else-to "4"            loses nothing of the document
#   2 discard:private-entry     loses private data, named in the history
#   3 supply:shortened-name-stated   loses the name in its place; full names on an appended page
#   4 supply:shortened-name     as 3, full names in the history only
#   5 discard:cut-name          loses the end of the name; two may collide, the second gets a number
#   6 picture:page              loses the page's text, tags and ink names
# chosen   2, 4, 6: the window shows no name, and a picture is better than no archive
[site."implementation-limits/name-lengths"]
try = ["discard:private-entry", "supply:shortened-name", "picture:page"]
```

A test in `tests/profiles.rs` compares every block with the table and fails on a problem left out. Only the `chosen` line is
written by hand. A site at `stop` carries a block too. `doc/pdfa-remedies.md` is printed from the same table.

## 8. The name

**`at-least-a-scan`.** It says the bar, where `as-if-printed` says an act. The sentence: *Convert whatever this program can draw, and
keep at least what a scan of the pages would keep.*

What moves: the file; one row of `profiles.rs`; the help text; the format's own example in `viewer-host/src/archiving.rs`;
`tools/drive-windows.sh`; `doc/teaching/stamps.tsv`; 65 test files by name. **Keep `as-if-printed` as an alias**, read by `--profile`,
`--archive` and `base =`, with one line in the report naming the new name. An operator's file then still works, and the
tests can move over time. Records (`doc/adr/`, `doc/history/`, `doc/questions/`) keep the old name.

## 9. The documents

Paragraphs to correct are in M04 and M21 by line. RFC 0007 section 5a.1a is where the misreading began (Table 167's Print flag as
the anchor), so it gets a dated note there. The page that holds the definition is drafted, with the over-long name as its worked
example: `doc/reviews/3239-every-conversion-problem-and-its-mitigations-audit/definition.md`, meant for `doc/profiles/README.md`.

## 10. The open converter questions

Q2691 is the only one without an answer. **Decided: yes.** A zero byte at the end of an `/Info` string is left off and the report says
so; no character is lost, and "If we can, we should of course convert". Any other undefined byte is written as
hexadecimal on an appended page by `no-data-loss` and `state-every-loss`, and dropped by the two window profiles.

## 11. What was not read

- `doc/pdf-a-mitigations.md`, `doc/pdf-a-conversion-limits.md` and RFC 0007 in part: every hit on print, press, paper, scan, corpus
  and *never*, with what surrounds it. A paragraph that argues from paper without those words can be missing.
- Some 400 refusal sentences of fonts and colour were read as sentences, not each with its code.
- The checker's predicates were not read against the standard, only its rows.
- Whether ISO 15444 or the ICC texts add a problem. ISO 19005-3 is not held.
- No conformance claim about an output was run through a validator.
