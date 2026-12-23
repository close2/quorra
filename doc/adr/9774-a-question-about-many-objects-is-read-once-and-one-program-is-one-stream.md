# 9774 — A question asked of many objects is read once, and one program is written as one stream

Status: accepted and **built**; section 4's refusal of copies past 32 MiB is succeeded by ADR 9853, which writes one object.
Context: `crates/pdf-archive-convert/src/prepare/metadata.rs`, `src/fonts.rs`, `src/fonts/sharers.rs`,
`src/fonts/shared_programs.rs`, `src/type3_widths.rs`, `src/languages.rs`, `src/sites.rs`,
`src/fenced/reaching.rs`; findings 3219-C02, C04, C05, C06, C11, C15, C17.
Clauses: ISO 32000-2 §7.7.3.4 (inheritance of page attributes), §9.9 (Table 124), §14.6.

## 1. What was wrong

Seven preparations asked, for each object in a list, a question whose answer needed the whole file,
and read the file again for each. None needs a hostile file: a catalogue with a packet per image, a
merge of many parts naming one face, a book whose pages share one resource dictionary. The figures
are counts from the tests, which fail on the earlier code.

| question | counted | before | after |
|---|---|---|---|
| which earlier cut ended a packet's need of a description (240 packets) | packet reads | 144 240 | 960 |
| whether another font of a program states another advance (64 fonts) | program loads | 2 080 | at most 256 |
| which claims on one Type 3 procedure agree (80 claims) | comparisons | 3 319 | at most 320 |
| which property lists a page's marks can name, pages and lists doubled | entries examined | 4 times as many | at most twice |
| which pages reach an object, pages and objects doubled (20 to 40) | objects visited | 8 000 to 64 000 | 20 to 40 |

## 2. The decision

- **An answer about the file is read once and looked up.** The packets' three earlier states are
  each read on first need. A program's fonts and the advances they state are read when the program
  is first asked about. A property list is examined once. The pages' reach is one walk that keeps
  what named each object, and a question follows those names back; it keeps at most 2²² names, and a
  walk cut there says of every object that no page is known to reach it, so the caller keeps the
  refusal it had.
- **One program is one stream.** Programs written into descriptors are keyed by Table 124's row and
  the bytes' SHA-256 digest, both where a face is embedded and where a shared program is copied to
  be restated. Thirty fonts restating one program alike wrote thirty copies and now name one.
- **A bound is asked before the thing it bounds is made.** The copies of a Type 3 procedure are
  counted before the first is written. A default colour space written on pages that inherit a direct
  `/Resources` copies that dictionary onto each page, so those copies are held to the same 32 MiB
  the two other rewrites that copy it keep, and past it the row is refused by name.

## 3. What was weighed

Merging equal streams once, over the finished output, would catch every writer at once. It would
also merge streams the producer wrote apart, and a producer's stream is kept as an object of its
own. So the sharing is made where this program writes a stream and nowhere else.

A digest is trusted without comparing the bytes. No two programs with one SHA-256 are known, and
keeping every program written to compare it would hold in memory what the sharing exists to avoid.

## 4. The cost

The reach's index holds a name per edge for as long as the photographs are decided. The defaults
that were written as copies past 32 MiB are now a refusal, where they were an archive of the pages
times the dictionary.
