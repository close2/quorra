// The list of pages, in which pages are chosen (ADRs 11705, 11755). What a press or a key chooses is the
// library's answer, one set of rules for every window: WinUI's own choosing is a picture of that answer and
// never a second one. Thumbnails are decoded only for the rows WinUI has made.

using System;
using System.Collections.Generic;
using System.Collections.ObjectModel;
using System.Linq;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Data;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Markup;
using Microsoft.UI.Xaml.Media;
using Quorra.Interop;
using Windows.Foundation;
using Windows.System;

namespace Quorra.App;

/// <summary>The choice as a list draws it.</summary>
/// <param name="Count">How many pages are chosen.</param>
/// <param name="At">The page the keyboard is on.</param>
/// <param name="Times">Another number whenever what is to be drawn of the choice is another.</param>
internal readonly record struct PagesChosen(int Count, int At, ulong Times);

internal sealed unsafe partial class QuorraWindow
{
    /// <summary>The list of pages is on the screen, or is not: a choice nobody sees does nothing.</summary>
    internal void PagesInSight(bool now) =>
        Library.Check("quorra_window_pages_seen", Native.quorra_window_pages_seen(handle, now));

    /// <summary>The button went down on <paramref name="page"/>. A page that has gone since is no page.</summary>
    internal void PressPage(int page, bool shift, bool control) => StillAPage("quorra_window_page_press",
        Native.quorra_window_page_press(handle, checked((nuint)page), shift, control));

    /// <summary>It came up, having moved away meanwhile or not.</summary>
    internal void ReleasePage(bool dragged) =>
        Library.Check("quorra_window_page_release", Native.quorra_window_page_release(handle, dragged));

    /// <summary>A key in the list, which has <paramref name="down"/> whole rows in sight: a QUORRA_CAME_*.</summary>
    internal uint KeyInPages(uint key, bool shift, bool control, int down)
    {
        uint came = 0;
        Library.Check("quorra_window_page_key",
            Native.quorra_window_page_key(handle, key, shift, control, 1, checked((nuint)down), &came));
        return came;
    }

    /// <summary>Whether <paramref name="page"/> is chosen.</summary>
    internal bool IsPageChosen(int page)
    {
        byte chosen = 0;
        StillAPage("quorra_window_page_is_chosen",
            Native.quorra_window_page_is_chosen(handle, checked((nuint)page), &chosen));
        return chosen != 0;
    }

    /// <summary>The choice as it is now, or null where there is no page.</summary>
    internal PagesChosen? ChosenPages()
    {
        nuint count = 0, at = 0;
        ulong times = 0;
        int status = Native.quorra_window_pages_chosen(handle, &count, &at, &times);
        if (status == Native.QUORRA_NO_ANSWER)
        {
            return null;
        }
        Library.Check("quorra_window_pages_chosen", status);
        return new PagesChosen(checked((int)count), checked((int)at), times);
    }

    /// <summary>What stands under the list: how many are chosen, where it is more than one.</summary>
    internal string PagesSay() => Library.ReadTextOrNone("quorra_window_pages_say",
        (into, cap, needed) => Native.quorra_window_pages_say(handle, into, cap, needed)) ?? string.Empty;

    private static void StillAPage(string entryPoint, int status)
    {
        if (status != Native.QUORRA_OUT_OF_RANGE)
        {
            Library.Check(entryPoint, status);
        }
    }
}

/// <summary>The list of pages, and the line under it that says how many are chosen.</summary>
internal sealed class PagesPanel
{
    // How far the pointer moves with the button down before the press is no click any more.
    private const double Slack = 4;

    private readonly Grid room;
    private readonly ListView list;
    private readonly TextBlock says;
    private readonly Func<QuorraWindow?> window;
    private readonly Action<string, Action> guard;
    private readonly Action<string, Action<QuorraWindow>> commit;
    private readonly Action<KeyRoutedEventArgs> otherKey;
    private readonly Action<FrameworkElement, Point?> menu;
    private readonly Action toThePage;
    private readonly ObservableCollection<int> pages = new();
    private ulong? drawn;
    // How the keyboard comes to the page it is on, while a press or a key of a person is acted on.
    private FocusState? follows;
    // Where the button went down on a page, and whether it has moved away since.
    private (Point At, bool Dragged)? pressed;
    // Another number with every press and key of a person, to tell what WinUI chose by itself from what a
    // screen reader asked for.
    private int inputs;

