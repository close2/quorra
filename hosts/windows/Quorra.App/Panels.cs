// Read only the visible panel. Thumbnails are decoded only for realized page rows.
using System;
using System.Collections.Generic;
using System.Linq;
using System.Runtime.InteropServices.WindowsRuntime;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Markup;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using Quorra.Interop;

namespace Quorra.App;

/// <summary>The native panels over the library's row vocabulary, with lazy page thumbnails.</summary>
internal sealed class WindowPanels
{
    private readonly NavigationView navigation;
    private readonly ComboBox choice;
    private readonly ListView list;
    private readonly TextBlock empty;
    private readonly Func<QuorraWindow?> window;
    private readonly Action<string, Action> guard;
    private readonly Action<string, Action<QuorraWindow>> commit;
    private readonly List<PanelRow> rows = new();
    private readonly HashSet<PanelRow> collapsed = new(ReferenceEqualityComparer.Instance);
    private bool labels;
    private bool changing;
    private bool dirty = true;
    private bool available = true;
    // Whether the key now down in the list is Enter, which goes where a click only shows.
    private bool entered;

    internal WindowPanels(NavigationView navigation, ComboBox choice, ListView list, TextBlock empty,
        Func<QuorraWindow?> window, Action<string, Action> guard,
        Action<string, Action<QuorraWindow>> commit, Action toThePage)
    {
        this.navigation = navigation;
        this.choice = choice;
        this.list = list;
        this.empty = empty;
        this.window = window;
        this.guard = guard;
        this.commit = commit;
        list.ItemTemplate = (DataTemplate)XamlReader.Load(
            "<DataTemplate xmlns=\"http://schemas.microsoft.com/winfx/2006/xaml/presentation\"><StackPanel /></DataTemplate>");
        navigation.PaneOpened += (_, _) => guard("a panel opened", Refresh);
        navigation.RegisterPropertyChangedCallback(NavigationView.IsPaneOpenProperty, (_, _) => ShowInPane());
        ShowInPane();
        navigation.SizeChanged += (_, resized) => list.Height = Math.Max(0, resized.NewSize.Height - 96);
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
            if (args.ClickedItem is int page)
            {
                commit("a page selected", open => open.GoToPage(page));
                if (goes) toThePage();
            }
            else if (args.ClickedItem is PanelRow row)
            {
                if (row.Kind == Native.QUORRA_ROW_ACTIVATE)
                {
                    commit("a panel item activated", open => open.Activate(row.Number, row.Generation));
                    if (goes) toThePage();
                }
                else if (row.Kind == Native.QUORRA_ROW_EXTRACT && row.Name is string name)
                    commit("an attachment extracted", open => open.Extract(name));
            }
        };
    }

    // A closed pane is a strip as wide as its button, in which a list and its choice are cut to nothing
    // a person can read.
    private void ShowInPane()
    {
        Visibility open = navigation.IsPaneOpen ? Visibility.Visible : Visibility.Collapsed;
        choice.Visibility = open;
        list.Visibility = empty.Text.Length == 0 ? open : Visibility.Collapsed;
        empty.Visibility = empty.Text.Length == 0 ? Visibility.Collapsed : open;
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
        if (available) SetAvailable(true, true, tab);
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
        rows.Clear();
        collapsed.Clear();
        if (tab == Native.QUORRA_TAB_PAGES)
        {
            // Enumerating indices does not read page dictionaries or decode thumbnails.
            list.ItemsSource = Enumerable.Range(0, open.PageCount);
        }
        else
        {
            rows.AddRange(open.Panel(tab));
            foreach (PanelRow row in rows) if (!row.Expanded) collapsed.Add(row);
            ShowRows();
        }
        dirty = false;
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
        for (int tab = 0; tab < choice.Items.Count; tab++)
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
    }

    private void ShowRows()
    {
        var visible = new List<PanelRow>();
        uint? hiddenBelow = null;
        foreach (PanelRow row in rows)
        {
            if (hiddenBelow is uint depth && row.Depth > depth) continue;
            hiddenBelow = null;
            visible.Add(row);
            if (collapsed.Contains(row)) hiddenBelow = row.Depth;
        }
        list.ItemsSource = visible;
    }

    private void Paint(ContainerContentChangingEventArgs args)
    {
        if (args.ItemContainer.ContentTemplateRoot is not StackPanel content) return;
        content.Children.Clear();
        if (args.InRecycleQueue || window() is not QuorraWindow open) return;
        args.Handled = true;
        if (args.Item is int page)
        {
            string label = open.PageLabel(page);
            // A screen reader would read the place in the list, counted from nought.
            AutomationProperties.SetName(args.ItemContainer, $"Page {label}");
            content.Children.Add(Text(label));
            if (open.Thumbnail(page) is Thumbnail thumbnail)
            {
                PageArea.ToPremultipliedBgra(thumbnail.Pixels);
                var bitmap = new WriteableBitmap(checked((int)thumbnail.Width), checked((int)thumbnail.Height));
                thumbnail.Pixels.CopyTo(bitmap.PixelBuffer);
                bitmap.Invalidate();
                content.Children.Add(new Image { Source = bitmap, MaxHeight = 180, MaxWidth = 220,
                    Stretch = Stretch.Uniform, HorizontalAlignment = HorizontalAlignment.Left });
                if (thumbnail.Departures != 0)
                    content.Children.Add(Text("The document's thumbnail does not meet its format constraints."));
            }
            return;
        }
        if (args.Item is not PanelRow row) return;
        AutomationProperties.SetName(args.ItemContainer, row.Title);
        var line = new StackPanel { Orientation = Orientation.Horizontal,
            Margin = new Thickness(Math.Min(row.Depth, 16) * 12, 0, 0, 0), Spacing = 4 };
        int index = rows.FindIndex(candidate => ReferenceEquals(candidate, row));
        if (index >= 0 && index + 1 < rows.Count && rows[index + 1].Depth > row.Depth)
        {
            var fold = new Button { Content = collapsed.Contains(row) ? "▸" : "▾",
                Padding = new Thickness(4) };
            fold.Click += (_, _) => guard("a panel branch folded", () =>
            {
                if (!collapsed.Remove(row)) collapsed.Add(row);
                ShowRows();
            });
            line.Children.Add(fold);
        }
        if (row.Kind == Native.QUORRA_ROW_TOGGLE)
        {
            var toggle = new CheckBox { Content = row.Title, IsChecked = row.On, IsEnabled = !row.Locked };
            toggle.Checked += (_, _) => commit("a layer enabled", current => current.SetGroup(row, true));
            toggle.Unchecked += (_, _) => commit("a layer disabled", current => current.SetGroup(row, false));
            line.Children.Add(toggle);
        }
        else line.Children.Add(Text(row.Title));
        content.Children.Add(line);
        if (row.Detail.Length > 0) content.Children.Add(Text(row.Detail));
    }

    private static TextBlock Text(string text) => new() { Text = text, TextWrapping = TextWrapping.Wrap };
}
