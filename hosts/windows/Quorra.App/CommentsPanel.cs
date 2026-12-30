// The list of every comment (ADR 11422). What it holds, finds and does is the library's; here are WinUI's
// controls, which rows are on the screen, and the keyboard.

using System;
using System.Collections.Generic;
using System.Collections.ObjectModel;
using System.Linq;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Data;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Markup;
using Microsoft.UI.Xaml.Media;
using Quorra.Interop;
using Windows.System;
using DispatcherQueuePriority = Microsoft.UI.Dispatching.DispatcherQueuePriority;
using DispatcherQueueTimer = Microsoft.UI.Dispatching.DispatcherQueueTimer;

namespace Quorra.App;

/// <summary>A place in the list and nothing else: what stands there is read as it is drawn.</summary>
internal sealed class CommentRow
{
}

/// <summary>The panel of the comments: a search, two switches, what is done to the chosen rows, and the rows.</summary>
internal sealed class CommentsPanel
{
    // How far a page of the list is, in comments, and how many of the ways to go on are seen at once.
    private const int Leap = 8;
    private const double OffersTall = 160;

    // How many rows may come and go one by one; more are given to the list together.
    private const int OneByOne = 400;

    // How strongly the marked words, the states and the answers are drawn, and how wide the strip in the
    // comment's colour and the side of a colour that is offered are.
    private const double Pale = 0.75;
    private const double Strip = 6;
    private const double Swatch = 16;

    // The least of the rows that stays in sight in a low window, whatever stands over them.
    private const double LeastRows = 160;
    private const double Between = 6;

    // How long after the last key in the search a screen reader is told how many were found.
    private static readonly TimeSpan Rested = TimeSpan.FromMilliseconds(700);

    private readonly Grid room;
    private readonly Func<string, Style> look;
    private readonly Func<QuorraWindow?> window;
    private readonly Action<string, Action> guard;
    private readonly Action<string, Action<QuorraWindow>> commit;
    private readonly Action<string> say;
    private readonly Action toThePage;

    private readonly ScrollViewer over = new();
    private readonly TextBox search = new();
    private readonly StackPanel offers = new();
    private readonly ScrollViewer offered = new() { MaxHeight = OffersTall, Visibility = Visibility.Collapsed };
    private readonly CheckBox pale = new() { MinWidth = 0 };
    private readonly ToggleButton pin = new();
    private readonly TextBlock status;
    private readonly WrapLine acts = new();
    private readonly ListView list = new() { SelectionMode = ListViewSelectionMode.Extended };
    private readonly DispatcherQueueTimer rests;

    private ObservableCollection<CommentRow> rows = new();
    private IReadOnlyList<RowsRun> chosen = Array.Empty<RowsRun>();
    private IReadOnlyList<CommentAct> actsShown = Array.Empty<CommentAct>();
    private IReadOnlyList<CommentOffer> offersShown = Array.Empty<CommentOffer>();

    // What had the keyboard when the search was asked to take it and could not yet.
    private object? keyboardWas;
    private bool pinned;
    private bool asked;

    // What the search held when the library was last told of it or told it.
    private string sought = string.Empty;

    /// <summary>An empty panel in <paramref name="room"/>.</summary>
    internal CommentsPanel(Grid room, Func<string, Style> look, Func<QuorraWindow?> window,
        Action<string, Action> guard, Action<string, Action<QuorraWindow>> commit, Action<string> say,
        Action toThePage)
    {
        this.room = room;
        this.look = look;
        this.window = window;
        this.guard = guard;
        this.commit = commit;
        this.say = say;
        this.toThePage = toThePage;
        status = new TextBlock { Style = look("SettingSentence") };
        rests = room.DispatcherQueue.CreateTimer();
        rests.IsRepeating = false;
        rests.Interval = Rested;
        rests.Tick += (_, _) => guard("the comments found", () => FrameworkElementAutomationPeer
            .CreatePeerForElement(status)?.RaiseAutomationEvent(AutomationEvents.LiveRegionChanged));
        Fill();
        Named(search, "CommentSearch", "Search comments");
        Named(list, "CommentRows", "Comments");
        AutomationProperties.SetAutomationId(pale, "CommentPale");
        AutomationProperties.SetAutomationId(pin, "CommentPin");
        AutomationProperties.SetAutomationId(status, "CommentStatus");
        AutomationProperties.SetLiveSetting(status, AutomationLiveSetting.Polite);
        TheSearch();
        TheRows();
        pale.Click += (_, _) => commit("the switch for the page", open => open.PaleComments(pale.IsChecked == true));
        pin.Click += (_, _) => commit("the list held still", open => open.PinComments(pin.IsChecked == true));
    }

