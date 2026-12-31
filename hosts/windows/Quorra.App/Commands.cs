// The commands the menus and the buttons show, read from the library's one table (ADR 11172): no
// name, chord, place or reason is written in C#. A command is known by its row in that table.

using System;
using System.Collections.Generic;
using Quorra.Interop;

namespace Quorra.App;

/// <summary>One command as the menus show it.</summary>
/// <param name="Row">Its row in the library's table, which every call names it by.</param>
/// <param name="Heading">The heading it stands under.</param>
/// <param name="Letter">The letter that opens that heading with Alt.</param>
/// <param name="Label">Its name.</param>
/// <param name="Tip">What will happen, in one sentence.</param>
/// <param name="Submenu">The menu inside the heading's that it stands in, or empty.</param>
/// <param name="SubmenuTip">What is inside that menu.</param>
/// <param name="Chord">The keys that do the same, as a person reads them, or empty.</param>
/// <param name="Shape">Its QUORRA_MENU_LINE, _SWITCH, _WORDS, _TOOL, _HOLDS and _STEPS.</param>
internal sealed record Command(
    int Row,
    string Heading,
    char Letter,
    string Label,
    string Tip,
    string Submenu,
    string SubmenuTip,
    string Chord,
    uint Shape)
{
    /// <summary>Whether its shape has <paramref name="bit"/>.</summary>
    internal bool Is(uint bit) => (Shape & bit) != 0;
}

/// <summary>What the tools show, as quorra_window_tools_shown and quorra_window_tools_text answer it.</summary>
/// <param name="Task">The task chosen, by its place in the choice.</param>
/// <param name="Hidden">Whether the person hid the row and the bar.</param>
/// <param name="Hand">The command whose tool is in the hand with no button in sight, or -1.</param>
/// <param name="Aim">What the pointer over the page shows: 0 what is under it, 1 a cross, 2 a hand.</param>
/// <param name="SizeChosen">The size's place in the list, or -1.</param>
/// <param name="Page">The page's field.</param>
/// <param name="Of">What stands beside it.</param>
/// <param name="Size">The size's field.</param>
internal sealed record ToolsShown(
    int Task, bool Hidden, int Hand, uint Aim, int SizeChosen, string Page, string Of, string Size);

/// <summary>The library's table and its lists, which no window changes.</summary>
internal static unsafe class CommandTable
{
    /// <summary>Every command, heading by heading in the order the menus show them.</summary>
    internal static IReadOnlyList<Command> Read()
    {
        int count = checked((int)Native.quorra_menu_count());
        var commands = new List<Command>(count);
        for (int row = 0; row < count; row++)
        {
            uint letter = 0;
            uint shape = 0;
            Library.Check("quorra_menu_entry", Native.quorra_menu_entry((nuint)row, &letter, &shape));
            commands.Add(new Command(
                row,
                Text(row, Native.QUORRA_MENU_HEADING),
                checked((char)letter),
                Text(row, Native.QUORRA_MENU_LABEL),
                Text(row, Native.QUORRA_MENU_TIP),
                Text(row, Native.QUORRA_MENU_SUBMENU),
                Text(row, Native.QUORRA_MENU_SUBMENU_TIP),
                Text(row, Native.QUORRA_MENU_CHORD),
                shape));
        }
        return commands;
    }

    /// <summary>A command's picture as path data in a square of 20, or empty where it has none.</summary>
    internal static string Picture(int row) => Text(row, Native.QUORRA_MENU_PICTURE);

    /// <summary>Another part of a row the ribbon draws, a QUORRA_MENU_LARGE_PICTURE to _SUBMENU_LINES.</summary>
    internal static string Part(int row, uint part) => Text(row, part);

    /// <summary>What stands in a QUORRA_TOOLS_* list of <paramref name="task"/>: each place's
    /// QUORRA_PLACE_* and the row it is about.</summary>
    internal static IReadOnlyList<Standing> Places(uint list, int task)
    {
        nuint count = 0;
        Library.Check("quorra_tools_count", Native.quorra_tools_count(list, checked((uint)task), &count));
        var places = new List<Standing>(checked((int)count));
        for (nuint index = 0; index < count; index++)
        {
            uint kind = 0;
            nuint row = 0;
            Library.Check("quorra_tools_place",
                Native.quorra_tools_place(list, checked((uint)task), index, &kind, &row));
            places.Add(new Standing(kind, checked((int)row)));
        }
        return places;
    }

