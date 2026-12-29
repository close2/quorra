// Effective library state and the pane's user choice stay separate: hiding navigation controls
// does not close an outline, and hiding all panels temporarily must not forget an open pane.
using System;

namespace Quorra.App;

internal readonly record struct WindowChrome(bool MenuBar, bool ToolBar, bool WindowUI, bool OtherWindows);
internal readonly record struct ChromeLayout(
    bool Menu, bool Permissions, bool Tools, bool Navigation, bool Status, bool Panels, bool PaneOpen);

internal sealed class ChromeState
{
    private bool panelsAllowed = true;
    private bool openBeforeHiding;

    internal ChromeLayout Apply(WindowChrome chrome, bool paneOpen, int? panel = null)
    {
        if (panelsAllowed && !chrome.OtherWindows) openBeforeHiding = paneOpen;
        if (!panelsAllowed && chrome.OtherWindows) paneOpen = openBeforeHiding;
        panelsAllowed = chrome.OtherWindows;
        if (chrome.OtherWindows && panel is int requested) paneOpen = requested >= 0;
        // HideMenubar takes the menus, and the reader's restriction levels then have a button of their
        // own (ADR 1145), as in the other hosts; presentation hides them all.
        return new(chrome.MenuBar && chrome.OtherWindows, !chrome.MenuBar && chrome.OtherWindows,
            chrome.ToolBar && chrome.OtherWindows, chrome.WindowUI && chrome.OtherWindows,
            chrome.WindowUI, chrome.OtherWindows, chrome.OtherWindows && paneOpen);
    }
}

/// <summary>Which of the three places a command is chosen from stand (ADR 11204).</summary>
/// <param name="Menu">The menu bar.</param>
/// <param name="Row">The row of small pictures, with the bar of the task.</param>
/// <param name="Ribbon">The line of tabs and the groups of the open one.</param>
internal readonly record struct ToolRooms(bool Menu, bool Row, bool Ribbon)
{
    /// <summary>What stands for what the document allows, in the form the person chose. The ribbon holds
    /// every command, so the menu bar goes while it is in sight and comes back where it is hidden
    /// (ADR 11127 point 6).</summary>
    internal static ToolRooms Of(bool menuAllowed, bool toolsAllowed, bool hidden, bool large)
    {
        bool shown = toolsAllowed && !hidden;
        return new(menuAllowed && !(shown && large), shown && !large, shown && large);
    }

    /// <summary>Whether what stands in those rooms may be made. Before the first page is on the screen
    /// it may not, and only the room is kept; a window without a document has no page to wait for, and
    /// one whose document shows none, being locked or broken, has come to rest without one.</summary>
    internal static bool MayBeFilled(bool document, bool pageShown, bool atRest) =>
        !document || pageShown || atRest;
}

/// <summary>How tall the ribbon is, in logical pixels, for the size of text the person chose in Windows'
/// own settings: known before anything of it is made, so that the page never moves (ADR 11126's eighth
/// sentence).</summary>
/// <param name="Line">The line of tabs.</param>
/// <param name="Small">One small button, of which three stand over one another.</param>
/// <param name="Name">The name beneath a group.</param>
internal readonly record struct RibbonHeights(double Line, double Small, double Name)
{
    /// <summary>The room above the first button and beneath the names, together.</summary>
    internal const double Around = 8;

    /// <summary>The buttons of a group: a large one is as tall as three small ones.</summary>
    internal double Things => 3 * Small;

    /// <summary>The groups with their names.</summary>
    internal double Body => Things + Name + Around;

    /// <summary>The heights where text is <paramref name="text"/> times its usual size, 1 to 2.25. A line
    /// of text of 12 is 16 tall and one of 14 is 20.</summary>
    internal static RibbonHeights For(double text) => new(
        Math.Ceiling(Math.Max(32, 20 * text + 12)) + 8,
        Math.Ceiling(Math.Max(28, 16 * text + 8)),
        Math.Ceiling(16 * text) + 8);
}

/// <summary>How wide the fields of the tools and the list of commands are, in logical pixels, for the size
/// of text the person chose in Windows' own settings.</summary>
/// <param name="Page">The field of the page's name.</param>
/// <param name="Size">The field of the size, with the button of its list.</param>
/// <param name="Search">The field in which a command is found.</param>
/// <param name="List">The list of commands, where the window has the room.</param>
internal readonly record struct FieldWidths(double Page, double Size, double Search, double List)
{
    /// <summary>The widths where text is <paramref name="text"/> times its usual size: what stands beside
    /// the words keeps its width and the words' own room grows with them. At the usual size they hold the
    /// longest a person usually meets, as "100% · Fit Height" and "Find a Command…".</summary>
    internal static FieldWidths For(double text) => new(
        Math.Ceiling(24 + 40 * text),
        Math.Ceiling(50 + 126 * text),
        Math.Ceiling(24 + 156 * text),
        Math.Ceiling(80 + 360 * text));
}
