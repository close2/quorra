# 8757 — An auto-sized list box shows fewer options rather than smaller ones

Session 3070. Status: **accepted**. Context: review 2332's M06; `variable_text::auto_size`'s
argument about Table 234's `/TI`; ISO 32000-2 §12.7.4.3, §12.7.5.4.

§12.7.4.3: "A zero value for size means that the font shall be auto-sized : its size shall be
computed as an implementation dependent function." This tree's function is the largest size at which
what is laid out fits the box, and for a list box what is laid out is every option from `/TI` on. That
is right for a short list (six labels in a 120-point box) and wrong for a long one: sixty options in a
100-point box were set at 1.64 points, which draws rules rather than a list.

**The choice.** A list box is never sized below `LIST_BOX_FLOOR`, six points, by the number of its
rows. Where every row fits only below the floor, the size is the largest at which every option's width
and one row's height fit, capped at the floor; rows past the box's foot fall outside the clip the
appearance opens, which is §12.7.5.4's scrolling list showing the options from `/TI` that fit. The
widths still bind, so a box too narrow for its longest option at six points is sized by its width, as
every other shape is. Six is half the conventional twelve-point body size; the clause states no number,
so this one is a choice, not a reading, and is said so where it is defined.

**Why not twelve.** A twelve-point floor would also move short lists in short boxes (two options in a
20-point box fit at 9.2 points and would be cut to one row), which the old rule already drew well; six
reaches only the lists the finding names.

Test: `an_auto_sized_list_box_of_many_options_stays_readable` (a row 1.64 points tall before, about 5.5
after, first row still `/TI`'s); `auto_sizing_a_list_box_fits_the_options_the_top_index_shows` is
unchanged and passes.
