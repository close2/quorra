// *Find a Command…* (ADR 11205): a person types what they want and is shown the command that does it, the
// way to it and its key. Which commands, in what order and in what words is the library's answer, the
// same the Qt and the GTK window show.
//
// One list serves the field beside the tools and, where that has no room, a field of its own. The keyboard
// stays in the field: the arrows move the choice, Enter takes it and Escape puts the list away.

using System;
using System.Collections.Generic;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Quorra.Interop;
using DispatcherQueuePriority = Microsoft.UI.Dispatching.DispatcherQueuePriority;
using VirtualKey = Windows.System.VirtualKey;

namespace Quorra.App;

/// <summary>One command that was found.</summary>
/// <param name="Row">Its row in the library's table.</param>
/// <param name="Dimmed">Whether it can do nothing now.</param>
/// <param name="Beneath">The way to it, or why it can do nothing now.</param>
internal readonly record struct FoundCommand(int Row, bool Dimmed, string Beneath);

/// <summary>What was found, and what the list says of it.</summary>
/// <param name="Lines">The commands, the likeliest first.</param>
/// <param name="Nothing">The sentence for an empty list.</param>
/// <param name="Prompt">What stands in the empty field.</param>
/// <param name="Keys">What the keys do.</param>
internal sealed record FoundCommands(IReadOnlyList<FoundCommand> Lines, string Nothing, string Prompt, string Keys);

internal sealed unsafe partial class QuorraWindow
{
    /// <summary>The commands <paramref name="typed"/> may mean, in no window for one without a document.</summary>
    internal static FoundCommands FindCommands(QuorraWindow? window, string typed)
    {
        nint handed = 0;
        Library.Check("quorra_commands_find", Native.quorra_commands_find(HandleOf(window), typed, &handed));
        nint found = handed;
        try
        {
            string Text(uint part, nuint index) => Library.ReadText("quorra_commands_text",
                (into, cap, needed) => Native.quorra_commands_text(found, part, index, into, cap, needed));
            nuint count = 0;
            Library.Check("quorra_commands_count", Native.quorra_commands_count(found, &count));
            var lines = new List<FoundCommand>(checked((int)count));
            for (nuint index = 0; index < count; index++)
            {
                nuint row = 0;
                byte dimmed = 0;
                Library.Check("quorra_commands_row", Native.quorra_commands_row(found, index, &row, &dimmed));
                lines.Add(new FoundCommand(
                    checked((int)row), dimmed != 0, Text(Native.QUORRA_COMMANDS_BENEATH, index)));
            }
            return new FoundCommands(lines, Text(Native.QUORRA_COMMANDS_NOTHING, 0),
                Text(Native.QUORRA_COMMANDS_PROMPT, 0), Text(Native.QUORRA_COMMANDS_KEYS, 0));
        }
        finally
        {
            Native.quorra_commands_free(found);
        }
    }

    /// <summary>A command chosen from the list, whose head it stands at the next time.</summary>
    internal void CommandUsed(int row) =>
        Library.Check("quorra_window_command_used", Native.quorra_window_command_used(handle, (nuint)row));
}

/// <summary>The list, and the field beside the tools that opens it.</summary>
internal sealed class CommandList
{
    private const string Name = "Find a Command";

    // How many lines Page Up and Page Down pass.
    private const int Page = 6;

    private readonly Border over;
    private readonly Func<string, Style> look;
    private readonly Func<double> room;
    private readonly Func<QuorraWindow?> window;
    private readonly Action<string, Action> guard;
    private readonly Action<int> choose;
    private readonly Action<string> say;
    private readonly Action leave;
    private IReadOnlyList<Command> commands = Array.Empty<Command>();
    // The words the lines were found with.
    private string sought = string.Empty;
    private IReadOnlyList<FoundCommand> lines = Array.Empty<FoundCommand>();
    private TextBox? beside;
    private TextBox? own;
    private FieldWidths widths = FieldWidths.For(1);
    private ListView? list;
    private TextBlock? none;
    private TextBlock? keys;
    // The field the list is up for.
    private TextBox? asked;

    /// <summary>The list in <paramref name="over"/>, which has <paramref name="room"/> logical pixels
    /// from its top to the window's foot. <paramref name="choose"/> does a command once the list has
    /// gone.</summary>
    internal CommandList(Border over, Func<string, Style> look, Func<double> room, Func<QuorraWindow?> window,
        Action<string, Action> guard, Action<int> choose, Action<string> say, Action leave)
    {
        this.over = over;
        this.look = look;
        this.room = room;
        this.window = window;
        this.guard = guard;
        this.choose = choose;
        this.say = say;
        this.leave = leave;
    }

