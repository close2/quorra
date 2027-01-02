// Native panel handles are borrowed only while their rows are copied into managed values.
using System;
using System.Collections.Generic;
using Quorra.Interop;

namespace Quorra.App;

/// <summary>A panel row with its hierarchy and the action the library assigns to it.</summary>
/// <param name="Heading">Whether it is the name of the rows after it.</param>
/// <param name="Change">What a row of What I Changed is about.</param>
/// <param name="Folds">Whether rows stand beneath it.</param>
internal sealed record PanelRow(string Title, string Detail, uint Depth, bool Expanded,
    uint Kind, uint Number, ushort Generation, bool On, bool Locked, string? Name,
    bool Heading = false, PastChange? Change = null, bool Folds = false);

/// <summary>What a row of What I Changed is about, by which it is found again in a list read anew.</summary>
/// <param name="Edits">The first half of the change's name.</param>
/// <param name="Acts">The other half.</param>
/// <param name="Stands">Its QUORRA_STANDS_*.</param>
/// <param name="Saved">Whether it is the point of a save.</param>
/// <param name="Pictured">Whether it has room for a small picture of its place.</param>
internal sealed record PastChange(uint Edits, uint Acts, uint Stands, bool Saved, bool Pictured)
{
    /// <summary>Whether <paramref name="other"/> is about the same, however it stands.</summary>
    internal bool IsAbout(PastChange? other) =>
        other is not null && (other.Edits, other.Acts, other.Saved) == (Edits, Acts, Saved);
}

/// <summary>A producer-supplied thumbnail, in straight RGBA before the window converts its copy.</summary>
internal sealed record Thumbnail(uint Width, uint Height, byte[] Pixels, uint Departures);

internal sealed unsafe partial class QuorraWindow
{
    internal static List<string> PanelLabels()
    {
        var labels = new List<string>();
        for (uint tab = 0; tab < Native.QUORRA_TAB_COUNT; tab++)
        {
            uint at = tab;
            labels.Add(Library.ReadText("quorra_tab_label",
                (into, cap, needed) => Native.quorra_tab_label(at, into, cap, needed)));
        }
        return labels;
    }

    /// <summary>Why the list of <paramref name="tab"/> is empty, or null where it is not, or is not known
    /// to be yet.</summary>
    internal string? PanelEmpty(uint tab) => Library.ReadTextOrNone("quorra_window_panel_empty",
        (into, cap, needed) => Native.quorra_window_panel_empty(handle, tab, into, cap, needed));

    internal int PageCount
    {
        get
        {
            nuint count = 0;
            Library.CheckStillThere("quorra_window_page_count", Native.quorra_window_page_count(handle, &count));
            return checked((int)count);
        }
    }

    /// <summary>§12.4.2's label of a page, or its number where the document states none, as most do.</summary>
    internal string PageLabel(int page) => Library.ReadTextOrNone("quorra_window_page_label",
        (into, cap, needed) => Native.quorra_window_page_label(handle, checked((nuint)page), into, cap, needed))
        ?? (page + 1).ToString(System.Globalization.CultureInfo.CurrentCulture);

    internal void GoToPage(int page) => Library.CheckStillThere("quorra_window_go_to_page",
        Native.quorra_window_go_to_page(handle, checked((nuint)page)));

    internal void SetGroup(PanelRow row, bool on) => Library.Check("quorra_window_set_group",
        Native.quorra_window_set_group(handle, row.Number, row.Generation, on));

    internal void Extract(string name) => Library.Check("quorra_window_extract", Native.quorra_window_extract(handle, name));

    /// <summary>The list of what was changed is on the screen, or is no longer.</summary>
    internal void ChangesInSight(bool now) => Library.Check("quorra_window_changes_in_sight",
        Native.quorra_window_changes_in_sight(handle, now));

    /// <summary>The list of files is on the screen, or is no longer: every file the document carries is looked for.</summary>
    internal void FilesInSight(bool now) => Library.Check("quorra_window_files_in_sight",
        Native.quorra_window_files_in_sight(handle, now));

