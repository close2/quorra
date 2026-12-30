# 11320 — On Windows a save takes the file's name as elsewhere

Status: accepted, 2026-12-30. Builds ADR [11289](11289-a-save-into-the-file-is-a-new-file-that-takes-its-name.md) for Windows and retires the last paragraph of the decision of
[11288](11288-where-a-save-goes-is-asked-once.md), which kept the window behind the C interface beside the file. Code: `viewer_host::saving::into`, `windows_sandbox::{create_like, carry_guards,
carry_streams, file_identity}`.

## The question

A save into the file is a new file, whole and on the disk, that then takes the old one's name while the viewer goes on reading the old one. Windows does not let a name be taken from an open
file by its older calls. Does it permit the swap safely, and by which call?

## Decision

1. **It does, by the rename the standard library already makes.** `std::fs::rename` asks for a rename with `FILE_RENAME_POSIX_SEMANTICS`, for which Microsoft states that "[e]xisting handles to the
   replaced file continue to be valid for operations such as read and write"
   (<https://learn.microsoft.com/windows-hardware/drivers/ddi/ntifs/ns-ntifs-_file_rename_information>). It is one step: before it the name leads to the old file, after it to the new. The
   document is opened by the standard library, which allows others to rename over it, so our own open file is never the reason for a refusal.
2. **Every refusal leaves everything as it was, and the save goes beside with its reason**: a program that holds the document without allowing the rename, a file system that has no such rename, a file
   that is read-only, has another name, or was changed since it was opened. A second name is read off the open file, `nNumberOfLinks`; which file it is, off its volume and its number there.
3. **The new file has the old one's access list and integrity label before its first byte**, and its named streams, the one that says a file came from the Internet among them, before it takes the name. The
   attributes that can be given only at the making are given there. Where one of these cannot be carried, the save goes beside: a file that is suddenly open to more people is worse than one beside.
4. **The calls stay where Windows' calls are.** `pdf-vfs` had steps 3's code for its own mount; it is moved to `windows-sandbox`, and both use it. `viewer-host` has no `unsafe` and gets none.

## What it costs

The owner, NTFS compression, extended attributes and the time of creation are not carried, as `pdf-vfs` does not carry them. Windows has no call that asks a directory to hold a new name, so a power cut in the
moment after the rename may bring back the old file, whole; it never leaves a half. On ReFS a file's number in 64 bits may not be unique, which could only call a changed file unchanged if its size and time
agreed too. On FAT no second name exists.

## Not chosen

*`ReplaceFileW`*: it is several steps, and two of its errors leave no file under the name; ADR 10486 refused it for the mount. *`MoveFileExW` alone*: refused while the document is open, which it always is.
*Closing the document for the swap*: another program may take it in between, and the viewer would read everything again.
