# 9682 — A job the printer took and changed says what was changed

Status: accepted. Review 3170 finding C18. RFC 8011 §4.1.7, Appendix B.1.2.2 and B.1.2.3.

## Context

IPP has three successful answers. Two of them say that the printer ignored or replaced an attribute, or that attributes
conflicted. All three were read as "sent". Two-sided printing asked of a printer that has none came out on one side, under
a sentence that said nothing of it.

## Decision

`Printer::submit_with` answers `Taken`: the job's number, the names in the Unsupported Attributes group, and whether the
printer said it changed anything, by its status or by naming something. The job's last word adds "the printer says it
ignored or changed what it was asked for", with each attribute in a person's words. A status that says so and names
nothing is reported as that. At most twelve names are said.

## Consequences

`ipp-attribute-fidelity` is not sent. It would make the printer refuse the job rather than change it, and a printer that
does not know `print-scaling` would then print nothing.
