# 9049 — A file name the document wrote is cut to 255 bytes, keeping its extension

Session 3106. Status: **accepted, built** (`viewer-host`'s `saving.rs`: `NAME_BYTES`, `shortened`).
Context: review 2501-I05; ADR 4031.

## The question

`saving::file_name` makes one ordinary file name out of a name a document wrote, and said every
change, but put no bound on its length: a `/F` or a signer's `/Name` of a kilobyte made a name every
later open, save or resolution against it failed on. What length, and what is kept?

## The decision

- **255 bytes**, the most ext4, XFS and Btrfs take in one component, which also fits the 255
  UTF-16 units of NTFS and APFS. One bound for every platform, so a name written on one is a name
  that could have been written on the others.
- **Cut on a character boundary, keeping an extension of at most 16 bytes**, because the extension
  is what a file manager opens the file by; a longer "extension" is part of the name and is cut
  with it. The cut is said beside the other changes.

## What it costs

A long signed revision's title loses its tail, `(read-only)` included, where its signer's name is
long enough to need the cut. The tab still opens read-only; only its name is shorter.
