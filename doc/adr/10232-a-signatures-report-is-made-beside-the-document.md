# 10232 — A signature's report is made beside the document

Session 3333. Status: **accepted**. Amends ADRs 1044, 2969. Context: ISO 32000-2 §12.8.3.4.5,
§12.8.1; ADRs 1543, 6805, 9994; finding 3303-P09.
Code: `crates/viewer-core/src/open.rs` (`Judging`, `Preparation`),
`crates/viewer-core/src/open/deferred.rs`, `crates/viewer-core/src/viewer/anticipation.rs`
(`reports_beside`, `wants_a_preparation`, `report_in_place`),
`crates/viewer-core/src/viewer/navigation.rs` (`report_the_document`),
`crates/viewer-host/src/native_window.rs` (`prepare_what_waits`),
`crates/viewer-confined/src/worker.rs` (`finish_the_report`).
Test: `crates/viewer-core/tests/report_beside_the_document.rs`, and one in each window.

## The problem

§12.8.3.4.5 has a signature verified "when the user opens a signed document". ADR 2969 does it once
page one is on the screen, so the page does not wait for it. The window did: the report was made
where commands are answered, and a digest reads every signed octet. For a signed file of some
hundred megabytes the first scroll, key or click after the first page met a window that stood still.

## The alternatives

- **With the outline, in the preparation that begins at the open.** One thread, one answer. The
  title's section and the contents would then wait for a digest of the file, and the digest would
  run beside page one's drawing.
- **A preparation of its own, once the report is asked for.** Taken.
- **A new event for the state in between.** Every window, the C interface and the wire to the
  confined process would carry it to say one sentence, which `Event::Reported` already carries to
  each of them.

## The decision

- **A host says that it makes reports beside the document** (`Viewer::reports_beside`). For a signed
  document `Command::Report` and `Command::Presented` then digest nothing. They say, once, that the
  signatures are still being checked and that whether they hold is not known yet. The viewer says
  that a preparation is wanted; the host runs it on a thread and hands the answer back.
- **Every window names the state** (`viewer_core::SIGNATURES_BEING_CHECKED`). The toolkit windows put
  the sentence on their status line and the C interface hands it to its caller. The windows with no
  status line, `quorra`, `quorra-confined` and the confined GTK window, have it in the title, which
  is the window's name to an assistive technology, from the question to the report
  (`viewer_host::status::CHECKING_SIGNATURES`), and print the sentence. A confined window knows the
  end by the first sentence of the report, since only sentences cross.
- **What the report is judged under crosses with it**: the trust policy, and the policy documents and
  revocation material a host fetched. An answer judged under anything that has changed since is
  dropped and asked for again. An answer for a file closed or opened anew is dropped. An edit and its
  undo change nothing a signature covers, since the report is of the file as it was opened.
- **It is said while its document is in front**, because a window shows what is said as being about
  that one. Landing behind another, it waits for its tab.
- **Lost with its thread, it is made in place**, as every other first use is.
- **The confined worker speaks only when spoken to**, so it answers the report's own exchange with
  the state in between and finishes the report in the next, the `Command::Presented` every host sends
  behind it. The window is another process and stands still for neither.
- **A host that says nothing keeps what it had**: a caller of the C interface who reads the answer to
  `Command::Report` reads the report. An unsigned document's report digests nothing and is made where
  it is asked for.

## Consequences

- Octets digested where commands are answered, for the first report and for the open's verification:
  none, held by a count rather than a time.
- What a person asks for that needs the report to answer, such as fetching revocation material before
  the report is in, still makes it where it is asked.
- A turn asked of the confined worker between the two exchanges waits for the digest, as it did.
- A confined worker that dies in the second exchange leaves the sentence that nothing is known of the
  signatures, which is true, and no sentence that a report was lost.
