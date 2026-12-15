# 2912 — XFA's merge binds each record in turn, and a global by the record's index

2026-12-15, `pdf-viewer-lane7`, branch `round-2912` on `main` `bd7a39062`. ADR 7501; ADRs 7502 to 7508 and Q2413
are unused.

- **What a record is.** Page 136's default stays: the first data group under `xfa:data` is the one record, and
  further groups are not records. Page 531's config `record` (a level, the start node at 0, or an element type: the
  first data group of that name and every one at its depth, siblings or not, page 532) and page 530's `range` (the
  record numbers processed, order kept) are now read (`config::Records`) and followed; an empty element states
  nothing, malformed content or two `common`s that disagree stay named in `Config::unfollowed`, and page 903's
  `forwardOnly` window joins them (page 247 lets it decide what is loaded).
- **The passes** (page 243). Each processed record is merged into a Form DOM of its own, held as one root of
  `FormDom` (`FormDom::roots`, record order): the root subform binds the record (page 182), `$record` names it
  (page 92), `$record[-1]`/`$record[+1]` its neighbours (page 247, past either end declined by name), page 202's
  step 3 runs over that pass's nodes, and each pass lets go of the last one's bindings. The layout lays out the
  first root (page 244's interactive note); the others are named in `declined` as not laid out (section 4b's).
  A budget spent by a later record names the records left and keeps the first.
- **Globals** (pages 176 and 246–247). A data value inside no record and no deeper than one, found flat; of
  several, the one whose index is the record's document number, none past the end; one alone binds every record.
- **Single-record behaviour.** Unchanged except where the config states `record` or `range`, now followed rather
  than declined (page 531): `merge::tests::a_config_that_nominates_records_is_declined` and `pdf-model`'s test of
  the same name became `…_is_followed`. Page 247's "no global data in non-record mode" is read as agreeing with
  the default (ADR 7501): `$data`'s only child leaves nothing outside it.
- **Tests**: eight in `merge::tests` and two in `config::tests` named in ADR 7501; §K.2's row lists them and stays
  `implemented`. `doc/todo/78` section 4a marks the item built.
- **Left**: laying out the records after the first on new pages, and a lazy merge of them (section 4b);
  `forwardOnly`'s window; the third round of section 4a.

**Gates.** `final.sh` (stamps equal at its start and end): fmt 0, clippy `-D warnings --all-targets` 0, worker bins 0,
Windows lint 0, nextest 0 (9312 passed, 85 skipped), audit-diff 0 (0 failed, 0 expected), doc 0, fuzz 0, `pdf-model`
corpus 0, raster_golden 0, drawn_while_read 0; conf 100 on this record's placeholder and on `repair_census` (three
defaults without a `// not a repair:` line). The lines were added after the run, comments alone; on the final source
with this record fmt 0, `xfa-form`'s clippy 0 and conf 0 were rerun.
