# 8493 — The confined window removes a file from its worker's list

Session 3036. Status: **accepted and built**. Context: ADR 4147 (attaching and removing a file from
the Edit menu), ADR 8429 (the confined window attaches through its worker), ADR 5301 (the worker's
files as `Listed`). Clauses: ISO 32000-2 §7.11.4, §7.7.4, §12.5.6.15. Held by `viewer-gtk`
`confined::tests::annotating::an_attached_file_is_removed_through_the_worker_as_in_process`.

## What was missing

`viewer_host::attaching::detachable` built the list a removal is chosen from by asking a `Viewer`,
which the confined window has not got: its files reached only its panel, asked with the panels.

## The decision

- **One construction of the list.** `attaching::names_of` takes any `panel::ListedFile` and gives
  each file's §7.7.4 tree key in the listed order; `detachable` is `names_of` over the in-process
  viewer's `Query::Attachments`, and the confined window's list is `names_of` over its worker's
  answer to the same query. Not `Answering`: the in-process answer lends `pdf_model`'s attachment and
  the worker's is `viewer_confined::Attachment`, and the trait both already implement is
  `ListedFile`.
- **Asked when a person asks.** "Remove an attached file…" joins the two attach entries on the
  page's secondary press. It sets an owed flag; `Batch::attachments` asks `Query::Attachments` alone
  with every exchange while the flag stands, and the first answer puts up the in-process window's
  dialogue, moved to `host::annotating::choose_a_file_to_remove`, or says
  `attaching::NOTHING_TO_DETACH`. Asking on every exchange while owed, not once, means a batch already
  in flight when the person asked cannot be taken for the answer.
- **The removal is the core's.** The choice is `Edit::Detach`: a file this session filed is
  forgotten, and one the document's tree names leaves it at the next save, §7.5.6's update marking
  what only the entry reached free. A file §12.5.6.15's annotation carries "contains a reference to
  a file" the annotation owns, and the worker's core refuses it by name as in process.
