# 11388 — *About* is typed in over the C interface

Status: accepted, 2026-12-30. Follows [11314](11314-what-a-document-says-of-itself-is-changed-in-its-row.md) for the window behind the C interface. Code: `viewer_ffi::window::about`, `viewer_ffi::panels`,
`hosts/windows/Quorra.App/Panels.cs`.

## Decision

**The panel is the shared one.** `quorra_window_properties_read` hands over the rows of `viewer_host::about`, with three more kinds of row: one to type in, one that does one thing about a field, and the one that writes everything known beside the
file. A caller learns from the kind what to put up, and from nothing else.

**One call acts on a row, and names it by its place in the panel it was read from.** Two rows can say the same: *Take This Out* stands under every single thing that is known. A number for each would be a second name for what the panel
holds already. The Windows window reads the panel again before it acts, and acts only where the row at that place is still the one a person saw.

**In Windows the line to type in stands over its row and is no part of it.** A `ListView` takes the space bar and Enter from whatever stands in a row, so a field inside one cannot hold two words. Enter says what is typed; going elsewhere says
it where it is another thing than before, as in the other windows; Escape leaves the field as it was. After either key the keyboard is on the row again.

## *Go to Page…* beside it

Decided in the library as well: tools the person hid come back for it, and where the document asks for a window without them (ISO 32000-2 Table 147's `/HideToolbar`) the window says so and hands the caller nothing to do
([11312](11312-what-one-takes-back-with-stands-in-the-row.md)).

## What it costs

One more function and three numbers. No structure changes, so the revision of the interface stays.
