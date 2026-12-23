# 9827 — A panel is built again when its own list moves

Session 3234. Status: **accepted**, built in `crates/viewer-gtk/src/confined/panels.rs`, `crates/viewer-ffi/src/window/owed.rs` and
`hosts/windows/Quorra.App/Panels.cs`. Context: a review of the windows; ADRs 5189, 9750, 9766 and 9769.

The core says that the files list moved on each turn to or from a page that carries files (ADR 9766), and that the layers did (ADR
9769). The in-process GTK and Qt windows build the one panel that moved. The confined GTK window asked for every panel's answers and
built them all, and the C library's record said only "the panels", so the Windows application read the one it shows again whichever
had moved. Pressing an outline entry that leads to such a page therefore scrolled the outline to its top, and on Windows opened what
the person had folded.

**What is owed names its panels, on both sides.** The confined window keeps the panels it wants in the set the other windows keep
(`viewer_host::panel::PanelsOwed`), asks the worker only what those show, and builds only those. A document that opens, and panels
shown after being hidden, still ask for every one.

**The C library says which**, as it does for controls (ADR 9750): `quorra_owed_panel_remade` answers for each panel of a
`QUORRA_OWED_PANELS` record. It is a new function, so the ABI's version stays; a caller that does not ask builds them all, as before.

**What stays.** A layer turned builds the confined window's layers panel again, which ADR 9769 accepts. The Windows half is compiled
by `tools/dotnet-check.sh` and run by nobody here: this machine has no Windows.
