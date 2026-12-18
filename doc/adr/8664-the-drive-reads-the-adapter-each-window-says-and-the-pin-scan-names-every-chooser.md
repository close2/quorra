# 8664 — The drive reads the adapter each window says, and the pin scan names every device chooser

Session 3058. Status: **accepted**. Finding 2474-G06. Context: ADR 2663 (the pin has two halves); ADR 4049; review 2394 U05; `tools/drive-windows.sh`; `tools/conformance/tests/drive_pins.rs`.

Re-read: the finding says no window prints an adapter. They do: `quorra` and `quorra-confined` under `--trace=launch` as `rendering with <adapter>`,
and the two toolkit windows under `--trace=frames` as `graphics device up in <time>: <adapter>; …` (`ReadBack`, `read_back.rs`). The drive never
read either, and launched with `events,launch`, so the toolkit windows' line was not even in its logs.

**Fix.** `device_drawn_on` launches each window once on the drive's own fixture with `launch,frames`, reads the line (`adapter_of_the_log`),
and records `00-device`: `works` for a description carrying `(Cpu,` (`viewer_device::lane::software_adapter`'s test), `wrong` for any other
adapter and for none. It runs in every window before the steps, `--step` runs included. **Not run here**: the drive needs the four release
window binaries and Xvfb; the extraction was run against the two sample lines, and `bash -n` passes.

**The scan.** `drive_pins.rs` flagged only the spellings it listed. `loosened_after` now flags any non-comment line after the pin that names
`WGPU_BACKEND`, `VK_ICD_FILENAMES`, `VK_DRIVER_FILES`, `WGPU_ADAPTER_NAME` or `WGPU_POWER_PREF`, or runs `env -i`, `env -` or
`env --ignore-environment`. `a_launch_that_restates_or_empties_the_pin_is_named` plants `WGPU_BACKEND=gl "$BIN/$WINDOW"` and four others;
the old scan passed four of the five (it named only a Radeon driver path, `-u` and `unset`).
