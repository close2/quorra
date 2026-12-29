# 11220 — A damaged file is saved whole, and the account says what is missing

Status: accepted (`doc/questions/A2948`, ADR 11065 points 3 and 5). Session 3483.
Clauses: ISO 32000-2 §7.3.10, §7.5.4, §7.5.5, §7.7.3.1, §7.7.3.2, §12.8.1.

## Context

Every verb reads a damaged file as far as it goes and warns (ADR 11065 points 1 and 2). None gives the person a file that is no longer damaged, and the ones that
write refuse a file whose page tree is gone, since they would file a guess as the producer's word.

## Decision

1. **`repair in.pdf -o out.pdf`** (`crates/pdf-transform/src/repair.rs`). Everything the catalog and the information dictionary lead to is read, streams and all, *before*
   anything is written, because a repair is known only once the object it is in has been read. The copy is made in memory, opened by the same reader, and
   each page drawn from both and compared dot for dot. Then it is written.
2. **`--check` does all of that but the writing**, so it can say what a copy would hold and whether it would be sound. It takes no `-o`.
3. **A file with no damage is not written**: the account says so and the status is 0. `--anyway` writes it. The sentence is *No damage was found in this file*, not that it
   is whole: a hole in a photograph or in a text without packing leaves nothing a reader trips over.
4. **A file whose end is gone is damaged even where nothing has to be mended.** A cut through what was added to a file leaves the earlier file, which reads
   perfectly, and somebody's last changes are missing.
5. **The guessed page tree is written, and called a guess** (ADR 11065 point 5). §7.7.3.1's tree "defines the ordering of pages in the document"; where it is gone the pages are
   written by object number and the account asks the person to look. The other verbs refuse such a file as before.
6. **Pages below a lost node are found again.** Where a `/Kids` names an object that is not in the file, the pages that state *that object* as their `/Parent` stand in its
   place. A page whose node is there and does not list it was taken out by somebody, and stays out.
7. **The account is data** (`repair::Account`): what was mended, what is lost, each page's state and how it compares, the signatures, what is left. `headline()` is the line a window
   shows, `lines()` the whole for a person, and `--report=json` the same for a program. Fifty classes of repair are told as eight things without a clause number; the classes
   stand in the JSON. Under `-o -` the account goes to standard error.
8. **Statuses are the table's**: 3 for a damaged file, checked or mended; 4 where a copy is asked for and no page is left; 2, 7 and 8 as they are. An empty file, a file that is no PDF,
   one with nothing but its start, and one that needs a password each have a sentence of their own.
9. **Limits**: 256 MiB from one stream and 4 GiB from all, past which streams cross unread and are counted; two minutes of comparing, past which pages are written and
   said to be uncompared. The rest is the budget and the confined worker of every verb.

## Consequences

- A signature does not survive: §12.8.1 has it cover the bytes of the file it is in. The account says so, under `--check` too.
- A copy of a protected file has no password unless one is given, as with the other verbs.
- Reading everything twice and drawing every page twice takes time that grows with the file. It is asked for once, for one file.
- The corpus walk is `crates/pdf-transform/tests/repair_corpus.rs`; its head states the command. It fails where a page of a copy draws otherwise.

## Not chosen

- *Writing without comparing*, or only on request: the person who mends a file is the one who cannot tell whether it worked.
- *Undoing a transfer that changed the line ends.* What it did to packed data can be undone only by trying; that is a guess about bytes, and no person can look whether it is right.
- *Status 9 for a check that finds damage.* 9 is for a file that is not what it claims to be (ADR 11055); 3 says the same of every other verb.
