# 9022 — An `EFOpen` attachment asks for its key when it is reached, and the document is read again with it

Status: accepted. Session 3103. Answers review 2334's P06 (fix group C). Builds on ADR 1040 (the
`EFOpen`/`DocOpen` pair read at the open), ADRs 1332 and 1335 (a held prompt answered by
`Command::Open` under the name it was asked about) and ADR 8759 (the same retry about a document
that stays open). Clauses: ISO 32000-2 §7.6.6 (Table 25's `/AuthEvent`), §7.6.4.1, §7.11.4.

## Context

§7.6.6 Table 25 says of `/AuthEvent`:

> The event that shall be used to trigger the authorization that is required to access file
> encryption keys used by this filter. If authorization fails, the event shall fail.

`pdf-syntax` reads it (ADR 1040): a document whose only encrypted content is reached through a
filter stating `EFOpen` opens when the default password authenticates nothing, and the streams that
filter protects refuse. Nothing above it then obtained the authorization at the event the entry
names. A person's save of the attachment, the `ef` of the URI the document came from, or a click on
an annotation carrying it was answered "states a filter or an encryption this program cannot undo"
— the event failed without the authorization having been attempted. §7.6.4.1 says what the reader
does when the default password does not authenticate: "If this authentication attempt fails, the
interactive PDF processor should prompt for a password."

## Decision

1. **`pdf_syntax::Document::key_withheld` names the credential a keyless open went without**:
   `Credential::Password` under the standard handler, `Credential::Recipient` under a public-key
   one, `None` where the key was authorized or nothing is encrypted. `Encryption`'s
   `authenticated: bool` became `withheld: Option<Credential>`, one fact rather than two.
2. **The access is where the prompt is raised** (`viewer::authorizing::deliver`, the one route every
   embedded-file hand-over takes): a stream refused as `StreamRefusal::DecryptionFailed` in a
   document whose key was withheld is held on the `Open`, and `Event::PasswordRequired` (or
   `RecipientRequired`) is raised about the open document's own name. One prompt stands for every
   file held at once, since one answer authorizes the filter for all of them.
3. **The answer is the existing retry**: `Command::Open` under that name with the file's bytes and
   the password. Hosts already answer the prompt that way (ADRs 1332, 8759); no protocol message,
   no C-header constant and no host change is added. An `Open` without a password of a document
   holding files is a host reopening it, and the held files go with the document it replaces.
4. **The document is read again and replaced.** `pdf_syntax::Document` is immutable, so a key
   authorized later is a second reading of the same bytes with the credential — what a person who
   typed the password at the open would have had. The bytes are compared first; other bytes
   authorize nothing and are said. Everything the first reading derived stays true of the second,
   because every object number is the same and every stream that decoded decodes alike; the view
   state, edit log and page in view are keyed by object number and carry over. Each held file is
   then found again by the route that reached it (the list's key, or the annotation's carried
   files) and handed over.
5. **A wrong password asks again** and keeps the files held, as the document-open prompt does.

## Left

A collection's container-held file (ADR 3040) decodes under the container's handler, whose bytes a
retry under the shown document's name does not supply; it is still said as undecodable. The media
routes (a rendition's embedded clip, a movie's poster), §12.3.5.1's initial document and the files
panel's preview pictures read the stream without this route. Hosts ask about a tab that is not the
window's first document only where `viewer_host::may_ask_about` accounts for it.

## Consequences

The authorization §7.6.6 requires is attempted at the event it names. A document's key can now be
authorized after it opened, so an incremental update written after the answer can carry the key
(`Encryption::for_identifier` answered `None` for the keyless reading).
