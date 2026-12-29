# 11128 — Every command has one picture, from one family drawn by one hand

Status: accepted. Session 3468; points 7 and 8 and the count in point 1 corrected by session 3475, after the pictures were built ([11160](11160-the-pictures-are-a-table-of-outlines-in-the-window-s-shared-half.md)); point 6 amended by [11188](11188-the-ribbon-is-the-same-table-drawn-large.md), point 5. Follows ADR 11127. The licence was read at its source on 2026-12-28.

## Context

**Elsewhere.** GNOME: pictures of one colour, "drawn as 16×16px SVGs", recoloured by the program, and a label or a picture, not both
(<https://developer.gnome.org/hig/guidelines/ui-icons.html>). KDE: its Breeze family, themable, and words beside most buttons; a red element where something is destroyed
(<https://develop.kde.org/hig/icons/>). Microsoft's guide leaves words away only where a picture is very well known.

**How it goes wrong.** GNOME's page says it plainly: the number of pictures people really know is small. A row of twenty unknown pictures is a riddle.

**Ours.** None.

## Decision

1. **The family is Fluent UI System Icons**, by Microsoft, under the MIT licence (<https://github.com/microsoft/fluentui-system-icons/blob/main/LICENSE>): one colour, one stroke, and
   each picture drawn anew for several sizes, 16, 20 and 24 nearly always, 28, 32 and 48 often. It covers about nine in ten of our commands ([`ribbon.md`](../products/ribbon.md) names each). Its notice goes into `NOTICE`.
2. **What it lacks we draw ourselves**, on its grid of 20 and 24 with its stroke, never by putting two of its pictures together at random. Never a picture that means something else: a command
   without a fitting one stands with its words alone until it has one.
3. **One command, one picture, everywhere**: ribbon, row, menu, search, the bar at marked words, the message line. Two commands share one only where they are the same act on one thing and on many (*Crop*, *Crop Pages…*).
4. **Sizes.** 16 in menus, 20 in the row and beside words, 32 above words. A 32 that the family lacks is the 24 drawn larger: these are lines, not dots, and the stroke grows with
   the picture. No bitmap is shipped.
5. **Colour.** The picture takes the colour of the text beside it. So the dark window needs no second set, and in high contrast the system's own colours hold. Three things have a
   colour of their own: the stripe under a pen shows the colour it will write; the tool in the hand has a ground *and* a line beneath it, never colour alone; what is destroyed for good (*Redact*) has a red part, as KDE asks.
6. **Words.** In the ribbon always. In the row a picture stands without words only if it is one of these: side panel, back, forward, previous, next, minus, plus, find, save, print, undo, redo, highlight, note, text
   box, more. All others have words there too.
7. **Compiled in, as outlines**, by a small tool that turns the chosen files into a `static` table and is not run in a build. No file is read and no font installed. Each toolkit
   draws the outline; a picture is made when it is first shown. The 131 used are about 108 KiB of numbers; the whole family is not shipped.
8. **A picture that turns its meaning in languages from right to left** (back, forward, side panel, undo) is mirrored. One with a letter or a digit in it (*Underline*, *Order of the Tab Key*) is used as it is drawn and is never mirrored: a letter turned round is no letter.

**Systems.** The same family on all four. KDE's own theme would give the window the system's pictures, and is what its guide would like; but then the manual, the search and the four
windows would show different pictures, and Breeze has none for half of the commands.

**Size.** In 11127's 4 rounds. **Scope.** None.

## Not chosen

*A family of our own*: 150 drawings at three sizes are a designer's half year. *Tabler* (MIT) *and Lucide* (ISC): good, but drawn once, on a grid of 24; at 16 the lines fall between the dots.
*Each system's own*: point 3. *Apple's symbols*: not read here, since macOS has no window of its own yet. *Pictures in many colours*: they fight with the page.
