# 8271 — A question shows a document-chosen URI or name escaped and isolated

Session 3008. Status: **accepted**, built in `crates/viewer-host/src/policy.rs` (`shown_in_a_question`, applied in
`asked_to_open` and `asked_to_open_remote`). Context: ADRs 4040, 4392. Answers review 2393's H06. Tests: `viewer-host`
`link_question::*`.

## Decision

The link question and the remote-document question show the document's string through `untrusted::said` — every
character of general category Cc and every Bidi_Control written as its escape — uncut, and inside a first-strong
isolate (U+2068 … U+2069) so that the string's own right-to-left letters cannot reorder the sentence (UAX #9's explicit directional isolates).
ISO 32000-2 Table 210 types `/URI` as an ASCII string and RFC 3986 admits neither class, so a valid URI is shown as
written. The string handed to the opener stays the document's. `uri_note` already wrote it this way (ADR 4392); the
question was the one place that did not.

## Consequences

The embedded-document question already writes its name with `{:?}`. The media question (review 2385's W07) is not
changed here.
