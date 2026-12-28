# 10678 — What a form stands in for goes with it

Status: accepted. Session 3431. Review 3428's C01. Clauses: ISO 32000-2 §12.5.6.23, §8.10.4, §14.11.7, §7.11.4, §12.7.7, §14.10. Extends ADRs
3948 and 10538. Code: `redact/proxies.rs`, `redact/frames.rs`, `redact.rs` (`build_form`).

## Context

A reference `XObject` is a form that is drawn in place of a page of another file. A processor that has the file draws that page and not the
form (§8.10.4). An OPI proxy is drawn in place of an original that a server puts there before printing (§14.11.7). Either leads to the
other file by an entry, `/Ref` or `/OPI`, and the other file may be embedded in this one. The removal cut the form's own marks and wrote the
entry back, so the whole page stayed in the file and a reader that follows the entry showed it again. A stand-in with no marks of its own
under the region was not touched at all.

## Decision

1. **A form with one of these entries is cut wherever its box meets a region**, whatever its own marks are. A box that cannot be read meets
   every region. The form is written without the entry. Where it is also used and not marked, that use keeps the producer's form, and the
   line of ADR 10538 names it.
2. **The report says what became of the other file.** One embedded here goes where the entry was all that led to it. Where something else
   names it, a line says so. Where it is a file beside this one, a line says that this redaction did not change it.
3. **The same is said of a picture's `/OPI`** and of the forms and pictures an annotation the region took is drawn through.
4. **A read-back that finds such a form under a region refuses the file.**
5. **Two siblings are named and not cut:** a page made from a named page (`/TemplateInstantiated`, §12.7.7), whose original no reader shows,
   and a page captured from the Web whose address the file states (§14.10). What of the original answers to the region is not known, and one
   named page may be the origin of many.

## Not chosen

Redacting the other file as well. Its page may be placed, turned and clipped, it may be encrypted, and it is another document with its own
readers. A person who marks a stand-in is told of it.

Leaving a stand-in alone where the region misses its marks. The marks are a picture of the page it stands for, often a rough one, and the
box is where that page appears.

## What it costs

A form that is marked in a corner loses its better version for all of its area, and the report names the entry. `/SeparationInfo`
(§14.11.4) names the other pages of a set of separations, which ADR 10702 has the report name.
