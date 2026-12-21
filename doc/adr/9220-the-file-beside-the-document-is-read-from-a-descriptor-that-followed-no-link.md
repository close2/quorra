# 9220 — The file beside the document is read from a descriptor that followed no link

Session 3127. Status: **accepted, built** (`quorra-transform`'s `quorra-transform/here.rs`:
`read_plain_file`, `open_without_following`; its three `here::tests`). Review 2307's S14. Context:
ADRs 1155, 2140; `CLAUDE.md` principle 3; ISO 32000-2 §7.11.2.1, §7.3.8.2.

## The question

Under `--resolve-external-data` a stream's `/F` names a file, and the broker reads it if the path is
one plain name in the document's own directory (`Fences::beside`, ADR 1155). It then read it with
`std::fs::read`, which follows symbolic links. A document unpacked from an archive beside a link
under the name its `/F` gives — to a private key, say — had the target read by the unconfined
process and embedded in the output. Open the descriptor and check it, or argue the path check holds?

## The decision

**The path check does not hold, so the check is made of the descriptor.** A name says nothing about
what a directory holds under it. `read_plain_file` opens the file without following a link in its
last component (`O_NOFOLLOW` on Unix, `FILE_FLAG_OPEN_REPARSE_POINT` on Windows, where the handle is
then the link itself and its metadata says so) and without waiting on a pipe (`O_NONBLOCK`), then
asks the opened file's metadata whether it is a plain file, refusing a link, a directory, a pipe or
a device by name. Nothing is checked first and opened after, so the name cannot change between the
two. The parent directory is the document's own, which the person named on the command line.

**A hard link is the file itself and is read.** Making one needs write access to the directory and,
under Linux's `protected_hardlinks`, ownership of or access to the target, and an archive tool
creates one only to a member it extracted; the person who could make that link could copy the file.

## Consequences

- `libc` joins `quorra-transform` for Unix, for two flag values and `ELOOP`.
- Tested on Unix: a plain file reads; a link under the stream's name is refused and its target is
  not read; a directory is refused.
