# Review 3218 — the windows around the page: tabs, panels, search, zoom, settings and keys in every host

2026-12-22. A read-only audit of what a window puts around the page: `viewer-host` except printing,
signatures, media and saving; `viewer-core`'s navigation, view, search, selection and history; and the
chrome of `viewer-gtk`, `viewer-qt`, `viewer-ui`, `viewer-ffi` and `hosts/windows`. It audits
`4270a794a`, and was worked in the worktree `pdf-viewer-audit3218`. Nothing was built or run. Each
finding is evidence from reading the code, and each names the failing test a fix round writes first.

Findings:
[`3218-the-windows-around-the-page-audit/findings.json`](3218-the-windows-around-the-page-audit/findings.json),
`3218-H01` to `H27`: **27 findings: 4 high, 11 medium, 12 low.**

## The question

Where the shared crate decides something, does every window do it? Is what one tab holds ever shown,
or acted on, in another? Does an answer that comes late reach the document that asked? Does a window
say something untrue, or offer a control that does nothing? Are §7.7.2's /PageLayout and /PageMode,
§12.2, §12.3 and §12.4.4 obeyed alike? And does work on the interface's thread grow with the document?

## Where the findings gather

- **State that belongs to a tab and is kept by the window.** The search's count of pages left (H01),
  `quorra`'s panel lists, miniatures and held annotation (H03, H04, H10), and the Qt window's previews
  (H16). `Showing` is the place such state is parked, and each of these is a field beside it.
- **A panel is built once and the document moves on.** The Files list belongs to the page in view and
  no window asks for it again on a turn (H02); the Layers list follows what the document's own groups
  and actions do, and three of the windows do not (H06).
- **The front document taken for the one meant.** A command that waits behind a slow page (H05), and an
  answer to a question about a file (H07), are both settled against whichever document is in front.
- **The confined windows** follow a link into another file and keep the first one's panels (H13) and
  notes (H27). The GTK one has a key table of its own (H14) and says everything on standard error (H15).
- **The Windows host** has seven around the focus, the cards, the timer and the pointer (group G5).
- **The Qt window's chrome** has four small ones of its own (H18, H19, H20, H21), one shared with GTK.

## The findings

| id | severity | what |
|---|---|---|
| H01 | high | A search still reading pages when another document comes to the front never ends. It keeps a processor core busy, and in `quorra` it stops the scripts' timers and the presentation's clock. |
| H02 | high | A file attached to a page is missing from the Files panel once the page has turned. The window tells the person to choose it there. Where two pages carry the same name, the other page's file is saved. |
| H03 | high | Closing a tab in `quorra` leaves the closed document's outline, files and properties beside the one that remains, and a click acts on the wrong document. |
| H04 | high | `quorra`'s Pages panel shows the first document's miniatures and labels for every document after it. |
| H05 | medium | A tab switched or closed while a slow page is read, with a scroll or a key waiting, leaves the other document's panels for good (GTK, Qt, C library). |
| H06 | medium | The Layers panel's switches do not follow a radio-button group, a set-OCG-state action, a script or a page turn (GTK, Qt, C library). |
| H07 | medium | The answer to a question about a file goes to the document in front, not to the one that asked, and the name is looked up beside the wrong file. |
| H08 | medium | A second question replaces the first, which is then never answered (`quorra`, Qt, C library). |
| H09 | medium | Find selects a match and does not scroll to it. On a page taller than the window the match can stay out of sight. |
| H10 | medium | An annotation held in `quorra` stays held over a tab switch, and Delete then removes the annotation of the same number in the other document. |
| H11 | medium | In the Windows host a click in the pane keeps the keyboard, and the page's keys do nothing until the page is clicked. |
| H12 | medium | In the Windows host a password or a question that falls due while the card for removing a file is up is declined, unseen. |
| H13 | medium | In the confined GTK window a link that opens another file in the tab leaves the first file's panels up, and a click on a row acts on the new file. |
| H14 | medium | Most keys of the shared table do nothing and say nothing in the confined GTK window, and Control with the wheel scrolls. |
| H15 | medium | The confined GTK window says everything on standard error alone, a search that found nothing and a file that cannot be opened included. |
| H16 | low | The Qt window keeps a collection's previews by file name, over a change of document. |
| H17 | low | The preview of a collection's file is looked up in the embedded document on the screen. |
| H18 | low | The Qt window opens every document with its panel up, `UseNone` included. ADR 5333's repair reached GTK, and the plan it names holds no line for the rest. |
| H19 | low | The Qt window goes back to the panel tab the document named each time its chrome is applied, over the person's choice. |
| H20 | low | In the Qt window Ctrl+F and `/` open the find bar over a full-screen presentation. |
| H21 | low | A collection that gives its whole window to the files leaves the window empty once the panel is put away (GTK, Qt). |
| H22 | low | A file chosen for removal is taken out of the document in front, not out of the one whose list was shown (C library, Windows host). |
| H23 | low | The Windows host says 'not in this window yet' for the keys of two things its own buttons do. |
| H24 | low | In the Windows host a document that is ready is not shown while the pointer keeps moving. |
| H25 | low | In the Windows host a drag whose release never comes goes on with no button down. |
| H26 | low | The Windows host cannot take a command-line word with a value in the next word, and then opens nothing. |
| H27 | low | `quorra-confined` keeps the first file's declined pages, and the field being typed into, after another file opens. |

