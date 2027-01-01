# 11650 — One profile in two spaces is not written `DeviceCMYK` under a `DefaultCMYK` of another

Status: accepted, 2027-01-01. Built in `crates/pdf-archive-convert/src/duplicate_profiles.rs`. Finding 3171-C01. Clauses: ISO 32000-2
§8.6.5.6 and §8.6.5.7; ISO 19005-2 section 6.2.4.2. Test: `a_duplicated_profile_used_beside_another_default_cmyk_stays_refused`.

## The problem

Where an `ICCBased` space holds the CMYK profile the output intent holds too, the conversion writes the space as `DeviceCMYK`, whose
colours the intent then gives. On a page whose resources state a `/DefaultCMYK` of another profile, `DeviceCMYK` is that other space
(§8.6.5.6). The marks changed colour, and the report said that nothing moved.

## What can be done

1. Write it, and name the change of colour as a loss. What the window showed is not what the archive shows.
2. Take the `/DefaultCMYK` off. The page's own `DeviceCMYK` marks would change instead.
3. Write another copy of the profile, different in a byte. The row is passed in letter, and the two profiles are still one.
4. **Refuse the row there**, with the page as a picture where the profile names that step.

## Decision

The fourth. A `/DefaultCMYK` that is itself `DeviceCMYK` is no other space and refuses nothing.

## Cost

A document that converted with changed colours stops now, or becomes pictures at those pages where the profile says so.
