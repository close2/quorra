// The ribbon (ADR 11204): the line of tabs, and beneath it the groups of the open tab, large pictures
// over their words. What stands where, what gives way in a narrow window, which letter reaches what and
// what a press of a tab means are the library's answers, the same the Qt and the GTK window show.
//
// Each group is made in the three shapes a width can give it, of which one is shown: an element says how
// wide it is only while it is there, and what gives way depends on all three.

using System;
using System.Collections.Generic;
using System.Linq;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Quorra.Interop;
using Point = Windows.Foundation.Point;
using VirtualKey = Windows.System.VirtualKey;

namespace Quorra.App;

/// <summary>The rooms of the ribbon in the window.</summary>
/// <param name="Around">All of it that stands above the page.</param>
/// <param name="Line">The line of tabs.</param>
/// <param name="Beneath">Where the groups stand beneath the tabs.</param>
/// <param name="Over">Where they stand over the page while they are folded away.</param>
internal sealed record RibbonRooms(FrameworkElement Around, Grid Line, Border Beneath, Border Over);

/// <summary>The ribbon.</summary>
internal sealed class Ribbon
{
    // How many small buttons stand over one another.
    private const int Rows = 3;

    // The mark at the end of a button that opens a menu, as WinUI draws it.
    private const double Chevron = 12;

    // How far under a tab's edge the middle of its letter stands: between the tab's word and the first
    // words of the groups, neither of which it covers.
    private const double LetterUnderTab = 3;

    private sealed record Stand(Standing Place, FrameworkElement? Shown);

    // One group in each of its shapes, with the buttons a letter can reach in each.
    private sealed class Shown
    {
        internal required RibbonGroup Group { get; init; }
        internal required NamedLine All { get; init; }
        internal required Dressed Large { get; init; }
        internal required Dressed Small { get; init; }
        internal required DropDownButton One { get; init; }
        internal (int Large, int Small, int One) Widths { get; set; } = (-1, -1, -1);
        internal uint Shape { get; set; } = Native.QUORRA_SHAPE_LARGE;

        // Whether anything of the group is more than seldom wanted; else it is one button in each shape.
        internal bool InSight => Group.Large.Count + Group.Small.Count > 0;
    }

    private sealed record Dressed(
        FrameworkElement Whole, IReadOnlyList<(Standing Place, ButtonBase Button)> Buttons, DropDownButton? Name);

    private readonly RibbonRooms rooms;
    private readonly Func<string, Style> look;
    private readonly Action<uint, int> step;
    private readonly Action leave;
    private readonly List<Stand> stands = new();
    private readonly List<RibbonTab> tabs = new();
    private readonly List<Shown> groups = new();
    private readonly StackPanel body = new()
    {
        Orientation = Orientation.Horizontal,
        Padding = new Thickness(8, RibbonHeights.Around / 2, 8, 0),
    };
    private WindowTools? tools;
    private IReadOnlyList<TabWords> words = Array.Empty<TabWords>();
    private IReadOnlyList<Standing> lost = Array.Empty<Standing>();
    private TabWords fileWords = new(string.Empty, string.Empty, string.Empty);
    private RibbonHeights heights = RibbonHeights.For(1);
    private DropDownButton? file;
    private DropDownButton? oneTab;
    private NamedLine? strip;
    private Button? more;
    private quorra_ribbon stands_as;
    private int built = -1;
    private double room;

    /// <summary>The ribbon in its <paramref name="rooms"/>, drawn with the styles <paramref name="look"/>
    /// names; <paramref name="step"/> takes a QUORRA_STEP_* and the tab it is about.</summary>
    internal Ribbon(RibbonRooms rooms, Func<string, Style> look, Action<uint, int> step, Action leave)
    {
        this.rooms = rooms;
        this.look = look;
        this.step = step;
        this.leave = leave;
        rooms.Around.KeyDown += OnKeyDown;
        rooms.Over.KeyDown += OnKeyDown;
        // The letters of Alt stand where a tip would hide them.
        AccessKeyManager.IsDisplayModeEnabledChanged += (_, _) =>
        {
            if (AccessKeyManager.IsDisplayModeEnabled)
            {
                Faces.PutTipsAway(rooms.Around);
            }
        };
    }