    /// <summary>An empty list in <paramref name="room"/>. <paramref name="otherKey"/> is given the keys that are
    /// not the list's, and <paramref name="menu"/> opens the menu for the chosen pages beside an element.</summary>
    internal PagesPanel(Grid room, Func<string, Style> look, Func<QuorraWindow?> window,
        Action<string, Action> guard, Action<string, Action<QuorraWindow>> commit,
        Action<KeyRoutedEventArgs> otherKey, Action<FrameworkElement, Point?> menu, Action toThePage)
    {
        this.room = room;
        this.window = window;
        this.guard = guard;
        this.commit = commit;
        this.otherKey = otherKey;
        this.menu = menu;
        this.toThePage = toThePage;
        list = new ListView
        {
            SelectionMode = ListViewSelectionMode.Extended,
            IsItemClickEnabled = false,
            ItemsSource = pages,
            // The keyboard's frame lies on the edges of a row, so what a row says keeps off them.
            ItemTemplate = (DataTemplate)XamlReader.Load(
                "<DataTemplate xmlns=\"http://schemas.microsoft.com/winfx/2006/xaml/presentation\"><StackPanel Padding=\"0,4\" /></DataTemplate>"),
        };
        AutomationProperties.SetAutomationId(list, "PageRows");
        AutomationProperties.SetName(list, "Pages");
        says = new TextBlock
        {
            Style = look("SettingSentence"),
            Margin = new Thickness(16, 4, 16, 4),
            Visibility = Visibility.Collapsed,
        };
        AutomationProperties.SetAutomationId(says, "PagesSay");
        AutomationProperties.SetLiveSetting(says, AutomationLiveSetting.Polite);
        room.RowDefinitions.Add(new RowDefinition { Height = new GridLength(1, GridUnitType.Star) });
        room.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        room.Children.Add(list);
        Grid.SetRow(says, 1);
        room.Children.Add(says);
        list.ContainerContentChanging += (_, args) => guard("a page's row shown", () =>
        {
            args.Handled = true;
            if (args.ItemContainer is ListViewItem row)
            {
                Paint(row, args.InRecycleQueue ? null : args.ItemIndex);
            }
        });
        list.PreviewKeyDown += (_, e) => guard("a key in the list of pages", () => Key(e));
        // WinUI's own rows take a press and mark it handled; the list hears of it all the same.
        list.AddHandler(UIElement.PointerPressedEvent, new PointerEventHandler(Pressed), true);
        list.AddHandler(UIElement.PointerMovedEvent, new PointerEventHandler(Moved), true);
        list.AddHandler(UIElement.PointerReleasedEvent, new PointerEventHandler(Released), true);
        list.AddHandler(UIElement.PointerCaptureLostEvent, new PointerEventHandler(Lost), true);
        list.AddHandler(UIElement.TappedEvent, new TappedEventHandler(Tapped), true);
        list.SelectionChanged += (_, _) => ChosenByWinUI();
        list.ContextRequested += (_, e) => guard("the menu of the pages", () => Menu(e));
        // Tab comes to the page the keyboard was on, which is also where the arrows go on from.
        list.GettingFocus += (_, e) =>
        {
            if (e.FocusState == FocusState.Keyboard && !Faces.IsWithin(e.OldFocusedElement, list)
                && window()?.ChosenPages() is PagesChosen now && Row(now.At) is ListViewItem at
                && !ReferenceEquals(at, e.NewFocusedElement))
            {
                e.TrySetNewFocusedElement(at);
            }
        };
    }

    /// <summary>How tall the panel is.</summary>
    internal double Height
    {
        set => room.Height = value;
    }

    internal Visibility Visibility
    {
        set => room.Visibility = value;
    }

    /// <summary>Whether the keyboard is in the list.</summary>
    internal bool HasTheKeyboard =>
        list.XamlRoot is not null && Faces.IsWithin(FocusManager.GetFocusedElement(list.XamlRoot) as DependencyObject, list);

    /// <summary>The pages as they are now. The rows that stay stay, so the list does not move.</summary>
    internal void Show(QuorraWindow open)
    {
        int count = open.PageCount;
        while (pages.Count > count)
        {
            pages.RemoveAt(pages.Count - 1);
        }
        while (pages.Count < count)
        {
            pages.Add(pages.Count);
        }
        foreach ((int page, ListViewItem row) in Made())
        {
            Paint(row, page);
        }
        drawn = null;
        Choice(open);
    }

    /// <summary>The choice as it is now, drawn where it is another one.</summary>
    internal void Choice(QuorraWindow open)
    {
        if (open.ChosenPages() is not PagesChosen now || now.Times == drawn)
        {
            return;
        }
        drawn = now.Times;
        Draw(open);
        string said = open.PagesSay();
        if (says.Text != said)
        {
            says.Text = said;
            says.Visibility = said.Length > 0 ? Visibility.Visible : Visibility.Collapsed;
            FrameworkElementAutomationPeer.CreatePeerForElement(says)
                ?.RaiseAutomationEvent(AutomationEvents.LiveRegionChanged);
        }
        if (follows is not null || HasTheKeyboard)
        {
            Follow(now.At, follows ?? FocusState.Keyboard);
        }
        else
        {
            list.ScrollIntoView(now.At < pages.Count ? pages[now.At] : null);
        }
    }

