# 9658 — Content that did not decode exempts nothing

Status: accepted. Session 3196. Review 3171 finding R01. Clause: ISO 19005-2 and ISO 19005-4 section 6.2.2.

A resource its content stream does not reference is exempt from the rows. Where that stream's filter was refused, or its
decode stopped short, its names were read as none or as a prefix's, and every resource it held was exempt.

**An owner with unread content is taken as naming every entry of its dictionary.** Leaving it out of the owners, as the
finding proposed, is not enough: a dictionary two owners share is cut by the names of the owners that are listed, so the
unread one's resources would still be exempt through the other. The same holds for a form that draws with the page's
dictionary: it is taken as naming every entry of the page's.

A converter removes an unreferenced entry only where no content stream in the file names it, so one stream not read whole
leaves it nothing to remove.

"Did not decode whole" is `Damage::stops_short`. A wrong check value hands over every byte, so its names are read as they
stand.

Test: `pdf-archive`'s `reach::a_resource_of_content_that_did_not_decode_is_not_exempt`.
