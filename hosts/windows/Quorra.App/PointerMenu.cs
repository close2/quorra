// The menu of a right click, a long press or the menu key (ADRs 11212, 11232). Which lines fit the thing it
// was aimed at, and what a line then does, are the library's answers; here are WinUI's two flyouts and
// where they stand.
//
// Nothing of it is made before somebody asks: a flyout is made each time one opens, and goes as it
// closes.

using System;
using System.Collections.Generic;
using System.Linq;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Media;
using Quorra.Interop;
using Windows.Foundation;

namespace Quorra.App;

/// <summary>A menu the library opened.</summary>
/// <param name="Name">What a screen reader calls it.</param>
/// <param name="Groups">The commands of each group, by their row in the library's table.</param>
/// <param name="Pictured">How many of the groups, from the first, are one row of small pictures.</param>
/// <param name="Beside">The quadrilateral of the thing it stands beside, in device pixels, or null.</param>
internal sealed record OfferedMenu(
    string Name, IReadOnlyList<IReadOnlyList<int>> Groups, int Pictured, float[]? Beside);

internal sealed unsafe partial class QuorraWindow
{
    /// <summary>The menu asked for in a QUORRA_ASKED_* way, at a point in device pixels where that is one;
    /// null where none opens.</summary>
    internal OfferedMenu? OpenMenu(uint asked, float x = 0, float y = 0) => OpenMenu(asked, x, y, out _);

    /// <summary>The same, and whether none opens yet because a worker has still to say what lies there.</summary>
    internal OfferedMenu? OpenMenu(uint asked, float x, float y, out bool waits)
    {
        nuint groups = 0;
        nuint pictured = 0;
        int status = Native.quorra_window_context_menu(handle, asked, x, y, 0, &groups, &pictured);
        waits = status == Native.QUORRA_NOT_YET;
        if (Library.IsNothing(status))
        {
            return null;
        }
        Library.Check("quorra_window_context_menu", status);
        var all = new List<IReadOnlyList<int>>(checked((int)groups));
        for (nuint group = 0; group < groups; group++)
        {
            nuint count = 0;
            Library.Check("quorra_window_context_menu_count",
                Native.quorra_window_context_menu_count(handle, group, &count));
            var lines = new List<int>(checked((int)count));
            for (nuint index = 0; index < count; index++)
            {
                nuint row = 0;
                Library.Check("quorra_window_context_menu_line",
                    Native.quorra_window_context_menu_line(handle, group, index, &row));
                lines.Add(checked((int)row));
            }
            all.Add(lines);
        }
        var quad = new float[8];
        fixed (float* into = quad)
        {
            status = Native.quorra_window_context_menu_beside(handle, into);
        }
        if (status != Native.QUORRA_NO_ANSWER)
        {
            Library.Check("quorra_window_context_menu_beside", status);
        }
        string name = Library.ReadText("quorra_window_context_menu_name",
            (into, cap, needed) => Native.quorra_window_context_menu_name(handle, into, cap, needed));
        return new OfferedMenu(name, all, checked((int)pictured), status == Native.QUORRA_NO_ANSWER ? null : quad);
    }

    /// <summary>A line of the open menu chosen, and what of it only this window can do; null where the menu
    /// was about a document that is not in front any more.</summary>
    internal uint? ChooseInMenu(int row, out float by)
    {
        uint act = 0;
        float distance = 0;
        int status = Native.quorra_window_context_menu_choose(handle, (nuint)row, &act, &distance);
        by = distance;
        if (status == Native.QUORRA_NO_ANSWER)
        {
            return null;
        }
        Library.Check("quorra_window_context_menu_choose", status);
        return act;
    }

    /// <summary>The words that are looked for now.</summary>
    internal string Needle() => Library.ReadText("quorra_window_find_needle",
        (into, cap, needed) => Native.quorra_window_find_needle(handle, into, cap, needed));
}

/// <summary>The flyouts over the page.</summary>
internal sealed class PointerMenu
{
    private readonly PageArea area;
    private readonly Func<QuorraWindow?> window;
    private readonly Func<IReadOnlyList<Command>> commands;
    private readonly Action<string, Action> guard;
    private readonly Action<int> choose;
    // WinUI's own menus of the fields over the page that have been given this one's lines. The fields may
    // share one, and it is given them once.
    private readonly List<FlyoutBase> withLines = new();

    /// <summary>The menus over <paramref name="area"/>; <paramref name="choose"/> does a line, by its row in
    /// the library's table, once the menu has closed.</summary>
    internal PointerMenu(PageArea area, Func<QuorraWindow?> window, Func<IReadOnlyList<Command>> commands,
        Action<string, Action> guard, Action<int> choose)
    {
        this.area = area;
        this.window = window;
        this.commands = commands;
        this.guard = guard;
        this.choose = choose;
        // A person has to be in a field before its menu opens, and most fields nobody ever is in.
        area.ControlLayer.GotFocus += (_, e) => guard("the menu of a field", () => Beneath(e.OriginalSource));
    }

