# Review 3356 — What a signed document admits, read as somebody who hides a change

2026-12-26. A read-only audit of one commit, `4fc8e98ef` (round 3352, ADRs 10342 to 10345, the owner's answers A2770 and A2772), read at
`63e039ed0`. It was worked in the worktree `pdf-viewer-audit3356`. Nothing was built or run: every finding rests on the code read, and each
names the test a fix round writes first. A test named here has not been seen red.

Findings: [findings.json](3356-what-a-signed-document-admits-audit/findings.json). **1 high, 4 medium, 1 low.**

| id | severity | what | group |
|---|---|---|---|
| 3356-C01 | high | The metadata stream, or the information dictionary, can be erased and the change is called a new date | G1 |
| 3356-C02 | medium | A trailer added without `/Info` or `/Encrypt` is told as "nothing changed" | G1 |
| 3356-C03 | medium | A store with its declared extension, and then a second signature, is refused at every level | G1 |
| 3356-C04 | medium | One packet of 1 MiB can cost two thousand million comparisons, for each signature | G1 |
| 3356-C05 | medium | A revocation list whose signature could not be checked leaves the report without a word | G2 |
| 3356-C06 | low | Whether the issuer's key is at hand is decided by a name anybody can put into the signature value | G2 |

## The one that matters most

**3356-C01.** The comparison notes that an object is reached "as what the document says of itself", and keeps one flag for the trailer's
`/Info` and the catalog's `/Metadata`. An object that was one of them is therefore taken as free to become the other. An update writes the
information dictionary, with a new date, over the metadata stream's object and points `/Info` there. The catalog still names that object
as `/Metadata`, and it is no stream any more. The signer's title, authors and every other XMP property are gone, and a certified document at
level 2 or 3 is said to hold only permitted changes, two of them a date. The reverse erases the information dictionary. Nothing can
be written in this way, only taken away. By ADR 10342 a property taken away is a change, and the tests hold that for every way but this one.

The train should not carry the commit without this mended. The mend is one more condition on each side.

## The questions of the brief

1. **The packet reader held.** Prefixes bound again midway, a default namespace, attribute against element, the order in a container,
   `xml:lang`, `rdf:parseType`, two descriptions, references, CDATA, comments, instructions, a second packet, a byte order mark, UTF-16, a
   false declaration and a date with parts were each followed through `packet.rs` and the tokenizer. Two packets that it finds alike state
   the same properties, and the reader the properties window uses shows the same for both. What it does not follow it calls a
   change. C04 is about its cost. The stream's dictionary may change only in how the data is encoded; a changed `/Type` or `/F`, a filter that
   fails and data cut short are changes. A page's own `/Metadata` is a change.
2. **The information dictionary**: C01 and C02. A first dictionary may hold a date alone. A direct `/Info`, a date that is none, a date in another
   object, a dictionary a page shares and one the update shows elsewhere are changes.
3. **`/Extensions`**: nothing could be hidden there. An entry replaced, taken away or given as an object of its own is a change, and so is
   any other key of the catalog in the same update. The strings of Table 49 and the prefix may say anything; no part of this program shows them. C03 is
   the opposite fault.
4. **What the person is told.** Every window, `quorra-confined` and the C interface pass on the notes of `viewer-core` unchanged. The first
   sentence names each kind of change with its count, whatever the verdict; the admitted dates and the declaration are named again beside a
   permitted verdict. In C01 those sentences are false, in C02 the first one is.
5. **The two smaller rules.** The allowance hides nothing: where it is spent, a page is reported and not admitted. The revocation rule does
   hide: C05 and C06.

## Doubts not filed

- `<?xpacket ... ?>` is left out whatever it says and however often it stands. No part of this program shows it.
- A changed title is told as "a change this program will not put a name to". Q2770's fourth choice would have named it, and was not taken.
- Where the trailer alone moved, the sentence names "object(s) 0". That is older than this commit.
- `/SigFlags` may change to anything beside a store or a signature. Nothing here reads it for display, and it is older too.
- An update that adds a store and writes again a date an earlier update wrote is not ranked. No producer is known to do so.

## Read, and not read

Read whole: the commit; `revision/packet.rs`, `dates.rs`, `declared.rs`, `reach.rs`, `reading.rs`, `allowance.rs`, `steps.rs`; the test file
`what_a_save_says_besides.rs`; ADRs 10342 to 10345, 9701 and 9466; Q2770 and Q2772. Read in part: `revision.rs` (lines 95 to 345, 1000 to
1260, 1498 to 2830, 3110 to 3360, 3540 to 4130), `canonical_xml.rs` (890 to 1010), `revocation.rs` (`from_list`, 2560 to 2700),
`applicability.rs` (492 to 524, 780 to 1110), `notes.rs` (the sentences on changes), `pdf-model`'s `xmp.rs`, `metadata.rs` and
`requirements.rs`, `pdf-syntax`'s `date.rs` and the trailer half of `xref.rs`, and the tokenizer of `xmlparser` 0.13.6. In the standard:
§7.5.6, §7.12, §14.3.3, Table 257, and the entries for metadata.

Not read: `revision/form.rs`, `signing.rs`, `defaults.rs` and `view.rs`, which the commit did not touch; the decoders behind the
stream's filters; the older tests but for their fixtures; ISO 16684-1 and the RFCs, which are cited as the code cites them. The earlier
reviews the brief lists were searched for these files in the queue of findings, and not read again.

## Fix groups

- **G1, the save**, first: C01, then C03 and C04, then C02 once Q2855 is answered. `revision.rs`, `revision/dates.rs`, `revision/reach.rs`,
  `revision/packet.rs` and the tests under `revision/tests/`.
- **G2, the lists**: C05 and C06. `revocation.rs`, `verdict/applicability.rs` and its tests. It shares no file with G1.
