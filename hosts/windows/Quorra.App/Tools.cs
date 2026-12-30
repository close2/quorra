// The tools in either of their forms: what both share, and the row of buttons above the page with the bar
// of the task over the room above the page (ADRs 11173, 11204 and 11323). The ribbon is Ribbon.cs. What stands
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
using Quorra.Interop;
using Windows.Foundation;
using DispatcherQueuePriority = Microsoft.UI.Dispatching.DispatcherQueuePriority;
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
    private IReadOnlyList<Standing> behind = Array.Empty<Standing>();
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
        Clear();
        task = chosen;
        behind = list == Native.QUORRA_TOOLS_BAR
            ? CommandTable.Places(Native.QUORRA_TOOLS_BEHIND, chosen)
            : Array.Empty<Standing>();
        foreach ((uint kind, int row) in CommandTable.Places(list, chosen))
        {
            FrameworkElement? shown = tools.Make(kind, row);
            stands.Add(new Stand(kind, row, shown));
            Put(shown, kind == Native.QUORRA_PLACE_SPACE);
        }
        Put(more, false);
    }

    /// <summary>The line without anything in it.</summary>
    internal void Clear()
    {
        line.Children.Clear();
        line.ColumnDefinitions.Clear();
        stands.Clear();
        behind = Array.Empty<Standing>();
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
            hidden |= !fits[at] && new Standing(stands[at].Kind, stands[at].Row).IsCommand;
        }
        more.Visibility = always || hidden ? Visibility.Visible : Visibility.Collapsed;
    }

    // A collapsed element asks for no room, so each is asked while it is shown.
    internal static int Width(FrameworkElement shown)
    {
        shown.Visibility = Visibility.Visible;
        shown.Measure(new Size(double.PositiveInfinity, double.PositiveInfinity));
        return (int)Math.Ceiling(shown.DesiredSize.Width);
    }

    private void FillMore(MenuFlyout menu)
    {
        menu.Items.Clear();
        var hidden = stands
            .Where(stand => stand.Shown is { Visibility: Visibility.Collapsed })
            .Select(stand => new Standing(stand.Kind, stand.Row))
            .Concat(behind);
        tools.FillMenu(menu.Items, hidden.Where(place => place.IsCommand));
    }
}

/// <summary>A field of the tools a person types into, which keeps what is half typed.</summary>
internal sealed class TypedField
{
    private readonly FieldWords words = new();

    internal TypedField(string prompt)
    {
        Box = new TextBox { PlaceholderText = prompt };
        Box.GotFocus += (_, _) =>
        {
            // Words half typed are gone on with where the caret was.
            if (!HalfTyped)
            {
                Box.SelectAll();
            }
        };
    }

    /// <summary>The field itself.</summary>
    internal TextBox Box { get; }

    /// <summary>Whether it has the keyboard.</summary>
    internal bool HasKeyboard => Box.FocusState != FocusState.Unfocused;

    /// <summary>Whether its words are a person's, neither given nor given up yet.</summary>
    internal bool HalfTyped => words.HalfTyped(Box.Text);

    /// <summary>Its words are done with.</summary>
    internal void Settle() => words.Settled(Box.Text);

    /// <summary>Writes <paramref name="said"/>, but not over words half typed.</summary>
    internal void Show(string said)
    {
        if (!words.MayWrite(Box.Text, said))
        {
            return;
        }
        if (Box.Text != said)
        {
            Box.Text = said;
            if (HasKeyboard)
            {
                // Ready to be typed over, as when the keyboard came.
                Box.SelectAll();
            }
        }
        Settle();
    }
}