    /// <summary>How tall the panel is.</summary>
    internal double Height
    {
        set
        {
            room.Height = value;
            // With large text what stands over the rows would leave them no room: it scrolls instead.
            over.MaxHeight = Math.Max(value / 2, value - LeastRows - Between);
        }
    }

    internal Visibility Visibility
    {
        set => room.Visibility = value;
    }

    /// <summary>The keyboard into the search, once the panel is laid out.</summary>
    internal void TakeTheKeyboard() => room.DispatcherQueue.TryEnqueue(DispatcherQueuePriority.Low,
        () => guard("the keyboard in the comments", () =>
        {
            // The first time the panel is opened its search may not be on the screen yet, and refuses. It is
            // asked again as the window is laid out, until a person has put the keyboard elsewhere.
            if (!search.Focus(FocusState.Keyboard) && room.XamlRoot is XamlRoot root)
            {
                room.LayoutUpdated -= AskAgain;
                keyboardWas = FocusManager.GetFocusedElement(root);
                room.LayoutUpdated += AskAgain;
            }
        }));

    private void AskAgain(object? sender, object e)
    {
        if (room.XamlRoot is not XamlRoot root || !ReferenceEquals(FocusManager.GetFocusedElement(root), keyboardWas)
            || search.Focus(FocusState.Keyboard))
        {
            room.LayoutUpdated -= AskAgain;
            keyboardWas = null;
        }
    }

    /// <summary>The list as the library has it now.</summary>
    internal void Show(QuorraWindow open)
    {
        CommentsRead now = open.Comments(Holds(search) || Holds(offers));
        bool had = Holds(list);
        search.PlaceholderText = now.Words.Hint;
        pale.Content = now.Words.Pale;
        pin.Content = now.Words.Pin;
        Tells(pale, now.Words.PaleTip);
        Tells(pin, now.Words.PinTip);
        pale.IsChecked = now.Pale;
        pin.IsChecked = pinned = now.Pinned;
        status.Text = now.Status;
        // What is typed is ahead of what the library was told, except in another document.
        if (now.Anew && search.Text != now.Sought)
        {
            sought = now.Sought;
            search.Text = now.Sought;
        }
        bool lost = Move(open, now);
        Choose(now.Chosen);
        ShowOffers(now.Offers);
        ShowActs(now.Acts);
        if (now.Top >= 0 && now.Top < rows.Count)
        {
            list.ScrollIntoView(rows[now.Top], ScrollIntoViewAlignment.Leading);
        }
        if (had && lost)
        {
            if (now.Current >= 0)
            {
                Reach(now.Current);
            }
            else
            {
                TakeTheKeyboard();
            }
        }
    }

    // The parts beneath each other; the rows have what the others leave.
    private void Fill()
    {
        room.Padding = new Thickness(12, 0, 4, 0);
        room.RowSpacing = Between;
        offered.Content = offers;
        var switches = new WrapLine();
        switches.Children.Add(pale);
        switches.Children.Add(pin);
        var parts = new StackPanel { Spacing = Between };
        foreach (FrameworkElement part in new FrameworkElement[] { search, offered, switches, status, acts })
        {
            parts.Children.Add(part);
        }
        over.Content = parts;
        room.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        room.RowDefinitions.Add(new RowDefinition { Height = new GridLength(1, GridUnitType.Star) });
        Grid.SetRow(list, 1);
        room.Children.Add(over);
        room.Children.Add(list);
    }

