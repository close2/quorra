// The menu bar, and the rows of any menu this window opens from the library's table (ADR 11172).
//
// A command that can do nothing now is drawn dimmed and stays one a person can point at and choose:
// WinUI shows no tip on a disabled item and lets no keyboard reach it, so a disabled one could not say
// why. Its tip, its help text for a screen reader and the status line when it is chosen all say it.

using System;
using System.Collections.Generic;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Quorra.Interop;

namespace Quorra.App;

/// <summary>What a command says at this moment in the window that shows it.</summary>
/// <param name="window">The window, or null while there is none.</param>
internal readonly struct WordsNow(Func<QuorraWindow?> window)
{
    /// <summary>Its name in a menu, in which undo and redo say what they would do.</summary>
    internal string Label(Command command) => Of(command, Native.QUORRA_MENU_LABEL, command.Label);

    /// <summary>What will happen, or why nothing can.</summary>
    internal string Tip(Command command, bool dimmed) =>
        (dimmed ? QuorraWindow.WhyNot(window(), command.Row) : null)
        ?? Of(command, Native.QUORRA_MENU_TIP, command.Tip);

    private string Of(Command command, uint part, string always) =>
        command.Is(Native.QUORRA_MENU_STEPS) ? QuorraWindow.WordsNow(window(), command.Row, part) : always;
}

/// <summary>One menu item or button that shows a command, kept as the command's state changes.</summary>
internal static class CommandLook
{
    // How strongly a command that can do nothing now is drawn, in every theme alike.
    internal const double Dimmed = 0.4;

    /// <summary>Names <paramref name="shown"/> for a screen reader and gives it the command's tip.</summary>
    internal static void Name(FrameworkElement shown, Command command)
    {
        AutomationProperties.SetName(shown, command.Label);
        if (command.Chord.Length != 0)
        {
            AutomationProperties.SetAcceleratorKey(shown, command.Chord);
        }
        Say(shown, command, command.Tip);
    }

    /// <summary>Shows whether the command can be used, and why not, or what it would do.</summary>
    internal static void Show(FrameworkElement shown, Command command, byte state, WordsNow words)
    {
        bool dimmed = (state & Native.QUORRA_MENU_DIMMED) != 0;
        shown.Opacity = dimmed ? Dimmed : 1.0;
        AutomationProperties.SetItemStatus(shown, dimmed ? "Unavailable" : string.Empty);
        if (shown is MenuFlyoutItem item && command.Is(Native.QUORRA_MENU_STEPS))
        {
            item.Text = words.Label(command);
            AutomationProperties.SetName(item, item.Text);
        }
        Say(shown, command, words.Tip(command, dimmed));
    }

    private static void Say(FrameworkElement shown, Command command, string said)
    {
        if (AutomationProperties.GetHelpText(shown) == said)
        {
            return;
        }
        AutomationProperties.SetHelpText(shown, said);
        // A menu's row shows its name and its keys itself; a button may show a picture alone.
        ToolTipService.SetToolTip(shown, shown is MenuFlyoutItem ? said : Named(command) + "\n" + said);
    }

    private static string Named(Command command) =>
        command.Chord.Length == 0 ? command.Label : $"{command.Label} ({command.Chord})";
}

/// <summary>Rows of commands in menus: made once, and shown as the library's states say.</summary>
internal sealed class CommandRows
{
    private readonly Action<int> choose;
    private readonly List<(MenuFlyoutItem Item, Command Command)> made = new();

    internal CommandRows(Action<int> choose) => this.choose = choose;

    /// <summary>Adds the commands to <paramref name="into"/>, each in its submenu, with their lines.</summary>
    internal void Add(IList<MenuFlyoutItemBase> into, IEnumerable<Command> commands)
    {
        MenuFlyoutSubItem? inner = null;
        foreach (Command command in commands)
        {
            bool begins = command.Submenu.Length != 0 && inner?.Text != command.Submenu;
            if (command.Submenu.Length == 0)
            {
                inner = null;
            }
            // A line stands above the submenu a command begins, and above the command elsewhere.
            if (command.Is(Native.QUORRA_MENU_LINE))
            {
                IList<MenuFlyoutItemBase> above = inner is null || begins ? into : inner.Items;
                if (above.Count > 0)
                {
                    above.Add(new MenuFlyoutSeparator());
                }
            }
            if (begins)
            {
                inner = new MenuFlyoutSubItem { Text = command.Submenu };
                ToolTipService.SetToolTip(inner, command.SubmenuTip);
                AutomationProperties.SetHelpText(inner, command.SubmenuTip);
                into.Add(inner);
            }
            (inner?.Items ?? into).Add(Item(command));
        }
    }

    /// <summary>Shows each row as <paramref name="states"/> says, by the command's row in the table.</summary>
    internal void Show(byte[] states, WordsNow words)
    {
        foreach ((MenuFlyoutItem item, Command command) in made)
        {
            byte state = states[command.Row];
            CommandLook.Show(item, command, state, words);
            // A press turned the tick itself, whether or not the command changed what it stands for.
            if (item is ToggleMenuFlyoutItem ticked)
            {
                ticked.IsChecked = (state & Native.QUORRA_MENU_TICKED) != 0;
            }
        }
    }

    private MenuFlyoutItem Item(Command command)
    {
        MenuFlyoutItem item = command.Is(Native.QUORRA_MENU_SWITCH)
            ? new ToggleMenuFlyoutItem()
            : new MenuFlyoutItem();
        item.Text = command.Label;
        // The chord is shown and not bound: a press reaches the library's own table of keys.
        item.KeyboardAcceleratorTextOverride = command.Chord;
        CommandLook.Name(item, command);
        item.Click += (_, _) => choose(command.Row);
        made.Add((item, command));
        return item;
    }
}

/// <summary>The menu bar.</summary>
internal sealed class WindowMenus
{
    private readonly MenuBar bar;
    private readonly CommandRows rows;
    private readonly Action refresh;
    private readonly List<(MenuBarItem Title, List<Command> Commands)> headings = new();

    /// <summary>The menus on <paramref name="bar"/>; <paramref name="refresh"/> is asked as one opens.</summary>
    internal WindowMenus(MenuBar bar, Action<int> choose, Action refresh)
    {
        this.bar = bar;
        this.refresh = refresh;
        rows = new CommandRows(choose);
    }

    /// <summary>The headings alone, which are all a closed menu bar shows.</summary>
    internal void Build(IReadOnlyList<Command> commands)
    {
        foreach (Command command in commands)
        {
            if (headings.Count == 0 || headings[^1].Title.Title != command.Heading)
            {
                var title = new MenuBarItem
                {
                    Title = command.Heading,
                    AccessKey = command.Letter.ToString(),
                };
                headings.Add((title, new List<Command>()));
                bar.Items.Add(title);
            }
            headings[^1].Commands.Add(command);
        }
    }

    /// <summary>The rows beneath the headings, made once the first page is on the screen.</summary>
    internal void Fill()
    {
        foreach ((MenuBarItem title, List<Command> commands) in headings)
        {
            if (title.Items.Count != 0)
            {
                continue;
            }
            rows.Add(title.Items, commands);
            title.Items[0].Loaded += (_, _) => refresh();
        }
    }

    /// <summary>The rows as <paramref name="states"/> says.</summary>
    internal void Show(byte[] states, WordsNow words) => rows.Show(states, words);
}
