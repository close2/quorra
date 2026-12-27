# 10532 — A password the encoding cannot hold is a wrong password

Status: accepted. Session 3397. Finding 2383-K03. Clauses: ISO 32000-2 §7.6.4.1, §7.6.4.3.2 step (a), §7.6.4.3.3. Extends ADR 6901.

## Context

At revisions 2 to 4 a password with a character `PDFDocEncoding` has no code for was answered `UnsupportedEncryption`. A window reads that
as a file no password opens, and closes it. The person had mistyped.

## Decision

1. Such a password is answered `PasswordRequired`. No writer that follows step (a) made a key from it, so the attempt has failed as any
   other, and §7.6.4.1 has the processor prompt again. Revisions 5 and 6 answered so already.
2. The answer names no character, which is a fact about the secret.
3. **A new password is the other way round.** Where a file is being protected and the password chosen cannot be prepared, the refusal
   says whose it is and that no reader could be given it. It is not `PasswordRequired`, which asks for the password of a file.

## Consequences

`UnsupportedEncryption` is left to what it means: a handler, a revision or a method this reader does not have.

Tests: `a_password_step_a_cannot_encode_is_a_wrong_password`, `a_new_password_that_cannot_be_prepared_is_not_asked_for_again`.
