# 9858 — What a file states for a printer goes at a named loss

Status: accepted, built in `crates/pdf-archive-convert/src/decision.rs`
(`Loss::PostscriptForPrint`), `decision/colour_and_graphics.rs` and `shown_alternates.rs`.
Context: finding 3239-M23; ADRs 2115, 4187, 9278, 9554.

## The question

A file may state something only a printer uses. ISO 32000-1 8.8.2 defines a PostScript `XObject` and
the PostScript inside a form, and 14.11.7 an `/OPI` entry, by which a prepress server puts another
picture in place of the proxy on the page. ISO 19005 forbids each. The converter removed them as
rewrites that lose nothing. On a screen that is true. A PostScript printer or a prepress server drew
something else from them, and no report said that it was gone.

## The ways

- **Remove it and say nothing is lost**, as before. False for whoever prints the source.
- **Remove it at a named loss**, chosen. No picture moves, and the report and the file's history
  name each object.
- **Keep the PostScript as an attachment** at 4f and 4e. It loses nothing, and no reader of the
  archive uses it. Not built.
- **Draw what the printer drew.** That needs a PostScript interpreter, and the page would no longer
  show what the screen shows.
- **Refuse.** Nothing is lost, and there is no archive.

## Decision

1. One loss, `postscript-for-print`, for the three rows of ISO 19005-2 sections 6.2.9.1 and 6.2.9.3,
   and for the `/OPI` of an image (section 6.2.8.1), which is the same entry on the other `XObject`.
2. An image's row answers for `/Alternates` too. It names the loss only where an image states
   `/OPI`, and beside `printed-rendition` where both hold. `/Alternates` alone is answered as before.
3. The two PostScript rewrites get an entry in the file's history, as the `/OPI` one has.
4. The report names the loss; no answer changes what a page shows.

## Per profile

| profile | answer | why |
|---|---|---|
| `as-shown`, `at-least-a-scan` | dropped | no window shows it |
| `state-every-loss` | dropped, stated on the appended page | it states what goes |
| `no-data-loss` | dropped, stated on the appended page; an image's `/OPI` in the report and the history | it is presentation, on paper only |
| `keep-everything`, `derive-attachments`, `factur-x` | dropped, named | the attachment is not built, and a refusal for something no reader sees is worse |
| `only-metadata-loss`, `refuse-any-loss` | refused | they promise that nothing of the kind is lost |

`no-data-loss` has no row for images' alternates, because one would also grant `printed-rendition`,
which it stops at. The loss is granted for the document by its other three rows (ADR 9554).

## Consequence

A file stating one of these is no longer converted under `only-metadata-loss` and `refuse-any-loss`.
This is what those two promise, and not a reason for or against. A scan of the bytes of the 4572 files under `doc/`, object streams
included, finds the entries in 21: fifteen are conformance suites' own test files, and six are other
people's (`178360`, `UMURF-Issue04_2007`, `GWG040_White_OP_ReadMe`, `GWG041_White_OP_ReadMe`,
`issue9940`, `027613`). How many of them converted under the two profiles before was not run.
