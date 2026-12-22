# 9671 — A sheet past the device's paper is a loss, decided before the job is sent

Session 3204. Status: **accepted**, built in `crates/print-windows/src/lib.rs`, `job/steps.rs` and `abi/gdi.rs`.
Context: review 3200's P05; RFC 0017 section 3.8; ADRs 4512, 5054, 5077, 7045.

GDI draws nothing past the device's edge and returns no error. The job never read the paper it drew on, so a page on a
queue whose paper number has no name here, or on a driver that answered another paper than the one asked, was cut and
reported as printed.

- The GDI route asks the queue's driver, before any band is drawn, what physical page it answers each distinct paper of
  the job with (`PrintSystem::device_papers`): a device context under the job's own `DEVMODE`, reset as the sheet resets
  it, and `PHYSICALWIDTH` and `PHYSICALHEIGHT`. A confined worker asks its broker.
- `DevicePaper::holds` compares the sheet with it, within half a point, the distance by which a sheet is given a named
  paper; a driver rounds its paper to its dots, and pages are written as 595 by 842.
- A sheet that does not fit is a loss like any other, in the job's one decision: refused by a silent job, printed and
  said at `losses:warn`, in the one question under `--choose`. Comparing at `EndPage`, as the review suggested, would
  find it after sheets were sent and after the question was answered.
- A paper that cannot be read stops the job: the calls are those that would print it.
- The unknown-paper line says, on this route, that what passes the edge is cut. The printer's unprintable margin is not
  counted: every printer has one, and the sheet is placed on the paper with it allowed for.
