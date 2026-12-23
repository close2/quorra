# 9681 — A stop during a submission cancels the job at the printer, and a lost answer is not a failure to print

Status: accepted. Review 3170 finding C17. RFC 8011 §4.3.3; RFC 9112 §8.

## Context

A job stopped while its submission was under way was taken by the printer and printed, and the window said that nothing had
been sent. A connection lost after the whole job had gone out was reported as "nothing printed", when the printer may well
have been printing it. A person who believes either prints the job again.

## Decision

1. When the printer has answered, the job's thread asks once more whether it was stopped. If so, it sends Cancel-Job for
   the number the printer gave. The last word names the job and says whether the printer cancelled it, refused to, or gave
   no number to cancel it by.
2. A stop that comes after the answer, and before the window has read it, does nothing at the printer. The last word says
   that the job is there and prints unless it is cancelled there.
3. What the printer has outranks why the job was stopped. "Nothing was sent" is said only where nothing was.
4. A request's body notes when the last of it was read out to the connection. A failure before that is a job the printer did
   not get, since a message cut short is incomplete. A failure after it is `SubmissionError::Unanswered`, and the last
   word is that it is not known whether the queue has the job.
5. A confined worker lost once every page has crossed stops nothing: the job needs nothing more from it.

6. A window that closes the document lets go of the job. What is not yet submitted is not sent. A job whose submission is
   under way is left to print: the person asked for it and has not asked for it to be cancelled, and there would be no
   window left to say that it had been. Only the reader's stop sends Cancel-Job.

## Consequences

"Read out to the connection" is not "received". A connection that breaks with the end of the body in the system's own
buffer is reported as unknown when the printer got less than the whole. That is the safe side of the two.

Cancel-Job is sent without a `requesting-user-name`, as Print-Job is. A queue that lets only a job's owner cancel it may
refuse, and the refusal is said.
