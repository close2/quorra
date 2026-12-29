// The row of buttons above the page and the bar of the task beneath it (ADR 11173). What stands
// where, what goes behind *more* in a narrow window, what the fields show and what a person typed into
// one means are the library's answers, the same the Qt and the GTK window show.

using System;
using System.Collections.Generic;
using System.Linq;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Markup;
using Microsoft.UI.Xaml.Media;
using Quorra.Interop;
using Windows.Foundation;
using VirtualKey = Windows.System.VirtualKey;

namespace Quorra.App;

/// <summary>One line of tools: what stands in it, and *more* for what has no room.</summary>
internal sealed class ToolLine
{
    private sealed record Stand(uint Kind, int Row, FrameworkElement? Shown);

    // The room between two places. A margin of each and not the grid's own spacing, so that it is in the
    // width a place asks for and a place put away takes it along.
    private static readonly Thickness Apart = new(0, 0, 2, 0);

    private readonly Grid line;
    private readonly uint list;
    private readonly WindowTools tools;
    private readonly List<Stand> stands = new();
    private readonly Button more;
    private IReadOnlyList<(uint Kind, int Row)> behind = Array.Empty<(uint, int)>();
    private int task;

    internal ToolLine(Grid line, uint list, WindowTools tools)
    {
        this.line = line;
        this.list = list;
        this.tools = tools;
        more = new Button { Content = new SymbolIcon(Symbol.More), AllowFocusOnInteraction = false };
        AutomationProperties.SetName(more, "More Tools");
        ToolTipService.SetToolTip(more, "Shows the tools that have no room here.");
        var menu = new MenuFlyout();
        menu.Opening += (_, _) => FillMore(menu);
        more.Flyout = menu;
    }

    /// <summary>Whether anything stands in the line.</summary>
    internal bool Any => stands.Count > 0 || behind.Count > 0;

    /// <summary>The line made for <paramref name="chosen"/>'s task, its buttons new.</summary>
    internal void Build(int chosen)
    {
        task = chosen;
        line.Children.Clear();
        line.ColumnDefinitions.Clear();
        stands.Clear();
        behind = list == Native.QUORRA_TOOLS_BAR
            ? CommandTable.Places(Native.QUORRA_TOOLS_BEHIND, chosen)
            : Array.Empty<(uint, int)>();
        foreach ((uint kind, int row) in CommandTable.Places(list, chosen))
        {
            FrameworkElement? shown = tools.Make(kind, row);
            stands.Add(new Stand(kind, row, shown));
            Put(shown, kind == Native.QUORRA_PLACE_SPACE);
        }
        Put(more, false);
    }

    private void Put(FrameworkElement? shown, bool room)
    {
        line.ColumnDefinitions.Add(new ColumnDefinition
        {
            Width = room ? new GridLength(1, GridUnitType.Star) : GridLength.Auto,
        });
        if (shown is not null)
        {
            shown.Margin = Apart;
            Grid.SetColumn(shown, line.ColumnDefinitions.Count - 1);
            line.Children.Add(shown);
        }
    }

    /// <summary>What has no room in <paramref name="room"/> logical pixels put behind *more*.</summary>
    internal void Fit(double room)
    {
        var widths = new int[stands.Count];
        for (int at = 0; at < widths.Length; at++)
        {
            widths[at] = stands[at].Shown is FrameworkElement shown && tools.Wanted(stands[at].Kind)
                ? Width(shown)
                : 0;
        }
        bool always = behind.Count > 0;
        int wide = Width(more);
        // Where *more* stands whatever the room, its own width is not there to be given away.
        int left = (int)Math.Floor(room) - (always ? wide : 0);
        bool[] fits = CommandTable.Fit(list, task, widths, left, always ? 0 : wide);
        bool hidden = false;
        for (int at = 0; at < fits.Length; at++)
        {
            bool wanted = tools.Wanted(stands[at].Kind);
            if (stands[at].Shown is FrameworkElement shown)
            {
                shown.Visibility = fits[at] && wanted ? Visibility.Visible : Visibility.Collapsed;
            }
            hidden |= !fits[at] && IsCommand(stands[at].Kind);
        }
        more.Visibility = always || hidden ? Visibility.Visible : Visibility.Collapsed;
    }

    // A collapsed element asks for no room, so each is asked while it is shown.
    private static int Width(FrameworkElement shown)
    {
        shown.Visibility = Visibility.Visible;
        shown.Measure(new Size(double.PositiveInfinity, double.PositiveInfinity));
        return (int)Math.Ceiling(shown.DesiredSize.Width);
    }

