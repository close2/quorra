# 10238 — A list of passwords is tried on a file that asks for one

Status: accepted, 2026-12-25. ISO 32000-2 §7.6.4.1, §7.6.4.3.2, §7.6.4.3.3, §7.6.4.3.4; the owner's `doc/questions/A2797` (way 1 of
Q2797, and not way 2); ADRs 9062, 10022. Code: `crates/pdf-transform/src/passwords.rs`, `crates/pdf-syntax/src/crypt.rs`,
`crates/quorra-transform`. Tests: `crates/pdf-syntax/tests/encryption_fixtures.rs`, `crates/pdf-archive-convert/tests/envelope.rs`,
`crates/quorra-transform/tests/archive/password_list.rs`.

## Context

`quorra-transform archive` took one password for one file. A person converting many files holds a few passwords and does not know which
file each belongs to. The owner agreed that the converter is given a list and tries each. A file nobody opens is not kept beside the archives.

## Decision

- **`--password-list <file>`, or `-` for standard input, on `archive`.** Never the passwords themselves on the command line, which every
  process listing and shell history shows. It is a usage error beside `--password-fd`: a run is given one password or a list.
- **A line is a password.** UTF-8, ended by LF or CRLF, a byte order mark dropped, and nothing else interpreted: a space or a `#` is part of
  the password, because a password may hold one. An empty line is counted and not tried.
- **The bound is 1000 lines of 1024 bytes.** A list past it, or not in UTF-8, or holding no password, is refused whole before a file is
  opened. A password left out in silence is a file that stays shut for a reason nobody is told. The refusal names the line, never its text.
- **The empty password is tried first**, as §7.6.4.1 has it, so a file that opens to anybody asks nothing of the list and is reported without
  a line. After it the lines are tried in order. Each is tried as owner and as user password, and the first that is either opens the file, with
  the access §7.6.4.1 gives that password. The converter's own question of the document's permissions is asked as before.
- **Each revision prepares the text its own way**: PDFDocEncoding at revisions 2 to 4, UTF-8 at 5, SASLprep and UTF-8 at 6. A line that has no
  such form for this file cannot be its password, so it is passed over and the next is tried. One password given alone still says why.
- **The report says the line's number and never the password**: `opened_by_password_list_line` in the JSON and one sentence in the text.
  Where none opens the file, the refusal says how many were tried. The report beside an envelope (ADR 10022) says it too. The envelope's page does
  not: it states facts of the file that arrived, and a count of tries is a fact of the run.
- **The confined worker asks its broker for the list** by the path the command line named, and the broker answers for that path alone.
- **A password's characters are overwritten when dropped** and its `Debug` prints none (`Secret`), as for one password.

## What a try costs

A full list that opens nothing, in a release build on this machine: 0.11 s at revision 3, and at revision 6 4.3 s with short passwords and 9.6 s
with passwords of 127 bytes. Algorithm 2.B is slow on purpose, and each line is hashed twice, as owner and as user. The usage text says
"four to ten seconds". The bound on lines is what bounds the time, so no clock stops a list half way: a conversion that depends on the
machine's load would open a file on one day and not on the next. The hashed entries are bounded too: a file whose `/O`, `/U` and identifier
come to more than 4096 bytes together is not tried against a list, and says so, because every try hashes them all.

## Which front doors take a list

`archive` alone. `merge` takes one password for one file already, and the other verbs are run on one file by a person who knows it. A window, the C
ABI and the .NET library convert a document that is already open, under the password it was opened with, so there is no file left to try. A
window that asks for a password lets a person type each.

## Consequences

`Document::open_with_passwords` and `Source::with_passwords` are the library's form of it. A second pass of one conversion reuses the
answer of the first. A document whose catalog is rebuilt during opening may be tried twice, so its worst case is twice the figures above.