    private void TheSearch()
    {
        search.TextChanged += (_, _) =>
        {
            string typed = search.Text;
            if (typed == sought)
            {
                return;
            }
            sought = typed;
            rests.Stop();
            rests.Start();
            commit("the comments searched", open => open.SeekComments(typed));
        };
        // The ways to go on are there while the keyboard is here, so they come back with it.
        search.GotFocus += (_, _) => room.DispatcherQueue.TryEnqueue(() => guard("the ways to go on", () =>
        {
            if (search.Text.Length > 0 && offersShown.Count == 0 && Holds(search) && window() is QuorraWindow open)
            {
                Show(open);
            }
        }));
        search.PreviewKeyDown += (_, e) =>
        {
            if (e.Key == VirtualKey.Down)
            {
                e.Handled = true;
                Step(0, false);
            }
            else if (e.Key == VirtualKey.Escape)
            {
                e.Handled = true;
                if (search.Text.Length == 0)
                {
                    toThePage();
                }
                else
                {
                    search.Text = string.Empty;
                }
            }
        };
    }

    private void TheRows()
    {
        list.ItemTemplate = (DataTemplate)XamlReader.Load(
            "<DataTemplate xmlns=\"http://schemas.microsoft.com/winfx/2006/xaml/presentation\"><Grid Padding=\"0,4\" ColumnSpacing=\"8\" /></DataTemplate>");
        list.ItemsSource = rows;
        list.ContainerContentChanging += (_, args) => guard("a comment shown", () =>
        {
            args.Handled = true;
            if (args.InRecycleQueue)
            {
                (args.ItemContainer.ContentTemplateRoot as Grid)?.Children.Clear();
            }
            else if (window() is QuorraWindow open)
            {
                Paint(open, args.ItemContainer, args.ItemIndex);
            }
        });
        list.SelectionChanged += (_, _) => Asked();
        list.DoubleTapped += (_, _) => commit("a comment opened", open => open.OpenComment());
        list.PreviewKeyDown += (_, e) => e.Handled = Pressed(e.Key);
        list.ContextRequested += (_, e) => guard("the menu of a comment", () => MenuAsked(e));
        // Whoever scrolls the list is reading it, so it stays where it is brought: with the wheel, with the
        // bar at its edge and with a finger.
        list.AddHandler(UIElement.PointerWheelChangedEvent, new PointerEventHandler((_, _) => Hold()), true);
        list.AddHandler(UIElement.PointerPressedEvent, new PointerEventHandler((_, e) =>
        {
            if (Above<ScrollBar>(e.OriginalSource) is not null)
            {
                Hold();
            }
        }), true);
        list.Loaded += (_, _) =>
        {
            if (Beneath<ScrollViewer>(list) is ScrollViewer moves)
            {
                moves.DirectManipulationStarted -= Dragged;
                moves.DirectManipulationStarted += Dragged;
            }
        };
    }

    private void Dragged(object? sender, object e) => Hold();

    private void Hold()
    {
        if (!pinned)
        {
            pinned = true;
            commit("the list scrolled", open => open.PinComments(true));
        }
    }

    // A key in the rows: the library knows which of them are comments, so the arrows are its. Whether it
    // meant something here.
    private bool Pressed(VirtualKey key)
    {
        int by = key switch
        {
            VirtualKey.Down => 1,
            VirtualKey.Up => -1,
            VirtualKey.PageDown => Leap,
            VirtualKey.PageUp => -Leap,
            VirtualKey.Home => -int.MaxValue,
            VirtualKey.End => int.MaxValue,
            _ => 0,
        };
        if (by != 0)
        {
            Step(by, MainWindow.Held(VirtualKey.Shift));
            return true;
        }
        switch (key)
        {
            case VirtualKey.Enter:
                commit("a comment opened", open => open.OpenComment());
                return true;
            case VirtualKey.Space:
                commit("a comment ticked", open => open.ActOnComments(Native.QUORRA_COMMENT_ACT_DONE));
                return true;
            case VirtualKey.Delete:
                commit("a comment deleted", open => open.ActOnComments(Native.QUORRA_COMMENT_ACT_DELETE));
                return true;
            default:
                return false;
        }
    }

    private void Step(int by, bool extends)
    {
        int row = -1;
        commit("the next comment", open => row = open.StepComments(by, extends));
        Reach(row);
    }

    // The keyboard on a row, once it is in sight.
    private void Reach(int row) => list.DispatcherQueue.TryEnqueue(() => guard("a comment reached", () =>
    {
        if (row < 0 || row >= rows.Count)
        {
            return;
        }
        list.ScrollIntoView(rows[row]);
        list.UpdateLayout();
        (list.ContainerFromIndex(row) as Control)?.Focus(FocusState.Keyboard);
    }));

