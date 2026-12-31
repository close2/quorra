# 11280 — *What I Changed* stands under *About*, and each line holds what can be done to it

Status: accepted, 2026-12-29; the picture it leaves out is built by ADR 11535. Builds points 3, 4 and 7 of ADR [10840](10840-the-past-is-a-list-in-plain-words-and-everything-is-in-it.md). Follows ADRs 10758, 11256, 11257 and 11258.
Code: `crates/viewer-host/src/past.rs`, `crates/viewer-host/src/native_window.rs`, `crates/viewer-gtk/src/tree.rs`, `crates/viewer-qt/cpp/window.cpp`, `crates/viewer-ui/src/chrome.rs`.

## The question

ADR 11256 to 11258 made the list; nobody could look at it. Where does it stand, what does a click on it do, and what may it cost while nobody looks?

## Decision

1. **In the panel, under *About*, and by its name in the *Edit* menu.** ADR 10758 puts what is true of the whole file there and gives no list a tab of its own. The menu's entry, and *Find a Command*,
   open the panel at the list with the keyboard on the newest line. With nothing done the entry is dimmed and says so, and the panel has no such heading.
2. **Newest on top, the document as it was opened at the bottom**, so that all can be taken back from the list as well.
3. **A click goes to the place and changes nothing.** Enter does the same and gives the page the keyboard. What changes the document is inside the line, one step away: *Back to Here*, and *Take This One
   Out* or in its place the reason why not. A person who clicks to see what a line means must not lose work by it.
4. **What is taken back stays, pale and struck through**, until something new is done. Pale alone is no sign for everybody, so the line says it in words as well.
5. **It is followed only while it is in sight.** An edit changes a number (`Viewer::past_count`); a window compares it when the panel is up and turned to, and asks for the list then. Before page one, and
   with the panel shut, nothing is asked.
6. **Following it keeps the person's place**: the lines opened, the line the keyboard is on and the scroll stay, because a list that jumps at each edit cannot be read while one works.
7. ***Copy the List*** puts it on the clipboard: one line an entry, the oldest first, the values longer than on the screen, and *taken back* where it is. A password field is in it by its name alone, since
   the text never enters a deed (ADR 11256). A file of its own is one paste away and needs no dialogue here.
8. **A screen reader has it from the toolkit** in Qt and GTK. The own-drawn window says its panel's lines itself, while the keyboard is in this list: it is the one list that a document's own structure
   does not say as well.

## No picture under the pointer yet

The page pictures that exist are the miniatures a producer put into the file (§12.3.4's `/Thumb`). They show the page before the change, few files have them, and they do not show the place. A picture of the
place wants one page drawn small on a request of its own, with the state of that moment, behind everything the screen waits for, and kept until the next edit. That is a second reader of the page's queue, and
not a detail of this list.

## Not chosen

*A tab of its own*: seven tabs, for something true of the whole file. *A click that takes back*, as the picture programs have it: their list is of one picture, and all of it is on the screen. *Menus on a line
by the right button alone*: nobody finds them, and no keyboard reaches them.
