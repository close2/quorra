# 3466 — The window drive tells old steps from real faults

2026-12-29, `pdf-viewer-lane7`, `round-3466`, now at `e26aba9e4`. `tools/drive-windows.sh` had called 104 steps *wrong* on the joined
tree. They are sorted by cause here, the drive's causes corrected and the program's mended.

- **The drive's own causes** ([ADR 11120](../adr/11120-the-window-drive-says-what-it-lacks-and-answers-what-it-is-asked.md)). Helper
  programs that were not built were not named; the header lists them and the start says which are missing. The accessibility bus was looked
  for where Arch puts it and not where Debian does. The window now asks before a loopback address, a media file and a full screen, and
  the drive did not answer. Places on the toolkits' windows were remembered and are now read from the photograph or the bus. Two fixtures
  had stopped being what their steps describe. Letters the keyboard has not got were dropped on a busy machine.
- **A repair counted as a thing not drawn** in `quorra`'s title
  ([ADR 11118](../adr/11118-a-repair-is-said-and-is-not-a-thing-not-drawn.md)).
- **Characters that only direct the text showed as boxes** in `quorra`'s own panels
  ([ADR 11119](../adr/11119-a-character-that-only-directs-the-text-draws-nothing.md)).
- **`quorra-confined` said "document 0"** where it meant the file's name.
- **Form controls in `quorra-gtk` had no name** for a screen reader that came after they were placed
  ([ADR 11121](../adr/11121-a-gtk-control-is-named-by-its-label-where-it-stands.md)).
- **A transition made the page being left jump** as presenting began, in both toolkit windows
  ([ADR 11122](../adr/11122-a-transition-leaves-the-page-from-where-it-stands.md)).
- **A slow page never arrived in `quorra-gtk`**: the loading bar took room, the page was asked for again at the new size, and the bar came
  back ([ADR 11123](../adr/11123-the-bar-of-a-page-being-drawn-takes-no-room-from-the-page.md)). In `quorra-qt` the bar stood still while
  there was no share to show; it moves now.
- **A script's question stayed up after the script had stopped waiting** where the machine was busy: each window looked once and never
  again ([ADR 11124](../adr/11124-a-question-a-script-stopped-waiting-for-is-looked-for-until-it-goes.md)).
- **Left.** A page read in pieces shows no share while it is inflated and planned, and the plan of a page that cannot be divided is long;
  `quorra-confined` without its worker speaks on the terminal only; `quorra` takes an unknown option for a file's name; the rows of a list
  box have no name on the bus in `quorra-gtk`, which wants GTK 4.12.
- **Question.** None; Q2951 and ADR 11125 are unused.

**Gates.** The whole drive ran once, its four windows side by side on a busy machine: 442 steps work, 10 not offered, 9 wrong. Each of the
nine was run again alone after its cause was mended or, for three that only the load had made red, unchanged: eight work, and the held picture
of a zoom in `quorra-qt` is *not offered*, because no frame landed inside a refresh here. The whole drive was not run a second time.
Clippy with warnings as errors exit 0 on the six window crates and `viewer-core`; rustdoc exit 0 on the five edited; the Windows lint exit 0.
Tests selected by subject: `viewer-core`'s headless 169 green, 487 of the four window crates green once the debug workers were built again
(146 had failed for want of them), and 394 green after the last edit, `viewer-ffi`'s among them.
Conformance ran 609, two red. One was this round's, a build line in the drive's header, mended and green. The other,
`every_default_is_beside_a_class_or_says_why_it_is_none`, names `pdf-colour`, which this round did not touch, and is still red.
No walk ran. The new tests were not run against the old code, except that the drive had shown each of these faults on the screen.
