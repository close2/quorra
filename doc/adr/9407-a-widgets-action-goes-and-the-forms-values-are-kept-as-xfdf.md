# 9407 — A widget's action goes and the form's values are kept as XFDF

> **Amended by ADR 9601**: the file has one byte budget, a value may be a text stream, and what could not be read is counted.

Status: accepted. Session 3151. A follow-on to ADR 9391 and ADR 1270. Clauses: ISO 19005-4 section 6.4.1
(paraphrased: a widget annotation or field dictionary holds no `A` key; a processor that removes the actions and
still keeps a form's values or logic keeps them as an XFDF embedded file whose specification states the
relationship `FormData`); ISO 19005-4 section 6.9 and Annex A; ISO 32000-2 §7.11.3 Table 43, §12.7.4.1 Table 226,
§12.7.4.3 Table 228, §14.13.2. The XFDF text is Adobe's XML Forms Data Format Specification 3.0, held under
`doc/md/` by `doc/questions/A97` and cited by section, never quoted (ADR 0187).

## Context

Three shipped profiles answer `forms/no-action-on-widget-or-field` at PDF/A-4f with `preserve`, `as = "xfdf"`. The
converter read no `as` key, so the row was refused, and every witness was also refused at 4f for holding no
embedded file. Round 3149 left it to be built from the held XFDF text alone.

## What the held text says

**It has an element for a field's value and none for an action on a widget or a field.** Section 1's table of
supported annotations lists `Widget` among those XFDF does not represent. Its *PDF, FDF and XFDF* section says
the FDF dictionary's `JavaScript` entry has no XFDF equivalent. The `field` element's content model in section
2 is child fields or values (`value`, `value-richtext`) and nothing else. The one `Action` element is a child of
a `link` annotation's `OnActivation`, and holds only `URI`, `Launch`, `GoTo`, `GoToR` or `Named`.

## Decision

**The file keeps the half of the clause's *values or logic* the held text can carry: the values.** Each field
dictionary named by its `/T` becomes a `field` element, nested as `/Kids` nests it; each terminal field's `/V`
(inherited by Table 226) becomes `value`, an array one `value` each, and its `/RV` becomes `value-richtext`.
Signature fields write no value, as section 2's `value` says. Text is escaped by the held text's *String
encoding conventions*, and a newline in a field becomes one line feed, as its `value` element says. `f` and
`ids` are not written: `f` names a file by path, and the file this one is embedded in has none.

**The actions still go, and the report says so.** The decision is `Configured` with the rewrite the `discard`
takes, `WidgetActionEntryRemoved`, and the sentence `PRESERVED_AS_XFDF` states the loss rather than the
no-loss sentence other attachments state. The attachment's description counts the fields and values written.
The relationship is `FormData` (the clause's own word, from Table 43's list). The media type is §14.13.2's
`application/octet-stream`, because neither held text states one for XFDF.

**What was not done, and why: the action as a `link` element.** A widget's `URI` or `GoTo` action could be
written as section 2's `link`/`OnActivation`/`Action`. That describes a `Link` annotation the producer never
wrote, and importing the file would create it. That is `CLAUDE.md`'s authoring line, crossed inside a file
instead of on a page. A script, a reset or a submit has no XFDF construct at all.

**This is not authoring.** Every byte of text in the file is the producer's `/T`, `/V` or `/RV`, re-encoded
from §7.9.2.2's text string into the held text's XML, with nothing computed, formatted or defaulted. A field
stating no value is written with none. The XML element names are the format's, not marks.

**Where it fails, the row's `on-failure` decides.** A document with no `/AcroForm` `/Fields` has no form whose
values a file could keep. A field tree that reaches one dictionary twice or nests past 64 levels (a resource
budget, `CLAUDE.md`'s third principle) is refused rather than written in part. A document with no `/ModDate`
has no date for Table 45, as ADR 2820 already requires of every attachment.

## Consequences

The three profiles' 4f rows now do what they say. A witness with a form and a modification date converts at 4f:
its actions go, and its values are kept in `form-data.xfdf`, which also answers Annex A's embedded-file
requirement. If ISO 19444-1 is ever bought and its sections 6.2 to 6.7 give fields an action element, the logic
half can be added beside the values (`doc/questions/A97`'s revisit condition).