    // The rows a person chose are told once the list has done with the press: the answer changes the list.
    private void Asked()
    {
        if (asked || Same(Ranges(), chosen))
        {
            return;
        }
        asked = true;
        list.DispatcherQueue.TryEnqueue(() =>
        {
            asked = false;
            List<RowsRun> now = Ranges();
            if (!Same(now, chosen))
            {
                commit("comments chosen", open => open.ChooseComments(now));
            }
        });
    }

    private List<RowsRun> Ranges()
    {
        var all = new List<RowsRun>();
        foreach (ItemIndexRange range in list.SelectedRanges.OrderBy(range => range.FirstIndex))
        {
            if (all.Count > 0 && all[^1].First + all[^1].Many == range.FirstIndex)
            {
                all[^1] = all[^1] with { Many = all[^1].Many + (int)range.Length };
            }
            else
            {
                all.Add(new RowsRun(range.FirstIndex, (int)range.Length));
            }
        }
        return all;
    }

    private static bool Same(IReadOnlyList<RowsRun> one, IReadOnlyList<RowsRun> other) => one.SequenceEqual(other);

    // The library's choice, which leaves out the names of the pages, shown by the list.
    private void Choose(IReadOnlyList<RowsRun> now)
    {
        chosen = now;
        if (Same(Ranges(), now))
        {
            return;
        }
        if (rows.Count > 0)
        {
            list.DeselectRange(new ItemIndexRange(0, (uint)rows.Count));
        }
        foreach (RowsRun run in now)
        {
            list.SelectRange(new ItemIndexRange(run.First, (uint)run.Many));
        }
    }

    // The window's rows brought to the library's, and those on the screen that say something else drawn again.
    // Whether the row with the keyboard may have gone.
    private bool Move(QuorraWindow open, CommentsRead now)
    {
        if (now.Anew)
        {
            Take(Enumerable.Range(0, now.Rows).Select(_ => new CommentRow()));
            return true;
        }
        int many = now.Changes.Sum(move => Math.Abs(move.Added - move.Removed));
        bool lost = many > OneByOne ? MoveTogether(now.Changes) : MoveOneByOne(open, now.Changes);
        if (rows.Count != now.Rows)
        {
            throw new QuorraException($"the list of comments has {now.Rows} rows and the window {rows.Count}");
        }
        return lost;
    }

    private void Take(IEnumerable<CommentRow> all)
    {
        rows = new ObservableCollection<CommentRow>(all);
        list.ItemsSource = rows;
    }

    // Every row the list is told of one by one costs it a little, and a search that finds one of fifty thousand
    // would hold the window up: the list is given its rows anew, at the row that was at its top.
    private bool MoveTogether(IReadOnlyList<RowsMoved> changes)
    {
        int top = (list.ItemsPanelRoot as ItemsStackPanel)?.FirstVisibleIndex ?? -1;
        CommentRow? held = top >= 0 && top < rows.Count ? rows[top] : null;
        var all = new List<CommentRow>(rows);
        foreach (RowsMoved move in changes)
        {
            all.RemoveRange(move.At, move.Removed);
            all.InsertRange(move.At, Enumerable.Range(0, move.Added).Select(_ => new CommentRow()));
        }
        Take(all);
        if (held is not null && rows.Contains(held))
        {
            list.ScrollIntoView(held, ScrollIntoViewAlignment.Leading);
        }
        return true;
    }

    private bool MoveOneByOne(QuorraWindow open, IReadOnlyList<RowsMoved> changes)
    {
        bool fewer = false;
        var other = new HashSet<CommentRow>(ReferenceEqualityComparer.Instance);
        foreach (RowsMoved move in changes)
        {
            int stay = Math.Min(move.Removed, move.Added);
            for (int row = move.At; row < move.At + stay; row++)
            {
                other.Add(rows[row]);
            }
            for (int gone = stay; gone < move.Removed; gone++)
            {
                rows.RemoveAt(move.At + stay);
                fewer = true;
            }
            for (int come = stay; come < move.Added; come++)
            {
                rows.Insert(move.At + come, new CommentRow());
            }
        }
        if (other.Count > 0 && list.ItemsPanelRoot is Panel panel)
        {
            foreach (ListViewItem item in panel.Children.OfType<ListViewItem>())
            {
                if (list.ItemFromContainer(item) is CommentRow row && other.Contains(row))
                {
                    Paint(open, item, rows.IndexOf(row));
                }
            }
        }
        return fewer;
    }

