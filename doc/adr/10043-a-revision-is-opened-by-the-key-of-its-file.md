# 10043 — An earlier revision is opened by the key its own file was opened with

Status: accepted. Session 3287. Review 3288 finding C02. Clauses: ISO 32000-2 §7.6.4.4, §7.5.6, §12.8.1. Extends ADR 3992.

## Context

A signature's signed revision is a prefix of the file, and in an encrypted file the prefix is encrypted as well. It was opened
without a password. For a file with a password this failed: the comparison with the signed revision, and the view of it, said
that the document is encrypted. The review expected a second prompt whose answer opened the current file under the signed
title. The core never asked that question, so that part was not found, and the failure in its place is what is mended. The
host's half of the danger was real in its form: the host kept a file for a password, and for a signed revision that would have
been the current file's bytes.

## Decision

- **`Document::open_revision` opens bytes with the key of a document already open**, where both state the same encryption: the
  same `/Encrypt` values and the same first `/ID` string. The key is a function of those and of what the person typed, so
  nothing is asked again and no password is kept. Where they differ, the bytes are opened as a file nobody gave a password for.
- Everything that reads a revision of an open file uses it: the comparison, the reach of a signature, the view, and the reading
  back of a file that revocation data was just stored in.
- **The view opens the document the comparison read**, and not a second reading of it.
- **A host opens a signed revision only as one.** `Arriving::opening` makes that command whatever password is offered with it.

## Consequences

An update that changed the encryption leaves the earlier revision unreadable here, as before, and it is said.