    private static bool IsCommand(uint kind) => kind is Native.QUORRA_PLACE_COMMAND or Native.QUORRA_PLACE_MENU;

    private void FillMore(MenuFlyout menu)
    {
        menu.Items.Clear();
        var hidden = stands
            .Where(stand => stand.Shown is { Visibility: Visibility.Collapsed })
            .Select(stand => (stand.Kind, stand.Row))
            .Concat(behind);
        tools.FillMenu(menu.Items, hidden.Where(place => IsCommand(place.Kind)));
    }
}

/// <summary>The row, the bar and their fields.</summary>
internal sealed class WindowTools
{
    // The room a page's name and a size are typed in, which hold the longest a person usually meets:
    // "100% · Fit Height", beside the list's button.
    private const double PageWidth = 64;
    private const double SizeWidth = 176;

    private readonly StackPanel around;
    private readonly Grid barLine;
    private readonly ToolLine row;
    private readonly ToolLine bar;
    private readonly Func<QuorraWindow?> window;
    private readonly Action<int> choose;
    private readonly Action<string, Action<QuorraWindow>> commit;
    private readonly Action leave;
    private readonly List<(ButtonBase Button, Command Command)> buttons = new();
    private readonly TextBox page = new() { Width = PageWidth, PlaceholderText = "Page" };
    private readonly TextBlock pageOf = new() { VerticalAlignment = VerticalAlignment.Center };
    private readonly ComboBox size = new()
    {
        IsEditable = true,
        Width = SizeWidth,
        PlaceholderText = "Size",
    };
    private readonly ComboBox taskChoice = new();
    private readonly ToggleButton hand = new() { AllowFocusOnInteraction = false };
    private IReadOnlyList<Command> commands = Array.Empty<Command>();
    private ToolsShown? shown;
    private byte[] states = Array.Empty<byte>();
    private int built = -1;
    private double room;
    private bool showing;
    private (int Row, long At) pressed = (-1, 0);

    /// <summary>The tools in <paramref name="around"/>, whose <paramref name="leave"/> gives the page the
    /// keyboard again.</summary>
    internal WindowTools(StackPanel around, Grid rowLine, Grid barLine, Func<QuorraWindow?> window,
        Action<int> choose, Action<string, Action<QuorraWindow>> commit, Action leave)
    {
        this.around = around;
        this.barLine = barLine;
        this.window = window;
        this.choose = choose;
        this.commit = commit;
        this.leave = leave;
        row = new ToolLine(rowLine, Native.QUORRA_TOOLS_ROW, this);
        bar = new ToolLine(barLine, Native.QUORRA_TOOLS_BAR, this);
    }

    /// <summary>What the document and the presentation allow; the person's own choice is the library's.</summary>
    internal bool Allowed { get; set; } = true;

    /// <summary>What the pointer over the page shows: 0 what is under it, 1 a cross, 2 a hand.</summary>
    internal uint Aim => shown?.Aim ?? 0;

    /// <summary>The row and its fields made once.</summary>
    internal void Build(IReadOnlyList<Command> table)
    {
        commands = table;
        Name(page, "Page", Native.QUORRA_TOOLS_TEXT_PAGE_TIP);
        Name(size, "Size", Native.QUORRA_TOOLS_TEXT_SIZE_TIP);
        Name(taskChoice, "Task", Native.QUORRA_TOOLS_TEXT_TASK_TIP);
        size.ItemsSource = CommandTable.Words(Native.QUORRA_TOOLS_TEXT_SIZE_NAME);
        IReadOnlyList<string> means = CommandTable.Words(Native.QUORRA_TOOLS_TEXT_TASK_MEANS);
        foreach (string name in CommandTable.Words(Native.QUORRA_TOOLS_TEXT_TASK_NAME))
        {
            var task = new ComboBoxItem { Content = name };
            ToolTipService.SetToolTip(task, means[taskChoice.Items.Count]);
            AutomationProperties.SetHelpText(task, means[taskChoice.Items.Count]);
            taskChoice.Items.Add(task);
        }
        page.KeyDown += (_, e) => PageKey(e);
        page.GotFocus += (_, _) => page.SelectAll();
        page.LostFocus += (_, _) => ShowPage();
        size.TextSubmitted += (_, typed) =>
        {
            typed.Handled = true;
            TypeSize(typed.Text);
        };
        size.SelectionChanged += (_, _) =>
        {
            if (!showing && size.SelectedItem is string chosen && size.SelectedIndex != shown?.SizeChosen)
            {
                TypeSize(chosen);
            }
        };
        taskChoice.SelectionChanged += (_, _) =>
        {
            if (!showing && taskChoice.SelectedIndex >= 0 && taskChoice.SelectedIndex != shown?.Task)
            {
                commit("a task chosen", open => open.ChooseTask(taskChoice.SelectedIndex));
            }
        };
        hand.Click += (_, _) =>
        {
            commit("the tool put down", open => open.PutToolDown());
            leave();
        };
        row.Build(0);
        ShowBar(0);
    }

