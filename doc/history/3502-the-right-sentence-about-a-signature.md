# 3502 — The right sentence about a signature

2026-12-30, `pdf-viewer-lane3`, branch `round-3502`, on `5e21a5782`.

- **One finding, one sentence** ([ADR 11337](../adr/11337-one-finding-is-one-sentence.md)). A digest that differs, a value that is not under its key, a range that leaves bytes out, a range that ends inside a save, a
  signature a later save took out and a place nobody signed were a few sentences between them. Each is a finding now with words that claim what its check found. The gravest stands on the line, the others under
  *Details*.
- **Several signatures** ([ADR 11338](../adr/11338-the-line-names-the-signature-that-is-the-trouble.md)) are counted, and the line names those that do not hold.
- **Three results**: *Confirmed*, *Not confirmed*, *Do not rely on this*, each with its reason, the same words in every window. The terminal keeps its own.
- **What was signed** ([ADR 11339](../adr/11339-what-was-signed-opens-from-the-signature-and-a-change-is-told-once.md)) opens read-only from the line and from the menu over the signature, at the page and place the person
  is at. The first change to a signed file says once what it does to the signatures.
- **A file cut inside its last save** ([ADR 11340](../adr/11340-a-file-cut-inside-its-last-save-says-so.md)) opened in silence as the version before anybody signed. Found by cutting thirty bytes from one of the files. It
  says now that its end is missing.
- **Two answers were too soft**: a certificate that is not the one the signature names, and a value that is under its key over attributes that do not fit. Both are *Do not rely on this*.
- **The eighteen signed files** of `doc/products/signature-layer.md` each hold their first sentence, written from how the file was made.

**Gates.** Clippy over the viewer crates and `pdf-signature` exit 0, the Windows lint exit 0, rustdoc with warnings as errors exit 0 after two links were mended. Tests of those crates: 4,968 of 4,981 passed. The
thirteen others, twelve of `viewer-device` and one of `viewer-gtk`, ran out of their time while another account held the graphics device; run again when it was free, 13 of 13 passed. Conformance whole: 612 of 612 passed,
before this record was written. Counted `launch_path`: exit 101 in two of two runs, on the two rows Q2949 asks about (the first
frame of `xfa_filled_imm1344e.pdf` and of `PDF20_AN001-BPC.pdf`, both below their bands). In the first run the memory high-water of `opt_demo.pdf` was also outside, 6.477 MiB against 6.000; the second gave 5.402, and
five runs of earlier rounds lie between 5.1 and 5.8. The heap counted in the first run was not higher than in those. Why one run took more is not known. No function of the C interface changed, so `tools/dotnet-check.sh` was not run. No walk was run.

**The join.** The same round brought the rounds beside it together on `join-7`: a file is its own editor, a clean copy and the earlier states, the easy window, and a screen reader's places in the own window.

- A state a signer signed and a state a save left open **by one way**, read-only, at the page and place one is at; there were two, and the earlier states opened at page one.
- The confined wire is **PDFVCF49**: three rounds had changed it, and the number was the same in two of them and missing in the third.
- The offset of the page in the own window is counted once.
- In *Notices*, that the signatures are still being checked is **one entry**, however often it is said, and a place nobody signed says in full words what a page may show there.
- A clean copy of a signed file says nothing of signatures when it is opened, and a test holds it.
- `tools/drive-windows.sh` drives what was signed and the earlier states by mouse and by key, and has settings of its own. It had read those of whoever used the account last, and a first save asked where it goes.
- The small faults of round 3506 came in last: a mark covers the tails of its letters, and a box without a look is seen.

**Gates of the join.** Clippy over the viewer crates and those of signatures, transforms, archives, fonts and the model exit 0, with the Windows lint and rustdoc. Their tests: 14,326 of 14,326. The drive in the three
windows: the steps, the tree and the errands work, in more than one run, since a key was lost or doubled now and then while the machine was very busy. Counted `launch_path`, before round 3506 came in and after: red on the two
rows of Q2949 and nowhere else; `opt_demo.pdf` gave 5.117 and 5.074 MiB. No walk was run.
