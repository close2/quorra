// The ribbon as the library lays it out (ADR 11204): its tabs, their groups, its letters and what gives
// way in a narrow window. No name, order or size of a group is written in C#.

using System;
using System.Collections.Generic;
using Quorra.Interop;

namespace Quorra.App;

/// <summary>What stands at one place of a list: a QUORRA_PLACE_* and the row it is about.</summary>
internal readonly record struct Standing(uint Kind, int Row)
{
    /// <summary>Whether it is a command's button or one that opens a submenu.</summary>
    internal bool IsCommand => Kind is Native.QUORRA_PLACE_COMMAND or Native.QUORRA_PLACE_MENU;
}

/// <summary>One tab of the ribbon.</summary>
/// <param name="Name">What it is called.</param>
/// <param name="Means">What it shows, in one sentence.</param>
/// <param name="Letters">The letters that open it with Alt, the one to be shown first.</param>
internal sealed record TabWords(string Name, string Means, string Letters);

/// <summary>One group of a tab.</summary>
/// <param name="Name">What it is called.</param>
/// <param name="Lines">The same on the one or two lines it has beneath a large picture.</param>
/// <param name="Large">What has a large picture.</param>
/// <param name="Small">What has a small one, three to a column.</param>
/// <param name="Behind">What its name opens.</param>
/// <param name="Whole">All of it, as one menu.</param>
internal sealed record RibbonGroup(
    string Name,
    string Lines,
    IReadOnlyList<Standing> Large,
    IReadOnlyList<Standing> Small,
    IReadOnlyList<Standing> Behind,
    IReadOnlyList<Standing> Whole);

/// <summary>What a letter reaches: a QUORRA_REACH_* and the row, or the group's place.</summary>
internal readonly record struct Reached(string Letter, uint Reach, int About);

/// <summary>The library's ribbon, which no window changes.</summary>
internal static unsafe class RibbonTable
{
    /// <summary>The tabs, in their order.</summary>
    internal static IReadOnlyList<TabWords> Tabs()
    {
        var tabs = new List<TabWords>();
        for (uint tab = 0; Text(Native.QUORRA_RIBBON_TEXT_TAB_NAME, tab, 0) is string name; tab++)
        {
            tabs.Add(new TabWords(
                name,
                Word(Native.QUORRA_RIBBON_TEXT_TAB_MEANS, tab),
                Word(Native.QUORRA_RIBBON_TEXT_TAB_LETTERS, tab)));
        }
        return tabs;
    }

    /// <summary>The button of the *File* menu, in the words a tab has.</summary>
    internal static TabWords File() => new(
        Word(Native.QUORRA_RIBBON_TEXT_FILE_NAME, 0),
        Word(Native.QUORRA_RIBBON_TEXT_FILE_MEANS, 0),
        Word(Native.QUORRA_RIBBON_TEXT_FILE_LETTERS, 0));

    /// <summary>The groups of a tab, from the start of the line to its end.</summary>
    internal static IReadOnlyList<RibbonGroup> Groups(int tab)
    {
        uint of = checked((uint)tab);
        var groups = new List<RibbonGroup>();
        for (nuint group = 0; Text(Native.QUORRA_RIBBON_TEXT_GROUP_NAME, of, group) is string name; group++)
        {
            groups.Add(new RibbonGroup(
                name,
                Text(Native.QUORRA_RIBBON_TEXT_GROUP_LINES, of, group) ?? name,
                Places(Native.QUORRA_RIBBON_LARGE, of, group),
                Places(Native.QUORRA_RIBBON_SMALL, of, group),
                Places(Native.QUORRA_RIBBON_BEHIND, of, group),
                Places(Native.QUORRA_RIBBON_WHOLE, of, group)));
        }
        return groups;
    }

    /// <summary>The line of tabs, or what its *File* opens: a QUORRA_RIBBON_* that is of no group.</summary>
    internal static IReadOnlyList<Standing> Places(uint list) => Places(list, 0, 0);