    /// <summary>Which places of a list stay in sight in <paramref name="room"/>.</summary>
    internal static bool[] Fit(uint list, int task, int[] widths, int room, int more)
    {
        var shown = new byte[widths.Length];
        fixed (int* wide = widths)
        fixed (byte* into = shown)
        {
            // An empty list has no array to point at, and nothing to fit.
            if (widths.Length > 0)
            {
                Library.Check("quorra_tools_fit", Native.quorra_tools_fit(
                    list, checked((uint)task), wide, (nuint)widths.Length, room, more, into));
            }
        }
        return Array.ConvertAll(shown, one => one != 0);
    }

    /// <summary>One of the words no window changes, a QUORRA_TOOLS_TEXT_*.</summary>
    internal static string Word(uint part) => Library.ReadText("quorra_tools_text",
        (into, cap, needed) => Native.quorra_tools_text(part, 0, into, cap, needed));

    /// <summary>A list of such words, whose end is QUORRA_OUT_OF_RANGE.</summary>
    internal static IReadOnlyList<string> Words(uint part)
    {
        var words = new List<string>();
        for (nuint index = 0; ; index++)
        {
            nuint needed = 0;
            if (Native.quorra_tools_text(part, index, null, 0, &needed) == Native.QUORRA_OUT_OF_RANGE)
            {
                return words;
            }
            nuint at = index;
            words.Add(Library.ReadText("quorra_tools_text",
                (into, cap, size) => Native.quorra_tools_text(part, at, into, cap, size)));
        }
    }

    /// <summary>The notices this program is distributed under.</summary>
    internal static string Notices() => Library.ReadText("quorra_notices", Native.quorra_notices);

    private static string Text(int row, uint part) => Library.ReadText("quorra_menu_text",
        (into, cap, needed) => Native.quorra_menu_text((nuint)row, part, into, cap, needed));
}

internal sealed unsafe partial class QuorraWindow
{
    // The handle, or null for a window that shows no document yet, which the menus' calls take.
    internal static nint HandleOf(QuorraWindow? window) => window?.handle ?? 0;

    /// <summary>What each command shows now, its QUORRA_MENU_DIMMED, _TICKED and _LIT by its row.</summary>
    internal static byte[] CommandStates(QuorraWindow? window)
    {
        nint handle = HandleOf(window);
        nuint needed = 0;
        int sized = Native.quorra_window_menu_states(handle, null, 0, &needed);
        if (sized != Native.QUORRA_BUFFER_TOO_SMALL)
        {
            Library.Check("quorra_window_menu_states", sized);
        }
        var states = new byte[checked((int)needed)];
        fixed (byte* into = states)
        {
            Library.Check("quorra_window_menu_states",
                Native.quorra_window_menu_states(handle, into, needed, &needed));
        }
        return states;
    }

    /// <summary>Why a command can do nothing now, or null where it can.</summary>
    internal static string? WhyNot(QuorraWindow? window, int row)
    {
        nint handle = HandleOf(window);
        return Library.ReadTextOrNone("quorra_window_menu_reason",
            (into, cap, needed) => Native.quorra_window_menu_reason(handle, (nuint)row, into, cap, needed));
    }

    /// <summary>One of a command's words as it is now, a QUORRA_MENU_*: undo and redo say what they would
    /// do.</summary>
    internal static string WordsNow(QuorraWindow? window, int row, uint part)
    {
        nint handle = HandleOf(window);
        return Library.ReadText("quorra_window_menu_text",
            (into, cap, needed) => Native.quorra_window_menu_text(handle, (nuint)row, part, into, cap, needed));
    }

    /// <summary>A command chosen, and what of it only this window can do; null where there is no
    /// document and it needs one.</summary>
    internal static uint? Choose(QuorraWindow? window, int row, out float by)
    {
        uint act = 0;
        float distance = 0;
        int status = Native.quorra_window_menu_choose(HandleOf(window), (nuint)row, &act, &distance);
        by = distance;
        if (status == Native.QUORRA_NO_ANSWER)
        {
            return null;
        }
        Library.Check("quorra_window_menu_choose", status);
        return act;
    }