    private void Paint(QuorraWindow open, SelectorItem item, int at)
    {
        if (item.ContentTemplateRoot is not Grid content)
        {
            return;
        }
        content.Children.Clear();
        content.ColumnDefinitions.Clear();
        if (open.Comment(at) is not CommentRead row)
        {
            return;
        }
        item.HorizontalContentAlignment = HorizontalAlignment.Stretch;
        // A page's name is passed over by the keyboard and chosen by nobody.
        item.IsHitTestVisible = !row.Heading;
        item.IsTabStop = !row.Heading;
        AutomationProperties.SetName(item, row.Spoken);
        AutomationProperties.SetHeadingLevel(item,
            row.Heading ? AutomationHeadingLevel.Level3 : AutomationHeadingLevel.None);
        content.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        content.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        if (!row.Heading)
        {
            Border strip = Coloured(row.Colour);
            strip.Width = Strip;
            strip.Visibility = row.Colour == 0 ? Visibility.Collapsed : Visibility.Visible;
            content.Children.Add(strip);
        }
        var said = new StackPanel { Spacing = 2 };
        Grid.SetColumn(said, 1);
        content.Children.Add(said);
        Part(said, row.Head).FontWeight = Microsoft.UI.Text.FontWeights.SemiBold;
        Part(said, row.Words);
        TextBlock marked = Part(said, row.Marked);
        marked.Opacity = Pale;
        marked.MaxLines = 2;
        marked.TextTrimming = TextTrimming.CharacterEllipsis;
        Part(said, row.Said).Opacity = Pale;
    }

    // The row is heard as one, by its name, so its parts are not heard again.
    private static TextBlock Part(StackPanel into, string words)
    {
        var part = new TextBlock
        {
            Text = words,
            TextWrapping = TextWrapping.Wrap,
            Visibility = words.Length == 0 ? Visibility.Collapsed : Visibility.Visible,
        };
        AutomationProperties.SetAccessibilityView(part, AccessibilityView.Raw);
        into.Children.Add(part);
        return part;
    }

    private Border Coloured(uint colour) => new()
    {
        Style = look("OfAColour"),
        Background = new SolidColorBrush(Windows.UI.Color.FromArgb(
            255, (byte)(colour >> 16), (byte)(colour >> 8), (byte)colour)),
    };

    private void ShowOffers(IReadOnlyList<CommentOffer> now)
    {
        if (now.SequenceEqual(offersShown))
        {
            return;
        }
        offersShown = now;
        offers.Children.Clear();
        offered.Visibility = now.Count == 0 ? Visibility.Collapsed : Visibility.Visible;
        foreach (CommentOffer offer in now)
        {
            var taken = new Button
            {
                Content = new TextBlock { Text = offer.Label, TextWrapping = TextWrapping.Wrap },
                HorizontalAlignment = HorizontalAlignment.Stretch,
                HorizontalContentAlignment = HorizontalAlignment.Left,
            };
            AutomationProperties.SetName(taken, offer.Label);
            taken.Click += (_, _) =>
            {
                search.Focus(FocusState.Programmatic);
                search.Text = offer.Text;
                search.Select(offer.Text.Length, 0);
            };
            offers.Children.Add(taken);
        }
    }

    // The buttons stay while they are the same ones; built again, the keyboard goes back to the one it was on.
    private void ShowActs(IReadOnlyList<CommentAct> now)
    {
        if (now.SequenceEqual(actsShown))
        {
            return;
        }
        int held = -1;
        for (int at = 0; at < acts.Children.Count; at++)
        {
            if (Holds(acts.Children[at]))
            {
                held = (int)actsShown[at].Button.Which;
            }
        }
        actsShown = now;
        acts.Children.Clear();
        foreach (CommentAct act in now)
        {
            ButtonBase button = NoteBox.Button(act.Button, () => commit("comments acted on",
                open => open.ActOnComments(act.Button.Which)), say);
            AutomationProperties.SetAutomationId(button, $"CommentAct{act.Button.Which}");
            if (act.Colour != 0)
            {
                Border swatch = Coloured(act.Colour);
                swatch.Width = swatch.Height = Swatch;
                button.Content = swatch;
                AutomationProperties.SetName(button, act.Button.Label);
            }
            acts.Children.Add(button);
            if (act.Button.Which == held)
            {
                room.DispatcherQueue.TryEnqueue(() => button.Focus(FocusState.Keyboard));
            }
        }
        if (now.Count == 0 && held >= 0)
        {
            TakeTheKeyboard();
        }
    }

