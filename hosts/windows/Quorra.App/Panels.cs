// Read only the visible panel.
using System;
using System.Collections.Generic;
using System.Collections.ObjectModel;
using System.Linq;
using System.Runtime.InteropServices.WindowsRuntime;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Markup;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using Quorra.Interop;
using DispatcherQueueTimer = Microsoft.UI.Dispatching.DispatcherQueueTimer;

namespace Quorra.App;

/// <summary>The native panels over the library's row vocabulary, beside those with rows of their own.</summary>
internal sealed class WindowPanels
{
    private readonly NavigationView navigation;
    private readonly ComboBox choice;
    private readonly ListView list;
    private readonly TextBlock empty;
    private readonly PagesPanel pages;
    private readonly CommentsPanel comments;
    private readonly FindsPanel finds;
    private readonly Func<QuorraWindow?> window;
    private readonly Action<string, Action> guard;
    private readonly Action<string, Action<QuorraWindow>> commit;
    private readonly List<PanelRow> rows = new();
    // What of them is unfolded, as the list has it, so that a change leaves the rest where it is.
    private readonly ObservableCollection<PanelRow> visible = new();
    private readonly HashSet<PanelRow> collapsed = new(ReferenceEqualityComparer.Instance);
    private bool labels;
    private bool changing;
    private bool dirty = true;
    private bool available = true;
    // Whether the key now down in the list is Enter, which goes where a click only shows.
    private bool entered;
    // The list the rows are of, and whether the library knows the one of the changes to be in sight.
    private int listed = -1;
    private bool changesInSight;
    private bool filesInSight;
    private bool pagesInSight;
    // The same of the list of comments and the list of finds.
    private bool commentsInSight;
    // Until the small pictures beside the lines of What I Changed are looked at again (ADR 11535).
    private readonly DispatcherQueueTimer steps;
    // How large the library draws one, and how soon one is looked for after the lines moved.
    private const int StepWide = 72, StepHigh = 48, StepsSoon = 100;
    private bool findsInSight;

    internal WindowPanels(NavigationView navigation, ComboBox choice, ListView list, TextBlock empty,
        PagesPanel pages, CommentsPanel comments, FindsPanel finds,
        Func<QuorraWindow?> window, Action<string, Action> guard,
        Action<string, Action<QuorraWindow>> commit, Action toThePage)
    {
        this.navigation = navigation;
        this.choice = choice;
        this.list = list;
        this.empty = empty;
        this.pages = pages;
        this.comments = comments;
        this.finds = finds;
        this.window = window;
        this.guard = guard;
        this.commit = commit;
        // The keyboard's frame lies on the edges of a row, so what a row says keeps off them.
        list.ItemTemplate = (DataTemplate)XamlReader.Load(
            "<DataTemplate xmlns=\"http://schemas.microsoft.com/winfx/2006/xaml/presentation\"><StackPanel Padding=\"0,4\" /></DataTemplate>");
        steps = list.DispatcherQueue.CreateTimer();
        steps.IsRepeating = false;
        steps.Tick += (_, _) => guard("the pictures of what was changed", LookAtTheSteps);
        list.Loaded += (_, _) =>
        {
            if (CommentsPanel.Beneath<ScrollViewer>(list) is not ScrollViewer moves) return;
            moves.ViewChanged -= Scrolled;
            moves.ViewChanged += Scrolled;
        };
        navigation.PaneOpened += (_, _) => guard("a panel opened", Refresh);
        navigation.RegisterPropertyChangedCallback(NavigationView.IsPaneOpenProperty, (_, _) => ShowInPane());
        ShowInPane();
        navigation.SizeChanged += (_, _) => Fit();
        choice.SizeChanged += (_, _) => Fit();
        choice.SelectionChanged += (_, _) =>
        {
            if (!changing) { dirty = true; guard("a panel selected", Refresh); }
        };
        list.ContainerContentChanging += (_, args) => guard("a panel row shown", () => Paint(args));
        list.PreviewKeyDown += (_, key) => entered = key.Key == Windows.System.VirtualKey.Enter;
        list.PreviewKeyUp += (_, _) => entered = false;
        list.ItemClick += (_, args) =>
        {
            // WinUI has one event for both. A click leaves the keyboard in the list, to go on choosing.
            bool goes = entered;
            entered = false;
            if (args.ClickedItem is PanelRow row)
            {
                if (row.Kind == Native.QUORRA_ROW_ACTIVATE)
                {
                    commit("a panel item activated", open => open.Activate(row.Number, row.Generation));
                    if (goes) toThePage();
                }
                else if (row.Kind == Native.QUORRA_ROW_EXTRACT && row.Name is string name)
                    commit("an attachment extracted", open => open.Extract(name));
                else if (row.Kind is Native.QUORRA_ROW_SHOW_CHANGE or Native.QUORRA_ROW_BACK_TO
                    or Native.QUORRA_ROW_TAKE_OUT or Native.QUORRA_ROW_COPY_CHANGES)
                {
                    commit("a change acted on", open => open.ActOnAChange(row));
                    if (goes && row.Kind == Native.QUORRA_ROW_SHOW_CHANGE) toThePage();
                }
                else if (row.Kind == Native.QUORRA_ROW_TYPE)
                    guard("a line to type in", () => TypeIn(row));
                else if (row.Kind is Native.QUORRA_ROW_SAY or Native.QUORRA_ROW_SAVE_KNOWN)
                    Says(row, PlaceOf(row), null);
            }
        };
    }