    /// <summary>The field beside the tools, made with the first form of them that stands.</summary>
    internal TextBox Field
    {
        get
        {
            if (beside is null)
            {
                beside = Asks(new TextBox { PlaceholderText = Name + "…" });
                // The list is up while the field has the keyboard.
                beside.GotFocus += (_, _) => guard("the list of commands", () => Show(beside));
            }
            return beside;
        }
    }

    /// <summary>The field and the list as wide as text of the chosen size asks for.</summary>
    internal void Grow(FieldWidths wide)
    {
        widths = wide;
        Field.Width = wide.Search;
    }

    /// <summary>The commands the lines are about, read from the library's table.</summary>
    internal void Reads(IReadOnlyList<Command> table) => commands = table;

    /// <summary>The list shown and the keyboard in its field: the one beside the tools where it is in
    /// sight, else one of its own.</summary>
    internal void Open()
    {
        if (beside is { Visibility: Visibility.Visible, IsLoaded: true, ActualWidth: > 0 }
            && beside.Focus(FocusState.Keyboard))
        {
            return;
        }
        Make();
        Show(own!);
        // The field stands in a border that was collapsed until now, and takes the keyboard once it has
        // been laid out.
        over.UpdateLayout();
        TextBox field = own!;
        field.Focus(FocusState.Keyboard);
        // A menu this was chosen from may give the keyboard back to what had it as the menu goes, which is
        // no wish to leave the list. This is asked before the field's own look at who has the keyboard.
        field.DispatcherQueue.TryEnqueue(DispatcherQueuePriority.Low, () =>
        {
            if (asked == field && field.FocusState == FocusState.Unfocused)
            {
                field.Focus(FocusState.Keyboard);
            }
        });
    }

    private TextBox Asks(TextBox made)
    {
        AutomationProperties.SetName(made, Name);
        AutomationProperties.SetAcceleratorKey(made, "Alt+Q");
        made.TextChanged += (_, _) =>
        {
            if (asked == made)
            {
                guard("the commands found", Fill);
            }
        };
        made.PreviewKeyDown += OnKey;
        made.LostFocus += (_, _) => made.DispatcherQueue.TryEnqueue(DispatcherQueuePriority.Low, () =>
        {
            // The bar beside the list may have the keyboard while a person drags it.
            if (asked == made && made.FocusState == FocusState.Unfocused && !HasKeyboard())
            {
                Close();
            }
        });
        return made;
    }

    private bool HasKeyboard()
    {
        var at = FocusManager.GetFocusedElement(over.XamlRoot) as DependencyObject;
        while (at is not null && at != over)
        {
            at = VisualTreeHelper.GetParent(at);
        }
        return at is not null;
    }

    private void Make()
    {
        if (list is not null)
        {
            return;
        }
        own = Asks(new TextBox());
        list = new ListView { SelectionMode = ListViewSelectionMode.Single, IsItemClickEnabled = true, IsTabStop = false };
        AutomationProperties.SetName(list, "Commands");
        list.ItemClick += (_, clicked) =>
        {
            if (clicked.ClickedItem is FrameworkElement { Tag: int at })
            {
                Choose(at);
            }
        };
        none = new TextBlock { TextWrapping = TextWrapping.Wrap, Margin = new Thickness(8) };
        AutomationProperties.SetLiveSetting(none, AutomationLiveSetting.Polite);
        keys = new TextBlock { Style = look("RibbonGroupName"), FontSize = 12, Margin = new Thickness(8, 4, 8, 0) };
        var all = new StackPanel { Spacing = 4 };
        all.Children.Add(own);
        all.Children.Add(none);
        all.Children.Add(list);
        all.Children.Add(keys);
        over.Child = all;
    }

    private void Show(TextBox from)
    {
        if (asked == from)
        {
            return;
        }
        Make();
        asked = from;
        bool alone = from == own;
        own!.Visibility = alone ? Visibility.Visible : Visibility.Collapsed;
        over.HorizontalAlignment = alone ? HorizontalAlignment.Center : HorizontalAlignment.Right;
        over.MaxWidth = widths.List;
        // The field and the line of keys stand above and beneath the list.
        list!.MaxHeight = Math.Clamp(room() - (alone ? 120 : 72), 80, 420);
        from.Text = string.Empty;
        Fill();
        over.Visibility = Visibility.Visible;
    }

    private void Close()
    {
        if (asked is not TextBox from)
        {
            return;
        }
        asked = null;
        over.Visibility = Visibility.Collapsed;
        from.Text = string.Empty;
        list!.Items.Clear();
        lines = Array.Empty<FoundCommand>();
    }

