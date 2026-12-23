# 9695 — A certification is asked about pages changed in place

Session 3209. Status: **accepted**, built in `crates/pdf-model/src/restriction.rs` (`asserted_in_place`,
`decide_in_place`), `crates/pdf-transform/src/lib.rs` (`Plan::pages_edited_in`, `consult_in_place`) and
`crates/pdf-vfs/src/{worker,wire,reading,consent}.rs`. Answers review 3199's D05. It narrows ADR 0818, whose argument is
about a split and stands for one.

## Context

`Operation::Assemble` is Table 22's bit 11, "insert, rotate, or delete pages". A split, a merge and an in-place page edit
are all that operation, so one level the reader sets governs all of them. ADR 0818 let every level of §12.8.2.2's Table 257
permit it: a split leaves the signed bytes where they were and writes another file.

The in-place edits (§7.5.6) change the certified document itself. At `on`, `ask` and `warn` its pages were deleted,
inserted and replaced and nothing was said, while an entry of its information dictionary was refused.

## Decision

1. **Whether the document changes is a second fact beside the operation**, not a thirteenth operation. The reader's
   levels, the command line's words and the windows' settings stay as they are; Table 22 still answers bit 11.
2. **For pages changed in place the certification is asked as it is for `Operation::Modify`**, and withholds it at all
   three levels: a page deleted, inserted or replaced is none of form filling, a page template, signing or an annotation.
   §12.7.5.5's `/Lock` `/P` is asked with it, as everywhere.
3. **Only the document being changed is asked so.** A certified document whose pages are carried into another is asked
   what a split asks.
4. **It is asked where the policy already is**, in `open_and_ask`, at the level the host set, so `ask` and `warn` work as
   they do for every other restriction and nothing is refused at `off`, the default.
5. **A mount asks before the write.** The consultation carries the same fact across the worker's wire. A person's yes is
   held with it, so a yes to reading a page out of a mount no longer lets the next deletion through.

Of the hosts, only a mount edits pages in place: the file manager's worker asks through the C interface
(`quorra_vfs_consult`, whose write and delete verbs carry the fact), and a kernel mount, which has nobody to ask, refuses at
`ask` and says so. No window and no verb of the command line does it; both ask what they asked.

## Not done

The sentence still names the operation "assembling a document out of these pages", which reads oddly for a deletion. The
words are `Operation::as_str`'s, shared with every host.
