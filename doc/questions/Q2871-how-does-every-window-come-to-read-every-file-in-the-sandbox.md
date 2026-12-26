# Q2871 — How does every window come to read every file in the sandbox?

Source: round 3374, 2026-12-26, a study; finding 2307-S01; `A1128`, `A24`; `doc/todo/34` and `59`.
Status: **open** — answered when `A2871-how-does-every-window-come-to-read-every-file-in-the-sandbox.md` exists beside this file.
The work begins without it; part 1 is needed in about seven rounds, parts 2 and 3 before that, part 4 at the switch.

## The situation

`A1128` decided that `quorra`, `quorra-qt`, `quorra-gtk` and the C interface read every file in the confined process by default, after
measuring. The study found that the two confined windows of today lack much of what the ordinary ones do, and that Qt and the C interface have
none. It recommends giving the ordinary windows one interface whose other side is in this process or in the confined one, so that each toolkit
keeps one window. About 15 rounds and the switch.

## The questions

1. **May the two separate confined windows (`quorra-confined`, and GTK's second window) be deleted** once the ordinary windows can do the same
   confined? Recommended: yes. `--confined` stays accepted.
2. **May the windows give the confined process this machine's fonts without asking the person?** Without them, text in a font that a file does not
   embed is lost or drawn in another face. A document can never turn this on; the window does. Recommended: yes, with an option that turns it
   off; the C interface leaves it off until the program that uses it turns it on.
3. **A program that uses the C interface will need the worker program beside it, or opening a file fails and says why.** A separate call asks for
   the unconfined way. Existing programs break until they ship the worker. Recommended: yes, with a new interface version.
4. **Opening a small file may stay 0.35 to 0.64 ms slower.** That was measured on 2026-12-02 and is measured again before the switch. May that
   one band move by the measured amount? Recommended: yes; the band of a page turn does not move.

Without another word from the owner, each window is switched when it has been measured, Linux first.
