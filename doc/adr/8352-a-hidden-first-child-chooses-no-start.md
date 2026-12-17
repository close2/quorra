# 8352 — A hidden first child chooses no start page

Session 3018. Status: **accepted**. Context: lifting ADR 8349's decline let one census document,
`xfa_dhl_shipment`, report its generated page one as complete — and that page drew nothing. Its
root's first subform child is `presence="hidden"` and breaks before it to a page area of its own,
so the layout started on that page area, put nothing on it (the child is hidden) and laid the form
out from the second page on. The decline had been hiding an empty page one.

## What the pages state

XFA 3.3 page 296, *Determining the start point*: "2. Else, look at the first subform child of the
root subform. If it asserts breakBefore, start with the pageArea and contentArea that satisfy its
break condition." Page 630, `presence`: `hidden` is "Participate in interaction but not layout or
rendering. The object is not displayed and does not take up space", and `inactive` takes part in
none of the three.

## Decision

A reading of the two together: **the first subform child page 296 reads is the first that takes
part in layout**. A `hidden` or `inactive` child is passed over, and its break chooses nothing,
as the layout already takes no break of a hidden subform anywhere else (it has no node in the
galley). `xfa_dhl_shipment` now starts on the page area its first shown subform names and draws
its shipment form on page one.