    private void Scrolled(object? sender, ScrollViewerViewChangedEventArgs e) => StepsIn(StepsSoon);

    // The lines in sight are told of in a while, where the list is seen and they are not told of before.
    private void StepsIn(uint milliseconds)
    {
        if (!changesInSight || steps.IsRunning) return;
        steps.Interval = TimeSpan.FromMilliseconds(milliseconds);
        steps.Start();
    }

    // Tells the library which lines are in sight, and shows the pictures that came since.
    private void LookAtTheSteps()
    {
        if (!changesInSight || window() is not QuorraWindow open) return;
        var seen = new List<PastChange>();
        if (list.ItemsPanelRoot is ItemsStackPanel rows && rows.FirstVisibleIndex >= 0)
        {
            for (int at = rows.FirstVisibleIndex; at <= rows.LastVisibleIndex && at < visible.Count; at++)
            {
                if (visible[at].Change is { Pictured: true } line) seen.Add(line);
            }
        }
        (bool changed, uint again) = open.StepsInSight(seen, list.XamlRoot?.RasterizationScale ?? 1);
        if (changed)
        {
            foreach (PanelRow row in visible)
            {
                if (row.Change is { Pictured: true } line && list.ContainerFromItem(row) is ListViewItem item
                    && CommentsPanel.Beneath<Image>(item) is Image room) Fill(room, open.StepPicture(line));
            }
        }
        if (again > 0) StepsIn(again);
    }

    private static void Fill(Image room, Thumbnail? picture) => room.Source = picture is null ? null : Bitmap(picture);

    internal static WriteableBitmap Bitmap(Thumbnail picture)
    {
        PageArea.ToPremultipliedBgra(picture.Pixels);
        var bitmap = new WriteableBitmap(checked((int)picture.Width), checked((int)picture.Height));
        picture.Pixels.CopyTo(bitmap.PixelBuffer);
        bitmap.Invalidate();
        return bitmap;
    }

    private int PlaceOf(PanelRow row) => rows.FindIndex(one => ReferenceEquals(one, row));

    // A row of About acted on, by its place: two of its rows can say the same. One that has gone since is
    // not acted on, and the list is read again.
    private void Says(PanelRow row, int place, string? typed)
    {
        bool done = false;
        commit("a row about the document", open => done = open.ActOnAbout(row, place, typed));
        if (done) return;
        dirty = true;
        guard("a panel updated", Refresh);
    }

