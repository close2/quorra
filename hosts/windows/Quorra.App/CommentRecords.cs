// The library's list of comments, copied into managed values: what is round the rows, and one row at a time
// (ADR 11422).

using System;
using System.Collections.Generic;
using System.Linq;
using Quorra.Interop;

namespace Quorra.App;

/// <summary>Rows to be replaced in the window's own list.</summary>
/// <param name="At">Where.</param>
/// <param name="Removed">How many go.</param>
/// <param name="Added">How many come.</param>
internal readonly record struct RowsMoved(int At, int Removed, int Added);

/// <summary>Rows next to each other.</summary>
/// <param name="First">The first of them.</param>
/// <param name="Many">How many.</param>
internal readonly record struct RowsRun(int First, int Many);

/// <summary>What is done to the chosen comments.</summary>
/// <param name="Button">Its button, whose number is a QUORRA_COMMENT_ACT_*.</param>
/// <param name="Colour">The colour it gives as 0xFFRRGGBB, 0 for none.</param>
internal sealed record CommentAct(BoxButton Button, uint Colour);

/// <summary>A way to go on with the search.</summary>
/// <param name="Label">What it is called.</param>
/// <param name="Text">What the search holds once it is taken.</param>
internal sealed record CommentOffer(string Label, string Text);

/// <summary>The words round the list that do not change.</summary>
internal sealed record CommentWords(string Hint, string Pin, string PinTip, string Pale, string PaleTip);

/// <summary>The list as it was read, without what its rows say.</summary>
/// <param name="Rows">How many rows there are.</param>
/// <param name="Anew">Whether they are other rows than the window had.</param>
/// <param name="Changes">What moved, in the order it is carried out.</param>
/// <param name="Chosen">The chosen rows.</param>
/// <param name="Current">The row the keyboard is on, or -1.</param>
/// <param name="Top">The row to bring to the top now, or -1.</param>
internal sealed record CommentsRead(int Rows, bool Anew, IReadOnlyList<RowsMoved> Changes,
    IReadOnlyList<RowsRun> Chosen, int Current, int Top, bool Pinned, bool Pale, string Status, string Sought,
    IReadOnlyList<CommentOffer> Offers, IReadOnlyList<CommentAct> Acts, CommentWords Words);

/// <summary>What one row says.</summary>
/// <param name="Heading">Whether it is a page's name.</param>
/// <param name="Colour">The comment's colour as 0xFFRRGGBB, 0 for none.</param>
/// <param name="Head">Who and when, or the page's name.</param>
/// <param name="Words">What the comment says.</param>
/// <param name="Marked">The words it marks.</param>
/// <param name="Said">Its states and answers.</param>
/// <param name="Spoken">All of it as a screen reader says it.</param>
internal sealed record CommentRead(bool Heading, uint Colour, string Head, string Words, string Marked,
    string Said, string Spoken);

internal sealed unsafe partial class QuorraWindow
{
    /// <summary>The list of comments is on the screen, or is no longer.</summary>
    internal void CommentsInSight(bool now) => Library.Check("quorra_window_comments_in_sight",
        Native.quorra_window_comments_in_sight(handle, now));

    /// <summary>The list as it is now; <paramref name="typing"/>, with the ways to go on with the search.</summary>
    internal CommentsRead Comments(bool typing)
    {
        nint taken = 0;
        Library.Check("quorra_window_comments_read",
            Native.quorra_window_comments_read(handle, false, typing, &taken));
        nint read = taken;
        try
        {
            nuint rows = 0, changes = 0, runs = 0, offers = 0, acts = 0;
            byte anew = 0, pinned = 0, pale = 0;
            long current = -1, top = -1;
            Library.Check("quorra_comments_shape",
                Native.quorra_comments_shape(read, &rows, &anew, &changes, &runs, &offers, &acts));
            Library.Check("quorra_comments_stands",
                Native.quorra_comments_stands(read, &current, &top, &pinned, &pale));
            string Text(uint part, nuint index = 0) => Library.ReadText("quorra_comments_text",
                (into, cap, needed) => Native.quorra_comments_text(read, part, index, into, cap, needed));
            return new CommentsRead(checked((int)rows), anew != 0, Moved(read, changes), Chosen(read, runs),
                checked((int)current), checked((int)top), pinned != 0, pale != 0,
                Text(Native.QUORRA_COMMENTS_STATUS), Text(Native.QUORRA_COMMENTS_SOUGHT),
                Enumerable.Range(0, checked((int)offers)).Select(at => new CommentOffer(
                    Text(Native.QUORRA_COMMENTS_OFFER_LABEL, (nuint)at),
                    Text(Native.QUORRA_COMMENTS_OFFER_TEXT, (nuint)at))).ToList(),
                Enumerable.Range(0, checked((int)acts)).Select(at => ActAt(read, (nuint)at, Text)).ToList(),
                new CommentWords(Text(Native.QUORRA_COMMENTS_HINT), Text(Native.QUORRA_COMMENTS_PIN),
                    Text(Native.QUORRA_COMMENTS_PIN_TIP), Text(Native.QUORRA_COMMENTS_PALE),
                    Text(Native.QUORRA_COMMENTS_PALE_TIP)));
        }
        finally
        {
            Native.quorra_comments_free(read);
        }
    }

