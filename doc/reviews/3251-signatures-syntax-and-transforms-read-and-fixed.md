# Review 3251 — what a reader trusts, what a writer shares, read and fixed

2026-12-23. The open entries of the audit queue for `pdf-signature`, `pdf-syntax`, `pdf-transform`, `quorra-transform`, `pdf-vfs` and
`print-job` were taken up, and the code around each was read as it stands. The fixes are in the same change; this file says what
was found by reading, and what was left.

## Found by reading, and fixed

- **3251-F01** `xref.rs`: a chain of up to 1 024 tables may each name one `/XRefStm`, decoded again each time; free entries were charged to no budget. ADR 9899.
- **3251-F02** `xref.rs` `scan_over`: every stream found was compared with every section.
- **3251-F03** `verdict/applicability.rs`: the signature over an OCSP response was verified once for each of its statuses that names the certificate (up to 256) and each issuer key.
- **3251-F04** `structure/reconcile.rs`: a `/RoleMap` whose types form a chain cost the square of its length in a merge.
- **3251-F05** `structure/reconcile.rs`: two `/ClassMap` classes written alike over different indirect objects were taken for one; the second source's attributes were lost without a word.
- **3251-F06** `structure/write.rs`: an element's `/C` written as a reference (or with one inside) went out under the source's object number, so it named another object; a `/S` written as a reference did not follow a renamed type; an indirect `/Headers` string likewise. An indirect `/ID` was left out of `/IDTree`.
- **3251-F07** `structure/hierarchy.rs`: elements 256 levels down were dropped and not reported.
- **3251-F08** `structure/write.rs`: each element was looked for among all top-level ones.
- **3251-F09** `redact/tiling.rs`: a cell read for what it draws was not charged to the walk's bound when it was not walked afterwards.
- **3251-F10** `redact/traces.rs`: a `/RV` character written by its number was not read, so a script restating the value was not found through it.
- **3251-F11** `security_store.rs`, `viewer-core/notes.rs`: each VRI hashed every signature's `/Contents` again (1 024 × 256 MiB at the bounds).

## Queue entries fixed

3235-C04, C05 and C08 (ADR 9900), 3201-T25 (ADR 9894), 3201-T27, 3201-T28 (ADR 9895), 3207-S01 (ADR 9897), 3236-S01 (ADR 9893),
3236-S02 and S03 (ADR 9898), 3229-S01 and S02, 2383-K04 to K06, 2363-W06, 2342-H09.

3237-C03 and 3207-S02 were written here too; the form that stands is review 3249's (ADRs 9879, 9880).

## Left

- **3251-L01** (from 3235-C08) a shading *pattern* the page cut, painted outside the region by a form with no `/Resources`, shows the holes.
- **3251-L02** (from 3235-C04) a form is settled before a later request that places the same object again.
- **3251-L03** `pdf-signature/revision.rs` `drawn_under`/`states_the_same`: resources an added page shares are compared once for each page and template; still a product.
- **3251-L04** the viewer's own attach and detach (`pdf-model/view/attachments.rs`, `view/writing.rs`, in flight) do not ask `Tree.cut` (ADR 9894), so a tree past the bound is still written back short there.
- **3251-L05** `serialize.rs` and `linearize.rs` (in flight) refuse offsets past 4 GiB where `write.rs` now widens the field (2363-W06).
- **3251-L06** `redact/tiling.rs`: whether a tile clear of the region shows the cell is asked of the painted path's *box*. A path in two far pieces may paint no such tile, and the cell's paths are then kept though nothing outside the region shows them.
- **3251-L07** `structure/write.rs`: a `/Ref` to an element the output does not hold is dropped; the report does not count it.
