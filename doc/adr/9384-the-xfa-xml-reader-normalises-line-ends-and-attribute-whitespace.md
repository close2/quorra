# 9384 — The XFA XML reader normalises line ends and attribute whitespace

Status: accepted. Answers the first two parts of review 2318's X08; the third is left (below).

## Context

XML 1.0 section 2.11 has an XML processor hand the application a line feed for each CRLF and each
lone CR, and section 3.3.3 has it hand an attribute value with each tab, line feed and carriage
return as a space. `xfa_form::xml::parse` kept the raw characters in both. The packet's byte
ranges, which the datasets writer and the redaction splice into, must stay the file's own.

## Decision

1. `line_ends` translates the raw text of each text and CDATA token before its references are
   expanded, so `&#xD;` — which the writer's `escape` emits for a carriage return in a value —
   still reads as a carriage return. Only the element's read text changes; every range stays.
2. `attribute_spaces` does the same for an attribute's raw value, a CRLF becoming one space. A
   packet declares no attribute types, so every value is CDATA and nothing is trimmed.
3. A token holding none of those characters is not copied (`Cow`), the cost on every packet that
   has none being one scan of the token.

## Left

Page 137's Example 4.11: a mixed-content data value's value is the concatenation of its character
data and its children's, in document order. The tree keeps an element's direct text without the
positions its children interleave at, so the full value needs either those positions or a second
read of the content range; `merge::make` and `Datasets::value` still read the direct text.