    /// <summary>What the row at <paramref name="row"/> says, or null past the rows.</summary>
    internal CommentRead? Comment(int row)
    {
        nint taken = 0;
        int status = Native.quorra_window_comment_read(handle, checked((nuint)row), &taken);
        if (status == Native.QUORRA_OUT_OF_RANGE)
        {
            return null;
        }
        Library.Check("quorra_window_comment_read", status);
        nint read = taken;
        try
        {
            byte heading = 0;
            uint colour = 0;
            Library.Check("quorra_comment_shape", Native.quorra_comment_shape(read, &heading, null, &colour));
            string Text(uint part) => Library.ReadText("quorra_comment_text",
                (into, cap, needed) => Native.quorra_comment_text(read, part, into, cap, needed));
            return new CommentRead(heading != 0, colour, Text(Native.QUORRA_COMMENT_HEAD),
                Text(Native.QUORRA_COMMENT_WORDS), Text(Native.QUORRA_COMMENT_MARKED),
                Text(Native.QUORRA_COMMENT_SAID), Text(Native.QUORRA_COMMENT_SPOKEN));
        }
        finally
        {
            Native.quorra_comment_free(read);
        }
    }

    internal void SeekComments(string text) =>
        Library.Check("quorra_window_comments_seek", Native.quorra_window_comments_seek(handle, text));

    /// <summary>The list holds still, or goes with the page again.</summary>
    internal void PinComments(bool on) =>
        Library.Check("quorra_window_comments_pin", Native.quorra_window_comments_pin(handle, on));

    /// <summary>What the search leaves out is pale on the page, or is not.</summary>
    internal void PaleComments(bool on) =>
        Library.Check("quorra_window_comments_pale", Native.quorra_window_comments_pale(handle, on));

    /// <summary>The rows a person chose; one alone is where the page goes.</summary>
    internal void ChooseComments(IReadOnlyList<RowsRun> chosen)
    {
        var numbers = new nuint[chosen.Count * 2];
        for (int run = 0; run < chosen.Count; run++)
        {
            numbers[run * 2] = checked((nuint)chosen[run].First);
            numbers[(run * 2) + 1] = checked((nuint)chosen[run].Many);
        }
        fixed (nuint* first = numbers)
        {
            Library.Check("quorra_window_comments_choose",
                Native.quorra_window_comments_choose(handle, first, (nuint)chosen.Count));
        }
    }

    /// <summary>The keyboard goes <paramref name="by"/> comments on; the row it is on then, or -1 in a list
    /// without a comment.</summary>
    internal int StepComments(int by, bool extends)
    {
        nuint row = 0;
        int status = Native.quorra_window_comments_step(handle, by, extends, &row);
        if (status == Native.QUORRA_NO_ANSWER)
        {
            return -1;
        }
        Library.Check("quorra_window_comments_step", status);
        return checked((int)row);
    }

    /// <summary>A QUORRA_COMMENT_ACT_* done to the chosen comments.</summary>
    internal void ActOnComments(uint which) =>
        Library.Check("quorra_window_comments_act", Native.quorra_window_comments_act(handle, which));

    /// <summary>The box of the comment the keyboard is on.</summary>
    internal void OpenComment() =>
        Library.Check("quorra_window_comments_open", Native.quorra_window_comments_open(handle));

    // The outline of the comment the page has just gone to, while it is ringed.
    private float[]? CommentRing()
    {
        var ring = new float[8];
        int status;
        fixed (float* quad = ring)
        {
            status = Native.quorra_window_comment_ring(handle, quad);
        }
        if (status == Native.QUORRA_NO_ANSWER)
        {
            return null;
        }
        Library.Check("quorra_window_comment_ring", status);
        return ring;
    }

    private static List<RowsMoved> Moved(nint read, nuint count)
    {
        var all = new List<RowsMoved>(checked((int)count));
        for (nuint index = 0; index < count; index++)
        {
            nuint at = 0, removed = 0, added = 0;
            Library.Check("quorra_comments_change",
                Native.quorra_comments_change(read, index, &at, &removed, &added));
            all.Add(new RowsMoved(checked((int)at), checked((int)removed), checked((int)added)));
        }
        return all;
    }

    private static List<RowsRun> Chosen(nint read, nuint count)
    {
        var all = new List<RowsRun>(checked((int)count));
        for (nuint index = 0; index < count; index++)
        {
            nuint first = 0, many = 0;
            Library.Check("quorra_comments_chosen", Native.quorra_comments_chosen(read, index, &first, &many));
            all.Add(new RowsRun(checked((int)first), checked((int)many)));
        }
        return all;
    }

    private static CommentAct ActAt(nint read, nuint index, Func<uint, nuint, string> text)
    {
        uint which = 0, colour = 0;
        byte enabled = 0, ticks = 0, on = 0;
        Library.Check("quorra_comments_act",
            Native.quorra_comments_act(read, index, &which, &enabled, &ticks, &on, &colour));
        return new CommentAct(new BoxButton(which, text(Native.QUORRA_COMMENTS_ACT_LABEL, index),
            text(Native.QUORRA_COMMENTS_ACT_TIP, index), enabled != 0, ticks != 0 ? on != 0 : null), colour);
    }
}