    /// <summary>The keyboard on the page it was on, once the list is laid out.</summary>
    internal void TakeTheKeyboard() => list.DispatcherQueue.TryEnqueue(Microsoft.UI.Dispatching.DispatcherQueuePriority.Low,
        () => guard("the keyboard in the pages", () =>
        {
            if (window()?.ChosenPages() is PagesChosen now)
            {
                Follow(now.At, FocusState.Keyboard);
            }
        }));

    // The row of `page` in sight and with the keyboard.
    private void Follow(int page, FocusState how)
    {
        if (page >= pages.Count)
        {
            return;
        }
        list.ScrollIntoView(pages[page]);
        list.UpdateLayout();
        if (Row(page) is ListViewItem row)
        {
            Keyboard.Give(row, how, guard);
        }
    }

    private ListViewItem? Row(int page) => list.ContainerFromIndex(page) as ListViewItem;

    // The rows WinUI has made, in sight and a little beyond.
    private IEnumerable<(int Page, ListViewItem Row)> Made()
    {
        if (list.ItemsPanelRoot is not ItemsStackPanel made || made.FirstCacheIndex < 0)
        {
            yield break;
        }
        for (int page = made.FirstCacheIndex; page <= made.LastCacheIndex && page < pages.Count; page++)
        {
            if (Row(page) is ListViewItem row)
            {
                yield return (page, row);
            }
        }
    }

    private bool[] Chosen(QuorraWindow open) => Enumerable.Range(0, pages.Count).Select(open.IsPageChosen).ToArray();

    private bool[] Shown()
    {
        var chosen = new bool[pages.Count];
        foreach (ItemIndexRange range in list.SelectedRanges)
        {
            for (int page = range.FirstIndex; page <= range.LastIndex && page < chosen.Length; page++)
            {
                chosen[page] = true;
            }
        }
        return chosen;
    }

    // WinUI's choosing made the library's, run by run, so that a screen reader hears of what changed alone.
    private void Draw(QuorraWindow open)
    {
        bool[] wanted = Chosen(open);
        bool[] had = Shown();
        for (int from = 0; from < wanted.Length;)
        {
            int to = from + 1;
            while (to < wanted.Length && wanted[to] == wanted[from] && had[to] == had[from])
            {
                to++;
            }
            if (wanted[from] != had[from])
            {
                var run = new ItemIndexRange(from, checked((uint)(to - from)));
                if (wanted[from])
                {
                    list.SelectRange(run);
                }
                else
                {
                    list.DeselectRange(run);
                }
            }
            from = to;
        }
    }

    // WinUI chose something by itself. Once the press or the key it may come from has been heard, the list
    // shows the library's choice again; where no person's press came, a screen reader asked for it, and that
    // is told to the library.
    private void ChosenByWinUI()
    {
        if (window() is not QuorraWindow open || Chosen(open).SequenceEqual(Shown()))
        {
            return;
        }
        int before = inputs;
        list.DispatcherQueue.TryEnqueue(() => guard("pages chosen by a screen reader", () =>
        {
            if (window() is not QuorraWindow now)
            {
                return;
            }
            bool[] had = Chosen(now);
            bool[] asked = Shown();
            if (had.Length != asked.Length || had.SequenceEqual(asked))
            {
                return;
            }
            if (before != inputs || pressed is not null)
            {
                Draw(now);
                return;
            }
            int only = asked.Count(is_ => is_) == 1 ? Array.IndexOf(asked, true) : -1;
            commit("pages chosen", told =>
            {
                if (only >= 0)
                {
                    told.PressPage(only, false, false);
                    told.ReleasePage(false);
                    return;
                }
                foreach (int page in Enumerable.Range(0, asked.Length).Where(page => asked[page] != had[page]))
                {
                    told.PressPage(page, false, true);
                    told.ReleasePage(false);
                }
            });
        }));
    }

    // Each key is the library's first. What is not the list's means what it means over the page, but for the
    // keys with which one leaves the list.
    private void Key(KeyRoutedEventArgs e)
    {
        bool shift = MainWindow.Held(VirtualKey.Shift);
        bool control = MainWindow.Held(VirtualKey.Control);
        if (MainWindow.Held(VirtualKey.Menu) || e.Key is VirtualKey.Tab or VirtualKey.F6 || Keys.Of(e.Key, shift) is not uint key)
        {
            return;
        }
        inputs++;
        uint came = Native.QUORRA_CAME_NOT_HERE;
        follows = FocusState.Keyboard;
        commit("a key in the list of pages", open => came = open.KeyInPages(key, shift, control, RowsInSight()));
        follows = null;
        if (came == Native.QUORRA_CAME_NOT_HERE)
        {
            otherKey(e);
            return;
        }
        e.Handled = true;
        if (came == Native.QUORRA_CAME_BACK_TO_THE_PAGE)
        {
            toThePage();
        }
    }