    // The line a field of About is typed in, over its row. It is no part of the row, since a list takes the
    // space bar and Enter from what stands in one. Enter says what is typed; so does going elsewhere, where
    // it is another thing than before; Escape leaves the field as it was (ADR 11388).
    private void TypeIn(PanelRow row)
    {
        if (list.ContainerFromItem(row) is not ListViewItem item) return;
        int place = PlaceOf(row);
        string was = row.Name ?? string.Empty;
        string name = row.Title.TrimEnd(':');
        var line = new TextBox { Header = name, Text = was, MinWidth = Math.Clamp(item.ActualWidth, 160, 400) };
        AutomationProperties.SetName(line, name);
        bool entered = false, left = false;
        var over = new Flyout { Content = line, Placement = FlyoutPlacementMode.BottomEdgeAlignedLeft };
        line.PreviewKeyDown += (_, key) =>
        {
            left |= key.Key == Windows.System.VirtualKey.Escape;
            if (key.Key != Windows.System.VirtualKey.Enter) return;
            key.Handled = true;
            entered = true;
            over.Hide();
        };
        over.Opened += (_, _) =>
        {
            line.Focus(FocusState.Programmatic);
            line.SelectAll();
        };
        // After the keyboard went back to the row, which the answer can build again.
        over.Closed += (_, _) => list.DispatcherQueue.TryEnqueue(() =>
        {
            string typed = line.Text;
            if (!left && typed != was) Says(row, place, typed);
            if ((entered || left) && place < rows.Count) TakeKeyboard(rows[place]);
        });
        over.ShowAt(item);
    }

    // The rows have what the pane's button and the choice over them leave, which is taller with large text.
    private void Fit() =>
        list.Height = pages.Height = comments.Height = finds.Height = Math.Max(0, navigation.ActualHeight - 64 - Math.Max(32, choice.ActualHeight));

    // A closed pane is a strip as wide as its button, in which a list and its choice are cut to nothing
    // a person can read.
    private void ShowInPane()
    {
        Visibility open = navigation.IsPaneOpen ? Visibility.Visible : Visibility.Collapsed;
        choice.Visibility = open;
        Visibility rows = empty.Text.Length == 0 ? open : Visibility.Collapsed;
        list.Visibility = Lists(Native.QUORRA_TAB_PAGES) || Lists(Native.QUORRA_TAB_COMMENTS) || Lists(Native.QUORRA_TAB_FINDS)
            ? Visibility.Collapsed : rows;
        pages.Visibility = Lists(Native.QUORRA_TAB_PAGES) ? rows : Visibility.Collapsed;
        comments.Visibility = Lists(Native.QUORRA_TAB_COMMENTS) ? rows : Visibility.Collapsed;
        finds.Visibility = Lists(Native.QUORRA_TAB_FINDS) ? rows : Visibility.Collapsed;
        empty.Visibility = empty.Text.Length == 0 ? Visibility.Collapsed : open;
        guard("what is in sight", Sight);
    }

    private bool Lists(uint tab) => choice.SelectedIndex == (int)tab;

    // Whether anybody sees What I Changed, the pages, the comments and the finds, which the library keeps up while somebody does.
    private void Sight()
    {
        if (commentsInSight != (navigation.IsPaneOpen && Lists(Native.QUORRA_TAB_COMMENTS)) && window() is not null)
        {
            commentsInSight = !commentsInSight;
            bool seen = commentsInSight;
            // Later, because the window may be in the middle of what it owes, and this has it owe more.
            list.DispatcherQueue.TryEnqueue(() => commit("the comments in sight", open =>
            {
                if (seen == commentsInSight) open.CommentsInSight(seen);
            }));
        }
        if (findsInSight != (navigation.IsPaneOpen && Lists(Native.QUORRA_TAB_FINDS)) && window() is not null)
        {
            findsInSight = !findsInSight;
            bool seen = findsInSight;
            if (!seen) finds.Leave();
            list.DispatcherQueue.TryEnqueue(() => commit("the finds in sight", open =>
            {
                if (seen == findsInSight) open.FindsInSight(seen);
            }));
        }
        pagesInSight = navigation.IsPaneOpen && Lists(Native.QUORRA_TAB_PAGES);
        TellOfThePages();
        if (filesInSight != (navigation.IsPaneOpen && Lists(Native.QUORRA_TAB_FILES)) && window() is not null)
        {
            filesInSight = !filesInSight;
            bool seen = filesInSight;
            list.DispatcherQueue.TryEnqueue(() => commit("the files in sight", open =>
            {
                if (seen == filesInSight) open.FilesInSight(seen);
            }));
        }
        bool now = navigation.IsPaneOpen && Lists(Native.QUORRA_TAB_DOCUMENT);
        if (now != changesInSight && window() is QuorraWindow open)
        {
            changesInSight = now;
            open.ChangesInSight(now);
            if (now) StepsIn(StepsSoon);
            else steps.Stop();
        }
    }

