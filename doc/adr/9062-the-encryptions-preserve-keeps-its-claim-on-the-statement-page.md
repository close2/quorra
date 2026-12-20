# 9062 — The encryption's `preserve` keeps its claim, and the statement page carries it when `record` asks

Status: accepted. Session 3108. Builds on ADR 1187 (the removal and the claim in the report and the history), ADR 3995
(the statement page's entry per requirement) and the first authoring amendment (`doc/scope-ratifications.md`).
Clauses: ISO 19005-2 section 6.1.3, ISO 19005-4 section 6.1.3, ISO 32000-2 §7.6.4.2 (Table 22), §7.6.1, Tables 20, 21.

## Context

`doc/todo/72`'s instrument ranks no `not-built-yet` site over pdf.js, `doc/corpora` or the veraPDF corpus at any target,
so the round took `doc/todo/66`'s unbuilt `preserve` and `supply` rows by documents reached. The shipped
`keep-everything` answers `file-structure/no-encryption` at all six targets with

    remedy = "preserve"
    record = ["report", "history", "page"]
    on-missing-password = "stop"

and `Configuration::unbuilt` named the row, because no `preserve` at that site was recognised: 23 pdf.js and corpora
documents and 4 of the veraPDF corpus fail the requirement. `doc/pdf-a-mitigations.md` already names this `preserve`:
the enforcement cannot survive section 6.1.3, the assertion can. ADR 1187 built two of its three places — the report's
sentence and an `xmpMM:History` entry naming every Table 22 flag the source withheld — wherever the loss `encryption` is
taken. The page was the third, and nothing read `record` or `on-missing-password`.

## Decision

1. **A `preserve` at `file-structure/no-encryption` takes the loss `encryption`**, as a `discard` there does: the removal
   is the same act (§7.6.2 makes encryption a property of the file, so the objects carried are already decrypted). What
   the word adds is where the claim is kept.
2. **`record` names those places**, each of `report`, `history` and `page`. The first two are written wherever the loss
   is taken (ADR 1187), so naming them states what happens; `page` writes the loss on the statement page, with the
   claim under it. Any other word is refused by name. A row without `page` composes no page for the encryption.
3. **The claim on the page is facts read from the source, under fixed labels**: `Encrypted under:` the `/Filter` the
   producer named with Table 20's `/V` and Table 21's `/R`; one `Permitted:` or `Withheld:` line per Table 22 operation
   this program reads, in the clause's order and in `SourceProtection`'s words; and whether the source was opened with
   the owner password, which makes every flag advisory for that reader. `SourceProtection::of` computes none of them.
   The first authoring amendment admits on an appended page "the statement a signature made to its reader (who signed,
   when, and whether it verified)", and its second paragraph a statement "in facts computed from the file and a fixed
   vocabulary naming the requirement and the loss". What an encryption asserted to its reader is the same kind of
   statement, and these labels join the page's vocabulary in `statement/requirements.rs`.
4. **`Tried before: no step`**: the claim is the row's first act, not a step tried before a discard.
5. **`on-missing-password` takes `stop` only.** A document this conversion cannot open without a password it was not
   given cannot be read at all, so it is refused whatever the row says. Any other word is refused by name rather than
   read and ignored. The 4f/4e `attach-source` the catalogue sketches is the signature row's key, not this row's, and is
   not read here.
6. A plain `append-statement` at the row is unchanged: requirement, loss and places, no claim. The claim follows the
   row that asked for it, `Preservation::keeps_the_claim`.

## Consequences

`keep-everything` no longer names `file-structure/no-encryption` as unbuilt at any target. Over the 27 witnesses, the
shipped `keep-everything` refused all 27 at 2b, 4 and 4f before; it now converts 14 at 2b and the same 14 at 4, each output
veraPDF-compliant, and the other 13 stop at `file-structure/permissions-dictionary-keys`' unbuilt `preserve`. At 4f all
27 still stop at the unbuilt appearance-state row (Q2608). No other shipped profile states this `preserve`, so the
archive corpus walk, which sweeps the default, `as-if-printed`, `as-shown`, `state-every-loss` and `no-data-loss`, cannot
move. The signature rows' `record` (`file-structure/document-signature-states-no-digest`,
`…/permissions-dictionary-keys`) stays unbuilt: their page needs the signature's statement, which no step composes yet.
`Preservation` gains a public field, so the fuzz targets were checked.
