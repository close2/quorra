# 9769 — The layers say when they move

Session 3227. Status: **accepted**, built in `crates/viewer-core/src/viewer/navigation.rs`, `crates/viewer-host/src/{panel,native_window}.rs`
and the windows. Context: an audit of the windows; ISO 32000-2 §8.11.4.3, §8.11.4.4 and §12.6.4.13; ADRs 0814, 4008 and 9766.

The GTK and Qt panels and a caller of the C library read a layer's state once, when the panel is built. Turning on one group of a
radio-button collection turns the others off, and their switches stayed on. A set-OCG-state action, a script and the readjustment
to the magnification move groups with no switch pressed at all. Under `/ListMode` `VisiblePages` the list itself is the pages'.

**`Event::LayersChanged`, sent by the core once a command has ended.** It compares what the answer rests on: every group's state,
the pages on the screen where the list is by page, and whether the reader's level has a lock stand. It is a comparison and not a
mark set where a group is moved, because there are six such places and a seventh would forget it. A document with no optional
content pays nothing; one with groups pays one walk of a small map a command, and copies it only when something moved.

**A switch pressed has its panel read again whatever came of it.** The toolkit's switch already stands where the person put it.
Where the level for a locked layer refuses, or is still asking, nothing moved in the document, so no event comes, and the switch
would show a state the document does not have.

**The windows move the switches and leave the list alone.** Building the list again after each press would scroll it to the top
and close what a person opened. Where the rows are the same but for their switches, GTK sets the switches on the screen and
keeps the states for the rows still to come, and Qt's model announces the rows whose state changed.

The event crosses the confined window's pipe and is a kind of the C library, whose count of kinds moves from 36 to 37. The confined
GTK window builds its layers panel again as it did after a switch (ADR 9827).
