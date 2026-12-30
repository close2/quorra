# 11375 — One dialogue asks for a new password, in every window

Status: accepted, 2026-12-30. Builds ADR 10974 points 1 to 3 in the windows, on ADR 11330's dialogue and its worker. Amends ADR 11126 point 3 by one errand.
Code: `viewer_host::locked`, `viewer_host::list_dialogue`, `viewer_host::clean`.

## Decision

1. ***Save a Copy with a Password…*** and ***Save a Copy without a Password…*** stand in the File menu beside the other ways to save, in the search over every command and in both forms of the tools, with a closed lock and an open one.
2. **The first screen is two lines, a tick that shows what is typed, and one sentence that follows every key.** Over them: *Nobody can open this copy without it. We cannot either.* The sentence says what is missing, that the two
   differ, what cannot be typed elsewhere, or the time to guess (ADR 11372). The button works when the sentence has nothing against it. Two that differ are said to differ at once, except where the second is the beginning of the
   first: that is a person typing.
3. **Under *More*** is the second password, and four ticks for what the first does not allow, under the sentence that every program decides for itself whether it keeps to them. A tick without a second password does nothing, and the
   sentence says so.
4. **The rows of the one list dialogue have a kind**: a choice, a tick, a line that hides, the tick that shows it, and the one that opens the rest. The words and the judgement are `viewer-host`'s; a window draws and hands back
   what is typed. The lines use the toolkit's own field for passwords and are emptied when the dialogue closes.
5. **The rest is the clean copy's**: the place, never the document's own name; the confined worker, given the passwords through a pipe; *Stop* on the line; one at a time. The copy holds the changes that are not saved. The line
   says that it is done after the file was opened with the password and refused without it (ADR 11370).
6. **The errand *send this so that only one person can open it* takes 5 steps with saving**: the command, the password, the password again, the place, with the command by two. It is the longest in the table beside *sign with
   a file*, and none of the steps can go: a password typed once and mistyped is a file nobody opens.

## The windows that are not here

- **The confined windows** dim both rows with their reason: their worker gives out no whole file.
- **Behind the C interface** *without a password* is there, by the dialogue for a place that window has. *With a password* is dimmed: a password has to go through a call that takes it and wipes it, and the live sentence through one
  that answers it. Both would be declared for .NET in the same change.

## Not chosen

*A dialogue of its own for passwords*: three windows would have built a second one. *A password kept for the person*: the system's store does it, asked by the person.
