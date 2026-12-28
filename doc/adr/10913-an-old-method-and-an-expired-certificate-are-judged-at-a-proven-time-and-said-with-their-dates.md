# 10913 — An old method and an expired certificate are judged at a proven time, and said with their dates

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3460. Clauses: ETSI TS 119 312; ETSI EN 319 102-1 clause
5.5.4; RFC 5280 section 6.1.3.

## Context

**Elsewhere.** Acrobat lets one choose the time: when it was signed, the stamp's time, now [A-prefs]. Firefox says *Expired* with the date
[M-words]. SHA-1 is *valid* in LibreOffice and Poppler (seen, file 12).

**How it goes wrong.** *When it was signed* is what the signer's clock said. A certificate that ran out is no fault: every signature gets there.
People read *expired* as *forged*.

**Better in a specialised tool.** The EU service: a table of methods with the day each stops being good, against the time that is proven [D-doc].

**Ours.** The same, with ETSI's table (`crates/pdf-signature/src/verdict.rs:382`, `SuiteConstraint`), and the earliest proven time. Said as *as of
1798448073 seconds after the epoch* (`crates/viewer-core/src/notes.rs:4348`, finding F6).

## Decision

1. **Dates are dates**, in the person's own way of writing them, with the zone where it matters.
2. **Expired, time proven earlier**: green. On the card: *The certificate ran out on 1 May 2026. A time stamp proves that the signature is older.*
3. **Expired, nothing proven**: amber, *The certificate ran out on 1 May 2026, and nothing proves that the signature is older.*
4. **An old method**, no proof of an earlier time: amber, *Signed with a method that can be forged today (SHA-1).* With proof: green, and a
   sentence on the card.
5. **A method that is being given up** is not in the line, only on the card: *Good until 31 December 2034, as things stand.*
6. **The choice of time is not offered as a setting.** There is one right time, the earliest proven one. *Judge as of …* on the full report is for
   experts and marks the report with that date.
7. `--accept-phased-out-suites` becomes `OldAlgorithms` of 10911 and a switch in the settings.

**Systems.** None. **Beneath.** Words only. **Size:** half a round, with 10902.

**Scope.** In scope. **Left to the owner.** Nothing.

## Not chosen

*Red for old methods*: nothing shows that this one was forged. *Three choices of time*: two of them are wrong.