    /// <summary>The tools whose buttons and fields stand in the ribbon.</summary>
    internal void Uses(WindowTools owner) => tools = owner;

    /// <summary>Whether its groups stand over the page now.</summary>
    internal bool IsOverThePage => stands_as.body == 2;

    /// <summary>The room it will take, kept in the window's own colour before anything of it is made.</summary>
    internal void KeepRoom(quorra_ribbon state)
    {
        stands_as = state;
        heights = RibbonHeights.For(new Windows.UI.ViewManagement.UISettings().TextScaleFactor);
        rooms.Line.Height = heights.Line;
        rooms.Beneath.Height = state.body == 0 ? heights.Body : 0;
        rooms.Over.Height = heights.Body;
    }

    /// <summary>Everything of it taken away again.</summary>
    internal void Clear()
    {
        rooms.Line.Children.Clear();
        rooms.Line.ColumnDefinitions.Clear();
        rooms.Beneath.Child = null;
        rooms.Over.Child = null;
        rooms.Over.Visibility = Visibility.Collapsed;
        body.Children.Clear();
        stands.Clear();
        tabs.Clear();
        groups.Clear();
        lost = Array.Empty<Standing>();
        file = null;
        oneTab = null;
        strip = null;
        more = null;
        built = -1;
    }

    /// <summary>The line of tabs made, and the groups of the open tab.</summary>
    internal void Make()
    {
        words = RibbonTable.Tabs();
        fileWords = RibbonTable.File();
        KeepRoom(stands_as);
        foreach (Standing place in RibbonTable.Places(Native.QUORRA_RIBBON_LINE))
        {
            FrameworkElement? shown = place.Kind switch
            {
                Native.QUORRA_PLACE_FILE => MakeFile(),
                Native.QUORRA_PLACE_TABS => MakeTabs(),
                Native.QUORRA_PLACE_COMMAND => Faces.Flat((ButtonBase)tools!.Make(place.Kind, place.Row)!),
                _ => tools!.Make(place.Kind, place.Row),
            };
            stands.Add(new Stand(place, shown));
            rooms.Line.ColumnDefinitions.Add(new ColumnDefinition
            {
                Width = place.Kind == Native.QUORRA_PLACE_SPACE
                    ? new GridLength(1, GridUnitType.Star)
                    : GridLength.Auto,
            });
            if (shown is not null)
            {
                shown.Margin = new Thickness(0, 0, 4, 0);
                shown.VerticalAlignment = VerticalAlignment.Center;
                Grid.SetColumn(shown, rooms.Line.ColumnDefinitions.Count - 1);
                rooms.Line.Children.Add(shown);
            }
        }
        more = Faces.Flat(new Button { Content = new SymbolIcon(Symbol.More), VerticalAlignment = VerticalAlignment.Top });
        AutomationProperties.SetName(more, "More Tools");
        ToolTipService.SetToolTip(more, "Shows the tools that have no room here.");
        more.Flyout = MenuOf(() => groups
            .Where(group => group.Shape == Native.QUORRA_SHAPE_MORE)
            .SelectMany((group, at) => at == 0
                ? group.Group.Whole
                : group.Group.Whole.Prepend(new Standing(Native.QUORRA_PLACE_LINE, 0))));
        Show(stands_as);
    }

