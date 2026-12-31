# Our tools as they are

What this project ships beside the viewer's windows, read in the code and the packaging by round 3462 on 2026-12-28. The comparison is
[`tools-compared.md`](tools-compared.md), the place of each in a window [`tools-window.md`](tools-window.md), what each still owes
[`tools-finished.md`](tools-finished.md).

## What is in the archives

| Archive | Programs | Said at |
|---|---|---|
| Linux | `quorra` `quorra-confined` `quorra-gtk` `quorra-qt` `quorra-transform` `quorra-retrieve` `quorra-draw` `quorrafs` `quorra-sound` and the workers | `.github/workflows/ci.yml:1445` |
| macOS | the same without `quorrafs`, `quorra-gtk`, `quorra-qt` | `.github/workflows/ci.yml:1454` |
| Windows | the macOS list with `quorra-print`, `quorra-print-worker` and `quorrafs-projected`; the WinUI window apart | `.github/workflows/ci.yml:1464` |

The KDE plugin is built where the KDE frameworks are and is not installed by anything. There is no package, no menu entry, no manual page, no
completion for a shell, no thumbnail or preview helper for a file manager.

## `quorra-transform`: one document in, files out

`crates/quorra-transform/src/bin/quorra-transform.rs`; the line is that of the usage text, which each verb's parser follows. One input for each run,
except `merge`. The document is parsed in a confined worker.

| Verb | Options | Usage at | Refuses or lacks |
|---|---|---|---|
| `render` | `--pages` `--dpi` `--scale-to` `--format png\|jpeg\|ppm\|pgm` `--quality` `--max-pixels` `--page-box` `--no-annotations` | 3168 | no TIFF, no transparency switch, no grey or one-bit page |
| `images` | `--pages` `--min-pixels` `--list` `--native` `--no-mask` `--format` `--quality` | 3182 | |
| `split` | `--pages` `--every n` `--at-bookmarks[=n]`, names from `%d %p %l %t` | 3203 | not by size, not by words on the page |
| `merge` | `a.pdf:1-5 b.pdf` `--collate` `--info Key=value` | 3221 | fields of one name and different kind or value: exit 4; no password for each input |
| `pages` | `--delete` `--rotate` `--move` `--insert` | 3251 | one document only; a second copy of a page with a field is refused; no replace, crop, size or labels |
| `optimize` | `--no-prune` `--object-streams` `--recompress` `--compression-level` `--linearize` `--images quality=n` | 3276 | `downsample=` is refused by name at 2522; no account of what takes the room |
| `protect` | `--none` `--owner` `--forbid print,copy,change,fill` | under `protect:` | one document; the copy has no earlier state and no signature |
| `redact` | `--black-out` `--image-samples` `--partial-output` | 3146 | applies marks; a window makes them and asks for this with `--black-out` (ADRs 11410, 11450) |
| `archive` | see below | 3309 | |
| `attachments` | `--list` `--save-all` `--save` `--attach` `--name` `--description` `--date` `--to-page` `--rect` `--icon` `--lang` `--remove` | 3158, 3514 | cannot replace one in place |

For every verb: `--report=json` `--strict` `--quiet-warnings` `--password-fd` `--password-file` `--encrypt-owner-fd` `--encrypt-owner-file`
`--encrypt-user-fd` `--encrypt-user-file` `--in-process` `--replace-input` `--restrictions`. A password is never an argument, because other users of the machine
can read arguments; a person at a terminal is asked for it, three times at most (ADR 11374).

**Statuses** (`crates/pdf-transform/src/lib.rs:1317`): 0 clean, 1 usage, 2 the file defeated us, 3 written with warnings, 4 refused by name, 5 refused
in part, 6 the program could not run.

**In the library and without a verb**: replacing a page, and stating the document's title and author, both as an update that leaves the old bytes
(`crates/pdf-transform/src/update.rs:179`).

**Nowhere**: many inputs, a folder, a list of steps in a file, standard input, progress, a repair verb, a check verb.

## The archive converter

`quorra-transform archive --to 2b|2u|2a|4|4f|4e`, usage 3309 to 3512: `--or-else-to` `--authorise` `--output-intent-profile` `--no-substitute`
`--cjk-pack` `--lgc-pack` `--password-list` `--font` `--resolve-external-data` `--remedy-sites` `--profile` `--config` `--depart-from-the-standard`
`--claim-conformance`. Parts 1 and 3 are no targets: their text is not held.

