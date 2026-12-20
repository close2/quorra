# 9102 — A stream whose decryption failed refuses the conversion by name, not as a write error

Status: accepted. Session 3113. Builds on ADR 3685 (a stream §7.6's decryption refused is held empty and never written
empty) and ADR 9022 (`Document::key_withheld`, the credential an `EFOpen` open went without).
Clauses: ISO 32000-2 §7.6.2, §7.6.6 (Table 25's `/AuthEvent`), §7.6.4.1; ISO 19005-4 section 6.9.

## Context

`auth-event-ef-open.pdf` (pdf.js) states `/StmF /Identity /StrF /Identity` and protects its one embedded file stream
with a crypt filter stating `/AuthEvent /EFOpen`, so it opens without a password and the reader holds that stream empty,
marked `decryption_failed`. At part 4's `f` an embedded file need not itself be PDF/A, so every shipped profile keeps the
attachment, the output reaches the stream, and `pdf_syntax::serialize` refuses it with `SerializeError::Undecrypted`.
The conversion turned that into `Refusal::Assembly`, exit 2: "the operation did not produce usable output", the status
of a file the program could not write. The document is readable and the request well formed; what stops the write is a
fact about the document's data, which is the meaning of a refusal by name (`Report::refused`, exit 4).

## Decision

1. **The serializer stays the judge of reachability.** It is the one reader that knows which objects the output
   carries, so `rewrite::convert` asks it and hands `SerializeError::Undecrypted` back typed as
   `Serialized::Undecrypted`, with the source object the slot stands for. Every other serializer error stays
   `Refusal::Assembly`.
2. **Stage 3 answers it as `Written::Refused`**, the variant for "the conversion was carried out and its result would
   not stand": a `Declined` naming the source's object and §7.6.2, nothing written, exit 4 (or 5 beside other outputs).
3. **No profile word answers it.** The data is not in this process to convert, preserve, attach or state, so there is no
   remedy to configure and no loss a profile could authorise; a stated loss would be the stream's removal, which no row
   of the decision table carries and which would leave the attachment's file specification naming nothing.
4. **The sentence says which credential decrypts it where the document knows.** Where `Document::key_withheld` names
   one, the only filters wanting the key state `EFOpen`, so the refusal is the password's absence and not the file's:
   the detail says so, and that §7.6.4.1's user or owner password (or §7.6.5.1's recipient key) supplies it. Otherwise
   it says the security handler or crypt filter could not decrypt the stream.

## Consequences

`auth-event-ef-open.pdf` at 4f exits 4 under `keep-everything` and `as-shown` with one refusal naming object 8 0 and
`/AuthEvent /EFOpen`, where it exited 2. The hand-built fixtures of `tests/encrypted_sources.rs` (an RC4 source and a
clear one whose page stream names an undefined crypt filter) assert the refusal block rather than any error text. The
recovered-structure rebuild (`recovered.rs`) serializes too and still answers an undecrypted stream with
`Refusal::Assembly`; no witness reaches it.
