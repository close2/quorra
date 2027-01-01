# Our windows as they are: every menu, key, panel and setting

Read in the code of this tree on 2026-12-28 (branch of round 3458, on `9e51fdc97`). The five windows:

| window | program | drawn by |
|---|---|---|
| **winit** | `quorra`, Linux, Windows and the only one on macOS | itself: sidebar, find line, cards (`crates/viewer-ui/src/bin/quorra/window.rs:1020`) |
| **Qt** | `quorra-qt` | Qt Widgets (`crates/viewer-qt/cpp/window.cpp`) |
| **GTK** | `quorra-gtk` | GTK 4 (`crates/viewer-gtk/src/host/window.rs`) |
| **WinUI 3** | `Quorra.App` | .NET over the C library (`hosts/windows/Quorra.App/MainWindow.xaml`) |
| **confined** | `quorra-confined` (winit) and `quorra-gtk --former-confined-window`; `quorra-gtk --confined` is the GTK window of the row above with its documents read by workers (ADR 11640) | the page comes from a worker process (`crates/viewer-ui/src/bin/quorra-confined/input.rs:396`, `crates/viewer-gtk/src/confined.rs:1302`) |

## One table for keys, one for menus

What a key means is one table for all windows (`crates/viewer-host/src/keys.rs:620`, with Control `:785`), and the menus are built from it (`crates/viewer-host/src/menu.rs:182`, ADR 4140). A key with no row does nothing (ADR 1192).
Menus exist in the Qt and GTK windows only.

| menu | entry | key |
|---|---|---|
| **Document** | Open… | Ctrl+O |
| | Next document; Close document | Ctrl+Tab; Ctrl+W |
| | Save | Ctrl+S, S |
| | Print… | Ctrl+P, Shift+P |
| | Archive…; Choose the archive conversion…; Stop the conversion | Shift+A; Ctrl+Shift+A; Shift+Esc |
| | Preferences… | Ctrl+Shift+P |
| | Signed revision | Shift+O |
| | Fetch the trusted lists; Fetch the revocation status; Save the fetched revocation material | Shift+T; Shift+R; Ctrl+Shift+R |
| | Restriction levels | R |
| | Notices | ? |
| **Edit** | Undo; Redo | Z; Y |
| | Copy; Select all; Clear the selection | Ctrl+C, C; A; Esc |
| | Find | Ctrl+F, F, / |
| | Highlight the selection; Strike out the selection | H; K |
| | Free text annotation | T |
| | Hold an annotation; Delete the held annotation | E; Del |
| | Attach a file to the document…; to a page…; Remove an attached file… | Ctrl+D; Ctrl+Shift+D; Ctrl+Del |
| **View** | Zoom in; Zoom out | +, =; − |
| | Fit the page; Fit the form's fields | 0; W |
| | Next page layout | L |
| | Pages panel | O |
| | Present | P |
| | Scroll up; Scroll down | Up; Down |
| | Measure | M |
| | Simulate the separations; Page boundary guidelines | Shift+S; B |
| | Draw text with no font in a substitute | none (a tick) |
| | Stop the draw | Esc, while the bar warns |
| **Go** | Next page; Previous page | Right, Page Down, Space; Left, Page Up |
| | First page; Last page | Home; End |
| | Back; Forward | Shift+Left; Shift+Right |
| | Next field; Previous field | Tab; Shift+Tab |

After these come the restriction menus, one for each question of `Act::ALL` (`crates/viewer-host/src/restriction.rs:225`): submitting a form, opening an embedded file, running scripts, programs a document starts, handing media to a player, importing data, full screen, printing with losses, opening links, opening other documents. Each has the levels off, on, ask, warn, for the window and for this document (ADR 1145).

**Usual keys that do nothing here:** Ctrl+Z, Ctrl+Y, Ctrl+Shift+Z, Ctrl+A, Ctrl with +, − and 0, Ctrl+G, F3, F9, F11, Alt+Left, Alt+Right, F1. `ctrl_meaning` has no row for the first eight and `Key` (`keys.rs:156`) does not name the function keys.

## What each window has

