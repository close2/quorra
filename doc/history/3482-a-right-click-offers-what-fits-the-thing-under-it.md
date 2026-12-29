# 3482 — A right click offers what fits the thing under it

2026-12-29, `pdf-viewer-lane3`, `round-3482` on `a4a87d9de`. ADR 10755 built for Qt, GTK and the own-drawn window; the Windows window is next, over the C interface.

- **One model**, `viewer_host::context_menu`, off the one table of commands: what is under a point or under the keyboard, which lines fit it, what a line comes to. ADR 11212.
- **Six things have a menu**: the page, marked words, a comment, a link, a field, a tab. A new command, *Follow the Link*, stands in *Go*, since every line has to stand in a menu too.
- **The keyboard opens it** (menu key, Shift+F10) and so does a long press of a finger or a pen, in GTK and Qt. A finger's press on the page now waits until it is known not to be a long one, so the marking stays.
- **Nothing of it is made** before a person asks; a test in each window.
- **Seen** in each window, light and dark: on and beside marked words, on a link, a comment, a field, a tab, the bare page and at the window's corner, by pointer and by key. Mended on the way: GTK's window
  spends the menu key on its menu bar before anything else hears it, and Qt knows Shift+F10 on Windows alone.
- **The *Read* tab of the ribbon** has its own tip in GTK and Qt (`ribbon::tab_tip`).
- **Left.** The lines whose commands are not there yet, the menus of the panels, pictures and things, the confined windows and Windows: listed in ADR 11212. The own-drawn window hears no touch. The long press has
  tests and was not tried on a touch screen. A GTK menu of one line has an empty strip beneath it, as GTK gives every short menu.

**Gates.** On this worktree, on `a4a87d9de` with this round's changes. `viewer-core`, `viewer-host`, `viewer-gtk`, `viewer-qt`, `viewer-ui` and `viewer-ffi`: clippy with every target and warnings as
errors, and rustdoc, exit 0; the Windows lint exit 0; formatting exit 0. Their tests under Xvfb: 3260 run, 3250 passed, 10 failed, 10 skipped. Nine of the ten were archive tests that met a
worker built from older sources, and one was the new check of the Qt window, run before the tools were filled. With the worker built and that check moved, the ten and their neighbours were run
again: 62 run, 62 passed; the whole of the six was not. The documents' tests: 612 run, 612 passed, after the teaching stages this round's files made stale were read again, three of them corrected,
and stamped. Not run: `launch_path` and `turn_path`, so the launch is held by the tests that nothing of the menu is made, and not by a counted number.