    /// <summary>The ribbon as the library says it stands.</summary>
    internal void Show(quorra_ribbon state)
    {
        bool another = state.tab != built;
        bool elsewhere = state.body != stands_as.body;
        stands_as = state;
        if (file is null)
        {
            // Not made: its room alone is there.
            rooms.Beneath.Height = state.body == 0 ? heights.Body : 0;
            return;
        }
        if (another)
        {
            Open(checked((int)state.tab));
        }
        Border into = state.body == 2 ? rooms.Over : rooms.Beneath;
        bool moved = into.Child != body && state.body != 1;
        if (moved)
        {
            rooms.Beneath.Child = null;
            rooms.Over.Child = null;
            into.Child = body;
        }
        rooms.Beneath.Height = state.body == 0 ? heights.Body : 0;
        rooms.Beneath.Visibility = state.body == 0 ? Visibility.Visible : Visibility.Collapsed;
        rooms.Over.Visibility = state.body == 2 ? Visibility.Visible : Visibility.Collapsed;
        if (another || moved || elsewhere)
        {
            Faces.PutTipsAway(rooms.Around);
            Fit(room);
        }
    }

    /// <summary>What gives way where the ribbon has <paramref name="wide"/> logical pixels.</summary>
    internal void Fit(double wide)
    {
        room = wide;
        if (wide <= 0 || file is null || rooms.Around.Visibility == Visibility.Collapsed)
        {
            return;
        }
        FitLine();
        if (stands_as.body != 1)
        {
            FitBody();
        }
        GiveLetters();
    }

    /// <summary>Whether <paramref name="one"/> stands in the ribbon.</summary>
    internal bool Holds(DependencyObject? one) => Faces.IsWithin(one, rooms.Around, rooms.Over);

    /// <summary>The keyboard goes to the open tab, or to the button that stands for all of them.</summary>
    internal bool TakeKeyboard()
    {
        if (oneTab is { Visibility: Visibility.Visible })
        {
            return oneTab.Focus(FocusState.Keyboard);
        }
        return stands_as.tab < tabs.Count && tabs[(int)stands_as.tab].Focus(FocusState.Keyboard);
    }

    /// <summary>Alt with a letter that no tab in sight shows: a tab behind the one button, or one that
    /// has the commands of a menu without a tab. Whether there is such a tab.</summary>
    internal bool Reach(char letter)
    {
        if (file is null || rooms.Around.Visibility == Visibility.Collapsed)
        {
            return false;
        }
        // Those in sight are WinUI's own access keys, which act on the character that follows this key.
        bool each = strip is { Visibility: Visibility.Visible };
        if (fileWords.Letters.IndexOf(letter) > 0)
        {
            file.Flyout.ShowAt(file);
            return true;
        }
        for (int tab = 0; tab < words.Count; tab++)
        {
            int at = words[tab].Letters.IndexOf(letter);
            if (at > 0 || (at == 0 && !each && tab != stands_as.tab))
            {
                step(Native.QUORRA_STEP_REACH_TAB, tab);
                return true;
            }
        }
        return false;
    }

    private DropDownButton MakeFile()
    {
        file = Faces.Flat(new DropDownButton { Content = fileWords.Name });
        AutomationProperties.SetName(file, fileWords.Name);
        AutomationProperties.SetHelpText(file, fileWords.Means);
        ToolTipService.SetToolTip(file, fileWords.Means);
        file.AccessKey = fileWords.Letters[..1];
        LetterUnder(file);
        // What the line has no room for stands at the menu's end, but for what is in it anyway.
        file.Flyout = MenuOf(() =>
        {
            IReadOnlyList<Standing> always = RibbonTable.Places(Native.QUORRA_RIBBON_FILE);
            List<Standing> rest = lost.Where(place => place.IsCommand && !always.Contains(place)).ToList();
            return rest.Count == 0
                ? always
                : always.Append(new Standing(Native.QUORRA_PLACE_LINE, 0)).Concat(rest);
        });
        return file;
    }

