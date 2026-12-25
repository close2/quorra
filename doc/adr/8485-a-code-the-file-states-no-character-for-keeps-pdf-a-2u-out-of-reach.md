# 8485 — A code the file states no character for keeps PDF/A-2u out of reach, and says so

> **Amended by ADR 10021**: a code the file states no character for may be mapped to U+FFFD, at the loss `unknown-character`.

Session 3035. Status: **accepted**.
Context: ISO 19005-2 section 6.2.11.7.2; ISO 32000-2 §9.10.2, §9.10.3, §9.6.5.4, §9.7.4.2;
ADR 1115 (the font's kind decides), ADR 5974 (a Type 3 procedure's name), ADR 8469 (what a file
states); `doc/pdf-a-conversion-limits.md` §4.3; `doc/todo/72` §4 item 6.

## Context

`fonts/to-unicode-present` and `fonts/to-unicode-values-are-usable` were the largest
`not-built-yet` groups at 2u in `the_shipped_profiles_list_every_refusal_by_site_and_reason`
(3 and 3, plus `t01-fail-d` and `-e` under the first). The derivation is §9.10.2's second method
over the codes a page shows, and each witness was read for any other statement that maps one of
its shown codes to a character — a standard encoding, a glyph name the Adobe Glyph List maps, a
predefined CMap's ordering (§9.10.2 step b), a Unicode subtable of the program's `cmap`:

| witness | font | the shown code reaches | stated character |
|---|---|---|---|
| `t01-fail-a` | Type 1 `CMEX10`, built-in encoding | `integraldisplay` | none: not in the AGL |
| `t01-fail-b` | Type 1 `MdSymbolA`, built-in encoding | code 73, `sym00C` | none |
| `t01-fail-c` | Type 3, `Differences` | `square`, `triangle` | none |
| `t01-fail-d` | Type 0, `Identity-H`, `CIDFontType2`, Adobe-Identity | a CID | none: the program has no `cmap` and no `post` |
| `t01-fail-e` | symbolic TrueType | code 1..4 | none: a `(1,0)` subtable and `post` format 3 |
| `t02-fail-a`, `-b`, `-c` | symbolic TrueType, `/ToUnicode` `<01>` → U+0000, U+FFFE, U+FEFF | code 1 | none: as `-e` |

None states a character for every code it shows. §9.10.2 closes the methods with "there is no way
to determine what the character code represents", and the clause's own last licence — a code "of
their choosing" — is the processor's for extraction, not a statement a file may carry as its
producer's (ADR 5974).

## Decision

A refusal that rests on the file stating no character is `NotThisTarget`, not `NotBuiltYet`: no
implementation reaches 2u from such a file, and 2b, which asks nothing of text extraction, is the
route `doc/pdf-a-conversion-limits.md` §4.3 already named ("-2u is unreachable and -2b is"). The
three reasons that say so — a name no list maps, a code reaching its glyph by no name, a composite
font's CID — take that kind only where the embedded program carries no Unicode `cmap` subtable
(`(0,*)`, `(3,1)`, `(3,10)`). Where one is there, it states a character for the glyphs it reaches
and reading a code's glyph back through it is a route this converter has not built: that stays
`NotBuiltYet`, under a sentence of its own. A font this reader could not load, a survey stopped by
its budget and no spare object number stay `NotBuiltYet`.

## Consequences

- `to_unicode::derive` returns the refusal's kind; `fonts/to-unicode-maps-every-shown-code`, which
  takes the same derivation, inherits it.
- Counts over the eight witnesses do not move (they were refused and are refused); the census
  reports them under `not-this-target`.
- Reopened by a witness whose program carries a Unicode subtable: the reverse reading is the
  remedy then, and its sentence names it.
