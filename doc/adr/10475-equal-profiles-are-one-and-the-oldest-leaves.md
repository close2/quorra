# 10475 — Two streams of the same ICC profile are one profile, and the one asked for longest ago leaves first

Status: accepted. Session 3385. Finding 3384-C03. ISO 32000-2 §8.6.5.5. Amends ADR 6245 and
[ADR 10420](10420-a-profile-is-read-where-the-transform-a-colour-takes-is-whole.md).

Code: `Profiles` (`crates/pdf-colour/src/colour/profiles.rs`), `ColourSpace::read_profile_stream`
(`crates/pdf-colour/src/colour/parsing.rs`), `IccSpaces` (`crates/pdf-model/src/content/icc_spaces.rs`), `DocumentMemo::keep_profile`
(`crates/pdf-model/src/content/document_memo.rs`).

## Context

The document keeps 64 MiB of profiles. What was past that was never kept, so a document whose every page carries its own copy of one press
profile filled the space with copies from its first pages, and every page after read its own copy at every mark.

## Decision

**Equal bytes are one profile.** A stream whose decoded bytes, and whose `/Range`, are those of a profile already held is given that
profile. It is read once and charged once. The bytes themselves are compared, so two profiles are never taken for one. What a stream's own
dictionary adds, an `/N` that is not the profile's, is said of that stream alone.

**The tables are shared; the profile's own allocation is not.** The interpreter tells the profile it reads `DeviceCMYK` through, an output
intent's or a group's, from the same profile named by an `ICCBased` space, by their allocations (`DeviceCmykReadings`, ADR 2276): inside a
CMYK group §11.7.2 redefines the first and not the second. So each stream, and an output intent beside its stream, holds a small profile of
its own over the one set of tables (`Profile::of_its_own`). Whoever counts bytes counts the tables (`Profile::tables_at`).

**The oldest leaves.** Where there is no room, the profile asked for longest ago is let go until there is. The bound stays 64 MiB. One
profile larger than that is drawn and not kept.

**What a page's interpretation keeps works the same way as its named spaces**: a shared profile is counted once, and where there is no
room everything held is let go. An interpretation is short, and what it lets go the document still has.

**An output intent's profile is read by the same function.** In a PDF/A or PDF/X file it is often the very stream of the page's `ICCBased`
space, and was read twice.

## What it costs

- A stream's bytes are decoded before they can be compared. A copy costs its inflation once, and no more after.
- A document that names more than 64 MiB of different profiles in turn is read again at each turn. ADR 10420 says what bounds that.
