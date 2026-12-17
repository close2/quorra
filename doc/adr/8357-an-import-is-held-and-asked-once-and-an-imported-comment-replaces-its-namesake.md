# 8357 — An import is held and asked once, and an imported comment replaces its namesake

Session 3019. Status: **accepted and built**. Context: ADR 8327 (what option 1 waited for), ADR 4176
(the refusal this retires), `doc/questions/A1347` (option 1), ADR 8125 (a deletion's standing), ADR
4007 (the stricter of two verdicts), ADR 1661 (an import's values). Clauses: ISO 32000-2 §12.7.6.4,
§12.7.8.3.4, Table 166 `/NM`, Table 167 bit 8, §7.5.6. Held by `viewer-core` `tests/held_import.rs`
and `pdf-model` `tests/forms_data.rs`.

## The hold

`interact::read_import` reads the file, compares its identifier and says its statuses; nothing of it
is applied and no Table 248 script runs. `Viewer::import` then asks the reader's level **once**, in
the crate that holds the policy (`CLAUDE.md` § *A document's restrictions are the reader's to set*):
`FillInForm` for its field values, `Annotate` for its annotations with Table 167's bit 8 on every
annotation a replacement would take away (ADR 8125's deletion standing), the stricter of the two
carried out (ADR 4007). Four arms: `off` and a document that asserts nothing apply it; `on` refuses
it out loud and applies nothing; `warn` applies and says why; `ask` holds the read file as
`Held::Import` and raises `Event::Asking`, whose notes name each annotation the import would replace.
`Command::Answer` applies the file read when the question was asked. The question is the ordinary
`Event::Asking`, so every host that asks its other restriction questions asks this one the same way
(`viewer-host`'s native window, `viewer-gtk`'s confined host, `viewer-ui`'s window, `viewer-ffi`).

## The replacement (A1347 option 1)

An imported annotation whose `/NM` an annotation of its page holds — the file's own or one added this
session — replaces it: `ViewState::remove_annotation` takes the holder with its popup and thread,
and the imported one is added, both in §7.5.6's update. Each is reported
(`Imported::replaced`). Still refused by name: a name an annotation **earlier in the same import**
holds (the file contradicts Table 166 itself), a holder that is a widget or a popup (no deletion of
those exists, ADR 8125), and one `/Annots` states directly (no object to free, ADR 8165).

## The log

The import's annotations are now an entry of `viewer-core`'s edit log, `Done::Import`, logged after
the import placed them and replayed by `ViewState::place_imported` alone. Before, an undo of any later
edit cleared every addition and took the imported annotations with it, while their values stayed.
The values and template pages stay outside the log, as an action's are (ADR 1661).

## Cost

Replacing takes the holder's replies too; an import that wanted to keep them has to carry them,
which an exported comment file does. Undoing an import takes back its annotations and not its values.
