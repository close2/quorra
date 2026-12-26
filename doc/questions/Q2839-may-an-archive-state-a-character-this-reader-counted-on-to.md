# Q2839 — May an archive state a character this reader counted on to?

Source: round 3340, 2026-12-26, finding 3340-C02; ADRs 10001, 10021, 10218, 10220; A2586.
Status: **open** — answered when `A2839-may-an-archive-state-a-character-this-reader-counted-on-to.md` exists beside this file. No
merge waits for it.

## The situation

A font's map says which character each code stands for. It can say it for a whole run of codes: "from code 1 on, the characters from U+AC00
on". ISO 32000-2 §9.10.3 defines such a run only until the last byte of the character reaches 255. Some producers, Korean ones among them,
write longer runs and mean the count to go on.

Since round 3328 this program counts on when it shows, searches or copies such text. The standard lets a reader choose there. It keeps
that choice apart from what the file states.

PDF/A at Levels U and A needs a character for every code shown. The converter has the counted character and does not write it, because in
the archive it would look like the producer's own word. It writes U+FFFD, "unknown character", instead. The page looks the same, but a
search that finds a word in the source does not find it in the archive. The profiles that promise the text stop.

## What can be done, by what it costs

| | the archive holds | the cost |
|---|---|---|
| 1 | the counted character, under a loss of its own name | the character is this program's reading; the report and the file's history name the font and the number of codes |
| 2 | U+FFFD, as today | the character is gone from the archive, though this program had it |
| 3 | a picture of the page with the text under it | the text and shapes as such; the text under the picture has the same question |
| 4 | the code without a character, at PDF/A-4 or Level B only | those targets ask no character; the user may have asked for another |
| 5 | nothing: the conversion stops | the file has no archive |

## The ask

1. **Way 1, in every profile except `refuse-any-loss`** (recommended). It keeps the most: the archive reads as the source does here, and the
   choice is named where a person and a program can see it. `refuse-any-loss` stops, since a choice of ours is not the file's word. This
   needs a new loss name, so that a user can still refuse it.
2. **Way 1 where `unknown-character` is taken today, and a stop in every profile that promises the text.** More careful: those profiles
   then promise only what the file itself states.
3. **Way 2, as it is.** The archive never states what this program chose.

This does not reopen A2586. The checker still holds that such a code in a source has no character.

## What the tree does meanwhile

Way 2 where the profile accepts `unknown-character`, and a stop where it does not.
