# 11348 — An organisation's file gives defaults, and fixes some

Status: accepted, 2026-12-30. Builds points 2, 3, 4 and 5 of [10988](10988-settings-are-kept-and-a-company-can-fix-some.md) on Linux and macOS.
Code: `viewer_host::kept_settings::company`.

## The question

How does whoever looks after a machine say what its people begin with and what they may not change, and what holds where that file cannot be believed?

## Decision

1. **`/etc/quorra/settings.txt`**, on macOS `/Library/Application Support/quorra/settings.txt`, in the form of the person's own file. `links = ask` is a default;
   `fixed links = ask` is fixed; `reason links = "…"` says why, to the person.
2. **Nearer wins**: what is fixed, then a word typed at the start or a change this window could not keep, then the person's files, then the organisation's
   default, then as delivered.
3. **What can be fixed is what a document may ask of this machine, and whom to believe.** A document's own restrictions can have a default and are never fixed:
   `CLAUDE.md` principle 3 says a reader can always switch them off. A `fixed` line for one is said to be none and counts as a default. **The locked process is no
   setting**, so there is no line that switches it off.
4. **A fixed row shows its value, *Set by your organisation*, and the reason.** `--settings` names the file each value is from. A word at the start that says otherwise is
   answered with the same sentence.
5. **A file that cannot be believed is said, and everything that could be fixed is at its strictest.** That is a file that cannot be read, is longer than the person's
   may be, is a folder, a pipe or a device, leads nowhere, or that anybody but the administrator may write: the file, the folder it lies in, and the folder of the link that leads to it.
   A link is followed, because only the administrator can have put it there. One `fixed` line whose value is none is at its own strictest, and the rest counts.
6. **`--as-delivered` leaves out the person's file and not the organisation's.** Otherwise it would be the word that unlocks everything.
7. **It is read before page one**, in the same step as the person's. Whether a document may ask something of the machine has to stand before the document is
   opened. Most machines have no such file, and there it costs one question to the system. Where there is one, the counted read of both
   files stays inside the band taken of the person's alone (`settings_kinstructions`), because a line is read without being copied and a level without a list being built of all. `CLAUDE.md` names both files, under
   one limit of size and one read for each; the owner agreed to the second (`doc/questions/A2980`).

**On Windows** the policy branch of the registry is read into the same names (ADR [11537](11537-on-windows-an-organisation-s-settings-are-one-key-of-its-policies.md)).

## Not chosen

*Going on as though there were no file* when it cannot be read: a mistake of one letter would open what was closed, and nobody would hear of it.
*Refusing to start*: a person could not read their documents because of somebody else's mistake. *A folder of files that are joined*: nobody has asked for a second one.
