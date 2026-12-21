# 9499 — A lone destination coordinate decides the display axis it maps to; a null zoom keeps the factor

Status: accepted. Session 3162. Answers review 2340's O05 and O06. Clauses: ISO 32000-2 §12.3.2.2
(Table 149), §7.7.3.3.

## O05

Table 149: "A null value for any of the parameters left, top, or zoom specifies that the current
value of that parameter shall be retained unchanged." The viewer kept the zoom *mode*, so a fit-width
window refitted a page of another size. The magnification is now read before a page turn beside the
retained corner, and a null or zero zoom under a fitting mode becomes that factor as a scale; a
stated scale is kept as stated. `a_null_zoom_keeps_the_factor_across_pages_of_two_sizes` drew the
1224-unit page at half the factor before.

## O06

Where one coordinate was decided and no current corner was read, `user_corner` filled the other
with the shown page's height as a user-space y, and applied the decided flags to display x and y even
where `/Rotate` swaps the axes. The undetermined component now stands for nothing: the display axis a
unit step of it moves is the one left alone. Through the viewer the path is not reached — its one
caller applies views after the page is placed and interpreted, so a current corner always exists —
and `a_lone_left_on_a_rotated_page_moves_only_the_axis_left_names` passes before and after; it pins
the rotated case the construction must keep.
