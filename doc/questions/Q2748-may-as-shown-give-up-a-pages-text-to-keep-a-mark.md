# Q2748 — May `as-shown` give up a page's text to keep a mark, and must it refuse at 2a?

Asked by round 3246. **Nothing waits on this**: both cases below are built as recommended.

## The situation

PDF/A does not allow a sound, movie or 3D annotation. The converter removes it and keeps what the window drew of it: on
the page, or on an extra page. In a few files neither works, for example where the drawing itself contains something
PDF/A forbids. The profile `as-shown` promises that nothing the window showed is lost. You said that refusing a
document is the worst outcome.

**Case 1, at 2b and 4.** The page can be archived as a picture. The mark is then where the window had it, and the page can
no longer be searched or copied. Before this round `as-shown` refused the document.

**Case 2, at 2a, in a tagged document.** 2a asks for text and for a structure that describes everything, so neither a
picture nor an extra page is allowed (your answer A1011). The mark can only be dropped, or the document refused.
Before this round `as-shown` refused. `at-least-a-scan` drops the mark and names it in the report.

## The question

1. **Keep both as they are now**: the picture in case 1, the refusal in case 2. Someone who wants the document at 2a
   takes `at-least-a-scan`, or `as-shown` at 2b.
2. Refuse in both cases. `as-shown` then never loses text, and more documents fail.
3. The picture in case 1, and in case 2 drop the mark and name it. No document fails here, and `as-shown` no longer keeps its
   promise at 2a.

Recommended: 1. The window's picture is kept wherever the target allows it, and `as-shown` drops nothing you saw.
