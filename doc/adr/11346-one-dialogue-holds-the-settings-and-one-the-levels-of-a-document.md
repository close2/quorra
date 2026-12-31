# 11346 — One dialogue holds the settings, and one what this document may do

Status: accepted, 2026-12-30. Builds points 1, 2, 4 and 5 of [10754](10754-a-setting-is-what-people-differ-in-and-it-is-kept.md) in Qt, GTK and the
drawn windows; replaces ADR 4191's dialogue of three rows and the menus of ADR 1145. Code: `viewer_host::settings_dialogue`,
`viewer_host::native_window::settings`, `viewer_ui::chrome::SettingsCard`.

## The question

Most of what a person can set was a word at the start and nowhere in a window. Where does it stand, who says what stands there, and what of the three
menus of levels that a toolkit window had beside its own?

## Decision

1. **`viewer-host` says it all**: which pages, which rows, the name and the sentence of each, its words, what stands now and why it cannot be changed.
   A window makes a control of each row and hands back what a person did. A row more is one line in one table.
2. **A row is there only where what it sets is built.** So there are five pages and not ADR 10754's six: *Opening and View*, *Comments and Forms*,
   *What a Document May Do*, *Signatures*, *Saving, Language, Memory*. *Keys and Row* has nothing to hold yet and is not there.
3. **What a document may do has two places.** The page is for every document. The entry *What This Document May Do…* in *Document*, and the key R, put
   up a dialogue of its own with a row for each of a document's restrictions; the word before the levels is *As in Settings*, with the level that is. The
   nearer one wins and goes with the document. The menus beside the four are gone.
4. **What a document may ask of the machine is set for every document only**, as it was: nothing could be said of one document alone before, and the levels
   are looked up in many places that ask no document. The row for one document waits until that lookup has one place.
5. **The words that lower a guard for one start stay words**: the signature suites that were withdrawn, and the rule that an issuer's answer be a day old at most. ADR 10754 asks
   whether people differ in a thing for good, and these are for one file on one day.
6. **`/HideMenubar` hides the menus and not the way to the levels** (`doc/questions/A2234`): while it does, a button *What This Document May Do* stands on
   the header, or alone on the menu bar.
7. **By key**: in the drawn card the arrows go through rows and change what stands, Enter writes, Page Up and Page Down turn; a toolkit's dialogue has its
   toolkit's keys. A screen reader is told each row's name, its value, its sentence and why it is fixed.
8. **A window that cannot do what a row is about shows the row dimmed with its reason.** The confined windows have the dialogue; their levels are read
   on this side of the boundary, and what the worker's viewer has to know crosses as a command. Scripts stay pinned in `quorra-confined` (`doc/questions/A193`).

## Not chosen

*The words in each window*: three sets of sentences, and the third is wrong. *A button that applies*: nobody knows what holds until it is pressed.
*A dimmed row for what is not built*: it tells a person about our plan and not about their program.
