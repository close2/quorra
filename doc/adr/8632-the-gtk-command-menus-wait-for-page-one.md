# 8632 — GTK's command menus wait for page one

Session 3053. Status: **accepted**. Finding 2473-W06. Context: `CLAUDE.md` principle 2 ("Nothing eager"); ADR 4140 (the menus), ADR 0623 (§14.7's bridge after the first frame); `crates/viewer-gtk/src/host/commands.rs`, `window.rs`, `react.rs`.

## What was wrong

`build_window` built the whole key table — about fifty `gio::SimpleAction`s and `gio::MenuItem`s, and a `PopoverMenuBar` over them — before the first page. Qt's window adds only the headings and fills each menu on `aboutToShow`. No launch-band figure covered it: the launch gate times `quorra`, not the GTK window.

## Measurement

A throwaway probe in `viewer-gtk` (Xvfb, `-screen 0 1280x1024x24`, 25 interleaved pairs after a warm-up pair, removed after the run): building the menus' model, actions and bar took a median of 45.7 ms (minimum 21.9). A window with a header bar holding them put up its first frame in a median of 177.8 ms (minimum 113.1), and the same window without them in 128.8 ms (minimum 72.2). About 49 ms is not within any noise of a first frame.

## Decision

The bar is packed into the header empty (`command_bar`) and furnished once (`furnish`): at the first refresh after the first frame is on the screen — the same point the accessibility bridge waits for — or earlier where the pointer enters the header bar first, which is the window whose document never shows a page. Table 147's `/HideMenubar` still acts on the same widget. The "after" figure is the probe's second arm by construction: the window at launch now holds an empty `PopoverMenuBar`, not the table. Not measured on `launch_path`, which does not start this window.

## Tests

`chrome_tests::the_command_menus_are_furnished_once_page_one_is_up`: a bar is built empty, and the window's first frame furnishes it with every heading. `every_command_entry_is_an_action_with_its_chord` reads the model `command_menus` returns.
