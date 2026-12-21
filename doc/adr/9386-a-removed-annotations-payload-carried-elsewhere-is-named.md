# 9386 — A removed annotation's payload carried elsewhere is named

Status: accepted. Answers review 2324's D12.

## Context

An annotation in the region is written as `null`. Its payload — a `FileAttachment`'s file, a
`Sound`'s sound, a `Movie`'s movie, a `Screen`'s rendition action, a `RichMedia` annotation's
content — is then written only where something else reaches it, such as `/Names /EmbeddedFiles` or
an `/AF` array. That copy was carried silently unless the removed page text happened to occur in it.

## Decision

`traces::carried_payloads` reads, for each removed annotation of those five subtypes, the objects
its payload entry reaches (at most 64), and each one the output still writes unchanged is named in
a warning: the annotation, its entry and the objects, never their content. This is ADR 3725's
*elsewhere*: carried as the producer wrote it, and named so that removing it is the reader's
decision. Nothing more is removed: a file the document's own name tree lists is not content in the
region.

## Consequences

`a_removed_attachment_s_file_reached_elsewhere_is_named` fails on the previous code.
