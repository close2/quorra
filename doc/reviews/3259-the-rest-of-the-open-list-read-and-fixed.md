# Review 3259 — the rest of the open list, read and fixed

2026-12-23. The open entries of the audit queue for fonts and page numbers, forms data, printing and the four windows were taken up, and
the code around each was read as it stands. The fixes were written without a build and are in the change of round 3261, which built and
judged them. This file says what was found by reading, and what was left.

## Found by reading, and fixed

- **3259-F01** `pdf-model/forms_data.rs`: the names of template pages, embedded forms data files and a supplied page that is then refused were decoded and not charged. ADR 9928.
- **3259-F02** `pdf-model/view/scripts.rs`, `aform/site.rs`: a script in a stream was decoded whole before its length was asked. ADR 9928.
- **3259-F03** `viewer-ui`'s `quorra/presentation.rs`: an answer kept for the end of a print outlived the file it was about. ADR 9930.
- **3259-F04** `quorra`'s window opened an arriving file over a print shown as the preview alone. ADR 9930.
- **3259-F05** `viewer-qt/cpp/window.cpp`: the window hid itself after its host was gone, and a text control that had the keyboard committed through the freed host.
- **3259-L02** every window: a password typed during a print, for a file already on its way, opened that file over the page being printed. ADR 9930.

## Left

- **3259-L01** [low] `pdf-model/popup.rs`: each popup window copies the whole `/Contents` of the annotation it belongs to. Many popups over one annotation, or over one `/Contents` object, copy the text once each, and no bound covers the product.
- **3259-L03** [low] `attachment.rs`, `collection.rs`, `attachment/rich_media.rs` and `view/script_sites.rs` list names with `tree::name_pairs`, which does not say that its walk was cut; a panel then shows part of the files and says nothing.
- **3259-L04** [low] `content/run/marked_ops.rs`: an element whose description stands inside another description is counted as already spoken, so its next content item outside is spoken as nothing. ADR 9713 settles the same of `/ActualText`.
- **3259-L05** [low] Windows: `CombBox` and `TextBox` count `/MaxLen` against what they hold; whether a value past it survives the first refresh was read and not run, there being no desktop.