    // The tabs, and the one button that stands for them in a narrow window.
    private Grid MakeTabs()
    {
        strip = new NamedLine("Tools", AutomationControlType.Tab);
        for (int at = 0; at < words.Count; at++)
        {
            strip.Children.Add(MakeTab(at));
        }
        strip.PreviewKeyDown += OnTabKey;
        oneTab = Faces.Flat(new DropDownButton());
        var choices = new MenuFlyout();
        for (int at = 0; at < words.Count; at++)
        {
            int tab = at;
            var choice = new MenuFlyoutItem { Text = words[at].Name };
            AutomationProperties.SetHelpText(choice, words[at].Means);
            choice.Click += (_, _) => step(Native.QUORRA_STEP_REACH_TAB, tab);
            choices.Items.Add(choice);
        }
        oneTab.Flyout = choices;
        string tip = CommandTable.Word(Native.QUORRA_TOOLS_TEXT_TASK_TIP);
        AutomationProperties.SetHelpText(oneTab, tip);
        ToolTipService.SetToolTip(oneTab, tip);
        OpensByLetter(oneTab, () => (int)stands_as.tab);
        LetterUnder(oneTab);
        var both = new Grid();
        both.Children.Add(strip);
        both.Children.Add(oneTab);
        return both;
    }

    private RibbonTab MakeTab(int at)
    {
        var face = new Grid();
        face.Children.Add(new TextBlock { Text = words[at].Name, VerticalAlignment = VerticalAlignment.Center });
        // Which tab is open is said by a line under it and not by a colour alone.
        face.Children.Add(new Border
        {
            Style = look("RibbonOpenTab"),
            Height = 3,
            VerticalAlignment = VerticalAlignment.Bottom,
            Opacity = 0,
        });
        RibbonTab tab = Faces.Flat(new RibbonTab { Content = face, Height = heights.Line - 8 });
        tab.Padding = new Thickness(10, 0, 10, 0);
        tab.VerticalContentAlignment = VerticalAlignment.Stretch;
        AutomationProperties.SetName(tab, words[at].Name);
        AutomationProperties.SetHelpText(tab, words[at].Means);
        ToolTipService.SetToolTip(tab, words[at].Means);
        tab.AccessKey = words[at].Letters[..1];
        OpensByLetter(tab, () => at);
        LetterUnder(tab);
        tab.Click += (_, _) =>
        {
            // The keyboard comes along from another button of the tools, which may be about to go, and
            // stays in a field or on the page.
            if (FocusManager.GetFocusedElement(tab.XamlRoot) is ButtonBase from && Holds(from))
            {
                tab.Focus(FocusState.Programmatic);
            }
            step(Native.QUORRA_STEP_PRESS_TAB, at);
        };
        tabs.Add(tab);
        return tab;
    }

    // A tab's letter opens it and shows the letters of what is in it. It never folds, as a click on the
    // open tab does, and the groups are there before WinUI looks for their letters.
    private void OpensByLetter(UIElement button, Func<int> tab)
    {
        button.IsAccessKeyScope = true;
        button.ExitDisplayModeOnAccessKeyInvoked = false;
        button.AccessKeyInvoked += (_, invoked) =>
        {
            invoked.Handled = true;
            step(Native.QUORRA_STEP_REACH_TAB, tab());
            body.UpdateLayout();
            PlaceLetters();
        };
    }

    // The letters of the line of tabs stand in one line, each at the lower edge of its own button. WinUI
    // would choose above or beneath for each by itself.
    private void LetterUnder(UIElement button)
    {
        button.KeyTipPlacementMode = KeyTipPlacementMode.Center;
        button.KeyTipVerticalOffset = (heights.Line - 8) / 2 + LetterUnderTab;
    }

    // The letter of a command stands on that command's own picture, and that of a group on the mark that
    // says it opens: beside a button there is no room that is not another button's.
    private void PlaceLetters()
    {
        IEnumerable<ButtonBase> all = groups
            .SelectMany(group => group.Large.Buttons.Concat(group.Small.Buttons).Select(one => one.Button)
                .Concat(new ButtonBase?[] { group.Large.Name, group.Small.Name, group.One }.OfType<ButtonBase>()))
            .Append(more!);
        foreach (ButtonBase button in all.Where(one => one.AccessKey.Length != 0 && one.ActualWidth > 0))
        {
            var middle = new Point(button.ActualWidth / 2, button.ActualHeight / 2);
            Point at = Faces.PictureOf(button) is FrameworkElement picture
                ? picture.TransformToVisual(button)
                    .TransformPoint(new Point(picture.ActualWidth / 2, picture.ActualHeight / 2))
                : new Point(button.ActualWidth - button.Padding.Right - Chevron / 2, middle.Y);
            button.KeyTipPlacementMode = KeyTipPlacementMode.Center;
            button.KeyTipHorizontalOffset = at.X - middle.X;
            button.KeyTipVerticalOffset = at.Y - middle.Y;
        }
    }