    /// <summary>The lines of the list of what was changed in sight, from the top. Whether another small picture is there than
    /// was, and after how many milliseconds to say so again, 0 for not at all.</summary>
    internal (bool Changed, uint Again) StepsInSight(IReadOnlyList<PastChange> lines, double scale)
    {
        uint[] edits = new uint[lines.Count], acts = new uint[lines.Count];
        for (int at = 0; at < lines.Count; at++) (edits[at], acts[at]) = (lines[at].Edits, lines[at].Acts);
        byte changed = 0;
        uint again = 0;
        fixed (uint* first = edits, second = acts)
            Library.CheckStillThere("quorra_window_steps_in_sight", Native.quorra_window_steps_in_sight(handle,
                first, second, (nuint)lines.Count, (float)scale, &changed, &again));
        return (changed != 0, again);
    }

    /// <summary>The small picture beside one line, or null while there is none.</summary>
    internal Thumbnail? StepPicture(PastChange line)
    {
        nint taken = 0;
        int status = Native.quorra_window_step_picture(handle, line.Edits, line.Acts, &taken);
        if (status == Native.QUORRA_NO_ANSWER) return null;
        Library.Check("quorra_window_step_picture", status);
        return Taken(taken);
    }

    /// <summary>A row of that list acted on.</summary>
    internal void ActOnAChange(PanelRow row) => Library.Check("quorra_window_change",
        Native.quorra_window_change(handle, row.Kind, row.Change?.Edits ?? 0, row.Change?.Acts ?? 0));

    /// <summary>A row of About acted on, with what was <paramref name="typed"/> into a field. False where the
    /// list has another row at <paramref name="place"/> by now, and nothing was done.</summary>
    internal bool ActOnAbout(PanelRow row, int place, string? typed)
    {
        nint panel = 0;
        int status = Native.quorra_window_properties_read(handle, &panel);
        if (status == Native.QUORRA_NO_ANSWER) return false;
        Library.Check("quorra_window_properties_read", status);
        try
        {
            if (place < 0 || (nuint)place >= Native.quorra_panel_len(panel)
                || RowAt(panel, (nuint)place) != row with { Folds = false }) return false;
            Library.Check("quorra_window_panel_act",
                Native.quorra_window_panel_act(handle, panel, (nuint)place, typed));
            return true;
        }
        finally { Native.quorra_panel_free(panel); }
    }

    private static PastChange? ChangeOf(nint panel, nuint row)
    {
        uint edits = 0, acts = 0, stands = 0;
        byte saved = 0;
        int status = Native.quorra_panel_change(panel, row, &edits, &acts, &stands, &saved);
        if (status == Native.QUORRA_NO_ANSWER) return null;
        Library.Check("quorra_panel_change", status);
        byte pictured = 0;
        Library.Check("quorra_panel_pictured", Native.quorra_panel_pictured(panel, row, &pictured));
        return new PastChange(edits, acts, stands, saved != 0, pictured != 0);
    }

    /// <summary>The rows of a list, each saying whether others stand beneath it.</summary>
    internal List<PanelRow> Panel(uint tab)
    {
        List<PanelRow> rows = PanelAsRead(tab);
        for (int index = 0; index + 1 < rows.Count; index++)
        {
            if (rows[index + 1].Depth > rows[index].Depth) rows[index] = rows[index] with { Folds = true };
        }
        return rows;
    }

    private List<PanelRow> PanelAsRead(uint tab)
    {
        if (tab == Native.QUORRA_TAB_CONTENTS) return Outline();
        nint taken = 0;
        int status = tab switch
        {
            Native.QUORRA_TAB_LAYERS => Native.quorra_window_layers_read(handle, &taken),
            Native.QUORRA_TAB_FILES => Native.quorra_window_attachments_read(handle, &taken),
            Native.QUORRA_TAB_ARTICLES => Native.quorra_window_articles_read(handle, &taken),
            Native.QUORRA_TAB_DOCUMENT => Native.quorra_window_properties_read(handle, &taken),
            _ => throw new QuorraException($"unknown panel {tab}")
        };
        // No answer means this document has no rows for the selected optional panel.
        if (status == Native.QUORRA_NO_ANSWER) return new List<PanelRow>();
        Library.Check("quorra_window_panel_read", status);
        nint panel = taken;
        try
        {
            var rows = new List<PanelRow>();
            for (nuint index = 0; index < Native.quorra_panel_len(panel); index++) rows.Add(RowAt(panel, index));
            return rows;
        }
        finally { Native.quorra_panel_free(panel); }
    }

