# 11290 — A save says that the earlier text is still in the file

Status: accepted, 2026-12-29. Builds ADR 10842 point 4 as far as it can be said today. Clause: ISO 32000-2 §7.5.6. Code: `viewer_host::past::leaves_earlier_text`.

## Decision

1. **After a save that leaves something behind the person changed or took away, one line says so**: the earlier text is still in this file, and whoever has
   the file can get at it. It takes the place of the plain *Saved.*, and says that too. Its answers are *Do Not Say This Again* and *Why?*.
2. **Only where there was something.** A field that was empty, a note that was added and nothing else: the line would be a warning about nothing, and a
   warning about nothing is not read the next time. What a change replaced decides, not that there was a change.
3. **It offers no clean copy, because there is none yet.** ADR 10842's sentence ends with *To send it without: Save a clean copy*; that half is written with
   the clean copy, by its round.
4. ***Do Not Say This Again* is kept as a setting**, `earlier-text-note = off`, in the file ADR 11288 point 3 names.

It is said for a save beside the file too, since that file is the one that will be sent.