    // The groups of `tab` in place of those that stand, and its tab marked.
    private void Open(int tab)
    {
        built = tab;
        for (int at = 0; at < tabs.Count; at++)
        {
            tabs[at].Open = at == tab;
            ((UIElement)((Grid)tabs[at].Content).Children[1]).Opacity = at == tab ? 1 : 0;
            // The keyboard comes to the open one, and goes on from it with the arrows.
            tabs[at].IsTabStop = at == tab;
        }
        oneTab!.Content = words[tab].Name;
        AutomationProperties.SetName(oneTab, $"Tools: {words[tab].Name}");
        var old = groups.SelectMany(group => group.Large.Buttons.Concat(group.Small.Buttons))
            .Select(one => one.Button).ToHashSet();
        tools!.Forget(old.Contains);
        body.Children.Clear();
        groups.Clear();
        foreach (RibbonGroup group in RibbonTable.Groups(tab))
        {
            Shown shown = Dress(group);
            groups.Add(shown);
            body.Children.Add(shown.All);
        }
        body.Children.Add(more!);
        tools.ShowAgain();
    }

    // `group` in each of its shapes, with the line that parts it from the next.
    private Shown Dress(RibbonGroup group)
    {
        var all = new NamedLine(group.Name, AutomationControlType.ToolBar)
        {
            // Tab goes from group to group and the arrows within one, as in every toolbar.
            TabFocusNavigation = KeyboardNavigationMode.Once,
            XYFocusKeyboardNavigation = XYFocusKeyboardNavigationMode.Enabled,
        };
        // The first picture its tools have, as `Group::pictured` says it for the other windows.
        string picture = group.Whole.Where(place => place.Kind != Native.QUORRA_PLACE_LINE)
            .Select(WindowTools.LargePicture).FirstOrDefault(data => data.Length > 0) ?? string.Empty;
        DropDownButton one = Faces.Flat(new DropDownButton
        {
            Content = Faces.Over(picture, group.Lines),
            VerticalAlignment = VerticalAlignment.Top,
            Flyout = MenuOf(() => group.Whole),
        });
        NameOpening(one, group.Name, "Opens the rest of these tools.");
        Dressed large = DressAs(group, group.Large, group.Small);
        Dressed small = DressAs(group, Array.Empty<Standing>(), group.Large.Concat(group.Small).ToList());
        all.Children.Add(large.Whole);
        all.Children.Add(small.Whole);
        all.Children.Add(one);
        all.Children.Add(new Border
        {
            Style = look("RibbonRule"),
            Width = 1,
            Margin = new Thickness(4, 4, 4, 4),
        });
        return new Shown { Group = group, All = all, Large = large, Small = small, One = one };
    }

