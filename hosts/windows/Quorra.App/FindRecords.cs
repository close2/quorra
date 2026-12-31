// The library's list of finds, copied into managed values: the switches, what is round the rows, and one row at
// a time (ADR 11513).

using System.Collections.Generic;
using Quorra.Interop;

namespace Quorra.App;

/// <summary>How strictly the words in the find bar are read.</summary>
internal readonly record struct FindSwitches(bool WholeWords, bool SameCapitals);

/// <summary>The list of finds as it was read, without what its rows say.</summary>
/// <param name="Rows">How many rows there are.</param>
/// <param name="Anew">Whether they are other rows than the window had.</param>
/// <param name="Changes">What moved, in the order it is carried out.</param>
/// <param name="Current">The row of the find a person is on, or -1.</param>
/// <param name="Top">The row to bring into sight now, or -1.</param>
/// <param name="Status">How many places there are, and how far the reading is.</param>
/// <param name="LastLine">What could not be searched, or empty.</param>
internal sealed record FindsRead(int Rows, bool Anew, IReadOnlyList<RowsMoved> Changes, int Current, int Top,
    string Status, string LastLine);

/// <summary>What one row says: a page's name in <paramref name="Before"/>, or a find among its words.</summary>
/// <param name="Heading">Whether it is a page's name.</param>
/// <param name="Before">The words before the find.</param>
/// <param name="Found">The find.</param>
/// <param name="After">The words after it.</param>
/// <param name="Spoken">All of it as a screen reader says it.</param>
internal sealed record FindRead(bool Heading, string Before, string Found, string After, string Spoken);

internal sealed unsafe partial class QuorraWindow
{
    /// <summary>A name or a tip of the find bar's, <paramref name="part"/> a QUORRA_FIND_BAR_*.</summary>
    internal static string FindBarText(uint part) => Library.ReadText("quorra_find_bar_text",
        (into, cap, needed) => Native.quorra_find_bar_text(part, into, cap, needed));

    /// <summary>The two switches of the find bar, which count for every document of the window.</summary>
    internal FindSwitches FindSwitches
    {
        get
        {
            byte whole = 0, same = 0;
            Library.Check("quorra_window_find_switches", Native.quorra_window_find_switches(handle, &whole, &same));
            return new FindSwitches(whole != 0, same != 0);
        }
        set => Library.Check("quorra_window_find_switch",
            Native.quorra_window_find_switch(handle, value.WholeWords, value.SameCapitals));
    }

    /// <summary>The list of finds is on the screen, or is no longer.</summary>
    internal void FindsInSight(bool now) => Library.Check("quorra_window_finds_in_sight",
        Native.quorra_window_finds_in_sight(handle, now));

    /// <summary>The list as it is now.</summary>
    internal FindsRead Finds()
    {
        nint taken = 0;
        Library.Check("quorra_window_finds_read", Native.quorra_window_finds_read(handle, false, &taken));
        nint read = taken;
        try
        {
            nuint rows = 0, changes = 0;
            byte anew = 0;
            long current = -1, top = -1;
            Library.Check("quorra_finds_shape",
                Native.quorra_finds_shape(read, &rows, &anew, &changes, &current, &top));
            var moved = new List<RowsMoved>(checked((int)changes));
            for (nuint index = 0; index < changes; index++)
            {
                nuint at = 0, removed = 0, added = 0;
                Library.Check("quorra_finds_change",
                    Native.quorra_finds_change(read, index, &at, &removed, &added));
                moved.Add(new RowsMoved(checked((int)at), checked((int)removed), checked((int)added)));
            }
            string Text(uint part) => Library.ReadText("quorra_finds_text",
                (into, cap, needed) => Native.quorra_finds_text(read, part, into, cap, needed));
            return new FindsRead(checked((int)rows), anew != 0, moved, checked((int)current), checked((int)top),
                Text(Native.QUORRA_FINDS_STATUS), Text(Native.QUORRA_FINDS_LAST_LINE));
        }
        finally
        {
            Native.quorra_finds_free(read);
        }
    }

    /// <summary>What the row at <paramref name="row"/> says, or null past the rows.</summary>
    internal FindRead? FindAt(int row)
    {
        nint taken = 0;
        int status = Native.quorra_window_find_read(handle, checked((nuint)row), &taken);
        if (status == Native.QUORRA_OUT_OF_RANGE)
        {
            return null;
        }
        Library.Check("quorra_window_find_read", status);
        nint read = taken;
        try
        {
            byte heading = 0;
            Library.Check("quorra_find_shape", Native.quorra_find_shape(read, &heading));
            string Text(uint part) => Library.ReadText("quorra_find_text",
                (into, cap, needed) => Native.quorra_find_text(read, part, into, cap, needed));
            return new FindRead(heading != 0, Text(Native.QUORRA_FIND_BEFORE), Text(Native.QUORRA_FIND_FOUND),
                Text(Native.QUORRA_FIND_AFTER), Text(Native.QUORRA_FIND_SPOKEN));
        }
        finally
        {
            Native.quorra_find_free(read);
        }
    }

    /// <summary>The page goes to the find in this row and marks it.</summary>
    internal void ChooseFind(int row) => Library.Check("quorra_window_finds_choose",
        Native.quorra_window_finds_choose(handle, checked((nuint)row)));

    /// <summary>The keyboard goes <paramref name="by"/> finds on and the page with it; the row it is on then, or
    /// -1 in a list without a find.</summary>
    internal int StepFinds(int by)
    {
        nuint row = 0;
        int status = Native.quorra_window_finds_step(handle, by, &row);
        if (status == Native.QUORRA_NO_ANSWER)
        {
            return -1;
        }
        Library.Check("quorra_window_finds_step", status);
        return checked((int)row);
    }
}
