# 3560 — One archive dialogue, and one line at its end

2027-01-02, `pdf-viewer-lane5`, `round-3560` on `58f795cc2`. ADR 11701.

- **The join** (`f7a4af4fd`, of `870bc6ce2`). One dialogue makes an archive in GTK, Qt and quorra's own window, whether the menu, *Shift + A*, a tile of the start
  window or `--errand` asked for it: the three steps of ADR 11667. It ends as every command that writes a file ends, with the line of ADR 11657 that opens, shows,
  sends or takes on the file, and what was lost stays readable there. The chooser it replaces is kept for the C interface's window alone.
- **What a window over workers does** (`quorra-gtk --confined`). The archive's steps and the commands on pages work. An errand is refused in words, with the way
  to do the same there.
- **Found by driving it.** *Make Smaller…* never opened over a worker: what the reader may do was asked a second time once the bytes had come, when the
  worker was not yet saying anything of the document again. The first answer is kept with the request.
- **Two tests read one folder.** An operator's folder of profiles is the process's, so `a_copied_line_writes_the_same_file` counted a neighbour's profile where
  tests are threads of one process. It looks at its own files; its neighbours already did.
- **The drive's own sentence** for the smaller copy was the one from before ADR 11657, in `made_smaller`; it waits for the line that is said.
- **Left.** The archive's steps in the Windows window; an errand done over workers; workers under Qt's window and quorra's own.

**Gates.** Over the workspace: check with all targets, fmt, clippy with warnings as errors, rustdoc with private items and the Windows lint exit 0, and
`dotnet-check` passes, without running its keyboard language. Tests of `viewer-host`, `viewer-gtk`, `viewer-qt`, `viewer-ui`, `viewer-confined`, the seat and the core:
3952 passed; of `viewer-ffi`: 354. After *Make Smaller…* was mended: fmt, clippy over the workspace, rustdoc of `viewer-host` and `viewer-gtk`, the Windows lint, and
the tests of `viewer-host`, `viewer-gtk`, `viewer-qt`, `viewer-ui` and `viewer-ffi` again, 2659 passed; the new test fails without the mend. Conformance without
`records`: 610 of 610, with the stages that name a changed file read and stamped; `records` alone after this paragraph. The drive's steps, each alone, on the software
device: `errand_tiles`, `archive_in_steps`, `archive_seen`, `pages_in_order` and `made_smaller` work in the three windows, `errand_tiles` in Qt at the second run, since the
typing stopped halfway in Qt's file dialogue at the first; with `--confined`, `archive_in_steps`, `pages_in_order` and `made_smaller` work in GTK. Only the
last of these was driven after the mend. On GitHub `f7a4af4fd` was green on Windows, macOS and .NET, and red in `test` for the stamps and the shared folder, both mended here. Not
run: the tests of the workspace, the walks, the counted gates, the whole drive and a clock.
