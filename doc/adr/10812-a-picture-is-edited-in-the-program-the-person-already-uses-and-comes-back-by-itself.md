# 10812 — A picture is edited in the program the person already uses, and comes back by itself

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3459. Clauses: ISO 32000-2 §8.9.5, §7.4.8. Stands on 10811.

## Context

**Elsewhere.** Acrobat: right click, *Edit using*, the program; its save changes the page [A-external]. PDF-XChange uses the program set for that kind
of file [X-images]; Tungsten from a floating bar, the program chosen in the options [T-objects]; Foxit has the same [F-manual].

**How it goes wrong.** The page may be closed while the picture is still open elsewhere; a JPEG saved again loses a little more each time. What the
manuals say of either: *not found*.

**Better in a specialised tool.** *Not found.* What is missing everywhere is a sign on the page that the picture is out.

**Ours.** Handing a file to this machine's own program is a settled port with the reader's levels, for media and for files a document names
(`crates/viewer-host/src/policy/media.rs`, `policy/launched.rs`). Nothing watches a file.

## Decision

1. **Hold a picture, *Edit in…*** with the system's list of programs for that kind; the last one stays on top.
2. **A copy goes into a directory of its own**, readable by this person only. A JPEG goes as the file it is; others as PNG or TIFF with their colour
   profile. A mask goes as transparency.
3. **While it is out** the picture has a thin frame and the bar says *Being edited in GIMP. Bring back · Stop*. The document can be read and edited
   on.
4. **Each save there is taken** once the file has been still for a second, decoded in the confined worker, and shown; all saves of one going-out are
   one step of undo. Saves of a picture with other proportions land as 10811 says.
5. **A JPEG that came back** is put in as it came; it is not encoded a second time by us.
6. **Closing the document** with a picture out asks *Bring back what was saved so far?* The copy is deleted afterwards, and the same is said in the
   notices if it could not be.

**Systems.** Linux: the desktop's *open with* list and `inotify`; in a Flatpak through the portal, which may hand over a copy that cannot be watched:
then only *Bring back*. macOS and Windows: their lists and their watchers.

**Beneath.** The watched copy in `viewer-host`. **Size:** 2 rounds.

**Scope.** As 10811. The same port serves an attached file that is edited and put back (10838).

**Left to the owner.** Nothing: the level of the hand-off is there already.

## Not chosen

*A picture editor of our own*, as Foxit has: every person has a better one.