    // Each document has a choice of its own, and each is told whether anybody sees it.
    private void TellOfThePages()
    {
        if (window() is QuorraWindow open) open.PagesInSight(pagesInSight);
    }

    /// <summary>The choice in the list of pages, which every press and key may have changed.</summary>
    internal void ThePagesChosen(QuorraWindow open)
    {
        TellOfThePages();
        if (pagesInSight && !dirty) pages.Choice(open);
    }

    /// <summary>The keyboard back in the list of pages, where that is in sight.</summary>
    internal bool ToThePages()
    {
        if (pagesInSight) pages.TakeTheKeyboard();
        return pagesInSight;
    }

    internal void SetAvailable(bool shown, bool open, int? panel)
    {
        available = shown;
        if (shown && panel is >= 0)
        {
            changing = true;
            try
            {
                Label();
                choice.SelectedIndex = panel.Value;
                dirty = true;
            }
            finally { changing = false; }
        }
        navigation.IsPaneVisible = shown;
        navigation.IsPaneOpen = shown && open;
        if (shown && open) guard("a requested panel shown", Refresh);
    }

    internal void Toggle()
    {
        if (available) navigation.IsPaneOpen = !navigation.IsPaneOpen;
    }

    /// <summary>The panel shown, turned to one QUORRA_TAB_*.</summary>
    internal void Show(int tab)
    {
        if (!available) return;
        SetAvailable(true, true, tab);
        if (Lists(Native.QUORRA_TAB_PAGES)) pages.TakeTheKeyboard();
        if (Lists(Native.QUORRA_TAB_COMMENTS)) comments.TakeTheKeyboard();
        if (Lists(Native.QUORRA_TAB_FINDS)) finds.TakeTheKeyboard();
    }

    /// <summary>The list of comments has something else to say.</summary>
    internal void CommentsMoved(QuorraWindow open)
    {
        if (!commentsInSight) return;
        comments.Show(open);
        Dim(open, (int)Native.QUORRA_TAB_COMMENTS);
    }

    /// <summary>The finds are others than they were. The tab says why it is empty, seen or not.</summary>
    internal void FindsMoved(QuorraWindow open)
    {
        if (navigation.IsPaneOpen && labels) Dim(open, (int)Native.QUORRA_TAB_FINDS);
        if (findsInSight) finds.Show(open);
    }

    /// <summary>The panel of What I Changed, with the keyboard on the newest line.</summary>
    internal void ShowTheChanges(int tab)
    {
        Show(tab);
        if (rows.Find(row => row.Change is not null) is PanelRow newest) TakeKeyboard(newest);
    }

    /// <summary>The panels the record names are read again. The one shown stays as it was scrolled and
    /// folded where it is not among them, and another is read when it is chosen (ADR 9827).</summary>
    internal void Changed(IReadOnlyList<bool> remade)
    {
        if (navigation.IsPaneOpen) guard("the empty panels", Dim);
        int tab = Math.Max(0, choice.SelectedIndex);
        if (tab < remade.Count && !remade[tab]) return;
        dirty = true;
        if (navigation.IsPaneOpen) guard("a panel updated", Refresh);
    }

    private void Refresh()
    {
        ShowInPane();
        if (!navigation.IsPaneOpen || window() is not QuorraWindow open) return;
        if (!labels)
        {
            changing = true;
            try
            {
                Label();
                choice.SelectedIndex = 0;
            }
            finally { changing = false; }
        }
        Dim();
        if (!dirty) return;
        uint tab = checked((uint)choice.SelectedIndex);
        List<PanelRow> before = listed == choice.SelectedIndex ? new(rows) : new();
        listed = choice.SelectedIndex;
        rows.Clear();
        if (tab == Native.QUORRA_TAB_COMMENTS || tab == Native.QUORRA_TAB_FINDS)
        {
            // They have rows of their own.
            list.ItemsSource = null;
        }
        else if (tab == Native.QUORRA_TAB_PAGES)
        {
            list.ItemsSource = null;
            pages.Show(open);
        }
        else
        {
            TakeRows(open.Panel(tab), before);
            ShowRows();
        }
        dirty = false;
    }