    /// <summary>The width the window has for a line, which decides what goes behind *more*.</summary>
    internal void SetRoom(double width)
    {
        if (width == room || commands.Count == 0)
        {
            return;
        }
        room = width;
        Fit();
    }

    private void Fit()
    {
        if (room > 0)
        {
            row.Fit(room);
            bar.Fit(room);
        }
    }

    /// <summary>What the tools show now, and each button as <paramref name="now"/> says.</summary>
    internal void Show(ToolsShown? moved, byte[] now)
    {
        states = now;
        if (moved is not null)
        {
            bool held = moved.Hand != (shown?.Hand ?? -1);
            // What stands beside the page's field takes room of its own.
            bool wider = moved.Of != (shown?.Of ?? string.Empty);
            shown = moved;
            ShowPage();
            ShowSize();
            showing = true;
            taskChoice.SelectedIndex = moved.Task;
            showing = false;
            bool another = ShowBar(moved.Task);
            if (held)
            {
                ShowHand(moved.Hand);
            }
            if (held || another || wider)
            {
                Fit();
            }
        }
        around.Visibility = Allowed && shown?.Hidden != true ? Visibility.Visible : Visibility.Collapsed;
        foreach ((ButtonBase button, Command command) in buttons)
        {
            byte state = now[command.Row];
            CommandLook.Show(button, command, state, WhyNot);
            // A press turned the button itself, whether or not the command took anything up.
            if (button is ToggleButton held)
            {
                held.IsChecked = (state & Native.QUORRA_MENU_LIT) != 0;
            }
        }
        hand.IsChecked = true;
    }

    // The bar of `task`, made where it is another than the one that stands: whether it was.
    private bool ShowBar(int task)
    {
        if (task == built)
        {
            return false;
        }
        built = task;
        buttons.RemoveAll(one => barLine.Children.Contains(one.Button));
        bar.Build(task);
        barLine.Visibility = bar.Any ? Visibility.Visible : Visibility.Collapsed;
        return true;
    }

    /// <summary>Whether a place of <paramref name="kind"/> has anything to show.</summary>
    internal bool Wanted(uint kind) => kind != Native.QUORRA_PLACE_HAND || shown?.Hand >= 0;

