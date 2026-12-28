# 10806 — Replace finds every place, shows what each will look like, and does them in one step

Status: proposed, with `doc/questions/Q2948` for the owner's word on the plan. Session 3459. Clauses: ISO 32000-2 §7.5.6, §9.10.2, §14.9.4. Stands on 10800, 10801, 10802.

## Context

**Elsewhere.** Foxit: *Search & replace*, Ctrl+T, whole words, case, one or all [F-manual]. PDFelement has it on Ctrl+T too [W-guide]. Tungsten over
several documents [T-find]. FlexiPDF also for fonts, sizes, colours, bookmarks and links, and over files [S-find]. The engine under Ashampoo's program
asks for reach, alignment, spacing and *fit text* [S-reflow].

**How it goes wrong.** Acrobat replaces one at a time; the question about 2500 places has stood since 2015, where the answers that call for *Replace
all* are the ones most approved and the reply is that a PDF is not for this [U-replaceall]. Where *all* exists nothing shows what it did to 2500
lines.

**Better in a specialised tool.** Visual Studio Code shows what is about to change as a list of old against new while one types, and replaces all, all
in one file, or one [P-code]. That is the way proposed.

**Ours.** The finder is there, over text split into pieces and across lines (`crates/viewer-host/src/finding.rs`). Nothing replaces.

## Decision

1. **Ctrl+F stays the finder; a second field opens under it** (*Replace with*, Ctrl+H, on macOS Option+Cmd+F). No second window.
2. **The list of 10802** fills as one types: page, the line before, the line after, a tick. A line that would run past its edge or lack a letter is
   marked and unticked beforehand, with the reason.
3. **Reach**: *Move the rest of the line*, *Keep the rest where it is*, *Set the paragraph again*, for all or for one line of the list. *Keep the
   rest* is the default where the new text is within the width of the old and a hair.
4. *Keep 2487 of 2500* does it. **One step of undo.** A bar at the foot counts while it works and can be stopped; stopped means nothing was changed.
5. **It also looks where the same words stand**: bookmarks, the title, notes, link addresses, field values, each a switch, off. Words in a picture are
   not found and the list's head says how many pages are pictures only.
6. **Fonts and colours** (*all text in this font to that one*) are the same list with another thing to look for.
7. **Several files** belong to the batch tool, with the same rules and a report, and the reader's restriction levels asked for each.

**Systems.** The key: Ctrl+H on Linux and Windows, Option+Cmd+F on macOS.

**Beneath.** 10800 on many pages; the update holds one stream for each changed page. **Size:** 3 rounds, 2 for several files.

**Scope.** As 10800.

**Left to the owner.** Whether looking for fonts and colours belongs in the first version. We would leave it.

## Not chosen

*Replace this, next, replace this*, as the only way: it is what people have complained of for eleven years. *Regular expressions* in the window: they
belong to the batch tool.