    private void Fill()
    {
        sought = asked?.Text ?? string.Empty;
        FoundCommands found = QuorraWindow.FindCommands(window(), sought);
        lines = found.Lines;
        own!.PlaceholderText = found.Prompt;
        keys!.Text = found.Keys;
        none!.Text = lines.Count == 0 ? found.Nothing : string.Empty;
        none.Visibility = lines.Count == 0 ? Visibility.Visible : Visibility.Collapsed;
        list!.Items.Clear();
        for (int at = 0; at < lines.Count; at++)
        {
            list.Items.Add(Line(at));
        }
        Point(0);
    }

    // One command: its picture, its name over the way to it, and its keys at the end.
    private ListViewItem Line(int at)
    {
        FoundCommand found = lines[at];
        Command command = commands[found.Row];
        var across = new Grid { ColumnSpacing = 12, Tag = at };
        foreach (GridLength wide in new[]
            { GridLength.Auto, new GridLength(1, GridUnitType.Star), GridLength.Auto })
        {
            across.ColumnDefinitions.Add(new ColumnDefinition { Width = wide });
        }
        FrameworkElement picture = Faces.Picture(CommandTable.Picture(command.Row));
        var name = new TextBlock { Text = command.Label, TextWrapping = TextWrapping.Wrap };
        // What is dimmed is the command and not the sentence that says why.
        double strength = found.Dimmed ? 0.5 : 1;
        picture.Opacity = strength;
        name.Opacity = strength;
        var words = new StackPanel();
        words.Children.Add(name);
        words.Children.Add(new TextBlock
        {
            Text = found.Beneath,
            FontSize = 12,
            Style = look("RibbonGroupName"),
            TextWrapping = TextWrapping.Wrap,
        });
        var chord = new TextBlock
        {
            Text = command.Chord,
            Style = look("RibbonGroupName"),
            VerticalAlignment = VerticalAlignment.Center,
        };
        Grid.SetColumn(words, 1);
        Grid.SetColumn(chord, 2);
        across.Children.Add(picture);
        across.Children.Add(words);
        across.Children.Add(chord);
        var line = new ListViewItem
        {
            Content = across,
            Tag = at,
            Padding = new Thickness(8, 4, 8, 4),
            HorizontalContentAlignment = HorizontalAlignment.Stretch,
            AllowFocusOnInteraction = false,
            IsTabStop = false,
        };
        AutomationProperties.SetName(line, command.Label);
        AutomationProperties.SetHelpText(line, found.Beneath);
        AutomationProperties.SetAcceleratorKey(line, command.Chord);
        AutomationProperties.SetItemStatus(line, found.Dimmed ? "Unavailable" : string.Empty);
        return line;
    }

    // The choice goes to line `at`, or to the nearest there is, and is said: the keyboard is in the field,
    // where a screen reader hears nothing of the list by itself.
    private void Point(int at)
    {
        if (lines.Count == 0)
        {
            Said(none!.Text);
            return;
        }
        at = Math.Clamp(at, 0, lines.Count - 1);
        list!.SelectedIndex = at;
        list.ScrollIntoView(list.Items[at]);
        Said($"{commands[lines[at].Row].Label}. {lines[at].Beneath}");
    }

    private void Said(string words)
    {
        if (asked is TextBox from)
        {
            FrameworkElementAutomationPeer.FromElement(from)?.RaiseNotificationEvent(
                AutomationNotificationKind.Other, AutomationNotificationProcessing.MostRecent, words, "command");
        }
    }

    private void OnKey(object sender, KeyRoutedEventArgs e)
    {
        if (asked is null)
        {
            return;
        }
        int at = list!.SelectedIndex;
        switch (e.Key)
        {
            case VirtualKey.Up:
                Point(at - 1);
                break;
            case VirtualKey.Down:
                Point(at + 1);
                break;
            case VirtualKey.PageUp:
                Point(at - Page);
                break;
            case VirtualKey.PageDown:
                Point(at + Page);
                break;
            case VirtualKey.Enter:
                // WinUI says that a text changed only once it has drawn it: the lines may be those of the
                // words before the last letter.
                if (asked is not null && asked.Text != sought)
                {
                    guard("the commands found", Fill);
                    at = list!.SelectedIndex;
                }
                Choose(at);
                break;
            case VirtualKey.Escape:
                Close();
                leave();
                break;
            default:
                return;
        }
        e.Handled = true;
    }

    // A command that can do nothing now stays in the list, whose line says why.
    private void Choose(int at)
    {
        if (at < 0 || at >= lines.Count)
        {
            return;
        }
        FoundCommand found = lines[at];
        if (found.Dimmed)
        {
            say(found.Beneath);
            return;
        }
        Close();
        guard("a command chosen", () => window()?.CommandUsed(found.Row));
        choose(found.Row);
    }
}
