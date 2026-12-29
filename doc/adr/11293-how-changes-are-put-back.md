# 11293 — How changes that were not saved are put back

Status: accepted, 2026-12-29. Completes ADR 10983 points 2 and 3. Code: `viewer_host::native_window::unsaved_changes`, `viewer_host::left_unsaved::ByQuestion`.

## The question

The offer: *Put them back · Look first · Throw away*. Into which bytes, in which state, and by which way?

## Decision

1. **Only into the bytes they were made in.** A change names a place, a field or the number of an annotation, and each may be another in another file. The
   sum of the whole document decides, read on a thread. Where it differs the offer has no *Put them back* and says why.
2. **A save into the file is no such difference.** The list knows the two parts such a file has; where the sums of both hold, the document is opened again as the
   first part alone, everything is made again, and the file is told to hold what it holds. So an undo goes behind that save, as it did before the end.
3. **Each command is carried out as it was the first time**, under the level that stood then, and nothing the document asks for on the way is asked again. Put back,
   they are ordinary changes, unsaved, each with its undo.
4. **Not into a document that was changed again meanwhile.** The changes begin where the document was opened; made behind others they would be something else. The window
   says to undo those first, and the offer stays.
5. **How long ago is said and not which day**: "from 3 hours ago". A day needs the time zone, which this program reads nowhere.
6. ***Look First* is the longer text in *Notices***, which names the changes. It changes nothing and leaves the offer.

## In the windows of a locked worker

They have a card with a yes and a no, and no line. The offer is a question whose two answers say what each does, *Put Them Back* and *Not Now* (ADR 11126); a no asks a second one, whether to throw them away, so that neither answer destroys
anything unsaid. Putting back lets the worker go and starts another, and the list goes to it as a dead worker's changes do (ADR 9821): **the
protocol carries nothing new**.

These windows do not ask before they close. A close there is therefore nobody's leave to throw anything away: what is not saved is written down before the window
goes, the window says so, and it is offered at the next opening.

## Not chosen

*Putting back by itself at the opening*: what a person sees would not be what the file holds, and they had not asked. *Putting back as much as fits a changed
file*: nobody could tell which half came back.
