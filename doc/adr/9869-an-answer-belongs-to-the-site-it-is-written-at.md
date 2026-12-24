# 9869 — An answer belongs to the site it is written at

Status: accepted, 2026-12-23. Context: ISO 19005-2 and ISO 19005-4 as a whole; `doc/rfc/0007` section 1;
the owner's words of 2026-12-22; ADRs 1209, 2262, 9554, 9849. Supersedes the reach of a loss from one
site to another that ADR 9554 left standing where the other site says nothing.
Code: `site_answers.rs`, `config.rs` (`stopped`, `everywhere`, `admitted_only_elsewhere`, `TAKEN_BESIDE`),
`decision.rs` (`accepted_at`). Tests: `tests/archive/an_answer_at_its_own_site.rs`,
`tests/profiles.rs` (`no_shipped_profile_accepts_at_one_site_what_another_site_takes`).

## The question

A configuration answers sites. What a `discard` admitted was folded into one set for the whole
document, so a file that accepted `content-as-drawn` for a misspelt number also accepted it for an
unknown blend mode, a site its author had never seen. The report then said the loss was authorised.

## Decision

**A loss is taken only where the site that failed admits it, or where the operator accepted it for the
document.** `ArchivePlan::stopped` holds what each site admits; `ArchivePlan::authorised` holds what
belongs to no site: the command line's `--authorise`, the losses `[profile]` states by name, and the two
the conversion itself asks about once (`signature-assertion`, `press-assumed`).

What followed from it:

- A site must list every loss its answer can take, or its `discard` could never be enough.
  `TAKEN_BESIDE` holds the ones the decision table did not name there.
- Where one act answers two sites, each is asked. The font embedding answers the row for
  `/DescendantFonts` too, and where both rows fail the font row's answer serves both.
- `overprint-mode` is asked at its own row, whichever act causes it.
- `discard:<loss>` in a `try` list takes one loss of a site, where a site has several and a profile wants
  one. The three keys at `fonts/font-programs-embedded` are its older spelling.
- Each shipped profile names its own answer at each site it had been answering through another.
  No document that converted is refused for this.
  > **Amended by ADR 10017**: two were, under `state-every-loss`. A row can take a picture's losses through
  > a decision it shares with the `DeviceCMYK` row, and seven rows of that profile did not name the step.
- An operator's older file reads as before and accepts less. The command that reads it prints one line
  per site that takes nothing now though the file accepts its loss elsewhere, with the line to write.

## What else could have been done

**Keep the reach, and report it.** The report would name a loss nobody answered for. Rejected.
**Refuse an older file until it names each site.** It would stop files that lose nothing by the change.

## Cost

`stopped` is no longer a good name for what the field holds. It keeps it because one of the owner's
audit tests builds the plan field by field.