| | winit | Qt | GTK | WinUI 3 | GTK confined | winit confined |
|---|---|---|---|---|---|---|
| menu bar | none; on macOS only the system's application menu | yes `window.cpp:2150` | in the header bar `host/commands.rs:49` | none | in the header bar | none |
| toolbar | none | ‹ › − + Fit `:2170` | ‹ › − + in the header `window.rs:655` | three text buttons `MainWindow.xaml:16` | as GTK | none |
| type a page number, a zoom | no | no | no | no | no | no |
| panels (seven, below) | drawn sidebar | tabs at the left `:2070` | notebook `:1110` | list with a chooser | tabs | none |
| several documents | yes, Ctrl+Tab | strip, hidden for one `:2118` | strip | Ctrl+Tab only; no strip | one document | one document |
| open a file | typed path (`arrivals.rs:15`), dropped file | dialogue | dialogue | "not in this window yet" | no | no |
| find | drawn line | bar `:2391` | search bar `host/find.rs:69`, Ctrl+G for next | "not in this window yet" | yes | no |
| preferences | says which command-line words | dialogue `:3825` | dialogue `host/preferences.rs:15` | dialogue `MainWindow.xaml.cs:194` | no | no |
| restrictions | card | menus `:5353` | button `host/restrictions.rs:198` | Permissions button | no | yes |
| archive | card | dialogue `:5168` | dialogue `host/archiving.rs:44` | card, by its key only | yes | yes |
| print | yes | dialogue with a page of ours `:2867` | dialogue with a page of ours `host/printing.rs:1192` | shows the preview; choosing a printer is not there yet `Dialogs.cs:206` | yes | yes |
| notices | card | dialogue `:2749` | dialogue | "not in this window yet" | no | no |
| context menu | none | none (right and middle button do nothing, checked at `:5555`) | none | none | three entries: attach to the document, attach to a page, remove `confined/annotating.rs:285` | none |

The seven panels (`viewer_host::Tab`): Contents, Pages, Comments (not in the Windows window), Layers, Files, Read (articles), About (properties of the document).

## Settings

| where | what |
|---|---|
| Preferences dialogue (`crates/viewer-host/src/preferences.rs`) | name on annotations; memory for decoded pictures, 64 MiB; language typed in forms. Kept while the window lives, never written to disk (ADR 4191) |
| restriction menus | the ten questions above |
| View menu | the substitute for text with no font |
| command line only | `--interface-language`, `--separations`, `--supersample`, `--exact`, `--cpu`, `--backend`, `--proxy`, `--proxy-pages`, `--page`, `--reference-files`, `--machine-fonts`, `--draw-widget-appearances`, `--archive`, `--archive-profiles`, `--reader-name`, `-title`, `-organisation`, `--trust-anchors`, `--trusted-lists`, `--accept-unknown-revocation`, `--accept-phased-out-suites`, `--real-time-revocation`, `--recipient-certificate`, `--recipient-key` |

## Beneath the windows, in no menu

| what | where it is |
|---|---|
| fit width, fit height, a zoom by number | `Zoom`, `crates/viewer-core/src/command.rs:2485` |
| go to a page by number | `PageTarget::Index`, `command.rs:2325` |
| underline, squiggly underline | `Markup`, `command.rs:1329` |
| a note, a reply, a state on a comment; its text, place and size | `Edit`, `command.rs:1329` |
| delete, rotate, move, insert, extract, split, merge pages; make smaller; redact; pictures of pages | `quorra-transform`, a command-line program (`crates/quorra-transform/src/bin/quorra-transform.rs:437`) |

## In no window and not beneath it

Dark pages; reading aloud; files opened lately; a reader's own bookmarks; the last place in a document kept; a search for commands; a toolbar one can change; keys one can change; two parts of a document side by side; snapshot; settings that outlive the window.

## What a person will stumble over

1. The usual undo key does nothing, while Z alone undoes. The same with Ctrl+A, Ctrl++ and Ctrl+0.
2. A page number can be read and nowhere typed.
3. A right click does nothing.
4. *Next page layout* walks through the layouts one after the other; no entry says which one is on.
5. Highlight and strike out stand under Edit, underline nowhere.
6. *Document* holds fifteen entries, four of them about fetching signature material.
7. The Windows program cannot open a file from its own window, and cannot search.
8. On macOS the window has no menu but the system's, though a Mac program is expected to list every command there.
