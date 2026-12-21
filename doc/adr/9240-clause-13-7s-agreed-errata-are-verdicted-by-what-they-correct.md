# 9240 — §13.7's agreed errata are verdicted by what they correct

Session 3130. Status: **accepted** (`doc/errata-read.md`'s last section; the notes of §13.7.2.1,
§13.7.2.2.1, §13.7.2.2.2, §13.7.2.3.1 and §13.7.2.3.4 in `doc/conformance/ledger.toml`). Context:
review 2467-L06; ADR 3581; `CLAUDE.md`'s clause 13 entry.

## The question

`doc/errata-read.md` disposed of five agreed errata over §13.7 — #163, #166, #58, #145 and #127 — as
inside the clause 13 exclusion. That exclusion now keeps out only the playing of video and the
rendering of 3D artwork, and the rows the errata land in are `implemented`. A verdict taken under
an exclusion that no longer covers its row is a verdict nobody took.

## The decision

- **Each erratum is read by what it corrects**, against the code that reads the row, and the
  verdict is recorded in a section of its own, with a pointer from each old row rather than a
  rewrite of what that row once said.
- **All five confirm.** #163 is a requirement on the file that a reader of each annotation's own
  settings meets either way; #145 and #127 correct wording and cross-references to what
  `views::view` reads; #166 makes a file without a configuration non-conforming, which the reader
  already refuses out loud; #58 relaxes a producer requirement the reader never relied on.
- **Each is cited in the row whose table its caret sits in**, which for three of them is not the
  heading `spec-errata emit` files them under, because the page reaches the next heading.

## What it costs

Five ledger notes grow by a sentence. No code or quotation moves.
