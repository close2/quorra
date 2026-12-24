# 9931 — A print job carries the login name, on this machine

Status: accepted. Session 3259. Finding 3205-S03. Clauses: RFC 8011 §4.1.6, §4.2.1.1, §4.3.3; ISO 32000-2 §12.7.6.2.

## Context

A job was sent with no `requesting-user-name`. RFC 8011 has the printer use a name of its own then, and a print system
that lets a person cancel their own jobs refused the cancelling: it knew no owner.

## Decision

**The name goes out with the job and with its cancelling, to a print system on this machine only.** The name is the
login name the environment states (`LOGNAME`, `USER`, `USERNAME`). It is sent where the address is a loopback one or
`localhost`. A name longer than the 255 octets an IPP name may have is not sent, since a cut name is somebody else's.

The local print system learns nothing by it: it can ask the system who owns the connection. A printer elsewhere would
learn an account name nobody chose to give it, so it is told none and works as before.

## Consequences

A print system reached under this machine's own host name counts as elsewhere, and a job there can still not be
cancelled by its owner.