/// <summary>The tools in the form the person chose, and the fields both forms have.</summary>
/// <remarks>Nothing of them is made before <see cref="Stand"/> is called, which is once the first page is
/// on the screen. The two forms have the same fields and not two pairs, so that a change of form takes
/// along whatever is being typed (ADR 11188 point 4).</remarks>
internal sealed class WindowTools
{
    private readonly Grid rowLine;
    private readonly Grid barLine;
    private readonly Border barOver;
    private readonly ToolLine row;
    private readonly ToolLine bar;
    private readonly Ribbon ribbon;
    private readonly Func<QuorraWindow?> window;
    private readonly Action<int> choose;
    private readonly Action<string, Action<QuorraWindow>> commit;
    private readonly Action leave;
    private readonly List<(ButtonBase Button, Command Command)> buttons = new();
    private readonly CommandList list;
    // Made with the first form that stands.
    private Fields? fields;
    private IReadOnlyList<Command> commands = Array.Empty<Command>();
    private ToolsShown? shown;
    private byte[] states = Array.Empty<byte>();
    private int built = -1;
    private double room;
    private double barRoom;
    private bool rowStands;
    private bool showing;
    // Which form stands: true for the ribbon, null for none yet.
    private bool? large;
    // The document in front, for which what is half typed in the fields is meant.
    private (nuint, nuint) front;
    private (int Row, long At) pressed = (-1, 0);

    /// <summary>The tools, whose <paramref name="leave"/> gives the page the keyboard again.</summary>
    internal WindowTools(Grid rowLine, Grid barLine, Border barOver, Ribbon ribbon, CommandList list,
        Func<QuorraWindow?> window, Action<int> choose, Action<string, Action<QuorraWindow>> commit,
        Action leave)
    {
        this.rowLine = rowLine;
        this.barLine = barLine;
        this.barOver = barOver;
        this.ribbon = ribbon;
        this.list = list;
        this.window = window;
        this.choose = choose;
        this.commit = commit;
        this.leave = leave;
        row = new ToolLine(rowLine, Native.QUORRA_TOOLS_ROW, this);
        bar = new ToolLine(barLine, Native.QUORRA_TOOLS_BAR, this);
        ribbon.Uses(this);
    }

    // The button of the sizes' list, which is in the field's own width.
    private const double SizesWidth = 30;

    /// <summary>The keyboard goes into the page's field, where there is one.</summary>
    internal void TypeAPage() => _ = fields?.Page.Box.Focus(FocusState.Keyboard);

    // The fields, what stands beside the page's and the list of the size's.
    private sealed class Fields
    {
        internal readonly TypedField Page = new("Page");
        internal readonly TextBlock PageOf = new() { VerticalAlignment = VerticalAlignment.Center };
        internal readonly StackPanel PageField = new() { Orientation = Orientation.Horizontal, Spacing = 4 };
        internal readonly TypedField Size = new("Size");
        internal readonly DropDownButton Sizes = new()
        {
            Width = SizesWidth,
            Padding = new Thickness(0, 0, 4, 0),
            VerticalAlignment = VerticalAlignment.Stretch,
            AllowFocusOnInteraction = false,
        };
        internal readonly StackPanel SizeField = new() { Orientation = Orientation.Horizontal };
        internal readonly ComboBox Task = new();
        internal readonly ToggleButton Hand = new() { AllowFocusOnInteraction = false };

        internal Fields()
        {
            PageField.Children.Add(Page.Box);
            PageField.Children.Add(PageOf);
            SizeField.Children.Add(Size.Box);
            SizeField.Children.Add(Sizes);
        }
    }

    /// <summary>Whether the person hid the tools, whichever form they have.</summary>
    internal bool Hidden { get; private set; }

    /// <summary>What the pointer over the page shows: 0 what is under it, 1 a cross, 2 a hand.</summary>
    internal uint Aim => shown?.Aim ?? 0;

    /// <summary>The commands the tools show, read from the library's table.</summary>
    internal void Reads(IReadOnlyList<Command> table) => commands = table;