## What holds

- **No settings file.** No window writes a setting or a list of recent files, and none reads one at
  launch, so there is no half-written or out-of-range settings file to meet.
- **Destinations, fragments and history.** Every form of Table 149 is read. Annex O's parameters are
  carried out left to right under a budget, and what cannot be done is named. The back and forward
  stacks are the document's own.
- **The launch path.** The restriction menus are built when they are opened, panels of page one's
  document after its first frame, and miniatures as they come into view.
- **One table of keys.** The menus' entries are the key table's, and each toolkit translates its keys
  into that table. A key means the same in every window but for H20,
  H23 and the confined GTK window's H14.
- **The reader's levels.** A tab keeps its own departures and a new document starts at the window's
  levels. Table 99's locked groups are refused with a reason. The menu of the levels stays when
  §12.2's /HideMenubar hides the rest.
- **What comes back late.** A drawn page finds its document by its token, and `respond`, a script's
  answer and the unsaved mark are sent to the document they are about. A reading that a close leaves
  behind is stopped.
- **Text.** Selecting, searching and copying skip the text of hidden layers, keep right-to-left order
  and join a word broken by a hyphen.
- **§12.4.4's presentations.** The navigation nodes follow the standard as erratum 304 corrects it.

## Alarms that did not stand

- A turn's read that lands after a tab switch does not caption the wrong tab: `PageChanged` is raised
  only for the document in front.
- A document that opens behind does not clear the levels of the one in front: the front's departures
  are parked before and put back after.
- The confined GTK window's Layers list is not stale: it asks for its panels after a switch.
- The GTK window's page list holds one object for each page and makes no widget until a row is seen.
- A search in the confined GTK window does not spin: its count belongs to the tab.
- The Windows host's numbers and structures agree with `quorra.h`, as far as the sweep compared them.
- A file dropped from a network path, or by a remote address, is refused in words.

Leads left as leads, because the state they need was not shown to be reachable: a password typed for
the first document opens the front tab's bytes (`native_window.rs`, `password_supplied`); a second
document whose file cannot be kept for another attempt leaves the core on a document with no tab
(`opened_beside` in GTK, Qt and the C library).

## What was read and what was not

Read whole, or whole but for tests, unless a part is named:

- `viewer-host`: `native_window` and its three modules, `documents`, `presentation`,
  `presentation_pump`, `loading`, `stand_in`, `annotating`, `panel`, `keys`, `preferences`, `menu`,
  `wheel`, `finding`, `status`, `copying`, `arrangement`, `gesture`, `fit`, `cursor`, `open_file`,
  `password`, `preparing`, `answering`, `unsaved`, `dropping`, `script_asks`, `restriction`,
  `measuring`, `policy/{settings,words}`, `reader`.
- `viewer-core`: `viewer.rs`, `viewer/{opening,navigation,search,layout,history,outcomes,geometry,answers,anticipation,read_ahead,pointer}`,
  `history`, `search`, `layout`, `presentation`, `open/{destinations,fragments,magnification,pages}`,
  the first 1100 lines of `select`.
- `viewer-gtk`: `host.rs`, `pages`, and `host/{tabs,react,find,panels,input,questions,presentation,window,preferences,commands,restrictions,drawing,opening,stand_in,requests}`;
  part of `tree`.
- `viewer-qt`: `host.rs`, `keys`, `host/{tabs,react,find,panels,input,questions,presentation,window,opening,stand_in,drawing,restrictions}`,
  `cpp/window.cpp`.