    private Dressed DressAs(RibbonGroup group, IReadOnlyList<Standing> over, IReadOnlyList<Standing> beside)
    {
        var buttons = new List<(Standing, ButtonBase)>();
        var things = new StackPanel { Orientation = Orientation.Horizontal, Height = heights.Things };
        foreach (Standing place in over)
        {
            ButtonBase button = tools!.InTheRibbon(place, over: true);
            button.VerticalAlignment = VerticalAlignment.Stretch;
            button.VerticalContentAlignment = VerticalAlignment.Top;
            buttons.Add((place, button));
            things.Children.Add(button);
        }
        foreach (Standing[] three in beside.Chunk(Rows))
        {
            var column = new StackPanel();
            foreach (Standing place in three)
            {
                ButtonBase button = tools!.InTheRibbon(place, over: false);
                button.Height = heights.Small;
                button.HorizontalAlignment = HorizontalAlignment.Stretch;
                button.HorizontalContentAlignment = HorizontalAlignment.Left;
                buttons.Add((place, button));
                column.Children.Add(button);
            }
            things.Children.Add(column);
        }
        var whole = new StackPanel();
        whole.Children.Add(things);
        DropDownButton? name = null;
        if (group.Behind.Count == 0)
        {
            // The group itself is called so, and is not read twice.
            TextBlock said = Faces.Words(group.Name);
            said.Style = look("RibbonGroupName");
            said.Height = heights.Name;
            said.Padding = new Thickness(0, 3, 0, 0);
            AutomationProperties.SetAccessibilityView(said, AccessibilityView.Raw);
            whole.Children.Add(said);
        }
        else
        {
            name = Faces.Flat(new DropDownButton
            {
                Content = Faces.Words(group.Name),
                Height = heights.Name,
                HorizontalAlignment = HorizontalAlignment.Center,
                Flyout = MenuOf(() => group.Behind),
            });
            name.Padding = new Thickness(6, 0, 6, 0);
            NameOpening(name, $"More: {group.Name}", "What is seldom wanted of these tools.");
            whole.Children.Add(name);
        }
        return new Dressed(whole, buttons, name);
    }

    private static void NameOpening(FrameworkElement button, string name, string means)
    {
        AutomationProperties.SetName(button, name);
        AutomationProperties.SetHelpText(button, means);
        ToolTipService.SetToolTip(button, means);
    }

    // A menu whose rows are read as it opens, so that each shows what it can do then.
    private MenuFlyout MenuOf(Func<IEnumerable<Standing>> places)
    {
        var menu = new MenuFlyout();
        menu.Opening += (_, _) =>
        {
            menu.Items.Clear();
            tools!.FillMenu(menu.Items, places(), lines: true);
        };
        return menu;
    }

    private void FitLine()
    {
        int one = ToolLine.Width(oneTab!);
        int each = ToolLine.Width(strip!);
        var widths = new int[stands.Count];
        for (int at = 0; at < widths.Length; at++)
        {
            Stand stand = stands[at];
            widths[at] = stand.Place.Kind == Native.QUORRA_PLACE_TABS
                ? each + 4
                : stand.Shown is FrameworkElement shown && tools!.Wanted(stand.Place.Kind) ? ToolLine.Width(shown) : 0;
        }
        (bool alone, bool[] stays) = RibbonTable.FitLine(widths, one + 4, (int)Math.Floor(room));
        strip!.Visibility = alone ? Visibility.Collapsed : Visibility.Visible;
        oneTab!.Visibility = alone ? Visibility.Visible : Visibility.Collapsed;
        for (int at = 0; at < stays.Length; at++)
        {
            if (stands[at].Shown is FrameworkElement shown)
            {
                shown.Visibility = stays[at] && tools!.Wanted(stands[at].Place.Kind)
                    ? Visibility.Visible
                    : Visibility.Collapsed;
            }
        }
        lost = stands.Where((_, at) => !stays[at]).Select(stand => stand.Place).ToList();
    }

    private void FitBody()
    {
        foreach (Shown group in groups.Where(group => group.Widths.One < 0))
        {
            // The line at the group's end, with the room beside it.
            const int End = 9;
            group.All.Visibility = Visibility.Visible;
            int one = ToolLine.Width(group.One) + End;
            group.Widths = group.InSight
                ? (ToolLine.Width(group.Large.Whole) + End, ToolLine.Width(group.Small.Whole) + End, one)
                : (one, one, one);
        }
        int dots = ToolLine.Width(more!);
        byte[] shapes = RibbonTable.Fit(groups.Select(group => group.Widths).ToList(), (int)Math.Floor(room), dots);
        for (int at = 0; at < shapes.Length; at++)
        {
            Take(groups[at], shapes[at]);
        }
        more!.Visibility = shapes.Contains((byte)Native.QUORRA_SHAPE_MORE) ? Visibility.Visible : Visibility.Collapsed;
    }

