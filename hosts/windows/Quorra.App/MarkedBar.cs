// The small bar beside words that were just marked (ADR 11421). Which commands it has, when it comes and
// goes and where it stands is the library's; here are its buttons.

using System;
using System.Collections.Generic;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Quorra.Interop;
using Windows.Foundation;
using Windows.System;

namespace Quorra.App;

internal sealed unsafe partial class QuorraWindow
{
    /// <summary>The commands of the bar, by their rows in the library's table.</summary>
    internal List<int> MarkedBarLines()
    {
        nuint count = 0;
        Library.Check("quorra_window_marked_bar_count", Native.quorra_window_marked_bar_count(handle, &count));
        var lines = new List<int>(checked((int)count));
        for (nuint index = 0; index < count; index++)
        {
            nuint row = 0;
            Library.Check("quorra_window_marked_bar_line", Native.quorra_window_marked_bar_line(handle, index, &row));
            lines.Add(checked((int)row));
        }
        return lines;
    }

    /// <summary>What a screen reader calls the bar.</summary>
    internal string MarkedBarName() => Library.ReadText("quorra_window_marked_bar_name",
        (into, cap, needed) => Native.quorra_window_marked_bar_name(handle, into, cap, needed));

    /// <summary>Where a bar of this size stands in <paramref name="room"/>, in device pixels; null where it
    /// would cover a marked word.</summary>
    internal Point? MarkedBarPlace(Size size, Rect room)
    {
        float x = 0;
        float y = 0;
        float* free = stackalloc float[] { (float)room.X, (float)room.Y, (float)room.Width, (float)room.Height };
        int status = Native.quorra_window_marked_bar_place(handle, (float)size.Width, (float)size.Height, free, &x, &y);
        if (status == Native.QUORRA_NO_ANSWER)
        {
            return null;
        }
        Library.Check("quorra_window_marked_bar_place", status);
        return new Point(x, y);
    }

    internal void MarkedBarLeave() =>
        Library.Check("quorra_window_marked_bar_leave", Native.quorra_window_marked_bar_leave(handle));
}

/// <summary>The bar over the page.</summary>
internal sealed class MarkedBar
{
    private readonly PageArea area;
    private readonly Func<Rect> room;
    private readonly Func<string, Style> look;
    private readonly Func<IReadOnlyList<Command>> commands;
    private readonly Action<string, Action<QuorraWindow>> commit;
    private readonly Action<int> choose;
    private readonly Action toThePage;
    private Border? bar;
    private Button? first;

    /// <summary>No bar over <paramref name="area"/> yet; <paramref name="choose"/> does a command by its row
    /// once the page has the keyboard.</summary>
    internal MarkedBar(PageArea area, Func<Rect> room, Func<string, Style> look,
        Func<IReadOnlyList<Command>> commands, Action<string, Action<QuorraWindow>> commit, Action<int> choose,
        Action toThePage)
    {
        this.area = area;
        this.room = room;
        this.look = look;
        this.commands = commands;
        this.commit = commit;
        this.choose = choose;
        this.toThePage = toThePage;
    }

    /// <summary>What a QUORRA_OWED_MARKED_BAR says becomes of it, a QUORRA_MARKED_BAR_*.</summary>
    internal void Become(QuorraWindow open, uint what, double scale)
    {
        switch (what)
        {
            case Native.QUORRA_MARKED_BAR_COMES:
                PutAway();
                Come(open, scale);
                break;
            case Native.QUORRA_MARKED_BAR_ENTERED:
                first?.Focus(FocusState.Keyboard);
                break;
            default:
                PutAway();
                break;
        }
    }

    private void PutAway()
    {
        if (bar is null)
        {
            return;
        }
        bool hadIt = area.XamlRoot is not null
            && Faces.IsWithin(FocusManager.GetFocusedElement(area.XamlRoot) as DependencyObject, bar);
        area.OverLayer.Children.Remove(bar);
        bar = null;
        first = null;
        if (hadIt)
        {
            toThePage();
        }
    }

    private void Come(QuorraWindow open, double scale)
    {
        if (scale <= 0)
        {
            return;
        }
        var row = new NamedLine(open.MarkedBarName(), AutomationControlType.ToolBar)
        {
            TabFocusNavigation = KeyboardNavigationMode.Cycle,
            XYFocusKeyboardNavigation = XYFocusKeyboardNavigationMode.Enabled,
        };
        AutomationProperties.SetAutomationId(row, "MarkedBar");
        IReadOnlyList<Command> all = commands();
        foreach (int line in open.MarkedBarLines())
        {
            Command command = all[line];
            Button button = Faces.Flat(new Button { Content = Faces.Picture(CommandTable.Picture(line)) });
            button.MinWidth = 40;
            button.MinHeight = 36;
            CommandLook.Name(button, command);
            button.Click += (_, _) => choose(line);
            first ??= button;
            row.Children.Add(button);
        }
        var made = new Border { Child = row, Style = look("OverThePage"), Padding = new Thickness(2) };
        made.PreviewKeyDown += (_, e) =>
        {
            if (e.Key == VirtualKey.Escape)
            {
                e.Handled = true;
                commit("the bar left", left => left.MarkedBarLeave());
            }
        };
        // The pointer moving on it is told to the page, which measures from it how far it has gone away.
        made.PointerPressed += (_, e) => e.Handled = true;
        made.PointerReleased += (_, e) => e.Handled = true;
        made.ContextRequested += (_, e) => e.Handled = true;
        bar = made;
        area.OverLayer.Children.Add(made);
        made.UpdateLayout();
        Rect free = room();
        Point? at = open.MarkedBarPlace(new Size(made.ActualWidth * scale, made.ActualHeight * scale),
            new Rect(free.X * scale, free.Y * scale, free.Width * scale, free.Height * scale));
        if (at is not Point place)
        {
            PutAway();
            return;
        }
        Canvas.SetLeft(made, place.X / scale);
        Canvas.SetTop(made, place.Y / scale);
    }
}
