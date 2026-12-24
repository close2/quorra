# 9955 — A document timestamp is a token, whatever its `/SubFilter` says

Status: accepted. Session 3268. Clauses: ISO 32000-2 §12.8.1, §12.8.3.2, §12.8.5.

## Context

Establishing a timestamp's instant takes three answers: whether the token is well formed, whether its signature
verifies, and whether its signer's certificate leads to an anchor. The first and third read the token in `/Contents`.
The second asked the dictionary's `/SubFilter` which kind of value it held, and `/adbe.x509.rsa_sha1` sent it to the
certificate in `/Cert`. A forger could so have the signature verified under a key of their own while the path was
built from a listed authority's certificate, placed in a token nobody had verified. The instant such a file stated was
shown as established.

Table 255 leaves no choice: "For document timestamp signatures, Contents shall be the TimeStampToken", while its
`/SubFilter` only *should* be `ETSI.RFC3161`.

## Decision

**The two sub-filters that change what `/Contents` is read as have no say over a `/DocTimeStamp`.** One predicate for
each answers it, and every place that verifies, digests or chooses certificates asks the predicate.

## Not chosen

Refusing a timestamp whose `/SubFilter` is another name: the entry's value is a *should*, and the token is verified as
fully without it.
