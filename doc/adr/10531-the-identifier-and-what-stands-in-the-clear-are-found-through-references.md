# 10531 — The identifier, and what stands in the clear, are found through references

Status: accepted. Session 3397. Finding 3223-T19. Clauses: ISO 32000-2 §7.3.10, §7.5.5 (Table 15), §7.6.2, §14.4. Extends ADR 10362.

## Context

A trailer's `/ID` may be a reference, and so may either of its strings. Table 15 asks for direct ones only where the file is encrypted.
Some readers resolved the array, some the strings, some neither. An encrypted file updated by a program that wrote the array apart
opened and could not be saved so that it opens again, and a submission of such a file named no identifier.

## Decision

1. `serialize::stated_identifier` reads the pair, `file_identifier` a trailer's, `permanent_identifier` its first string. Every reader
   uses them: the key, an update, an FDF's `/ID`, an XFDF's `ids`, an import's comparison, Tables 43 and 95, a supplied file, and the
   archive's comparison of one revision's identifier with the next.
2. §7.6.2 leaves the identifier and the strings of the encryption dictionary unencrypted. What is exempt is **every object the trailer's
   two entries lead through**, by number, noted before the key exists.
3. With `/EncryptMetadata` false the document's metadata stream is found the same way: through whatever references lead from `/Root`
   and `/Metadata`.

## Not chosen

*Refusing an encrypted file whose identifier is indirect.* Its producer broke Table 15, and nothing about the file is in doubt.

## Consequences

A ring or a chain past the reader's bound leads to nothing, so the file states no identifier, and an encrypted one asks for a password
that never fits. An importer that finds the pair in a form page's document joins the form through the same chain (`supplied.rs`).

Tests: `an_encrypted_file_whose_identifier_is_a_reference_is_opened_by_its_password_after_an_update`,
`an_identifier_stated_by_reference_travels_with_the_submission`, `a_trailer_of_rings_and_long_chains_is_answered`, and one in each reader.
