# 10988 — Settings are kept, and a company can fix some

Status: accepted (`doc/questions/A2948`), in the smaller plan. Session 3461. Keys in square brackets are rows of `doc/products/selling-features-sources.md`. Points 1 and 5 are built by [11240](11240-what-a-person-chose-is-kept-in-one-small-file.md), points 2 to 4 by [11348](11348-an-organisation-s-file-gives-defaults-and-fixes-some.md) and, on Windows, [11537](11537-on-windows-an-organisation-s-settings-are-one-key-of-its-policies.md).

## Context

**In the products.** A large dialogue with many pages; for companies a kit that writes the installer's settings, group policies, and locks that grey a
setting out [A-admin, T-home, E-policy]. SumatraPDF reads one text file beside the program: this is allowed and that is not [S-restrict]. It goes
wrong when a setting is grey and nobody says why.

**In ours.** Nothing is kept: levels and preferences last as long as the window (`crates/viewer-host/src/preferences.rs:1`), or come from the command
line. 3458 has the settings' dialogue.

## Decision

Yes to both, by one text file each.

1. **The person's file** holds what was changed and nothing else. It is read after the first page is on the screen; what must be known before, such as a
   restriction's level, is a few bytes in the same read as the program's own start, and measured.
2. **The machine's file**, writable by the administrator only, gives defaults and fixes some. A fixed setting shows its value and **Set by your
   organisation**, with the reason, if the file states one.
3. What can be fixed: levels for scripts, submissions, media and links; no network at all; remembering files; archive profile. **Not** the locked
   renderer: nobody can switch that off.
4. A fixed level may be stricter than the reader's wish. For a document's own restrictions, a company can fix the default but the reader's switch
   stays, as the principle says.
5. `quorra --settings` prints each value and which file it is from.

**By system.** /etc and the user's configuration directory; on Windows the policy branch of the registry read into the same names, so that
administrators find what they expect; a managed profile on macOS.

**Beneath the window.** Read by the host with typed errors; an unreadable machine file is reported and its fixed settings hold at their strictest.

**Scope.** `CLAUDE.md`'s launch rule forbids scanning configuration there; reading one file after page one is asked for keeps it, the few early values
need the owner's word.

**Size.** Three rounds.

**Answered** (`doc/questions/A2948`). No: a company may fix our settings, not that.

**In charge.** This ADR for the two files and the company; ADR 10754 for which settings there are, for the dialogue, and for the few values read
before page one.

## Not chosen

- A dialogue for every inner value.
- A server that hands out settings.
