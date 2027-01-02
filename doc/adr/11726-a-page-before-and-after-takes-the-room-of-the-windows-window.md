# 11726 — A page before and after takes the room of the Windows window

Status: accepted and built in `hosts/windows`. Session 3563. Carries ADR 11695 into the fourth window.
Code: `hosts/windows/Quorra.App/Smaller.cs`.
Clauses: none.

## Decision

**The dialogue grows while a page is looked at and is its own size again in the list.** Windows states the most a dialogue takes, 548 by 756, and a page at that size shows no difference in a letter. It is given the
width of the page, a dot of it on a dot of the screen, and the height of the window; where the window is narrower the page is made smaller and never larger than it came. The size stays while the next page is drawn.

**Both drawings are copied once and kept while the page is in sight.** Going from one to the other then changes which picture stands there and draws nothing, and the eye finds a change by its flicker.

**The page is an image to a screen reader, and the keyboard is on it.** Its name says which of the two is in sight, and its help where they differ. The space bar, the pointer and a finger hold it; a finger that begins to
scroll lets go of it.

**Escape is asked of the library first.** Where it went back from a page the dialogue does not hear of the key; elsewhere the dialogue closes as Windows closes it, and with it ends whatever was still worked out.

**A page has an edge.** Its white is the white of a dialogue in the light look, and nobody saw where it ended.

**Where three buttons side by side would break a word in two, *Stop* is there only while there is something to stop.** That is the narrowest window with the text at 200 %. Elsewhere it stays, greyed, so that no
button moves under a pointer.

**A written file is shown in its folder with the shell's own `SHOpenFolderAndSelectItems`.** It is the call Windows has for this, and it can
come up with the folder alone: on the machine of the window drive the first call chose nothing and the second chose the file, and `explorer /select` chose nothing either. The launcher of the Windows Runtime, which stood here
before, was asked once there, chose nothing, and was not asked again; that it is worse is not shown.

## Cost

A page higher than the window is scrolled, as in the other windows, so that of a tall page one part at a time is compared.