    /// <summary>The tools made in the form that is wanted, where they stand in the other or in none. Called
    /// while the form that goes is still in sight, since the keyboard leaves it with its room. Words half
    /// typed in the page's field go along, and get the keyboard again wherever it was.</summary>
    internal void Stand(bool asRibbon)
    {
        if (large == asRibbon)
        {
            return;
        }
        fields ??= MakeFields();
        Fields made = fields;
        bool first = large is null;
        TypedField[] typedInto = { made.Page, made.Size };
        TypedField? typing = Array.Find(typedInto, one => one.HasKeyboard) ?? Array.Find(typedInto, one => one.HalfTyped);
        (int from, int count) = typing is null ? (0, 0) : (typing.Box.SelectionStart, typing.Box.SelectionLength);
        DependencyObject? at = made.PageField.XamlRoot is XamlRoot root
            ? FocusManager.GetFocusedElement(root) as DependencyObject
            : null;
        bool ours = Faces.IsWithin(at, rowLine, barLine) || ribbon.Holds(at);
        FieldWidths widths = FieldWidths.For(new Windows.UI.ViewManagement.UISettings().TextScaleFactor);
        made.Page.Box.Width = widths.Page;
        made.Size.Box.Width = widths.Size - SizesWidth;
        list.Grow(widths);
        large = asRibbon;
        buttons.Clear();
        built = -1;
        row.Clear();
        bar.Clear();
        ribbon.Clear();
        foreach (FrameworkElement field in new FrameworkElement[]
            { made.PageField, made.SizeField, made.Task, made.Hand, list.Field })
        {
            (field.Parent as Panel)?.Children.Remove(field);
        }
        if (asRibbon)
        {
            ribbon.Make();
        }
        else
        {
            row.Build(0);
            ShowBar(shown?.Task ?? 0);
        }
        if (shown is ToolsShown now)
        {
            ShowHand(now.Hand);
            showing = true;
            made.Task.SelectedIndex = now.Task;
            showing = false;
        }
        if (first)
        {
            ShowPage();
            ShowSize();
            Fit();
            return;
        }
        Fit();
        // Once the field stands in its new place, which is when it can have the keyboard.
        made.PageField.DispatcherQueue.TryEnqueue(DispatcherQueuePriority.Low, () =>
        {
            if (typing is not null)
            {
                typing.Box.UpdateLayout();
                GoOnTyping(typing.Box, from, count);
            }
            else if (ours)
            {
                // The button that had the keyboard is gone, and WinUI would choose the next by itself.
                leave();
            }
        });
    }

    // The keyboard and the caret in the field that has just been moved. An element that WinUI has not
    // loaded in its new place yet takes no keyboard, and is asked again as soon as it is.
    private static void GoOnTyping(TextBox field, int from, int count)
    {
        void Again(object sender, RoutedEventArgs e)
        {
            field.Loaded -= Again;
            field.Focus(FocusState.Programmatic);
            field.Select(from, count);
        }
        if (!field.Focus(FocusState.Programmatic))
        {
            field.Loaded += Again;
        }
        field.Select(from, count);
    }

    /// <summary>The words half typed in the fields given up, and the page and the size shown there
    /// again.</summary>
    internal void GiveUpWords()
    {
        if (fields is Fields made)
        {
            made.Page.Settle();
            made.Size.Settle();
            ShowPage();
            ShowSize();
        }
    }

