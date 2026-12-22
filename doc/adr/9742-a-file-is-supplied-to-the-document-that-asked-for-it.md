# 9742 — A file is supplied to the document that asked for it

Session 3222. Status: **accepted**, built in `crates/viewer-core/src/{command,viewer}.rs`, `viewer/outcomes.rs`,
`crates/viewer-host/src/native_window/requests.rs`, `crates/viewer-ui/src/bin/quorra/dispatch.rs` and
`crates/viewer-confined/src/protocol/command.rs`. Context: an audit of the windows; ADRs 1227, 1291, 3991 and 9741;
ISO 32000-2 §7.11.2, §12.6.4.3, §12.7.6.4.

`Event::NeedsFile` names the document that asked. `Command::Supply`, its answer, named none and went to the document in
front. Two things put another document there in between: a person who changes tab while the question stands, and a document
opened behind, whose fragment asks for its form data in the command that opens it and is answered once the front is given
back. The file was then looked for beside the document in front and supplied to it. That document had asked for nothing, so the
yes did nothing and nobody was told, while the one that asked went on waiting; where both had asked, the values of one file
went into the other's fields.

## Decision

- **`Command::SupplyFor` names the document**, and every window with tabs sends it. `Command::Supply` stays for a host that
  opens one document, and means the one in front.
- **Form data, a named page and a decline reach the document where it stands**, as `Command::Respond`'s form data already
  does.
- **A jump brings its document to the front first.** A remote go-to, an embedded one, a thread in another file and a launched
  PDF change the page being looked at (`Purpose::is_a_jump`). The window brings the tab forward and the core moves its focus,
  so the two agree.
- **The name is resolved beside the asking document.** §7.11.2's relative specification is relative to the file that states
  it.
- **Table 29's full screen carries its document too**: a yes presents the document whose catalog asked.
- **Where the document closed while the question stood, a yes reads nothing and says so.**

The confined wire gains the command, so its greeting moves to `PDFVCF32`.

## What it costs

A document opened behind whose own open action goes to another file comes to the front, where the reader asked for it behind.
The alternative is a link that opens nothing, or the wrong document replaced.

The decline a cancelled password prompt owes (`Arrivals::declined`) still goes to the document in front, and the confined
windows still answer the worker in front. Neither is changed here.
