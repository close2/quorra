# 11759 — The window lets the print worker run in its container

Status: accepted.

## Context

The print worker runs in an AppContainer. A program in one may be started only from a file whose rights let the container read it. `quorra-print
--install` grants that (`icacls`, for *all application packages*). The WinUI window is a folder unpacked anywhere, and nobody installs its printing.

## Decision

The library grants it itself, once in a process and before its first print: `print_windows::confined::grant_the_print_worker`, which is the code
that `--install` runs. It is made only where the right is missing. The right is to read and to run one file, and it goes to containers that could read it in `Program Files` anyway.

A grant that fails is not an error there: the worker then does not start, and the job says so.

## Consequences

- A person who may not change the folder's rights cannot print from it until somebody who may has done so. The sentence says what did not start.
- `quorra-print-worker.exe` has to stand beside the window, and the packing puts it there.
