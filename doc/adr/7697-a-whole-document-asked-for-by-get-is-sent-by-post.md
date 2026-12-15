# 7697 — A whole document asked for by GET is sent by POST, and the reader is told

Session 2936. Status: **accepted**. Context: review 2343's C08, ADR 1062 (the submission is composed
here and sent by a host), ADR 1070 (bit 4's GET against a body). Changes nothing about who allows a
transmission (ADR 1327, `doc/questions/A130`). Reads ISO 32000-2 §12.7.6.2, Table 240.

## The reading

Bit 9, `SubmitPDF`: "If set, the document shall be submitted as PDF … If set, all other flags shall
be ignored except GetMethod." Bit 4, `GetMethod`: "If set, field names and values shall be
submitted using an HTTP GET request." The bit that survives defines a GET only for field names and
values, and a whole document is neither; nothing in the table says how a GET carries a document. A
GET carries its data in the URL and has no body to carry `application/pdf` in. That is a silence,
and what follows is a choice, stated as one.

## The choice

`whole_document` sends the document by POST, the one request that carries it, and puts a sentence
on `Submission::owed` naming bit 4 and why. Before, it composed `Method::Get` with the document as
the body, and `viewer_host::submit::transmit` sent a GET that dropped the body: the server received
an empty request and the reader was told nothing.

Refusing by name would not be silent either, but it would send nothing for a document that asked
to be sent and that a reader allowed to go; bit 9's instruction is whole, and only bit 4 has no
defined meaning beside it.

## Tests

`tests/submission.rs::submit_pdf_with_get_method_sends_the_document_by_post_and_says_why`.