    private static PanelRow RowAt(nint panel, nuint at)
    {
        uint depth = 0, kind = 0, number = 0;
        ushort generation = 0;
        byte expanded = 0, on = 0, locked = 0, heading = 0;
        Library.Check("quorra_panel_heading", Native.quorra_panel_heading(panel, at, &heading));
        Library.Check("quorra_panel_depth", Native.quorra_panel_depth(panel, at, &depth, &expanded));
        Library.Check("quorra_panel_action", Native.quorra_panel_action(panel, at, &kind, &number,
            &generation, &on, &locked));
        string title = Library.ReadText("quorra_panel_text",
            (into, cap, needed) => Native.quorra_panel_text(panel, at, 0, into, cap, needed));
        string detail = Library.ReadTextOrNone("quorra_panel_text",
            (into, cap, needed) => Native.quorra_panel_text(panel, at, 1, into, cap, needed)) ?? string.Empty;
        string? name = kind is Native.QUORRA_ROW_EXTRACT or Native.QUORRA_ROW_TYPE ? Library.ReadText("quorra_panel_name",
            (into, cap, needed) => Native.quorra_panel_name(panel, at, into, cap, needed)) : null;
        return new PanelRow(title, detail, depth, expanded != 0, kind, number, generation,
            on != 0, locked != 0, name, heading != 0, ChangeOf(panel, at));
    }

    private List<PanelRow> Outline()
    {
        nint taken = 0;
        int status = Native.quorra_window_outline_read(handle, &taken);
        if (status == Native.QUORRA_NO_ANSWER) return new List<PanelRow>();
        Library.Check("quorra_window_outline_read", status);
        nint outline = taken;
        try
        {
            var rows = new List<PanelRow>();
            for (nuint index = 0; index < Native.quorra_outline_len(outline); index++)
            {
                nuint at = index;
                uint depth = 0, number = 0;
                ushort generation = 0;
                byte expanded = 0;
                Library.Check("quorra_outline_depth", Native.quorra_outline_depth(outline, at, &depth, &expanded));
                Library.Check("quorra_outline_object", Native.quorra_outline_object(outline, at, &number, &generation));
                string title = Library.ReadText("quorra_outline_title",
                    (into, cap, needed) => Native.quorra_outline_title(outline, at, into, cap, needed));
                rows.Add(new PanelRow(title, string.Empty, depth, expanded != 0, Native.QUORRA_ROW_ACTIVATE,
                    number, generation, false, false, null));
            }
            return rows;
        }
        finally { Native.quorra_outline_free(outline); }
    }

    internal Thumbnail? Thumbnail(int page)
    {
        nint taken = 0;
        int status = Native.quorra_window_thumbnail_read(handle, checked((nuint)page), &taken);
        if (status == Native.QUORRA_NO_ANSWER) return null;
        Library.Check("quorra_window_thumbnail_read", status);
        return Taken(taken);
    }

    // A small picture copied out of its handle, which is given back.
    internal static Thumbnail Taken(nint taken)
    {
        try
        {
            uint width = 0, height = 0, format = 0, departures = 0;
            nuint length = 0;
            Library.Check("quorra_thumbnail_info", Native.quorra_thumbnail_info(taken, &width, &height,
                &format, &length, &departures));
            if (format != Native.QUORRA_FORMAT_RGBA8 || (ulong)length != (ulong)width * height * 4)
                throw new QuorraException("the thumbnail has an unexpected format or byte count");
            byte[] pixels = new byte[checked((int)length)];
            nuint written = 0;
            fixed (byte* into = pixels)
                Library.Check("quorra_thumbnail_copy", Native.quorra_thumbnail_copy(taken, into, length, &written));
            if (written != length) throw new QuorraException("the thumbnail copy changed size");
            return new Thumbnail(width, height, pixels, departures);
        }
        finally { Native.quorra_thumbnail_free(taken); }
    }
}
