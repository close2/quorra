# 9845 — The profile that keeps what a scan would is named for its bar, and not for printing

Status: accepted, 2026-12-23; the built parts are `pdf-archive-convert` (`profiles.rs`: `FORMER_NAMES`,
`current_name`, `renamed`; `config/base.rs`), `quorra-transform` and `viewer-host`.
Context: the owner's words of 2026-12-22 on the converter's profiles, ADRs 1138, 2490, 9554.

## The question

The profile was named `as-if-printed`, and its file, four documents and several rounds argued from
the name: a printer would have drawn this, paper would have lost that. The owner's words settle what
the profile is:

> The "as if printed" profile allows dropping of a lot of information. Only the information which
> would survive "as if printed and scanned in again" must survive. It is not a profile, where we try
> to imitate printing!

and allow it another name ("you may rename the profiles").

## Decision

1. **`doc/profiles/README.md` defines the four words** — problem, mitigation, profile, last resort —
   and what each shipped profile is for. The profile files, the PDF/A documents and the code point
   there and restate nothing.
2. **The profile is named `at-least-a-scan`.** The name says the bar: what the output keeps is at
   least what a scan of the pages would. It says nothing of how a page is drawn, and the output shows
   what the screen shows, as every shipped profile's does.
3. **`as-if-printed` keeps naming it, everywhere a profile is named**: `--profile`, `[profile]
   base`, the choice a window stored, the C library, and the request a host hands the worker. An
   operator's file is theirs; a rename on our side is no reason for it to stop reading. The old name
   is resolved in one place, `profiles::current_name`, and a listing of the profiles shows only the
   new one.
4. **The new name is said once for a conversion**, by the host that read the old one: on standard
   error by `quorra-transform`, as a line of the plan by a window. The file written names the
   profile by its present name, so an archive holds one name for one set of answers.

## What was not chosen

- *`as-shown-or-less`*, *`lowest-bar`*: each names the profile by its neighbour or by nothing a reader
  can picture.
- *Refusing the old name with a hint*: an operator's whole run would stop for a word.
- *Two files*: two copies of the answers drift apart, and the difference list (ADR 9851) could then
  not say which is meant.