    private Fields MakeFields()
    {
        var made = new Fields();
        Name(made.Page.Box, "Page", Native.QUORRA_TOOLS_TEXT_PAGE_TIP);
        Name(made.Size.Box, "Size", Native.QUORRA_TOOLS_TEXT_SIZE_TIP);
        Name(made.Sizes, "Sizes", Native.QUORRA_TOOLS_TEXT_SIZE_TIP);
        Name(made.Task, "Task", Native.QUORRA_TOOLS_TEXT_TASK_TIP);
        IReadOnlyList<string> means = CommandTable.Words(Native.QUORRA_TOOLS_TEXT_TASK_MEANS);
        foreach (string name in CommandTable.Words(Native.QUORRA_TOOLS_TEXT_TASK_NAME))
        {
            var task = new ComboBoxItem { Content = name };
            ToolTipService.SetToolTip(task, means[made.Task.Items.Count]);
            AutomationProperties.SetHelpText(task, means[made.Task.Items.Count]);
            made.Task.Items.Add(task);
        }
        made.Page.Box.KeyDown += (_, e) => FieldKey(e, made.Page, () => TypePage(made.Page));
        made.Page.Box.LostFocus += (_, _) => ShowPage();
        made.Size.Box.KeyDown += (_, e) =>
        {
            FieldKey(e, made.Size, () => TypeSize(made.Size, made.Size.Box.Text));
            // The key that opens the list of a box on Windows.
            if (e.Key == VirtualKey.Down && MainWindow.Held(VirtualKey.Menu))
            {
                e.Handled = true;
                made.Sizes.Flyout.ShowAt(made.Sizes);
            }
        };
        made.Size.Box.LostFocus += (_, _) => ShowSize();
        var sizes = new MenuFlyout();
        sizes.Opening += (_, _) => FillSizes(sizes, made.Size);
        made.Sizes.Flyout = sizes;
        made.Task.SelectionChanged += (_, _) =>
        {
            if (!showing && made.Task.SelectedIndex >= 0 && made.Task.SelectedIndex != shown?.Task)
            {
                commit("a task chosen", open => open.ChooseTask(made.Task.SelectedIndex));
            }
        };
        made.Hand.Click += (_, _) =>
        {
            commit("the tool put down", open => open.PutToolDown());
            leave();
        };
        return made;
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

    /// <summary>The same for the bar of the task, which is as wide as the page's room.</summary>
    internal void SetBarRoom(double width)
    {
        if (width == barRoom)
        {
            return;
        }
        barRoom = width;
        if (large == false && width > 0)
        {
            bar.Fit(width);
        }
    }

    /// <summary>Whether the row of tools has its room, without which the bar of a task has none.</summary>
    internal void RowStands(bool stands)
    {
        rowStands = stands;
        ShowTheBar();
    }

    // The bar shown or put away. Whoever had the keyboard there has it in the page afterwards.
    private void ShowTheBar()
    {
        Visibility now = rowStands && large == false && bar.Any ? Visibility.Visible : Visibility.Collapsed;
        if (barOver.Visibility == now)
        {
            return;
        }
        bool ours = barOver.XamlRoot is XamlRoot root
            && Faces.IsWithin(FocusManager.GetFocusedElement(root) as DependencyObject, barOver);
        barOver.Visibility = now;
        if (ours && now == Visibility.Collapsed)
        {
            leave();
        }
    }

    /// <summary>The form that stands made again, for text of another size.</summary>
    internal void MakeAgain()
    {
        if (large is bool form)
        {
            large = !form;
            Stand(form);
        }
    }

    /// <summary>What gives way asked again, for tools that were out of sight.</summary>
    internal void Fit()
    {
        if (room <= 0)
        {
            return;
        }
        if (large == true)
        {
            ribbon.Fit(room);
        }
        else if (large == false)
        {
            row.Fit(room);
            if (barRoom > 0)
            {
                bar.Fit(barRoom);
            }
        }
    }

    /// <summary>What decides which form stands, where the library says another thing than before; all of
    /// it is kept for tools that are not made yet. <paramref name="strip"/> says which document is in
    /// front: words typed for another are not kept.</summary>
    internal void Know(ToolsShown? moved, (nuint, nuint) strip)
    {
        if (strip != front)
        {
            front = strip;
            GiveUpWords();
        }
        if (moved is null)
        {
            return;
        }
        Hidden = moved.Hidden;
        if (large is null)
        {
            shown = moved;
        }
    }

    /// <summary>What the tools show now, and each button as <paramref name="now"/> says.</summary>
    internal void Show(ToolsShown? moved, byte[] now)
    {
        states = now;
        if (fields is not Fields made)
        {
            return;
        }
        if (moved is not null)
        {
            bool held = moved.Hand != (shown?.Hand ?? -1);
            // What stands beside the page's field takes room of its own.
            bool wider = moved.Of != (shown?.Of ?? string.Empty);
            shown = moved;
            ShowPage();
            ShowSize();
            showing = true;
            made.Task.SelectedIndex = moved.Task;
            showing = false;
            bool another = large == false && ShowBar(moved.Task);
            if (held)
            {
                ShowHand(moved.Hand);
            }
            if (held || another || wider)
            {
                Fit();
            }
        }
        foreach ((ButtonBase button, Command command) in buttons)
        {
            byte state = now[command.Row];
            CommandLook.Show(button, command, state, Words);
            // A press turned the button itself, whether or not the command took anything up.
            if (button is ToggleButton held)
            {
                held.IsChecked = (state & Native.QUORRA_MENU_LIT) != 0;
            }
        }
        made.Hand.IsChecked = true;
    }

    /// <summary>The buttons in <paramref name="gone"/> are there no longer.</summary>
    internal void Forget(Func<ButtonBase, bool> gone) => buttons.RemoveAll(one => gone(one.Button));

    /// <summary>A button that has just been made, as the last states say.</summary>
    internal void ShowAgain() => Show(null, states.Length == 0 ? QuorraWindow.CommandStates(window()) : states);

    // The bar of `task`, made where it is another than the one that stands: whether it was.
    private bool ShowBar(int task)
    {
        if (task == built)
        {
            return false;
        }
        built = task;
        Forget(button => barLine.Children.Contains(button));
        bar.Build(task);
        ShowTheBar();
        return true;
    }

    /// <summary>Whether a place of <paramref name="kind"/> has anything to show.</summary>
    internal bool Wanted(uint kind) => kind != Native.QUORRA_PLACE_HAND || shown?.Hand >= 0;

    /// <summary>What stands at a place, or nothing for the room between.</summary>
    internal FrameworkElement? Make(uint kind, int about)
    {
        fields ??= MakeFields();
        switch (kind)
        {
            case Native.QUORRA_PLACE_COMMAND:
                return ButtonFor(commands[about], Face(commands[about]));
            case Native.QUORRA_PLACE_MENU:
                return MenuFor(commands[about], commands[about].Submenu);
            case Native.QUORRA_PLACE_PAGE:
                return fields.PageField;
            case Native.QUORRA_PLACE_SIZE:
                return fields.SizeField;
            case Native.QUORRA_PLACE_TASK:
                return fields.Task;
            case Native.QUORRA_PLACE_HAND:
                return fields.Hand;
            case Native.QUORRA_PLACE_SEARCH:
                return list.Field;
            case Native.QUORRA_PLACE_LINE:
                return new AppBarSeparator();
            default:
                return null;
        }
    }

    /// <summary>The button of the ribbon for a command or a submenu, with a large picture over its words
    /// or a small one beside them.</summary>
    internal ButtonBase InTheRibbon(Standing place, bool over)
    {
        Command command = commands[place.Row];
        bool menu = place.Kind == Native.QUORRA_PLACE_MENU;
        string Part(uint own, uint submenu) => CommandTable.Part(place.Row, menu ? submenu : own);
        object face = over
            ? Faces.Over(
                Part(Native.QUORRA_MENU_LARGE_PICTURE, Native.QUORRA_MENU_SUBMENU_LARGE_PICTURE),
                Part(Native.QUORRA_MENU_LINES, Native.QUORRA_MENU_SUBMENU_LINES))
            : Faces.Beside(
                Part(Native.QUORRA_MENU_PICTURE, Native.QUORRA_MENU_SUBMENU_PICTURE),
                menu ? command.Submenu : command.Label,
                small: true);
        return Faces.Flat(menu ? MenuFor(command, face) : ButtonFor(command, face));
    }

    /// <summary>The picture of a place at 32, for the button that stands for its whole group.</summary>
    internal static string LargePicture(Standing place) => CommandTable.Part(place.Row,
        place.Kind == Native.QUORRA_PLACE_MENU
            ? Native.QUORRA_MENU_SUBMENU_LARGE_PICTURE
            : Native.QUORRA_MENU_LARGE_PICTURE);

    /// <summary>The commands at <paramref name="places"/> as rows of a menu, a submenu as one. With
    /// <paramref name="lines"/> the lines between them are those of the list, and else the menus' own.</summary>
    internal void FillMenu(IList<MenuFlyoutItemBase> into, IEnumerable<Standing> places, bool lines = false)
    {
        var rows = new CommandRows(choose);
        foreach (Standing place in places)
        {
            if (!place.IsCommand)
            {
                into.Add(new MenuFlyoutSeparator());
                continue;
            }
            Command command = commands[place.Row];
            uint shape = lines ? command.Shape & ~Native.QUORRA_MENU_LINE : command.Shape;
            rows.Add(into, place.Kind == Native.QUORRA_PLACE_MENU
                ? Within(command.Submenu)
                : new[] { command with { Submenu = string.Empty, Shape = shape } });
        }
        rows.Show(states, Words);
    }

    private IEnumerable<Command> Within(string submenu) => commands.Where(one => one.Submenu == submenu);

    private WordsNow Words => new(window);

    private ButtonBase ButtonFor(Command command, object face)
    {
        // The kind that tells a screen reader it is pressed, where it can be.
        ButtonBase button = command.Is(Native.QUORRA_MENU_HOLDS) ? new ToggleButton() : new Button();
        button.Content = face;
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

    private DropDownButton MenuFor(Command first, object face)
    {
        var menu = new MenuFlyout();
        menu.Opening += (_, _) =>
        {
            menu.Items.Clear();
            FillMenu(menu.Items, Within(first.Submenu).Select(one => new Standing(Native.QUORRA_PLACE_COMMAND, one.Row)));
        };
        var button = new DropDownButton
        {
            Content = face,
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
        return command.Is(Native.QUORRA_MENU_WORDS)
            ? Faces.Beside(picture, command.Label)
            : Faces.Picture(picture);
    }

    private void ShowHand(int about)
    {
        if (about < 0 || fields is null)
        {
            return;
        }
        Command command = commands[about];
        ToggleButton hand = fields.Hand;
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

    // Escape gives the words up, and Enter means them.
    private void FieldKey(KeyRoutedEventArgs e, TypedField typed, Action given)
    {
        if (e.Key == VirtualKey.Escape)
        {
            e.Handled = true;
            typed.Settle();
            ShowPage();
            ShowSize();
            leave();
        }
        else if (e.Key == VirtualKey.Enter)
        {
            e.Handled = true;
            given();
        }
    }

    private void TypePage(TypedField page) =>
        Typed(page, Native.QUORRA_TOOLS_TEXT_PAGE_TIP, open => open.TypePage(page.Box.Text));

    private void TypeSize(TypedField size, string typed) =>
        Typed(size, Native.QUORRA_TOOLS_TEXT_SIZE_TIP, open => open.TypeSize(typed));

    // The library's sizes, made as the list opens, the one that is shown marked.
    private void FillSizes(MenuFlyout sizes, TypedField field)
    {
        sizes.Items.Clear();
        foreach (string name in CommandTable.Words(Native.QUORRA_TOOLS_TEXT_SIZE_NAME))
        {
            var size = new RadioMenuFlyoutItem
            {
                Text = name,
                GroupName = "Size",
                IsChecked = sizes.Items.Count == shown?.SizeChosen,
            };
            // Once the list has closed and given the keyboard back.
            size.Click += (_, _) => field.Box.DispatcherQueue.TryEnqueue(
                DispatcherQueuePriority.Low, () => TypeSize(field, name));
            sizes.Items.Add(size);
        }
    }

    // What was typed carried to the window. Refused, the field keeps the words and the keyboard, and
    // its help says why, as the status line does; taken, the page has the keyboard again.
    private void Typed(TypedField typed, uint tip, Func<QuorraWindow, bool> take)
    {
        TextBox field = typed.Box;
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
            typed.Settle();
            ShowPage();
            ShowSize();
            leave();
        }
    }

    private void ShowPage()
    {
        if (shown is ToolsShown now && fields is Fields made)
        {
            made.PageOf.Text = now.Of;
            made.Page.Show(now.Page);
        }
    }

    private void ShowSize()
    {
        if (shown is ToolsShown now && fields is Fields made)
        {
            made.Size.Show(now.Size);
        }
    }
}