    /// <summary>What stands at a place, or nothing for the room between.</summary>
    internal FrameworkElement? Make(uint kind, int about)
    {
        switch (kind)
        {
            case Native.QUORRA_PLACE_COMMAND:
                return ButtonFor(commands[about]);
            case Native.QUORRA_PLACE_MENU:
                return MenuFor(commands[about]);
            case Native.QUORRA_PLACE_PAGE:
                var field = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 4 };
                field.Children.Add(page);
                field.Children.Add(pageOf);
                return field;
            case Native.QUORRA_PLACE_SIZE:
                return size;
            case Native.QUORRA_PLACE_TASK:
                return taskChoice;
            case Native.QUORRA_PLACE_HAND:
                return hand;
            case Native.QUORRA_PLACE_LINE:
                return new AppBarSeparator();
            default:
                return null;
        }
    }

    /// <summary>The commands at <paramref name="places"/> as rows of a menu, a submenu as one.</summary>
    internal void FillMenu(IList<MenuFlyoutItemBase> into, IEnumerable<(uint Kind, int Row)> places)
    {
        var rows = new CommandRows(choose);
        foreach ((uint kind, int about) in places)
        {
            rows.Add(into, kind == Native.QUORRA_PLACE_MENU
                ? Within(commands[about].Submenu)
                : new[] { commands[about] with { Submenu = string.Empty } });
        }
        rows.Show(states, WhyNot);
    }

    private IEnumerable<Command> Within(string submenu) => commands.Where(one => one.Submenu == submenu);

    private string? WhyNot(int about) => QuorraWindow.WhyNot(window(), about);

    private ButtonBase ButtonFor(Command command)
    {
        // The kind that tells a screen reader it is pressed, where it can be.
        ButtonBase button = command.Is(Native.QUORRA_MENU_HOLDS) ? new ToggleButton() : new Button();
        button.Content = Face(command);
        // A press with the mouse leaves the keyboard with the page; Tab still reaches the button.
        button.AllowFocusOnInteraction = false;
        CommandLook.Name(button, command);
        button.Click += (_, _) => Pressed(command);
        buttons.Add((button, command));
        return button;
    }

    // A second press of a tool's button within the system's double-click time keeps the tool in the
    // hand. Counted here rather than by DoubleTapped, whose order beside Click is not promised.
    private void Pressed(Command command)
    {
        long now = Environment.TickCount64;
        bool again = command.Is(Native.QUORRA_MENU_TOOL) && pressed.Row == command.Row
            && now - pressed.At <= new Windows.UI.ViewManagement.UISettings().DoubleClickTime;
        pressed = again ? (-1, 0) : (command.Row, now);
        if (again)
        {
            commit("a tool kept in the hand", open => open.KeepTool(command.Row));
        }
        else
        {
            choose(command.Row);
        }
    }

    private DropDownButton MenuFor(Command first)
    {
        var menu = new MenuFlyout();
        menu.Opening += (_, _) =>
        {
            menu.Items.Clear();
            FillMenu(menu.Items, Within(first.Submenu).Select(one => (Native.QUORRA_PLACE_COMMAND, one.Row)));
        };
        var button = new DropDownButton
        {
            Content = first.Submenu,
            Flyout = menu,
            AllowFocusOnInteraction = false,
        };
        AutomationProperties.SetName(button, first.Submenu);
        AutomationProperties.SetHelpText(button, first.SubmenuTip);
        ToolTipService.SetToolTip(button, first.SubmenuTip);
        return button;
    }

    // The library's picture, beside the words where it does not stand alone.
    private static object Face(Command command)
    {
        string picture = CommandTable.Picture(command.Row);
        if (picture.Length == 0)
        {
            return command.Label;
        }
        // A PathIcon takes the button's own ink, in every theme and in high contrast.
        var icon = new PathIcon
        {
            Data = (Geometry)XamlBindingHelper.ConvertValue(typeof(Geometry), picture),
            Width = 20,
            Height = 20,
        };
        if (!command.Is(Native.QUORRA_MENU_WORDS))
        {
            return icon;
        }
        var face = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6 };
        face.Children.Add(icon);
        face.Children.Add(new TextBlock { Text = command.Label });
        return face;
    }

    private void ShowHand(int about)
    {
        if (about < 0)
        {
            return;
        }
        Command command = commands[about];
        hand.Content = Face(command);
        AutomationProperties.SetName(hand, command.Label);
        const string Means = "This tool is in your hand. Press it to put it down.";
        AutomationProperties.SetHelpText(hand, Means);
        ToolTipService.SetToolTip(hand, Means);
    }

    private static void Name(FrameworkElement field, string name, uint tip)
    {
        string said = CommandTable.Word(tip);
        AutomationProperties.SetName(field, name);
        AutomationProperties.SetHelpText(field, said);
        ToolTipService.SetToolTip(field, said);
    }

    private void PageKey(KeyRoutedEventArgs e)
    {
        if (e.Key == VirtualKey.Escape)
        {
            e.Handled = true;
            leave();
            return;
        }
        if (e.Key != VirtualKey.Enter)
        {
            return;
        }
        e.Handled = true;
        Typed(page, Native.QUORRA_TOOLS_TEXT_PAGE_TIP, open => open.TypePage(page.Text));
    }

    private void TypeSize(string typed)
    {
        Typed(size, Native.QUORRA_TOOLS_TEXT_SIZE_TIP, open => open.TypeSize(typed));
        ShowSize();
    }

    // What was typed carried to the window. Refused, the field keeps the words and the keyboard, and
    // its help says why, as the status line does; taken, the page has the keyboard again.
    private void Typed(FrameworkElement field, uint tip, Func<QuorraWindow, bool> take)
    {
        bool taken = false;
        string why = string.Empty;
        commit("a field of the tools", open =>
        {
            taken = take(open);
            why = open.FieldRefused();
        });
        string said = taken || why.Length == 0 ? CommandTable.Word(tip) : why;
        AutomationProperties.SetHelpText(field, said);
        ToolTipService.SetToolTip(field, said);
        if (taken)
        {
            leave();
        }
    }

    // The page is written into its field unless a person is typing there.
    private void ShowPage()
    {
        if (shown is ToolsShown now)
        {
            pageOf.Text = now.Of;
            if (page.FocusState == FocusState.Unfocused)
            {
                page.Text = now.Page;
            }
        }
    }

    private void ShowSize()
    {
        if (shown is not ToolsShown now)
        {
            return;
        }
        showing = true;
        size.SelectedIndex = now.SizeChosen;
        size.Text = now.Size;
        showing = false;
    }
}