    /// <summary>A key pressed with what is held, and what of it only this window can do; null where
    /// the library leaves the press to Windows.</summary>
    internal static uint? Press(QuorraWindow? window, uint key, bool shift, bool command, bool alt, out float by)
    {
        uint act = 0;
        float distance = 0;
        byte taken = 0;
        Library.Check("quorra_window_press_held", Native.quorra_window_press_held(
            HandleOf(window), key, shift, command, alt, &act, &distance, &taken));
        by = distance;
        return taken != 0 ? act : null;
    }

    /// <summary>The document that was <paramref name="shown"/> written with its edits as another file.</summary>
    internal void SaveCopy(ulong shown, string? path) =>
        Library.Check("quorra_window_save_copy", Native.quorra_window_save_copy(handle, shown, path));

    /// <summary>The file name a dialogue starts with for that copy.</summary>
    internal string CopyName() => Library.ReadText("quorra_window_copy_name",
        (into, cap, needed) => Native.quorra_window_copy_name(handle, into, cap, needed));

    /// <summary>The find bar's words as they are typed: marked on the page shown, and no search begun.</summary>
    internal void FindWords(string needle) =>
        Library.Check("quorra_window_find_words", Native.quorra_window_find_words(handle, needle));

    /// <summary>The next occurrence in the document, or the one before.</summary>
    internal void Find(string needle, bool backward) =>
        Library.Check("quorra_window_find", Native.quorra_window_find(handle, needle, backward));

    /// <summary>The search ended and its marks gone.</summary>
    internal void FindStop() =>
        Library.Check("quorra_window_find_stop", Native.quorra_window_find_stop(handle));

    /// <summary>How many places hold the words, and which of them is marked.</summary>
    internal string FindStanding() => Library.ReadText("quorra_window_find_standing",
        (into, cap, needed) => Native.quorra_window_find_standing(handle, into, cap, needed));

    /// <summary>What the tools show, where that is another thing than when this was last asked; else null.</summary>
    internal ToolsShown? ToolsMoved(bool panel)
    {
        byte moved = 0;
        Library.Check("quorra_window_tools_moved", Native.quorra_window_tools_moved(handle, panel, &moved));
        if (moved == 0)
        {
            return null;
        }
        quorra_window_tools shown = default;
        Library.Check("quorra_window_tools_shown", Native.quorra_window_tools_shown(handle, &shown));
        return new ToolsShown(
            checked((int)shown.task), shown.hidden != 0, shown.hand, shown.aim, shown.size,
            FieldText(Native.QUORRA_FIELD_PAGE), FieldText(Native.QUORRA_FIELD_OF),
            FieldText(Native.QUORRA_FIELD_SIZE));
    }

    /// <summary>Why what was typed last into the page's or the size's field meant nothing.</summary>
    internal string FieldRefused() => FieldText(Native.QUORRA_FIELD_REFUSED);

    private string FieldText(uint field) => Library.ReadText("quorra_window_tools_text",
        (into, cap, needed) => Native.quorra_window_tools_text(handle, field, into, cap, needed));

    /// <summary>A task chosen, whose bar stands beneath the row from now on.</summary>
    internal void ChooseTask(int task) =>
        Library.Check("quorra_window_choose_task", Native.quorra_window_choose_task(handle, checked((uint)task)));

    /// <summary>A page typed; false where there is none such, which <see cref="FieldRefused"/> explains.</summary>
    internal bool TypePage(string typed) =>
        Meant("quorra_window_type_page", Native.quorra_window_type_page(handle, typed));

    /// <summary>A size typed or chosen, answered as <see cref="TypePage"/> is.</summary>
    internal bool TypeSize(string typed) =>
        Meant("quorra_window_type_size", Native.quorra_window_type_size(handle, typed));

    private static bool Meant(string entryPoint, int status)
    {
        if (status == Native.QUORRA_NO_ANSWER)
        {
            return false;
        }
        Library.Check(entryPoint, status);
        return true;
    }

    /// <summary>A command's tool taken up to stay in the hand after each use.</summary>
    internal void KeepTool(int row) =>
        Library.Check("quorra_window_keep_tool", Native.quorra_window_keep_tool(handle, (nuint)row));

    /// <summary>Whatever tool is in the hand put down.</summary>
    internal void PutToolDown() =>
        Library.Check("quorra_window_put_tool_down", Native.quorra_window_put_tool_down(handle));
}
