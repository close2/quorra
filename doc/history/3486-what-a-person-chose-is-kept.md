# 3486 — What a person chose is kept

2026-12-29, `pdf-viewer-lane4`, on `79e3c8917`, the joined next train. ADRs 10754, 10988, 11127 and `doc/questions/A2948`.

- **One small file**, `quorra/settings.txt`: the window's size, the form of the tools, the layout, and each level the person changed. Read once before page one, written as a
  thing is chosen, whole or not at all; two windows both keep what they changed; a line not understood stays and is said. ADR 11240.
- **In the Qt, the GTK and the own-drawn window and both confined ones.** The command line is nearer than the file. `--as-delivered` reads and writes none; `--settings` prints
  each value and where it is from.
- **A person's layout** stands where the document states none. ADR 11241.
- **Tried by hand** under a virtual display in every program: a start alone writes no file, a size drawn by hand comes back, a bad line is said and left.
- **Mended from the join.** The walk of `repair` asks for its image decoder and has its line in `tools/state.sh`; two links in the documentation of `viewer-confined` and
  `viewer-ffi` led nowhere.
- **Left.** The page colours have no line, since no window can show them yet. The Windows window keeps nothing: the C interface has no call for the file, the size or the notices, and
  its settings handle says of such a word that it is none of its own.

**Gates.** On this worktree, on `79e3c8917` with this round's changes. The whole tree: clippy with every target and warnings as errors, the format check, the Windows lint and the
fuzz targets' check exit 0. The eight viewer crates: rustdoc exits 0; their tests, 3653 run, two red. One, the header's list of words, was this round's and is mended, and
`viewer-ffi` and `viewer-confined` ran again, 537 passed. The other, `the_keyboard_opens_it` in `viewer-gtk`, is red without this round's doing and passes with the mend that stands at
`f127ac819`, tried here and taken out again. `the_last_picture_stands_until_the_size_wanted_last_is_drawn` ran out of its 120 seconds once on a busy machine and passed in every
later run that ended; why is not known. `launch_path`, counted rows only: 46 of 48 figures inside their bands, and the two outside are the two of Q2949, as it states them; the new row for the settings
had no band then and got one from that run and six pairs of its two children counted by hand. The gate has not run with the new band. The documents' tests are green. No other walk ran: not
`turn_path`, not the walk of `repair`, whose mend is linted only. Seventeen stages of the teaching walks were read whole and stamped; one sentence was added.
