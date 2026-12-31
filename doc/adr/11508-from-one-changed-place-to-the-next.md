# 11508 — D goes to the next place that was changed after a signature, and Shift+D to the one before

Status: accepted, 2026-12-31. Carries out the second half of [11102](11102-what-was-changed-stands-on-the-page-in-a-layer-of-the-window.md), point 6.
Code: `Strip::next_change` in `crates/viewer-host/src/signature_strip.rs`, `Flags::in_order`, `card::no_change`.

## The question

A flag stands beside each change, and a person with many of them, or with the keyboard alone, wants to go through them one after another and miss none.

## Decision

- **The order is the document's**: page by page from the top, then what was changed on no page, and last, as one, all the changes nobody is warned of. A person who asks for every change is shown those too, and is not made to go through forty fields that were filled in by leave.
- **From where one is**: from the change whose card is up; else from the one last gone to, while its page is in sight; else from the first page in sight. After the last comes the first.
- **Going there is what a press on the flag does**: its page comes, its place comes into sight, its card goes up. There is one way to a change, and the key takes it.
- **Where there is none, a line says why**: nobody signed; the comparison still runs; nothing was changed; this *is* what was signed.
- **D takes no key from anybody.** It had no meaning without Control. A field, the find bar and a card's text field have their letters first, as with every key of the table. In a presentation it means nothing, for the flags are not there.
- *Next Change After Signing* and *Previous Change After Signing* stand in the menu *Sign* and in the search for a command.

## Not chosen

*F8, as a comparison of texts has it.* Nobody can guess it, and on a small keyboard it needs a second key.