    /// <summary>Shows <paramref name="offered"/> beside <paramref name="place"/>, a rectangle in the area's
    /// logical pixels; a finger does not cover what stands <paramref name="above"/> it.</summary>
    internal void Show(OfferedMenu offered, Rect place, bool above)
    {
        FlyoutBase flyout = offered.Pictured > 0 ? WithPictures(offered) : Plain(offered, choose);
        var options = new FlyoutShowOptions
        {
            // WinUI puts it on the other side by itself where the window or the screen ends.
            Placement = above ? FlyoutPlacementMode.TopEdgeAlignedLeft : FlyoutPlacementMode.BottomEdgeAlignedLeft,
            Position = new Point(place.X, above ? place.Y : place.Y + place.Height),
            ShowMode = FlyoutShowMode.Standard,
        };
        if (place.Width > 0 && place.Height > 0)
        {
            options.ExclusionRect = place;
        }
        flyout.ShowAt(area, options);
    }

    /// <summary>Shows <paramref name="offered"/> over <paramref name="beside"/>, at <paramref name="at"/> in it or
    /// beneath it; <paramref name="chosen"/> does a line.</summary>
    internal void Show(OfferedMenu offered, FrameworkElement beside, Point? at, Action<int> chosen)
    {
        var options = new FlyoutShowOptions { Placement = FlyoutPlacementMode.BottomEdgeAlignedLeft };
        if (at is Point point)
        {
            options.Position = point;
        }
        Plain(offered, chosen).ShowAt(beside, options);
    }

    /// <summary>Where a menu asked for with the keyboard stands: at <paramref name="quad"/>, in device pixels
    /// at <paramref name="scale"/> to a logical one, and in the upper middle where that is nothing. A thing
    /// half out of sight has its menu where it can be seen.</summary>
    internal Rect Beside(float[]? quad, double scale)
    {
        if (quad is null)
        {
            return new Rect(area.ActualWidth / 2, area.ActualHeight / 3, 0, 0);
        }
        double Across(double x) => Math.Clamp(x / scale, 0, area.ActualWidth);
        double Down(double y) => Math.Clamp(y / scale, 0, area.ActualHeight);
        var from = new Point(Across(quad.Where((_, at) => at % 2 == 0).Min()), Down(quad.Where((_, at) => at % 2 == 1).Min()));
        var to = new Point(Across(quad.Where((_, at) => at % 2 == 0).Max()), Down(quad.Where((_, at) => at % 2 == 1).Max()));
        return new Rect(from, to);
    }

    /// <summary>Where a menu asked for with the pointer <paramref name="at"/> marked words stands: along the
    /// line of the <paramref name="marked"/> quadrilaterals that is nearest, so that its words stay in sight.
    /// The point itself where that line is turned, whose foot can be far away.</summary>
    internal Rect AtTheLine(IReadOnlyList<float[]> marked, Point at, double scale)
    {
        static double Off(double from, double low, double high) => Math.Max(0, Math.Max(low - from, from - high));
        float[]? line = marked
            .OrderBy(quad => Off(at.Y, Beside(quad, scale).Top, Beside(quad, scale).Bottom))
            .ThenBy(quad => Off(at.X, Beside(quad, scale).Left, Beside(quad, scale).Right))
            .FirstOrDefault();
        if (line is null || Math.Abs(line[3] - line[1]) > Math.Abs(line[2] - line[0]))
        {
            return new Rect(at.X, at.Y, 0, 0);
        }
        Rect stands = Beside(line, scale);
        return new Rect(at.X, stands.Y, 1, stands.Height);
    }

    private MenuFlyout Plain(OfferedMenu offered, Action<int> chosen)
    {
        var flyout = new MenuFlyout();
        var rows = new CommandRows(chosen);
        foreach (IReadOnlyList<int> group in offered.Groups)
        {
            if (flyout.Items.Count > 0)
            {
                flyout.Items.Add(new MenuFlyoutSeparator());
            }
            rows.Add(flyout.Items, group.Select(ALine));
        }
        flyout.Opened += (_, _) => Name<MenuFlyoutPresenter>(flyout.Items[0], offered.Name);
        return flyout;
    }

