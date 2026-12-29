# 3474 — What takes the room in a file, and a heavy page drawn

2026-12-29, `pdf-viewer-lane5`, branch `round-3474`, on session 3469's `dd44c1e86`. The smaller plan's first two items (`doc/questions/A2948`), on the command line.

- **The shares** ([ADR 11056](../adr/11056-a-document-is-made-smaller-after-showing-what-takes-the-room.md), points 1 and 7). `optimize --what` lists pictures, fonts, painting,
  attached files and the rest with the ten largest of each and their page, then the heavy pages and what drawing them would give; also as JSON. It writes nothing. ISO 32000-2, 19.2 MB, takes 2.2 s:
  pictures 28 %, fonts 17, painting 36, attached files 1, the rest 17.
- **The heavy page** ([ADR 11141](../adr/11141-a-heavy-page-is-drawn-in-three-ways-and-compared.md)). `optimize --draw-heavy[=<dots>]`, 72 to 600, 200 where none is stated, off unless asked. The
  heavy runs in their own places, else all paths beneath the letters, else the page whole with its words unseen; each weighed, and compared dot by dot.
- **The witness.** 26 of the heaviest real pages, each cut out of its file, at 200 dots an inch; 14 drawn, their painting 37.9 MB before and 7.2 after, the 26 files 79.6 MB
  before and 43.6 after. All 14: `qpdf --check` 0, no dot off by more than 16 of 255 in our drawing at 200, the same words by `pdftotext`.
  Poppler's drawings differ along the edges of the lines, which each reader smooths its own way; nothing was missing where they were looked at.

| page | before | after | | page | before | after |
|---|---|---|---|---|---|---|
| 2637207, 36 | 13.0 MB | 2.9 MB | | 1899917, 2 | 1.5 MB | 669 kB |
| 2637428, 7 | 8.3 MB | 77 kB | | 0792370, 11 | 1.3 MB | 45 kB |
| 0792229, 29 | 2.6 MB | 757 kB | | 2637075, 14 | 1.1 MB | 273 kB |
| 1899253, 3 | 2.0 MB | 431 kB | | 2637271, 1 | 917 kB | 471 kB |
| 1899748, 14 | 1.9 MB | 251 kB | | 1899134, 2 | 777 kB | 325 kB |
| 2637352, 7 | 1.7 MB | 70 kB | | 0792326, 17 | 735 kB | 378 kB |
| 1899072, 27 | 1.6 MB | 279 kB | | 1899077, 6 | 515 kB | 247 kB |

- **What stays, and why.** Not under half: 0792052, 0792585, 0792842, 0792996, 2637783, 2637987. Layers: 2550014, 2637760. Spot colours and letters as a clip: 2637792. 595 dots
  differ, a page group in CMYK: 2637967. A photograph of 911 million samples, past our own limit: 0792144. Not heavy, half of it inline images: 2637026.
  1899917 and 2637352 come from PDF/X files, and in the whole file they stay as well: a cut-out page carries no output intent.
- **Left.** The third item, `--images downsample=`, was not begun. Of ADR 11056 also points 2, 3 and 5, the window, and `--at-most`; `--paths shorten` waits for
  `doc/questions/Q2952`. ADRs 11142 to 11147 and Q2954 are unused.
- **Teaching.** Stages 1, 2 and 5 and the whole walk of `how-a-document-becomes-pdfa.md` were read again, nothing in them had moved, the running example was run, and they were stamped.

**Gates.** On `dd44c1e86` with this round's changes: format exit 0; clippy of `pdf-transform`, `quorra-transform` and `pdf-vfs`, warnings as errors, exit 0; the workers' build exit 0; the
Windows lint exit 0; the tests of those three exit 0, 1 037 passed; rustdoc exit 0; conformance exit 0, 609 passed; `fuzz`'s programs and `viewer-ffi`, `pdf-archive-convert`,
`pdf-projfs` and `viewer-host` compile. No walk ran but the 26 pages above, as the brief asked.
