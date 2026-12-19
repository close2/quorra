# 8887 — §7.11.4's three file commands have chords, and `quorra` answers them on a typed line

Session 3086. Status: **accepted, built** (`viewer-host`'s `keys.rs`, `menu.rs`; `viewer-ui`'s `quorra/filing.rs`;
the key translations of `viewer-gtk`, `viewer-qt`, `viewer-ffi` and `viewer-ui`). The owner's `doc/questions/A2558`
part 1; ADRs 8662, 4147, 4141, 1275.

## The decision

The owner chose "the chord plus the typed-path line" so that all three windows reach §7.11.4's three file commands.

- **A key row, `viewer_host::Key::D`**, and three Control rows in `ctrl_meaning`: Control with `d` attaches a file
  to the document, Control and Shift with `d` attaches one to a page, and Control with Delete removes one — Delete
  being the key that already removes the held annotation. Each means `WindowAct::Files(files)`, a new act carrying
  `attaching::Files`. All three are gone while a presentation runs, for Ctrl + O's reason: each puts up a dialogue.
  `d` alone binds nothing: an unmodified letter is a tool on the page, and these open a dialogue.
- **The menu shows them.** The Edit menu's three entries stay `Does::Files`, since choosing one asks for its dialogue
  rather than whatever its chord means at the moment, and `Entry::chord` now answers each one's chord;
  `every_file_command_is_an_entry` holds the two tables to one another.
- **Every host translates the key and carries out the act**: `viewer-gtk` (in-process and confined) and `viewer-qt`
  put up the dialogue their menu entry already puts up (`ask_for_files`); `viewer-ffi` hands it to its caller as three
  new acts, `QUORRA_ACT_ATTACH_TO_DOCUMENT`, `_ATTACH_TO_PAGE` and `_DETACH` (31 to 33), and `QUORRA_KEY_D` (36),
  numbered after the rest so no number a caller passes changes meaning.
- **`quorra` answers on a typed line** in the band the find bar and Ctrl + O's line share: "Attach to the document:"
  and "Attach to a page:" take a path, beginning beside the document as Ctrl + O's does (ADR 1275's argument that a
  path typed is the control a chooser is a convenience over), and "Remove the attached file:" takes a name, the names
  it can take printed as a note when it opens. The answer goes through `viewer_host::attaching` as in every window:
  `read_to_attach` then `Edit::Attach`, or `Annotating::carry` for a page, or `detach`. With nothing attached the
  removal chord prints `NOTHING_TO_DETACH` and opens no line.

## Proof

`viewer-host`: `every_file_command_is_an_entry` (each entry's chord means its own `Files` act, and nothing while
presenting), `each_label_names_what_its_chord_means` (the three labels pinned to their acts), and the key-table tests
counting 37 keys with `d` bound under Control only. Each host's `every_key_the_table_states_has_one_in_this_toolkit`
names `d`; `viewer-ffi`'s `header_and_library_agree` holds the new numbers to `quorra.h`.
`quorra/filing.rs`'s `each_line_names_its_command`. Not counted: a window driven through the line end to end.
