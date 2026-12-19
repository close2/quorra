# 8718 — The media worker's header says the worker as built

Session 3065. Status: **accepted**. Context: review 2484's P02, RFC 0015 sections 5 and 6, the owner's
`doc/questions/A1006`, ADRs 3297, 3514, 3526, 3528.

`pdf-media-worker`'s crate header and manifest described RFC 0015 section 5's sound-only worker: "no
descriptor", a ceiling "sized against one request", and four modules as "the only code here that reads a
byte the document wrote". The crate has decoded H.264 since ADR 3526, holds one descriptor (a video
stream's ring, ADR 3514) and is held to a ceiling sized against a 1080-line clip (ADR 3528); `video` and
`vui`, the largest readers of untrusted bytes in it, were missing from the list a reviewer audits, fuzzes
and keeps out of the host by.

The header now states both payloads, the host's half as it is (started at the first play, budgeted from
outside, reading no byte as structure), the confinement as `pdf_sandbox::lockdown_linux` installs it for
`Profile::Media` — Landlock's denial of filesystem and network; the script list's one thread, no
executable memory and no file written; `recvmsg` on standard input only and `mmap` of the ring shared and
read-write; three inherited descriptors and the ring's slot; the 1080-line ceiling — and the seven
modules that read the document's bytes. The manifest's description names sound and H.264.

Test: `pdf-media-worker` `tests::the_header_names_every_module_of_the_crate`, which fails on the old
header (it named neither `video` nor `vui`). P04 and P05 of the same group no longer held: `video.rs`
cites the held H.264 text, and the non-verbatim 14496-12 phrase is gone.