    // At marked words: the small pictures side by side, and the other lines beneath them.
    private CommandBarFlyout WithPictures(OfferedMenu offered)
    {
        // Both of its parts stand from the start, so there is nothing for WinUI's button "…" to do.
        var flyout = new CommandBarFlyout { AlwaysExpanded = true };
        bool worded = offered.Groups.Take(offered.Pictured).SelectMany(group => group).All(row => Fits(AsSaidHere(row).Label));
        for (int group = 0; group < offered.Groups.Count; group++)
        {
            IList<ICommandBarElement> into =
                group < offered.Pictured ? flyout.PrimaryCommands : flyout.SecondaryCommands;
            if (into.Count > 0)
            {
                into.Add(new AppBarSeparator());
            }
            foreach (int row in offered.Groups[group])
            {
                AppBarButton line = Button(AsSaidHere(row), group < offered.Pictured, flyout);
                if (group < offered.Pictured && !worded)
                {
                    // The tip and the name a screen reader says still have the words.
                    line.Label = string.Empty;
                }
                into.Add(line);
            }
        }
        flyout.Opened += (_, _) => Name<CommandBar>((DependencyObject)flyout.PrimaryCommands[0], offered.Name);
        return flyout;
    }

    // Whether each word of `label` fits beneath a small picture at the size of text chosen in Windows. WinUI
    // gives it a room of 60 that does not grow, in letters of 12, and breaks a longer word anywhere.
    private static bool Fits(string label) => label.Split(' ').All(word =>
    {
        var written = new TextBlock { Text = word, FontSize = 12 };
        written.Measure(new Size(double.PositiveInfinity, double.PositiveInfinity));
        return written.DesiredSize.Width <= 60;
    });

    // A line of a CommandBarFlyout, as a picture or as words with their keys.
    private AppBarButton Button(Command command, bool pictured, CommandBarFlyout flyout)
    {
        var button = new AppBarButton
        {
            Label = command.Label,
            KeyboardAcceleratorTextOverride = command.Chord,
        };
        if (pictured && Faces.Picture(CommandTable.Picture(command.Row)) is IconElement picture)
        {
            button.Icon = picture;
        }
        CommandLook.Name(button, command);
        button.Click += (_, _) =>
        {
            // WinUI leaves the row of pictures up for another press; here one press is the answer.
            flyout.Hide();
            choose(command.Row);
        };
        return button;
    }

    // The command as a line here: in no submenu, with no line of the menus' above it, and nothing that is
    // on or off.
    private Command ALine(int row)
    {
        Command command = AsSaidHere(row);
        const uint Elsewhere = Native.QUORRA_MENU_LINE | Native.QUORRA_MENU_SWITCH;
        return command with { Shape = command.Shape & ~Elsewhere };
    }

    // The command with the words it has under the pointer, where no menu holds another: one from a menu
    // inside a menu says that menu's name first, *Rotate View Left*.
    private Command AsSaidHere(int row)
    {
        Command command = commands()[row];
        if (command.Is(Native.QUORRA_MENU_STEPS))
        {
            // *Delete 3 Pages*, where so many are chosen.
            var words = new WordsNow(window);
            command = command with { Label = words.Label(command), Tip = words.Tip(command, false) };
        }
        return command.Submenu.Length == 0
            ? command
            : command with { Label = $"{command.Submenu} {command.Label}", Submenu = string.Empty };
    }

    // The name of the menu that `line` is in, which only the element WinUI made for it can carry.
    internal static void Name<TMenu>(DependencyObject line, string name)
        where TMenu : FrameworkElement
    {
        DependencyObject? at = line;
        while (at is not null and not TMenu)
        {
            at = VisualTreeHelper.GetParent(at);
        }
        if (at is TMenu menu)
        {
            AutomationProperties.SetName(menu, name);
        }
    }

    // A field that is typed into keeps WinUI's own menu, with Cut, Copy and Paste, and has this one's lines
    // beneath them. WinUI fills its menu anew each time it opens, before this is asked.
    private void Beneath(object focused)
    {
        if (focused is not (TextBox or PasswordBox)
            || ((FrameworkElement)focused).ContextFlyout is not CommandBarFlyout own
            || withLines.Contains(own))
        {
            return;
        }
        withLines.Add(own);
        own.Opening += (_, _) => guard("the menu of a field", () =>
        {
            if (!Faces.IsWithin(own.Target, area.ControlLayer)
                || window()?.OpenMenu(Native.QUORRA_ASKED_IN_A_FIELD) is not OfferedMenu offered)
            {
                return;
            }
            foreach (IReadOnlyList<int> group in offered.Groups)
            {
                if (own.SecondaryCommands.Count > 0)
                {
                    own.SecondaryCommands.Add(new AppBarSeparator());
                }
                foreach (int row in group)
                {
                    own.SecondaryCommands.Add(Button(AsSaidHere(row), false, own));
                }
            }
        });
    }
}
