# 8463 — Auto-hyphenation is read and declined by name where a line wraps

Session 3032. Status: **accepted**. Context: a `para`'s `hyphenation` element (pages 748–749) was read by nothing, so a
paragraph stating `hyphenate="1"` was wrapped at its spaces only, silently (trap 5).

## What the pages state

Page 748: `hyphenate` "0 Disable auto-hyphenation. This is the default. 1 Enable auto-hyphenation for words which meet
all other requirements." Page 56: "Automatic hyphenation is used when wrapping text from one line to the
next."

## Decision

`Para::hyphenate` carries the attribute (an absent `hyphenation` or attribute is page 748's default, 0). The layout
does not hyphenate: a text whose paragraph enables it and whose lines wrap — a record laid in more than one line — is
declined by name, plain or rich; a text that does not wrap cannot be hyphenated and is laid out as it is. Building
auto-hyphenation (page 65's controls, a dictionary per locale) is its own slice.
