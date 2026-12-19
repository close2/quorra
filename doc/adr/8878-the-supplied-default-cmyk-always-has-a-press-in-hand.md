# 8878 — The supplied `/DefaultCMYK` always has a press in hand, so its condition says nothing of one

Session 3085. Status: **accepted, built** (`pdf-archive-convert`'s `prepare.rs`:
`Destinations::of`, `Destinations::assumed_press`; `supplied_cmyk.rs`: `prepare`). ADR 8789's
finding, not changed there; ADRs 2130, 2518, 2705, 2747, 2795 and 4065 (the press and its stand-ins).
Clauses: ISO 19005-2 section 6.2.4.3 and ISO 19005-4 section 6.2.4.3.

## The question

`Destinations::of` decided whether the `/DefaultCMYK` over a supplied or stood-in press is prepared
(`cmyk_by_supply`, which also asks the survey) as: the row wanted, the intent not a CMYK one, an
intent in hand, and `plan.profile.is_some() || assumed_press.is_some()`. Two lines above,
`assumed_press` was built as `Some(…)`. Was the fourth term meant to say something it no longer
says, or is it dead?

## What the term meant, and why it is dead

Section 6.2.4.3's sentence for `DeviceCMYK` offers two licences: a PDF/A output intent whose
destination profile is CMYK, or a `/DefaultCMYK` colour space, which this converter writes as an
`ICCBased` space over a CMYK profile, so that profile states a press. The term asked whether such a
profile was in hand at all. When it was written it could be false: ADR 2130 prepared the default only
over a press the operator supplied, and ADR 2747's stand-in (the shipped press under `press-assumed`,
the configured press, or this reader's assumed inks) was offered at part 4 alone and, at part 2,
only where a transparency group's colour space failed (ADR 2795). ADR 4065 made the stand-in unconditional at
both parts, because the `DeviceN` default part 2 otherwise took draws every mark through
§10.4.2.5's formula rather than through the inks the source was drawn with. Since then a press is
always in hand, `assumed_press` is always `Some`, and the term is always true.

Nothing it could mean today is unsaid elsewhere. Whether the press in hand can answer the clause —
that it is a CMYK profile — is `supplied_cmyk::prepare`'s first check after the intent's family
(`SUPPLIED_NOT_CMYK`), and it reads the press actually chosen: the supply over the stand-in. The
term never asked that, and moving that check up into `cmyk_by_supply` would change which
conversions walk the content for a refusal they then report, which is no part of this question.

## The decision

The term is removed, and with it the `Option`: `Destinations::assumed_press` is the pair itself,
`supplied_cmyk::prepare` takes it as such, and its `(None, None)` arm and the sentence it returned
(`NO_PRESS_SUPPLIED`), which no conversion could reach since ADR 4065, go with it. The doc comment
of `assumed_press`, which still said a conversion nobody supplied a press for walks nothing more
than it did, now says a stand-in is always there; the teaching walk's stage 3 says the same.

No test fails before the change and passes after it, because no input distinguishes the two: the
removal is proved by the byte identity of every conversion over the archive corpora, reported in
ADR 8879, whose arms carry this change too.
