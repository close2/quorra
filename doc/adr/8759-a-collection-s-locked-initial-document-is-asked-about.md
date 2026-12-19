# 8759 — A collection's locked initial document is asked about, under the container's name

Session 3070. Status: **accepted**. Context: review 2334's P07; ADRs 1332, 1335 (the remote, thread
and named-page holds), 3040 (§12.3.5.1's initial document); ISO 32000-2 §7.6.4.1, §12.3.5.1.

§7.6.4.1: "If this authentication attempt fails, the interactive PDF processor should prompt for a
password." A file a link names (§12.6.4.3, §12.6.4.7, §12.7.8) that asks for one is held as a `Locked`
and the host prompts. A collection whose `/D` names an embedded document under a user password was
answered differently: the container's pages, and a note that the child "cannot be presented". Two
routes to an encrypted child gave two answers to one clause.

**The construction.** `interact::initial_document` holds `PasswordRequired` as a fourth `Held`,
`Held::Initial`, keeping the child's decoded bytes and the container. The prompt is raised under the
container's name, which is the one document the host opened. The container's pages stay shown until
the answer comes, and stay if it never does.

**The retry, and why the host contract does not change.** A host answers `Event::PasswordRequired` by
sending `Command::Open` again under the name it was asked about, with the bytes it holds for that name.
For a file a document named, those are the file the host was supplied. Here they are the container,
since no host has the child's bytes. So `Locked::retried_with` compares what was sent with the
container's bytes. If they are the same, the kept child opens under the password. If they differ, it is
another open under the same name, and the hold ends rather than answering a new file with the child. The
host sends what it always sent, so `Event::PasswordRequired`'s documented answer holds unchanged and no
owner question was needed. A placed child gets the container as its one parent, as an unlocked one does
(`present_initial`, shared by both paths).

**What a cancelled prompt does.** `Locked::purpose` becomes `Option<Purpose>`, `None` for this hold,
because no file was supplied for it and so `Command::Supply` with no bytes cannot name it. A cancel
changes nothing on screen, because the container is already what is shown. The hold ends with the next
open of any name, which is `Viewer::open`'s rule for every hold.

**Limits, said plainly.** The host side is unchanged. `viewer_host::may_ask_about` prompts for a
window's first document and for arrivals, so a collection opened as a later tab is answered with the
host's "not asked" sentence. Making that tab's bytes retryable is the host's, and is left to it. A child
under a public-key handler (`RecipientRequired`) still keeps the container and says why: §7.6.5.1's
answer is a certificate, and holding it would need a recipient retry this hold does not model. The
GoToE route into an embedded encrypted child (`pdf_model::action::open_embedded`) still declines with
the password error's text. That is the same inconsistency one clause over, outside this finding's
scope, and it is named here so that it is not mistaken for a decision.

Test: `collection_initial_document.rs::an_initial_document_that_asks_for_a_password_is_asked_about`.
It covers the prompt, a wrong password asked again, the child presented after the right one, and a
different file under the same name opening as itself.
