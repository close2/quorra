# 11615 — A usual key counts until its certificate ends, and a method that ran out is told from a broken one

Status: accepted, 2027-01-01, while `doc/questions/Q3016` is open: this is its option 1, built as recommended. Amends ADR
[4011](4011-a-suite-ts-119-312-no-longer-admits-withholds-the-word-by-default.md). Clauses: ISO 32000-2 §12.8.3.4.5; ETSI TS 119 312 V2.1.1 clauses 3.4, 8.4, 9.3 and 9.5 and Annex D; ETSI EN 319 102-1 V1.4.1
clause 5.3. Code: `ts_119_312::Assessment::{signer_certificate, withholding}`, `ts_119_312::Issue::has_only_run_out`, `viewer_core::Finding::MethodRanOut`.

## Context

ADR 4011 withholds the word where Table 6's end date had passed by the best signature time. For an RSA key of 1 900 to 2 999 bits that is 31 December 2026, so since 1 January 2027 most signed PDFs without a time stamp read *The signature is
made with a method that is not held to be safe any more.* Two things in that are harsher than the standard.

**Table 6 is not all that clause 8.4 says of these keys.** The paragraph under it, in this program's words since ETSI's may not be reproduced (ADR 1085), has four rules: no new certificate is issued for a key of 1 900 to 2 999 bits after 31 December 2026; one issued by
that day has to end by 31 December 2028; the key pair gets no further certificate after that, whatever its parameters; and every later certificate is for an RSA key of at least 3 000 bits or for a recommended scheme.

**Nobody broke such a key.** ETSI EN 319 102-1 clause 5.3 calls this state `CRYPTO_CONSTRAINTS_FAILURE_NO_POE`: what is missing is the proof that the signature existed while the method counted.

## Decision

### 1. Such a signature counts at its best signature time while its certificate does

Where the signer's certificate begins by 31 December 2026, ends by 31 December 2028 and has not ended at the best signature time, Table 6's end date does not withhold the word. A certificate with a permitted end in 2028 is a certificate that may be
used until then; a rule that let it exist and refused every signature made with it would leave the sentence without an object.

- **Against it** stand clause 3.4, where `L[2026]` is a phase-out date no later than 31 December 2026, and clause 9.3, by which a signer's key shall remain suitable for the whole of its certificate's validity. Both are general, and the paragraph speaks of
  this very key and this very date, so it governs here. Annex D Table D.2 suggests a still earlier limit, before 2026-01-01, for the same keys; it is informative, and Table 6 contradicts it in the same document.
  Clause 9.3's issue is reported as before.
- **The day of issue is `notBefore`.** A certificate states no other. One dated back would pass, and only its authority could do that.
- **A certificate that runs past 2028 changes nothing.** It is not one the paragraph allows, so it has no claim on it, and cutting it off at 2028 would be a rule of this program's own.
- **A key without a certificate, or with one whose validity does not read, changes nothing.** The paragraph speaks of certificates.
- **The signer's certificate alone is asked.** The paragraph binds every certificate on such a key, an authority's too, but ADR 4011 withholds only for the signature's own suite. The keys of authorities, responders and time-stamping units are clause 9.5's: its
  *should* is reported and withholds nothing, so there is nothing here to loosen, and to begin withholding for them would be another question.
- **Table 7's DSA keys have the same end date and no such paragraph.** They end with 2026.
- **The assessment does not change.** It still lists the modulus as legacy and its phase-out as passed, beside a signature that is called valid.

### 2. What ran out is told from what nobody should use, by the tables

- **Run out**: a table still lists the mechanism as legacy, with an end date that had passed (`Issue::PhasedOut`). Annex D bears the line out where it names these mechanisms: for SHA-224 (Table D.1) and RSA below 3 000 bits (Table D.2) its column of the first known
  practical attack gives none.
- **Not admitted**: no table lists it (`Issue::NotListed`). Here stand MD5, SHA-1, for which Table D.1 dates an attack, and short RSA keys. For RSA of 1 024 and 1 536 bits Table D.2 gives none too, so that column alone does not draw the line; being left out of Tables 1 to 7 does, as
  ADR 4011 read it. They keep today's words.

Where a signature has both, the graver one is named: SHA-1 under a key that ran out is SHA-1.

### 3. The words

The line: *Nothing proves that it was signed before its method ran out.* Under *Details*: *A method to sign with counts only until a set day, and the day of this one is past. That is no sign that somebody broke it. A time stamp from before that day could have proved
it.* It is true as well of a signature a time stamp dates after the end.

## Consequences

| clock | certificate to the end of 2028 | certificate that runs longer | the same, stamped in 2026 | SHA-1, MD5 |
|---|---|---|---|---|
| 2026 | confirmed | confirmed | confirmed | a method not held to be safe |
| 2027 | confirmed | nothing proves… | confirmed | the same |
| 2029 | the certificate ran out | nothing proves… | confirmed | the same |

A signature with a time stamp of 2027 or 2028 under a certificate to the end of 2028 stays confirmed after it, because its best signature time does.

**If the owner answers otherwise.** Option 2, only the words: the call of `signer_certificate` in `applicability::Report::of` goes, with the method, its field and its tests. Option 3, as it was: that, and `signed::against_the_signer` answers `OldMethod` for every `SuiteNotAdmitted`.
