# 8011 — A time's zone is `Z` or signed; the null clause formats the empty value, by choice

Session 2975. Status: **accepted**. Finding 2489-Z14. Clauses: XFA 3.3 page 1046 (the time zone), pages
1184–1185 (null-category picture clauses, Examples 26.36 and 26.37).

## (a) The zone — fixed

`canonical::time` took the zone from the first `Z`, `+` or `-` and, where it was not exactly `Z`, dropped its
first character without checking it was a sign, so `192045.321Z0100` and `19:20:45Z01` read as zoned times.
Page 1046's zone is `Z`, `+HH[MM]` or `-HH[MM]`; anything else after the seconds now makes the text no time.
Test: `canonical::tests::a_zone_that_is_neither_z_nor_signed_is_refused`.

## (b) The null clause — answered, no change

`picture::format` writes a `null{}` clause for an empty value, because this program's form data holds a null
value as the empty string. Read against the chapter, that is the standard's own mapping at the boundary this
formatter sits on: Example 26.36 parses the empty input `""` under `null{'n/a'}` to null, so an empty value and
a null one are the same value by the time a picture writes it. A non-null empty text can only come from data
that states one apart from null, and the data model here carries no such distinction; the formatter cannot be
asked to tell apart what its input does not hold.

**Reopening trigger**: when the form's data carries a data value's null-ness apart from its text (a data value's
`isNull`, or `nullType` read from the configuration), the formatter takes it and the null clause writes only a
null value.