    // The rows read anew. One that says what it said is the same row, and one about the same change is
    // folded as that one was.
    private void TakeRows(List<PanelRow> read, List<PanelRow> before)
    {
        var folded = new HashSet<PanelRow>(collapsed, ReferenceEqualityComparer.Instance);
        collapsed.Clear();
        foreach (PanelRow row in read)
        {
            int same = before.FindIndex(old => old == row);
            PanelRow now = same < 0 ? row : before[same];
            PanelRow? was = same >= 0 ? now
                : before.Find(old => old.Depth == row.Depth && row.Change is not null && row.Change.IsAbout(old.Change));
            if (same >= 0) before.RemoveAt(same);
            if (was is null ? !now.Expanded : folded.Contains(was)) collapsed.Add(now);
            rows.Add(now);
        }
    }

    // The names of the lists, each an entry of its own so that one can be dimmed.
    private void Label()
    {
        if (labels) return;
        foreach (string label in QuorraWindow.PanelLabels()) choice.Items.Add(new ComboBoxItem { Content = label });
        labels = true;
    }

    // A list that is empty stands dimmed among the others and says why, there and in its own room
    // (ADR 11274). It can still be chosen.
    private void Dim()
    {
        if (window() is not QuorraWindow open) return;
        for (int tab = 0; tab < choice.Items.Count; tab++) Dim(open, tab);
    }

    private void Dim(QuorraWindow open, int tab)
    {
        string why = open.PanelEmpty((uint)tab) ?? string.Empty;
        var entry = (ComboBoxItem)choice.Items[tab];
        entry.Opacity = why.Length == 0 ? 1 : 0.6;
        ToolTipService.SetToolTip(entry, why.Length == 0 ? null : why);
        AutomationProperties.SetHelpText(entry, why);
        if (tab == choice.SelectedIndex && empty.Text != why)
        {
            empty.Text = why;
            ShowInPane();
        }
    }

    private void ShowRows()
    {
        var shown = new List<PanelRow>();
        uint? hiddenBelow = null;
        foreach (PanelRow row in rows)
        {
            if (hiddenBelow is uint depth && row.Depth > depth) continue;
            hiddenBelow = null;
            shown.Add(row);
            if (collapsed.Contains(row)) hiddenBelow = row.Depth;
        }
        if (!ReferenceEquals(list.ItemsSource, visible))
        {
            visible.Clear();
            foreach (PanelRow row in shown) visible.Add(row);
            list.ItemsSource = visible;
            return;
        }
        PanelRow? held = WithTheKeyboard(out int place);
        int first = 0;
        while (first < shown.Count && first < visible.Count && ReferenceEquals(shown[first], visible[first])) first++;
        int last = 0;
        while (last < shown.Count - first && last < visible.Count - first
            && ReferenceEquals(shown[^(last + 1)], visible[^(last + 1)])) last++;
        while (visible.Count > first + last) visible.RemoveAt(first);
        for (int at = first; at < shown.Count - last; at++) visible.Insert(at, shown[at]);
        // The keyboard stays with the change it was at, and else at its place in the list.
        if (held is not null && !shown.Exists(row => ReferenceEquals(row, held)) && shown.Count > 0)
        {
            TakeKeyboard(shown.Find(row => held.Change?.IsAbout(row.Change) == true)
                ?? shown[Math.Min(place, shown.Count - 1)]);
        }
    }

    // The row that has the keyboard, itself or by what stands in it.
    private PanelRow? WithTheKeyboard(out int place)
    {
        place = -1;
        var at = list.XamlRoot is null ? null : FocusManager.GetFocusedElement(list.XamlRoot) as DependencyObject;
        while (at is not null and not ListViewItem) at = VisualTreeHelper.GetParent(at);
        if (at is not ListViewItem item || list.ItemFromContainer(item) is not PanelRow row) return null;
        place = list.IndexFromContainer(item);
        return row;
    }

