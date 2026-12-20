# 9016 — A profile states the target to try where its first refuses

Session 3102. Status: **accepted, built** (`pdf-archive-convert`'s `config.rs`:
`Configuration::fallback`, `fallback_key`; `quorra-transform`'s `or_else_target`,
`profile_fallback`). Amends ADR 2498's R06b. Finding 2320-L13. Owner's stance A681 (elegant
remedy first, else a stated loss, no refusal absolute) and A694 item 1.

## The question

At PDF/A-2a the structure fences refuse an untagged document, correctly: no structure or
`ActualText` is invented. What a company does then is take the lower level, 2u or 2b. That was
reachable only as the verb's `--or-else-to` flag, so a profile — the file in which the stance asks
an operator to write down what they accept — could not say "Level A where it can be had, else
Level U".

## The decision

`[profile] or-else-to = "<target>"` names the second target. ADR 2498's split stands: the plan
names one target and `apply` never sees a second attempt; the key is read by the configuration and
handed to the face, which runs the second conversion exactly as it does for the flag.

- **The flag outranks the key.** The call site is where an operator states this run's intent
  (`doc/rfc/0007` section 4.7.3), so `--or-else-to` on the command line wins over a profile's key.
- **At its own target the key is none.** A profile works with all six targets; a key naming the
  target the run asked for would ask for a second try that refuses the same way, so it is read as no
  fallback rather than as an error.
- **A word naming no target is an error**, naming the key, before any document is read.
- **A configuration declaring a tool** is refused with the key as with the flag, for ADR 2498's
  reason: a tool's `{target}` is filled from one target.

## What remains

The window's archive command reads profiles through `profiles::Contribution` and runs one
conversion; it does not yet offer a second target, from the key or otherwise.
