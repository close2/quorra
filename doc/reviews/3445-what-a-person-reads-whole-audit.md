# Review 3445 — What a person reads, copies, hears and finds listed, read by somebody else

2026-12-27. A read-only audit of round 3412 (`0884ad39a`; ADRs 10602 to 10608), in the worktree `pdf-viewer-audit3445`. Nothing was built
or run: the findings rest on the code read, and each names the test a fix round writes first.

Findings: [findings.json](3445-what-a-person-reads-whole-audit/findings.json). **1 high, 2 medium, 5 low.**

| id | severity | what | group |
|---|---|---|---|
| 3445-C01 | high | A stray object with a field's name lets a foreign value into the data of a certified XFA form | G1 |
| 3445-C02 | medium | Greek or Russian over a /DR font with a Latin encoding is still refused, pack in hand | G2 |
| 3445-C03 | medium | A link tells its first target only, and nothing where it submits, opens an embedded file or runs a script | G3 |
| 3445-C04 | low | A launched file that is no PDF is declined over unsaved edits | G4 |
| 3445-C05 | low | A linked file's name can speak for the program in a description | G3 |
| 3445-C06 | low | A retyped note shows its old words where the page's allowance is spent | G5 |
| 3445-C07 | low | A small line close under a title can lose its line break | G5 |
| 3445-C08 | low | Three parts of the change have no test that needs them | G3, G6 |

**The patch should not be gated as it stands.** C01 has to be mended first. The others can follow.

## The one that must change it

**3445-C01.** ADR 10602 makes the data of a certified form again from the fields and compares the bytes. The bytes are held closely; the
fields are not. Any changed dictionary with a `/T` counts as a field, also one that nothing in the document names, and such an object is
outside the document and permitted at every level. Whoever writes a foreign amount into the data adds one stray object that states it, and the
comparison says that the form was filled in. An XFA reader then shows the amount under the author's certification.

## Three ways to pass a foreign change through the data

1. **A value from an object that is no field of the form.** It passes: C01.
2. **A value the XFA form cannot hold.** `says` does not look at what `keep` could not keep, so a field changed that way passes with data that
   leave it out. Not filed: the same update without any data is filling in too, and this program's own save does the same and says so.
3. **The bytes, the place and the template.** Another packet, order, name or dictionary entry, a template or locale written again, a second
   name for the stream, a form signed with data in it: each is reported, by the code and by the tests. `NeedsRendering` changed in the
   catalog is an entry `registered` does not know, and is reported.

## The other subjects

- **The pack.** Widths are stated for every code of a font this program makes, code 32 stays the space, and a value past 254 characters
  is declined. A value the pack holds in part is refused, never written in part. On a machine with fonts the order is the document's, the machine's, the
  pack's. C02 is the case left out.
- **A link's target.** Control and direction characters are escaped, a megabyte is cut for showing and kept whole or not at all on the wire, and
  ten thousand links share one allowance. A cycle in `/Next` ends. `/GoToR` and `/Launch` are told by their file. C03 and C05 are what is left.
- **Copied and spoken text.** An inner phrase is forgotten only where the outer one is spoken, and one spoken before the section opened stays
  spoken. Both spellings of `<br>` agree. A superscript inside a left-to-right phrase on a right-to-left line goes on from its own word and stays
  on the line. A raised mark after a left-to-right phrase drawn in several runs still gets a break, which ADR 10603 states as its rule.
- **Lists.** Each cut is recorded where it is made, a list of exactly 4096 files is worded for both cases, and replies count once in the
  words of a page's windows.
- **A box of five numbers.** §7.9.5 asks for four, and the first four are drawn as before. The repair is logged for the page that uses the box and not
  for one that states its own. §14.11.2 states nothing against it.
- **An undefined entry of `MH`.** §13.2.2 makes the object non-viable, and the keys listed are those of Tables 294 and 295. The floating
  window's entries count only where that window is used, as Table 294's `/F` has it.

## Whether the tests are red with their fix taken out

Read, not run. The tests of the certified form, line breaks, nested phrases, the raised mark, the popups, the related names, the size column, the
page box, `MH`, the thread's question and the untagged links would be red or would not compile. The test of the pack's face would be red, but it
is ignored without the pack, so no ordinary gate runs it. C08 lists the three gaps.

## What the rounds beside this one must know

- **3416**: the wire carries the document's own address and file name; C08 asks for both in its round trip.
- **3417 and 3438**: C02 is theirs to place. A named font without codes is asked neither of the machine nor of the pack.
- **3443**: C05 needs the same way of marking a name as its questions do.

## Read and not read

Read whole: `revision/data.rs`, `tests/xfa_certified_form.rs`, the diff of `reach.rs`, `form.rs` and `filling.rs`; `classify`, `classify_one`, `redefined`
and `take_back`; the diff of `variable_text.rs`, `rich_text/layout.rs`, the converter, `link.rs`, `action.rs`, `popup.rs`, `page.rs`, `media.rs`,
`marked_ops.rs`, `readback.rs`, `attachment.rs`, `collection.rs`, `requirements.rs`, `panel.rs`, `policy.rs`, the wire, both accessibility files and
`outcomes.rs`, with `set_in`, `link_target`, `separate_text` and `resume_remote` whole and the
first half of `popups`.

Not read: item 0 (`xfa-form`, the encryption, linearisation and submission changes), the ledger rows, the teaching stages, and the retired sentences.
How the screen reader's adapter publishes the address was not followed past `set_url`, and no table outside ISO 32000-2 was opened.

## Doubts not filed

- A page is told by its place in the file, where the document may state a label for it (§12.4.2).
- The addresses are read in a room of their own and are then charged to the elements' words when the answer is made, so a page of very many
  long addresses can still cut words. The cut is said.
