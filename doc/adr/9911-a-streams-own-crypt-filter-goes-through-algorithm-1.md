# 9911 — A stream's own crypt filter goes through Algorithm 1

Status: accepted. Session 3255. Review 3202 finding L03. Clauses: ISO 32000-2 §7.4.10, §7.6.3.2, §7.6.6 (Table 25).

## Context

§7.4.10 ends:

> If a stream specifies a crypt filter, then the security handler does not apply "Algorithm 1: Encryption of data using the RC4 or AES algorithms" in 7.6.3, "General encryption algorithm" to the key prior to decrypting the stream. Instead, the security handler shall decrypt the stream using the key as is.

Table 25 says of `V2` and of `AESV2` that the application "shall ask the security handler for the file encryption key and shall
implicitly decrypt data with 7.6.3.2", which is Algorithm 1. This program follows Table 25 for a stream that names its own
filter. The ledger said it followed §7.4.10's sentence, and no ADR weighed the two. No issue of the working group on the point
was found in `doc/errata`, nor by one search of the web.

## Decision

The two sentences have two subjects, and both hold. Table 25's `None` has the application "not decrypt data" and "direct the
input stream to the security handler for decryption": there the handler decrypts, and §7.4.10 says it does so with the key as it
is. Under `V2`, `AESV2` and `AESV3` the application decrypts, and Table 25 names the algorithm. So a stream naming a `V2` or
`AESV2` filter goes through Algorithm 1 under that filter's key.

`/CFM` `None` is refused by name, no security handler of this program having a decryption of its own.

## What was not chosen

Reading §7.4.10 over all filters would have one filter decrypt a stream in one way when `/StmF` names it and in another when the
stream does, which Table 25 leaves no room for: it states the method for the filter and not for the route to it.

## Consequences

No code changes. Whoever finds a real file that decrypts only with the key as it is reopens this. The fixtures that hold it were
written for the purpose, and are not evidence of what producers do.
