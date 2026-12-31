# 11545 — The copy for certain people is opened again without anybody's key

Status: accepted. Session 3533. Clause: ISO 32000-2 §7.6.5.1.

## Context

`protect` opens its copy again before it says that it is written (ADR 11370). For a password it has the password. For people it has their certificates,
and the keys are theirs alone.

## Decision

Three things are asked of the file, not of the writer:

1. it does not open without a key, and asks for a certificate;
2. every chosen person is named in one of the lists that stand in the file;
3. what the lists envelope opens it, and it has as many pages as the document.

For the third the sealed lists give a `RecipientKey` that holds the seed and the permissions this program put in the envelopes. It lives as long as the
run, is written nowhere, and its `Debug` says nothing of what it holds. **It does not show that a person's own key opens their envelope**, and the
documentation says so; that is held by the tests, with keys, for each kind of key and by two other implementations (ADR 11543).

**Whoever makes the copy is asked whether they are among the people.** Without their own certificate the copy is made and a warning says that they may not
be able to open it. It is a warning and not a refusal: to send something one need not keep a copy of is an ordinary thing to do, and the document it was
made from is still there.

The people are part of the plan (`Lock::For`) and a password is not (ADR 1161): a certificate is no secret. `pdf-transform` takes `pdf-pki` for reading the files they
come in, `pdf_pki::files`, which was `viewer-host`'s private reader and is one function for both now.

## Not chosen

- Asking for the maker's own private key to prove the copy: it would be asked for each time, and shows it of one person.
