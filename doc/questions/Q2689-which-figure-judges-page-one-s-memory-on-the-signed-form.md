# Q2689 — Which figure judges page one's memory on the signed form?

Source: round 3189, 2026-12-23; ADRs 2667, 3957, 4121, 4533; `doc/checks/launch-path.toml`.
Status: **open** — answered when `A2689-which-figure-judges-page-one-s-memory-on-the-signed-form.md` exists beside this file.

## What was found

`peak_anon_mib` of `xfa_filled_imm1344e.pdf` has the band 1.5 .. 3.0 MiB, and three gate runs on trees that did
not touch it read 2.41, 2.95 and 3.13. The figure is the median of nine children. Each child's is a difference: what
the process had allocated when page one was drawn, less what it had allocated once its graphics device was up.

- **It is not the kernel's 2 MiB pages.** They are off in these children, and the kernel's own count of them,
  read every 4 ms, was 0 in all eighteen.
- **It is not the program.** Over the eighteen the first part read 14.84 to 15.27 MiB (standard deviation 0.11)
  and the device's part 11.34 to 13.09 (0.51). The figure read 1.82 to 3.93 and follows the device's part alone (correlation
  -0.98). The two medians of nine were 2.93 and 2.84, and two runs of the gate read 2.91 and 2.82, so the upper end of the band lies inside the figure's own scatter.
- **Nor the C library's arenas, nor the number of processors.** With one arena it read 0.62 to 3.27, held to four
  processors 2.07 to 3.88.
- **Another counted row says it without the noise.** `peak_heap_mib` is the bytes the program itself holds at
  once beyond the device. Eight children read 12.75 to 12.83 MiB, where its band is 11.47 .. 14.04.

Why the device's part moves is not proved. It is the process's high-water, which the kernel keeps in per-processor
counters, less the pages of mapped files, which are counted exactly; the second moved by 1.7 MiB between children.

## What the tree does meanwhile

No band moved. The row stays judged at 1.5 .. 3.0, so a merge's launch gate can fail on it with nothing changed; a
failure of this row alone, with `peak_heap_mib` inside its band, is that scatter.

## The ask

1. **Print the figure on this row and judge `peak_heap_mib`** (recommended). `peak_anon_mib = none` here, as the
   file already does for a figure it does not judge. Lost: a rise in what the driver or the C library holds for this
   page, under about 2 MiB of which this row cannot tell from noise today. The other five rows keep their bands.
2. **Widen the band**, to 1.0 .. 4.0. It stops the false failures, and lets a rise of half the figure pass.
3. **Mend the subtraction.** The device's part would be read as the exact count of allocated pages instead of by
   difference. It may be steady; that is not measured, and all six rows' bands would be taken again.
