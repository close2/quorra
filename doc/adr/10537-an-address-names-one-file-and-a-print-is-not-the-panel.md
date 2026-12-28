# 10537 — An address names one file, and a print is not the panel

Status: accepted. Session 3397. Findings 3185-K10, 2343-C10. Clauses: ISO 32000-2 §7.11.4.2, §8.11.4.5, §O.2.1. Extends ADRs 1173, 9697.

## Context

`#ef=name` hands the file it names to the host as `Extraction::Fragment`, and a host opens a PDF that comes so. The files that §7.11.4.2
relates to it came under the same word, so a document could have files opened that the address does not name.

While a document prints, §8.11.4.5's `Print` states stand over those of the layer panel. A switch was compared with what shows. One that the
print happened to agree with was dropped, and the layer came back when the print was over.

## Decision

1. Under `Extraction::Fragment` the named file is handed over alone. That it has related files, how many, and that extracting it from the
   list of files hands them over too is said.
2. A switch from a panel is compared with both, what shows and the state beneath it. It does nothing only where both agree with it.

## Not chosen

*Handing the related files over as offered by a click.* Nobody clicked, and every one would be decoded because an address asked.

Tests: `an_address_naming_a_file_hands_over_that_file_alone`, `a_panel_change_during_a_print_outlives_it`.
