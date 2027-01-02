# 11665 — A default colour space is used though no stream names it

Status: accepted and built. Session 3556. Closes 3554-V01.
Code: `crates/pdf-archive/src/reach.rs`, `crates/pdf-archive-convert/src/fenced/held.rs`.
Clauses: ISO 32000-2 §8.6.5.6, §7.8.3; ISO 19005-2 section 6.2.2, ISO 19005-4 section 6.2.2.

## The problem

Both parts of ISO 19005 exempt a named resource that the content stream does not reference. The check read "reference" as "its name stands in the
stream". A `/DefaultRGB` never stands there: `rg` selects `DeviceRGB`, and §8.6.5.6 has the entry's value used in its place. So a `/DefaultRGB`, `/DefaultGray`
or `/DefaultCMYK` that leads to nothing passed the check though every mark of the page went through it, and the list of entries a converter may take out held it too.

## What can be done

1. **Work out which entries a page draws through**: its operators, its pictures' and shadings' own spaces, the black it begins with, its groups, each in every form and
   glyph it reaches. Exact, and a second reading of all of them beside the one the survey makes.
2. **Take all three as used.** A default on a page that paints nothing in its family is then checked although it could be exempt.

## Decision

The second. It can only make the exempt set smaller, which is the direction the module keeps everywhere. What it costs is that a file with a broken default that nobody
draws through fails; the converter mends the entry like any other, and refuses no file for it.

`names_stated_in` cannot know the three either, so `stands_in_unnamed` is beside it, and the step that takes an unread entry away from a page asks both.