    /// <summary>The letters of a tab, each with what it reaches.</summary>
    internal static IReadOnlyList<Reached> Letters(int tab)
    {
        var letters = new List<Reached>();
        for (nuint index = 0; ; index++)
        {
            uint letter = 0;
            uint reach = 0;
            nuint about = 0;
            int status = Native.quorra_ribbon_letter(checked((uint)tab), index, &letter, &reach, &about);
            if (status == Native.QUORRA_OUT_OF_RANGE)
            {
                return letters;
            }
            Library.Check("quorra_ribbon_letter", status);
            letters.Add(new Reached(((char)letter).ToString(), reach, checked((int)about)));
        }
    }

    /// <summary>The QUORRA_SHAPE_* of each group in <paramref name="room"/>, for its three widths.</summary>
    internal static byte[] Fit(IReadOnlyList<(int Large, int Small, int One)> groups, int room, int more)
    {
        var shapes = new byte[groups.Count];
        if (groups.Count == 0)
        {
            return shapes;
        }
        var widths = new int[3 * groups.Count];
        for (int at = 0; at < groups.Count; at++)
        {
            (widths[3 * at], widths[3 * at + 1], widths[3 * at + 2]) = groups[at];
        }
        fixed (int* wide = widths)
        fixed (byte* into = shapes)
        {
            Library.Check("quorra_ribbon_fit",
                Native.quorra_ribbon_fit(wide, (nuint)groups.Count, room, more, into));
        }
        return shapes;
    }

    /// <summary>Which places of the line stay in <paramref name="room"/>, and whether the tabs are one
    /// button, <paramref name="oneTab"/> wide.</summary>
    internal static (bool OneTab, bool[] Stays) FitLine(int[] widths, int oneTab, int room)
    {
        var stays = new byte[widths.Length];
        byte one = 0;
        fixed (int* wide = widths)
        fixed (byte* into = stays)
        {
            Library.Check("quorra_ribbon_fit_line", Native.quorra_ribbon_fit_line(
                wide, (nuint)widths.Length, oneTab, room, &one, into));
        }
        return (one != 0, Array.ConvertAll(stays, stay => stay != 0));
    }

    private static List<Standing> Places(uint list, uint tab, nuint group)
    {
        nuint count = 0;
        Library.Check("quorra_ribbon_count", Native.quorra_ribbon_count(list, tab, group, &count));
        var places = new List<Standing>(checked((int)count));
        for (nuint index = 0; index < count; index++)
        {
            uint kind = 0;
            nuint row = 0;
            Library.Check("quorra_ribbon_place",
                Native.quorra_ribbon_place(list, tab, group, index, &kind, &row));
            places.Add(new Standing(kind, checked((int)row)));
        }
        return places;
    }

    private static string Word(uint part, uint tab) => Text(part, tab, 0) ?? string.Empty;

    private static string? Text(uint part, uint tab, nuint group) => Library.ReadTextUntilTheEnd(
        "quorra_ribbon_text",
        (into, cap, needed) => Native.quorra_ribbon_text(part, tab, group, into, cap, needed));
}

internal sealed unsafe partial class QuorraWindow
{
    /// <summary>Which form the tools have and how the ribbon stands; for no window, how one without a
    /// document begins.</summary>
    internal static quorra_ribbon Ribbon(QuorraWindow? window)
    {
        quorra_ribbon stands = default;
        Library.Check("quorra_window_ribbon", Native.quorra_window_ribbon(HandleOf(window), &stands));
        return stands;
    }

    /// <summary>The ribbon takes a QUORRA_STEP_*: the window's own, or for no window the one that
    /// stands as <paramref name="stands"/>.</summary>
    internal static quorra_ribbon RibbonStep(QuorraWindow? window, quorra_ribbon stands, uint step, int tab)
    {
        Library.Check("quorra_window_ribbon_step",
            Native.quorra_window_ribbon_step(HandleOf(window), &stands, step, checked((uint)tab)));
        return stands;
    }
}
