# 3397 — An identifier is found where it stands, and a form sends what it says

2026-12-27. ADRs 10530 to 10537. Findings 3223-T19, 3223-T21, 2383-K03, 3251-L05 with 2363-W06, 2363-W05, 3188-S3, 2343-C09, 3206-W18,
2318-X10, 3185-K10, 2343-C10 and 2343-C12.

A file past 4 GiB is written with the offsets it has. The one place that cannot hold them, a linearised file's hint tables, is refused by
name. The file's identifier is read wherever a reference may put it, so a protected file that another program had updated can be saved and
opened again, and a submission says which file it came from. A password with a character that the old encryptions cannot hold is a wrong
password and is asked for again; a new one that no reader could be given is said to be that. An object whose header states a generation
that none has is passed over.

One click can no longer have the whole document composed 256 times: the bodies of a chain share 64 MiB. Line breaks go out as HTML asks,
and what is asked of a server goes before a fragment. A blank XFA form gains its data on the first save. An address that names an attached
file gets that file and no other, and a layer switched off during a print stays off.

Two findings were a sentence each: `--help` says that a linearised file without object streams keeps its input's kind of cross-reference
section, and `forms_data.rs` says why an import does nothing with `/Differences`.

Elsewhere, the same mistake: the identifier in Tables 43 and 95, in a supplied file and in the archive's comparison of revisions; the
catalog that a brought form is joined to; the position that a link's `/IsMap` asks for.

Twenty of the new tests were run against the source as it was before, and each failed there.

Left: 3194-O09 and 3224-S07 need the windows. `pdf-signature`'s `revision/dates.rs` still takes the first reference from `/Info` and
`/Metadata`.

Files: `crates/pdf-syntax/src/xref_records.rs` (new), `write.rs`, `serialize.rs`, `linearize.rs`, `crypt.rs`, `parser.rs`, `repair.rs`,
`xref.rs`, `document.rs` and `document/`; `crates/xfa-form/src/datasets.rs`; `crates/pdf-model/src/{submission,forms_data,xfa,action,
file_spec,reference,optional_content}.rs`, `xfa/redaction.rs`, `view/{writing,optional_content}.rs`, `view/pages/supplied.rs`;
`crates/pdf-archive/src/table/metadata.rs`; `crates/viewer-core/src/{interact.rs,viewer/media.rs}`; `quorra-transform`'s usage; their tests.

**Gates.** Green: fmt, clippy, the workspace's tests (15196 of 15196, 107 skipped), the script engine's, the fuzz targets, and ten corpus
walks. Conformance is 606 of 607: teaching stamps, each stale through the base's files too; `records` names five older records.
Rustdoc stops at four private links in
`pdf-signature`, the base's. The Windows check was red on the base's `report_beside_the_document.rs`, then on `confined_path.rs`; both got
their platform line after the run, and it and those two crates' clippy were rerun green. A wording of ADR 10533 also came later.
`turn_path` is red on `find_page` alone (15.72; Q2821). `launch_path` is red twice on the same three rows: `frame_kinstructions` of
`PDF20_AN001-BPC.pdf` (10267) and `Well-Tagged-PDF-WTPDF-1.0.pdf` (32234), which round 3389 read the same without this change, and
`opt_demo.pdf`'s `peak_anon_mib` (6.34, 6.62 over 6.00), which round 3401 read at 6.34 without it and round 3389 at 5.31; the live heap there
is in its band. No band moved.
