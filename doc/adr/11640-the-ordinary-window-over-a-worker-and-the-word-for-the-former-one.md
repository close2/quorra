# 11640 — The ordinary GTK window over a worker, and a word for the former one

Status: accepted. Session 3553. Carries out stage W's row 7; answers `doc/questions/A2871` items 1 and 2. Supersedes the meaning [ADR 5005](5005-the-gtk-window-takes-its-pages-from-the-confined-worker-behind-a-switch.md) gave `--confined`.

Code: `crates/viewer-gtk/src/bin/quorra-gtk.rs`; `crates/viewer-host/src/side.rs`; `crates/viewer-gtk/src/host/hearing.rs`; `tools/drive-windows.sh`.

## Decision

**`quorra-gtk --confined` opens the window everybody knows**, whose documents a worker of its own reads for each. One value, `viewer_host::Side`, says who reads, and it is used where the viewer is made. Nothing else in the window asks it.

**The fonts of this machine are lent** in that window, and `--no-machine-fonts` turns it off. Without the option a page whose fonts are not in the file would look different over the worker, and a person would take that for a fault of the page.

**A worker that is not there is an error that is said.** The document does not open, the line of messages says why, and nothing is read in this process instead. Falling back would give a person who asked for the lock a window without one.

**The former window stands until round 8 takes it away, under `--former-confined-window`.** The word says what it is. Two windows behind one word would have needed a third word to choose, and the tests of the former window still run against it.

**Without the option nothing changes**: the viewer stands in this process as before.

**The drive runs the same steps on either side**: `tools/drive-windows.sh --confined`. The GTK suite does too, with `QUORRA_TESTS_CONFINED` in the environment. A test that looks at what the window does while its own process works says that it was passed
over, and why.