- `viewer-ffi`: `window.rs`, `window/{owed,shown,opening,chrome,restrictions,arranging,wheel,placement}`,
  `session/navigation`, `settings`, `keyboard`, `panels`.
- `viewer-ui`'s `quorra`: `app`, `find`, `arrivals`, `presentation`, `dispatch`, `window`, `sidebar`,
  `title`, `overlays`, `typing`, `filing`, `files`, `arguments`, `cadence`.
- `viewer-gtk`'s `confined.rs`, and `viewer-ui`'s `quorra-confined/{events,input,window,frames,typing}`;
  `confined/{tabs,panels,asking,arranging,heard,annotating}`.
- `hosts/windows`: `MainWindow`, `Dialogs`, `DialogRecords`, `PanelRecords`, `Panels`, `Keys`,
  `KeyboardLanguage`, `Permissions`, `Chrome`, `PageArea`, `Notes`, `App`, `Library`, `Controls`,
  `QuorraWindow`. The Windows host cannot run on the machine used here.

Two subagent sweeps read the confined windows and the Windows host, the two groups above. What they
reported is filed only where the code behind it was read again here; the parts of those files that no
finding cites were read by the sweep alone.

**Not read**, and no claim is made of it: `viewer-host`'s `typing`, `clock`, `drawing`, `oversize`,
`popup`, `script_timers`, `machine_faces` and the body of `policy`; `viewer-core`'s `command`, `query`,
the rest of `select`, `open/{deferred,interpretation,edits}` and most of `open/kept`; `viewer-gtk`'s
`controls`; most of `viewer-qt`'s `bridge`; `quorra`'s `pictures` and `viewer-ui`'s `chrome`.
Of the confined windows: `confined/{files,filling}` beyond the parts cited, and `quorra-confined`'s
`permissions`, `sending`, `arguments`, `exchange`, and most of `screen`, `asking` and `worker`. Of the
Windows host: `Probe`, `DisplayRefresh` and the generated interop files. `viewer-ffi`'s `abi/`.

## Fix groups, in order

1. **G1-the-shared-window** (H01, H02, H05, H06, H07, H09, H17): `viewer-host/src/{native_window,finding,panel,documents}.rs`,
   `native_window/requests.rs`; `viewer-core/src/viewer/{search,outcomes,answers,authorizing}.rs` and
   `command.rs`; `viewer-gtk/src/host/{find,react,tabs,panels}.rs`; `viewer-qt/src/host/{find,react,tabs,panels}.rs`;
   `viewer-ffi/src/window.rs` and `window/{shown,owed}.rs`. The largest, and first: the panel lists that
   are due (Files, Layers, and those of a tab switched behind a slow page) want one signal.
2. **G2-quorra** (H03, H04, H10): `viewer-ui/src/bin/quorra/{app,dispatch,sidebar,window,find,filing}.rs`. After
   G1, whose new field on `Command::Supply` it follows; its own findings can start beside G1.
3. **G4-the-question-queue** (H08): `viewer-host/src/restriction.rs`,
   `viewer-ui/src/bin/quorra/dispatch.rs`, `viewer-qt/src/host/questions.rs`,
   `viewer-qt/cpp/window.cpp`, `viewer-ffi/src/window.rs`. It shares files with each of the others, so it
   goes after G1 and G2 and before G3.
4. **G3-the-qt-window** (H16, H18, H19, H20, H21): `viewer-qt/cpp/window.{cpp,h}`,
   `viewer-qt/src/host/{window,questions,input}.rs`, and for the GTK half of the empty window
   `viewer-gtk/src/host/{panels,window}.rs`.
5. **G5-the-windows-host** (H11, H12, H22, H23, H24, H25, H26): `hosts/windows/Quorra.App/{MainWindow.xaml,MainWindow.xaml.cs,Dialogs.cs,Panels.cs}`,
   `hosts/windows/Quorra.App/QuorraWindow.cs`, `viewer-ffi/src/window/{annotating,shown}.rs`. It can run
   beside every other but G1, with which it shares `shown.rs`.
6. **G6-the-confined-windows** (H13, H14, H15, H27): `viewer-gtk/src/confined.rs`,
   `viewer-gtk/src/confined/{panels,asking,heard}.rs`,
   `viewer-ui/src/bin/quorra-confined/{events,typing}.rs`. It goes with 3206's G11, which changes the same
   key function, and can run beside every other group here.
