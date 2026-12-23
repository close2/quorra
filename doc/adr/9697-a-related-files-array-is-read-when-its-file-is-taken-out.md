# 9697 — A related files array is read when its file is taken out

Session 3209. Status: **accepted**, built in `crates/pdf-model/src/attachment.rs` (`Attachment::related`,
`Attachment::related_files`) and `crates/viewer-core/src/viewer/media.rs` (`hand_over_related`). Answers review 3199's D12.

## Context

ADR 9399 hands a file's §7.11.4.2 related files over beside it, and filled the pairs into every `Attachment` as it was
listed. The list is asked for while a document opens, and shows none of them. A listing takes up to 4096 files and an array
up to 4096 pairs. The clause bounds neither the array's length nor how many specifications share one, so a file of some
100 KB could make the listing hold the product of the two. ADR 9600's budget is on the decoded bytes of one extraction and
is not reached here.

## Decision

1. `Attachment::related` is Table 43's `/RF` as the specification states it, unread: a reference count, whatever it names.
2. `Attachment::related_files` reads the array, and extraction is its one caller. One extraction reads one array, whose
   4096-pair bound is then the total, under ADR 9600's budget for the bytes.

## Not done

No total bound on a listing's names and descriptions is added here: each is a string the file states once per specification.