    // The menu of a row, by the right button, a long press or the menu key: what the buttons over the rows do,
    // for the rows that are chosen. A row that is not one of them is chosen first, as by a click (ADR 11445).
    private void MenuAsked(ContextRequestedEventArgs e)
    {
        if (Above<ListViewItem>(e.OriginalSource) is not ListViewItem item)
        {
            return;
        }
        e.Handled = true;
        int row = list.IndexFromContainer(item);
        if (row < 0)
        {
            return;
        }
        if (!chosen.Any(run => row >= run.First && row < run.First + run.Many))
        {
            commit("a comment chosen for its menu", open => open.ChooseComments(new List<RowsRun> { new(row, 1) }));
        }
        bool pointed = e.TryGetPosition(item, out Windows.Foundation.Point at);
        // The library's answer to the choice comes first: it says which acts there are.
        list.DispatcherQueue.TryEnqueue(() => guard("the menu of a comment shown", () =>
        {
            if (actsShown.Count == 0 || (list.ContainerFromIndex(row) as ListViewItem) is not ListViewItem now)
            {
                return;
            }
            var where = new FlyoutShowOptions();
            if (pointed)
            {
                where.Position = at;
            }
            MenuOfActs().ShowAt(now, where);
        }));
    }

    private MenuFlyout MenuOfActs()
    {
        var menu = new MenuFlyout();
        foreach (CommentAct act in actsShown)
        {
            BoxButton button = act.Button;
            MenuFlyoutItem line = button.On is bool on ? new ToggleMenuFlyoutItem { IsChecked = on } : new MenuFlyoutItem();
            line.Text = button.Label;
            // As on the buttons: one that can do nothing now can still be reached, since its tip says why.
            line.Opacity = button.Enabled ? 1.0 : CommandLook.Dimmed;
            AutomationProperties.SetItemStatus(line, button.Enabled ? string.Empty : "Unavailable");
            Tells(line, button.Tip);
            line.Click += (_, _) =>
            {
                if (button.Enabled)
                {
                    commit("comments acted on", open => open.ActOnComments(button.Which));
                }
                else
                {
                    say(button.Tip);
                }
            };
            menu.Items.Add(line);
        }
        string name = chosen.Sum(run => run.Many) > 1 ? "For these comments" : "For this comment";
        menu.Opened += (_, _) => PointerMenu.Name<MenuFlyoutPresenter>(menu.Items[0], name);
        return menu;
    }

    // Whether the keyboard is on `one` or in it.
    private bool Holds(UIElement one) => room.XamlRoot is not null
        && Faces.IsWithin(FocusManager.GetFocusedElement(room.XamlRoot) as DependencyObject, one);

    private static void Named(DependencyObject one, string id, string name)
    {
        AutomationProperties.SetAutomationId(one, id);
        AutomationProperties.SetName(one, name);
    }

    private static void Tells(DependencyObject one, string tip)
    {
        ToolTipService.SetToolTip(one, tip);
        AutomationProperties.SetHelpText(one, tip);
    }

    private static T? Above<T>(object? source)
        where T : DependencyObject
    {
        var at = source as DependencyObject;
        while (at is not null and not T)
        {
            at = VisualTreeHelper.GetParent(at);
        }
        return at as T;
    }

    private static T? Beneath<T>(DependencyObject from)
        where T : DependencyObject
    {
        for (int child = 0; child < VisualTreeHelper.GetChildrenCount(from); child++)
        {
            DependencyObject one = VisualTreeHelper.GetChild(from, child);
            if ((one as T ?? Beneath<T>(one)) is T found)
            {
                return found;
            }
        }
        return null;
    }
}