    private static void Take(Shown group, uint shape)
    {
        static Visibility If(bool there) => there ? Visibility.Visible : Visibility.Collapsed;
        group.Shape = shape;
        group.Large.Whole.Visibility = If(group.InSight && shape == Native.QUORRA_SHAPE_LARGE);
        group.Small.Whole.Visibility = If(group.InSight && shape == Native.QUORRA_SHAPE_SMALL);
        group.One.Visibility = If(!group.InSight || shape == Native.QUORRA_SHAPE_ONE);
        group.All.Visibility = If(shape != Native.QUORRA_SHAPE_MORE);
    }

    // The library's letters on what is in sight, shown by WinUI once the tab's own letter was typed.
    private void GiveLetters()
    {
        IReadOnlyList<Reached> letters = RibbonTable.Letters(built);
        UIElement owner = oneTab is { Visibility: Visibility.Visible } ? oneTab : tabs[built];
        oneTab!.AccessKey = words[built].Letters[..1];
        void Give(UIElement? button, string letter)
        {
            if (button is not null)
            {
                button.AccessKey = letter;
                button.AccessKeyScopeOwner = owner;
            }
        }
        Give(more, string.Empty);
        for (int at = 0; at < groups.Count; at++)
        {
            Shown group = groups[at];
            string whole = letters.FirstOrDefault(
                one => one.Reach == Native.QUORRA_REACH_GROUP && one.About == at).Letter ?? string.Empty;
            foreach (Dressed dressed in new[] { group.Large, group.Small })
            {
                bool there = dressed.Whole.Visibility == Visibility.Visible;
                foreach ((Standing place, ButtonBase button) in dressed.Buttons)
                {
                    uint reach = place.Kind == Native.QUORRA_PLACE_MENU
                        ? Native.QUORRA_REACH_MENU
                        : Native.QUORRA_REACH_COMMAND;
                    string? letter = letters.FirstOrDefault(
                        one => one.Reach == reach && one.About == place.Row).Letter;
                    Give(button, there ? letter ?? string.Empty : string.Empty);
                }
                Give(dressed.Name, there ? whole : string.Empty);
            }
            Give(group.One, group.One.Visibility == Visibility.Visible ? whole : string.Empty);
            if (group.Shape == Native.QUORRA_SHAPE_MORE && more!.AccessKey.Length == 0)
            {
                Give(more, whole);
            }
        }
    }

    // The arrows go from tab to tab, which opens as it is reached, and Down goes into the groups.
    private void OnTabKey(object sender, KeyRoutedEventArgs e)
    {
        int last = tabs.Count - 1;
        int at = tabs.FindIndex(tab => tab.FocusState != FocusState.Unfocused);
        int by = strip!.FlowDirection == FlowDirection.RightToLeft ? -1 : 1;
        int? to = e.Key switch
        {
            VirtualKey.Left => at - by,
            VirtualKey.Right => at + by,
            VirtualKey.Home => 0,
            VirtualKey.End => last,
            _ => null,
        };
        if (at >= 0 && to is int next)
        {
            e.Handled = true;
            next = Math.Clamp(next, 0, last);
            step(Native.QUORRA_STEP_REACH_TAB, next);
            tabs[next].Focus(FocusState.Keyboard);
        }
        else if (at >= 0 && e.Key == VirtualKey.Down)
        {
            e.Handled = true;
            if (stands_as.body == 1)
            {
                step(Native.QUORRA_STEP_REACH_TAB, at);
                body.UpdateLayout();
            }
            (FocusManager.FindFirstFocusableElement(body) as Control)?.Focus(FocusState.Keyboard);
        }
    }

    // Escape goes back one step: what stands over the page goes, and then the page has the keyboard.
    private void OnKeyDown(object sender, KeyRoutedEventArgs e)
    {
        if (e.Key != VirtualKey.Escape || e.Handled)
        {
            return;
        }
        e.Handled = true;
        if (IsOverThePage)
        {
            TakeKeyboard();
            step(Native.QUORRA_STEP_PUT_AWAY, 0);
        }
        else
        {
            leave();
        }
    }
}
