# 9900 — What a redaction shares is settled for every stream that uses it

Status: accepted. Session 3251. Review 3235 findings C04, C05 and C08. Clauses: ISO 32000-2 §7.8.3, §8.7.4.2,
§14.12.4.1, §14.13. Amends ADRs 9665 and 9666.

## Context

A shading cut by the region is written again beside the producer's entry when something else still shows it whole.
"Something else" was the page's own stream. Two cases were missed. A form that states no `/Resources` finds its names in
the page's (§7.8.3), so it shows whatever the page's entry becomes. And a form with resources of its own that has a
shading of the same name was counted as a user of the page's.

The report named the associated files of a page, of removed annotations and of elements. It said nothing about those of
an image or a form written without its `/AF`, or of the document parts and the document above the page.

## Decision

- **A name counts for the dictionary it resolves in.** The uses of an entry are gathered over the page's stream and
  every stream that has no resources of its own, and settled once the whole page is walked.
- **An `sh` that the region takes whole leaves no replacement**, and the producer's entry stays for its other uses.
- **Every `/AF` the removal touches is said.** Where the owner went, its files are named as lost, or as still in the
  output if something else names them. Where the owner stays, its files are named as the producer's word on a whole of
  which a part is gone.

## Consequences

Two cases remain: a shading *pattern* the page cut, painted outside the region by a form without resources, and an
object placed again by a later request after a form was settled.