    // The keyboard on a row, once the list has laid it out.
    private void TakeKeyboard(PanelRow row) => list.DispatcherQueue.TryEnqueue(() => guard("a panel row reached", () =>
    {
        list.ScrollIntoView(row);
        list.UpdateLayout();
        (list.ContainerFromItem(row) as Control)?.Focus(FocusState.Keyboard);
    }));

    private void Paint(ContainerContentChangingEventArgs args)
    {
        if (args.ItemContainer.ContentTemplateRoot is not StackPanel content) return;
        content.Children.Clear();
        content.Opacity = 1;
        if (args.InRecycleQueue || window() is not QuorraWindow open) return;
        args.Handled = true;
        if (args.Item is not PanelRow row) return;
        // What the look of a line of What I Changed says to the eye is in its second line in words, and a
        // field is read with what it holds.
        AutomationProperties.SetName(args.ItemContainer,
            (row.Change is null && row.Kind != Native.QUORRA_ROW_TYPE) || row.Detail.Length == 0 ? row.Title : $"{row.Title}, {row.Detail}");
        var line = new Grid { Margin = new Thickness(Math.Min(row.Depth, 16) * 12, 0, 0, 0), ColumnSpacing = 4 };
        line.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        line.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        content.Opacity = row.Change?.Stands == Native.QUORRA_STANDS_TAKEN_BACK ? 0.6 : 1;
        if (row.Folds)
        {
            var fold = new Button { Padding = new Thickness(4), VerticalAlignment = VerticalAlignment.Top };
            fold.Click += (_, _) => guard("a panel branch folded", () =>
            {
                if (!collapsed.Remove(row)) collapsed.Add(row);
                Folded(fold, row);
                ShowRows();
            });
            Folded(fold, row);
            line.Children.Add(fold);
        }
        if (row.Kind == Native.QUORRA_ROW_TOGGLE)
        {
            var toggle = new CheckBox { Content = row.Title, IsChecked = row.On, IsEnabled = !row.Locked };
            toggle.Checked += (_, _) => commit("a layer enabled", current => current.SetGroup(row, true));
            toggle.Unchecked += (_, _) => commit("a layer disabled", current => current.SetGroup(row, false));
            Grid.SetColumn(toggle, 1);
            line.Children.Add(toggle);
        }
        else
        {
            TextBlock title = Text(row.Title);
            title.VerticalAlignment = VerticalAlignment.Center;
            if (row.Heading) title.FontWeight = Microsoft.UI.Text.FontWeights.SemiBold;
            if (row.Change?.Stands == Native.QUORRA_STANDS_TAKEN_OUT)
                title.TextDecorations = Windows.UI.Text.TextDecorations.Strikethrough;
            Grid.SetColumn(title, 1);
            line.Children.Add(title);
        }
        if (row.Detail.Length > 0)
        {
            // Beneath the words it belongs to, and not beneath the button that folds.
            line.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
            line.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
            TextBlock detail = Text(row.Detail);
            Grid.SetColumn(detail, 1);
            Grid.SetRow(detail, 1);
            line.Children.Add(detail);
        }
        if (row.Change is { Pictured: true } pictured)
        {
            // Its room from the start, so that no line moves when it comes. The words beside it say it all to
            // a screen reader.
            var room = new Image { Width = StepWide, Height = StepHigh, VerticalAlignment = VerticalAlignment.Center };
            AutomationProperties.SetAccessibilityView(room, AccessibilityView.Raw);
            Fill(room, open.StepPicture(pictured));
            line.ColumnDefinitions.Insert(1, new ColumnDefinition { Width = GridLength.Auto });
            foreach (UIElement words in line.Children)
            {
                if (words is TextBlock text) Grid.SetColumn(text, 2);
            }
            Grid.SetColumn(room, 1);
            if (row.Detail.Length > 0) Grid.SetRowSpan(room, 2);
            line.Children.Add(room);
            StepsIn(StepsSoon);
        }
        content.Children.Add(line);
    }

    private void Folded(Button fold, PanelRow row)
    {
        bool shut = collapsed.Contains(row);
        fold.Content = shut ? "▸" : "▾";
        AutomationProperties.SetName(fold, shut ? $"Unfold {row.Title}" : $"Fold {row.Title}");
    }

    private static TextBlock Text(string text) => new() { Text = text, TextWrapping = TextWrapping.Wrap };
}
