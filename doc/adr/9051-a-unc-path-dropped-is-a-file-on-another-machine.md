# 9051 — A UNC path dropped is a file on another machine

Session 3106. Status: **accepted, built** (`viewer-host`'s `dropping.rs`: `dropped_path`,
`local_file`, `unc_server`, `on_another_machine`). Context: review 2501-I06; ADR 4149; RFC 8089
appendix E.3.2.

## The question

ADR 4149 refuses `file://server/share/x.pdf` because opening it makes this machine connect to
`server`. The same file spelled `\\server\share\x.pdf`, `\\?\UNC\server\share\x.pdf` or
`file:////server/share/x.pdf` was accepted, and winit's dropped files arrive as paths, so the quorra
window never met the refusal.

## The decision

- **One sentence for every spelling**: the file is on the machine `server`, and this reader opens
  only a file on this machine.
- **A path is a UNC path where `Path::components` says so** (`Prefix::UNC`, `Prefix::VerbatimUNC`),
  which only Windows answers; `\\?\C:\x.pdf` is a local disk and opens. `dropped_path`, which winit's
  window calls, asks first, and a `file:` URI's decoded path is asked too.
- **`file:////server/…` is refused on every platform**: RFC 8089's appendix writes the UNC string
  into the path after an empty authority, and that names `server` whatever this machine is.

## What it costs

A person who means a share must copy the file first, as ADR 4149 already asks for a `file://` URI.