Profiles, each a file under `doc/profiles/` that names every problem and what is done about it: `refuse-any-loss`, `only-metadata-loss`,
`keep-everything`, `no-data-loss`, `as-shown`, `at-least-a-scan`, `state-every-loss`, `derive-attachments`, `factur-x`.

In a window: `--archive <target>:<profile>`, Shift+A converts, Ctrl+Shift+A chooses again, Shift+Escape stops
(`crates/viewer-host/src/archiving.rs:71`, `:223`, `:425`; the Windows chooser at `hosts/windows/Quorra.App/Dialogs.cs:143`). The result is written beside
the document. The window offers no fonts, no output profile and no departures, says its losses after the fact, and shows no page of the result.

## The archive check

No program of its own. `quorra-retrieve archive-check <file> <target>` answers in JSON (`tools/pdf-retrieve/src/main.rs:111`,
`tools/pdf-retrieve/src/answer.rs:129`) from `pdf_archive::check` (`crates/pdf-archive/src/lib.rs:120`). It ends with 0 whether the file conforms or
not, since the status speaks of the question having been answered. `pdf_model::pdfua` checks for accessibility and only our writers ask it.

`quorra-retrieve` answers besides: `document` `outline` `sections` `structure` `text` `page` `section`, with `--annotations` `--subtype`
`--no-artifacts` `--logical` `--in-process`. Always JSON, never plain text; pages count from 0. A password comes as it does to `quorra-transform`.

## `quorra-draw`

`quorra-draw <file.pdf> [--page n] [--dpi 150] -o out.png` (`crates/quorra-draw/src/main.rs:77`): one page on the graphics device, for comparison with
`render`. A page the device refuses ends with 4.

## `quorra-print`, Windows only

`crates/print-windows/src/bin/quorra-print/options.rs:15`: `--printer` `--choose` `--copies` `--collate` `--duplex` `--pages` `--paper` `--tray`
`--scale fit|actual|shrink` `--n-up 1|2|4` `--dpi` `--jpeg-passthrough` `--native-colour` `--restrictions` `--wait` `--max-spool` `--max-cpu-time`
`--no-fallback` `--raster` `--route auto|xps|gdi` `--password-stdin` `--confined` `--unconfined` `--dry-run` `--report text|json` `--install`.
Several files in one run. `--route=ipp`, `--route=raw`, `--uri`, `--pdl` are refused as a later phase's (`:281`).

**Statuses** (`crates/print-windows/src/job/mod.rs:58`): 0 printed, 1 printed with losses said, 2 usage, 3 not opened, 4 restricted, 5 refused for
losses, 6 too large for the spool budget, 7 not sent, 8 cancelled, 9 not built, 10 still in the queue.

It cannot name the printers or their trays, print the odd pages, print backwards, make a booklet or a poster, force grey, or take a folder. The windows'
own printing can do odd, even and backwards (`crates/viewer-host/src/printing.rs:580`, `:626`). On Linux and macOS no program prints without a window.

## The document as a folder

| Face | Command | At |
|---|---|---|
| Linux | `quorrafs [--allow-other] [--foreground] [--machine-fonts] [--password-fd n \| --password-file file] [--lang tag] <file.pdf> <mountpoint>` | `crates/pdf-fuse/src/main.rs:104` |
| Windows | `quorrafs-projected <document.pdf> <root>`, `--password-fd`, `--password-file`, `--install` | `crates/pdf-projfs/src/main.rs:55` |
| KDE | the address `pdf:/`, read and write | `kio/src/pdfworker.cpp:442` |

Inside (`crates/pdf-vfs/src/layout.rs`): `pages/`, `renders/150/` and `renders/300/`, `images/`, `text/`, `attachments/`, `meta/`. Deleting a page's file
deletes the page, copying a PDF in inserts it, a new file under `attachments/` is attached. Each is an update that leaves the old bytes. A rename is
refused (`crates/pdf-fuse/src/lib.rs:627`).

## The C interfaces

`crates/viewer-ffi/include/quorra.h`: a viewer and its events, fields, panels, saving, signatures, scripts, a print job, and the archive converter. Four
example programs in `crates/viewer-ffi/c/`. Counted by `grep -oE "\bquorra_[a-z0-9_]+\(" crates/viewer-ffi/include/quorra.h | sort -u | wc -l`.
`crates/pdf-vfs-ffi/include/quorra_vfs.h` gives the folder to a host. **No other verb of `quorra-transform` can be reached from C**: no split, merge,
page work, optimising or redaction.

## In a window today

The archive conversion above; an attachment taken out, put in or removed; a fresh copy saved. Nothing else of this page has a graphical face.