    // How many rows fit in the list whole, by the height of those that are there.
    private int RowsInSight()
    {
        double tallest = Made().Select(one => one.Row.ActualHeight).DefaultIfEmpty(0).Max();
        return tallest > 0 ? Math.Max(1, (int)(list.ActualHeight / tallest)) : 1;
    }

    private int? PageOf(object? source)
    {
        var at = source as DependencyObject;
        while (at is not null and not ListViewItem)
        {
            at = VisualTreeHelper.GetParent(at);
        }
        int page = at is ListViewItem row ? list.IndexFromContainer(row) : -1;
        return page < 0 ? null : page;
    }

    // A finger that goes down may be about to scroll; its tap is a press.
    private void Pressed(object sender, PointerRoutedEventArgs e)
    {
        PointerPoint(e, out Point at, out bool left);
        if (!left || PageOf(e.OriginalSource) is not int page)
        {
            return;
        }
        inputs++;
        pressed = (at, false);
        bool shift = MainWindow.Held(VirtualKey.Shift), control = MainWindow.Held(VirtualKey.Control);
        follows = FocusState.Pointer;
        commit("a page pressed", open => open.PressPage(page, shift, control));
        follows = null;
    }

    private void Moved(object sender, PointerRoutedEventArgs e)
    {
        if (pressed is not (Point from, false))
        {
            return;
        }
        PointerPoint(e, out Point at, out _);
        if (Math.Abs(at.X - from.X) > Slack || Math.Abs(at.Y - from.Y) > Slack)
        {
            pressed = (from, true);
        }
    }

    private void Released(object sender, PointerRoutedEventArgs e) => Ends(pressed?.Dragged ?? false);

    private void Lost(object sender, PointerRoutedEventArgs e) => Ends(pressed?.Dragged ?? false);

    private void Ends(bool dragged)
    {
        if (pressed is null)
        {
            return;
        }
        inputs++;
        pressed = null;
        commit("a page released", open => open.ReleasePage(dragged));
    }

    private void Tapped(object sender, TappedRoutedEventArgs e)
    {
        if (e.PointerDeviceType == Microsoft.UI.Input.PointerDeviceType.Touch && PageOf(e.OriginalSource) is int page)
        {
            inputs++;
            Press(page);
        }
    }

    private void Press(int page) => commit("a page pressed", open =>
    {
        open.PressPage(page, false, false);
        open.ReleasePage(false);
    });

    private void PointerPoint(PointerRoutedEventArgs e, out Point at, out bool left)
    {
        Microsoft.UI.Input.PointerPoint point = e.GetCurrentPoint(list);
        at = point.Position;
        left = e.Pointer.PointerDeviceType != Microsoft.UI.Input.PointerDeviceType.Touch
            && point.Properties.IsLeftButtonPressed;
    }

    // The menu is for the chosen pages, and a page pointed at that is none of them is chosen first, as in a
    // list of files.
    private void Menu(ContextRequestedEventArgs e)
    {
        if (window() is not QuorraWindow open)
        {
            return;
        }
        inputs++;
        if (e.TryGetPosition(list, out Point at))
        {
            if (PageOf(e.OriginalSource) is int page)
            {
                e.Handled = true;
                if (!open.IsPageChosen(page))
                {
                    Press(page);
                }
                menu(list, at);
            }
        }
        else if (open.ChosenPages() is PagesChosen now)
        {
            e.Handled = true;
            menu(Row(now.At) ?? (FrameworkElement)list, null);
        }
    }

    private void Paint(ListViewItem row, int? shown)
    {
        if (row.ContentTemplateRoot is not StackPanel content)
        {
            return;
        }
        content.Children.Clear();
        if (shown is not int page || window() is not QuorraWindow open)
        {
            return;
        }
        string label = open.PageLabel(page);
        // A screen reader would read the place in the list, counted from nought.
        AutomationProperties.SetName(row, $"Page {label}");
        content.Children.Add(Text(label));
        if (open.Thumbnail(page) is Thumbnail thumbnail)
        {
            content.Children.Add(new Image { Source = WindowPanels.Bitmap(thumbnail), MaxHeight = 180, MaxWidth = 220,
                Stretch = Stretch.Uniform, HorizontalAlignment = HorizontalAlignment.Left });
            if (thumbnail.Departures != 0)
            {
                content.Children.Add(Text("The document's thumbnail does not meet its format constraints."));
            }
        }
    }

    private static TextBlock Text(string text) => new() { Text = text, TextWrapping = TextWrapping.Wrap };
}
