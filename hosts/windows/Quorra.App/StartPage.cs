// The window while it has no document: Open… large, a place to drop a file, a tile for each errand (Errands.cs),
// and beneath them the last files, where the person wants them remembered (ADRs 11405 and 11443). What is listed, its words and what each press
// means are the library's; a file chosen here opens in this window.
using System;
using System.Collections.Generic;
using System.Linq;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Quorra.Interop;

namespace Quorra.App;

/// <summary>One of the last files.</summary>
/// <param name="Name">Its name.</param>
/// <param name="Sentence">When it was opened, or that it is gone, and its folder.</param>
/// <param name="Place">Its whole path.</param>
/// <param name="Gone">Whether it is not there any more.</param>
internal sealed record LastFile(string Name, string Sentence, string Place, bool Gone);

/// <summary>What the library has for a window without a document: the last files and the words.</summary>
internal sealed unsafe class Starting : IDisposable
{
    private readonly QuorraSettings settings;
    private nint start;

    private Starting(nint start, QuorraSettings settings)
    {
        this.start = start;
        this.settings = settings;
        Files = Listed();
    }

    /// <summary>The last files as the disk has them now, or null for a window that reads no settings.</summary>
    internal static Starting? Read(QuorraSettings settings)
    {
        nint start = 0;
        int status = Native.quorra_start_read(settings.Handle, &start);
        if (status == Native.QUORRA_NO_ANSWER)
        {
            return null;
        }
        Library.Check("quorra_start_read", status);
        return new Starting(start, settings);
    }

    /// <summary>The files, the one opened last first, as they were when this was read, or last searched.</summary>
    internal IReadOnlyList<LastFile> Files { get; private set; }

    /// <summary>Only the files with these words in their name or folder.</summary>
    internal void Search(string typed)
    {
        Library.Check("quorra_start_search", Native.quorra_start_search(start, typed));
        Files = Listed();
    }

    /// <summary>No more files are remembered: the sentence that says so.</summary>
    internal string DoNotRemember()
    {
        Library.Check("quorra_start_do_not_remember", Native.quorra_start_do_not_remember(start));
        return Words(Native.QUORRA_START_SAID);
    }

    /// <summary>The small picture of the first page of the file in the row, or null where there is none.</summary>
    internal Thumbnail? Picture(int row)
    {
        nint taken = 0;
        int status = Native.quorra_start_picture(start, checked((nuint)row), &taken);
        if (status == Native.QUORRA_NO_ANSWER)
        {
            return null;
        }
        Library.Check("quorra_start_picture", status);
        return QuorraWindow.Taken(taken);
    }

    /// <summary>The words of <paramref name="part"/>, a QUORRA_START_*.</summary>
    internal string Words(uint part, int row = 0) => Library.ReadText("quorra_start_text",
        (into, cap, needed) => Native.quorra_start_text(start, part, checked((nuint)row), into, cap, needed));

    /// <summary>The file in the row is forgotten: the sentence that says so.</summary>
    internal string Forget(int row)
    {
        Library.Check("quorra_start_forget", Native.quorra_start_forget(start, checked((nuint)row)));
        return Words(Native.QUORRA_START_SAID);
    }

    /// <summary>Every file is.</summary>
    internal string ForgetAll()
    {
        Library.Check("quorra_start_forget_all", Native.quorra_start_forget_all(start));
        return Words(Native.QUORRA_START_SAID);
    }

    /// <summary>The window for the file in the row, or null where it cannot be opened.</summary>
    internal QuorraWindow? Open(int row)
    {
        nint window = 0;
        int status = Native.quorra_start_open(start, settings.Handle, checked((nuint)row), &window);
        return Opened("quorra_start_open", status, window);
    }

    /// <summary>The window for what was open the last time, or null where it cannot be opened.</summary>
    internal QuorraWindow? OpenLastTime()
    {
        nint window = 0;
        int status = Native.quorra_start_open_last_time(start, settings.Handle, &window);
        return Opened("quorra_start_open_last_time", status, window);
    }

    public void Dispose()
    {
        Native.quorra_start_free(start);
        start = 0;
    }

    private static QuorraWindow? Opened(string entryPoint, int status, nint window)
    {
        // What was there when the list was read may have gone since.
        if (status is Native.QUORRA_UNREADABLE or Native.QUORRA_NO_ANSWER)
        {
            return null;
        }
        Library.Check(entryPoint, status);
        return QuorraWindow.Of(window);
    }

    private List<LastFile> Listed() =>
        Enumerable.Range(0, checked((int)Native.quorra_start_len(start))).Select(Row).ToList();

    private LastFile Row(int row)
    {
        byte gone = 0;
        Library.Check("quorra_start_gone", Native.quorra_start_gone(start, checked((nuint)row), &gone));
        return new LastFile(Words(Native.QUORRA_START_ROW, row), Words(Native.QUORRA_START_ROW_SENTENCE, row),
            Words(Native.QUORRA_START_ROW_PLACE, row), gone != 0);
    }
}

/// <summary>What the page's area shows until there is a document.</summary>
internal sealed class StartPage
{
    // The widest the list becomes, and the room around it.
    private const double Widest = 640;
    // The room of a small picture, which has twice as many pixels.
    private const double PictureWide = 54, PictureHigh = 72;

    private readonly Grid room;
    private readonly PageArea area;
    private readonly Func<string, Style> look;
    private readonly Func<QuorraSettings?> settings;
    private readonly Action<string, Action> guard;
    private readonly Action openOne;
    private readonly Action<Func<QuorraWindow?>> open;
    private readonly Action<string> forgotten;
    private readonly Func<ErrandTiles> errands;
    private readonly Action stop;
    private Button? large;
    private ErrandTiles? tiles;
    // The tile pressed last, which has the keyboard again when what it led to is over; -1 for none.
    private int pressed = -1;
    // What is said while an archive copy is made, and whether one is.
    private StackPanel? working;
    private bool works;
    private Starting? starting;
    // The rooms of the small pictures, by the file's row; others after a search.
    private List<Border> rooms = new();

    /// <param name="openOne">Open…, with the system's dialogue.</param>
    /// <param name="open">Takes the window a press here opened; null where it could not be.</param>
    /// <param name="forgotten">Something was forgotten: the sentence that says so.</param>
    /// <param name="errands">Makes the tiles.</param>
    /// <param name="stop">What an errand is making is not wanted.</param>
    internal StartPage(Grid room, PageArea area, Func<string, Style> look, Func<QuorraSettings?> settings,
        Action<string, Action> guard, Action openOne, Action<Func<QuorraWindow?>> open, Action<string> forgotten,
        Func<ErrandTiles> errands, Action stop)
    {
        this.room = room;
        this.area = area;
        this.look = look;
        this.settings = settings;
        this.guard = guard;
        this.openOne = openOne;
        this.open = open;
        this.forgotten = forgotten;
        this.errands = errands;
        this.stop = stop;
    }

    /// <summary>Whether it is what the window shows.</summary>
    internal bool Stands => room.Visibility == Visibility.Visible;

    /// <summary>Shows it, with the last files as they are now.</summary>
    internal void Show()
    {
        starting?.Dispose();
        starting = settings() is QuorraSettings read ? Starting.Read(read) : null;
        room.Children.Clear();
        rooms = new();
        large = null;
        tiles = null;
        working = null;
        if (starting is not Starting shown)
        {
            return;
        }
        var column = new StackPanel { Spacing = 8, MaxWidth = Widest, Padding = new Thickness(24, 40, 24, 24) };
        large = new Button
        {
            Content = shown.Words(Native.QUORRA_START_OPEN),
            Style = (Style)Application.Current.Resources["AccentButtonStyle"],
            FontSize = 20,
            Padding = new Thickness(32, 12, 32, 12),
            HorizontalAlignment = HorizontalAlignment.Center,
        };
        large.Click += (_, _) =>
        {
            pressed = -1;
            openOne();
        };
        column.Children.Add(large);
        column.Children.Add(Sentence(shown.Words(Native.QUORRA_START_DROP_HERE), HorizontalAlignment.Center));
        if (shown.Words(Native.QUORRA_START_SAYS) is { Length: > 0 } itself)
        {
            column.Children.Add(Sentence(itself, HorizontalAlignment.Center));
        }
        column.Children.Add(Heading(ErrandTable.Words(Native.QUORRA_ERRAND_HEADING)));
        tiles = errands();
        column.Children.Add(tiles.Element);
        working = Working();
        column.Children.Add(working);
        if (shown.Words(Native.QUORRA_START_LAST_FILES) is { Length: > 0 } heading)
        {
            Listed(shown, column, heading);
        }
        foreach ((uint words, string what, Func<string> does) in new (uint, string, Func<string>)[]
        {
            (Native.QUORRA_START_FORGET_ALL, "every file forgotten", shown.ForgetAll),
            (Native.QUORRA_START_DO_NOT_REMEMBER, "no more files remembered", shown.DoNotRemember),
        })
        {
            if (shown.Words(words) is { Length: > 0 } says)
            {
                var button = new Button { Content = says, Margin = new Thickness(0, 8, 0, 0) };
                button.Click += (_, _) => Forgets(what, does);
                column.Children.Add(button);
            }
        }
        // Over the page's area, which has nothing to show, and is then no stop of the Tab key.
        // The column in a room of its own: as the content itself, one with a widest is not put in the middle.
        var middle = new Grid();
        middle.Children.Add(column);
        room.Children.Add(new ScrollViewer
        {
            Content = middle,
            HorizontalScrollBarVisibility = ScrollBarVisibility.Disabled,
        });
        room.Visibility = Visibility.Visible;
        area.IsTabStop = false;
    }

    // The small pictures, each in a turn of the loop that has nothing else to do: the page stands without them.
    private void Pictures(Starting shown, List<Border> into, int row)
    {
        if (row >= into.Count)
        {
            return;
        }
        room.DispatcherQueue.TryEnqueue(DispatcherQueuePriority.Low, () => guard("the picture of a file", () =>
        {
            if (!ReferenceEquals(shown, starting) || !ReferenceEquals(into, rooms))
            {
                return;
            }
            if (shown.Picture(row) is Thumbnail picture)
            {
                into[row].Child = new Image
                {
                    Source = WindowPanels.Bitmap(picture),
                    MaxWidth = PictureWide,
                    MaxHeight = PictureHigh,
                };
                AutomationProperties.SetAccessibilityView(into[row].Child, AccessibilityView.Raw);
            }
            Pictures(shown, into, row + 1);
        }));
    }

    /// <summary>A document is there: the page's area is the page's again.</summary>
    internal void Leave()
    {
        room.Visibility = Visibility.Collapsed;
        room.Children.Clear();
        large = null;
        tiles = null;
        working = null;
        area.IsTabStop = true;
        starting?.Dispose();
        starting = null;
    }

    /// <summary>The errand at <paramref name="place"/> was asked for by its tile.</summary>
    internal void Pressed(int place) => pressed = place;

    /// <summary>Whether an archive copy is being made, which is said beneath the tiles.</summary>
    internal void Works(bool now)
    {
        if (now != works)
        {
            works = now;
            if (working is StackPanel line)
            {
                line.Visibility = works ? Visibility.Visible : Visibility.Collapsed;
            }
        }
    }

    /// <summary>The keyboard on the tile pressed last, or on Open….</summary>
    internal bool TakeKeyboard(FocusState how)
    {
        Button? first = pressed >= 0 ? tiles?.At(pressed) : large;
        if (first is not Button open)
        {
            return false;
        }
        Keyboard.Give(open, how, guard);
        return true;
    }

    private void Listed(Starting shown, StackPanel column, string heading)
    {
        column.Children.Add(Heading(heading));
        if (shown.Words(Native.QUORRA_START_LAST_TIME) is { Length: > 0 } lastTime)
        {
            var again = new Button { Content = lastTime };
            again.Click += (_, _) => open(shown.OpenLastTime);
            column.Children.Add(again);
        }
        var rows = new StackPanel { Spacing = 8 };
        if (shown.Words(Native.QUORRA_START_SEARCH) is { Length: > 0 } search)
        {
            var typed = new TextBox { PlaceholderText = search };
            AutomationProperties.SetName(typed, search);
            typed.TextChanged += (_, _) => guard("a search of the last files", () =>
            {
                shown.Search(typed.Text);
                Fill(shown, rows);
            });
            column.Children.Add(typed);
        }
        Fill(shown, rows);
        column.Children.Add(rows);
    }

    private void Fill(Starting shown, StackPanel rows)
    {
        rows.Children.Clear();
        rooms = new();
        string forget = shown.Words(Native.QUORRA_START_FORGET_ONE);
        for (int at = 0; at < shown.Files.Count; at++)
        {
            rows.Children.Add(Row(shown, at, forget));
        }
        if (shown.Files.Count == 0)
        {
            rows.Children.Add(Sentence(shown.Words(Native.QUORRA_START_NONE_FOUND), HorizontalAlignment.Left));
        }
        Pictures(shown, rooms, 0);
    }

    private Grid Row(Starting shown, int at, string forget)
    {
        LastFile file = shown.Files[at];
        var words = new StackPanel { Spacing = 2 };
        words.Children.Add(new TextBlock
        {
            Text = file.Name,
            FontWeight = Microsoft.UI.Text.FontWeights.SemiBold,
            TextWrapping = TextWrapping.Wrap,
        });
        words.Children.Add(Sentence(file.Sentence, HorizontalAlignment.Left));
        words.VerticalAlignment = VerticalAlignment.Center;
        var page = new FontIcon { Glyph = "\uE8A5", FontSize = 28, Opacity = 0.6 };
        AutomationProperties.SetAccessibilityView(page, AccessibilityView.Raw);
        var picture = new Border { Width = PictureWide, Height = PictureHigh, Child = page };
        rooms.Add(picture);
        var across = new Grid { ColumnSpacing = 12 };
        across.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        across.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        across.Children.Add(picture);
        Grid.SetColumn(words, 1);
        across.Children.Add(words);
        // One that is gone opens nothing, and its sentence says why.
        var name = new Button
        {
            Content = across,
            Style = look("StartFile"),
            IsEnabled = !file.Gone,
        };
        AutomationProperties.SetName(name, file.Name);
        AutomationProperties.SetHelpText(name, file.Sentence);
        ToolTipService.SetToolTip(name, file.Place);
        name.Click += (_, _) => open(() => shown.Open(at));
        var away = new Button { Content = forget, VerticalAlignment = VerticalAlignment.Center };
        AutomationProperties.SetName(away, $"{forget}: {file.Name}");
        away.Click += (_, _) => Forgets("a file forgotten", () => shown.Forget(at));
        var row = new Grid { ColumnSpacing = 8 };
        row.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        if (file.Gone)
        {
            // The system's chooser takes neither a title nor a folder, so the row says what is looked for.
            string look = shown.Words(Native.QUORRA_START_LOOK_FOR_IT);
            var find = new Button { Content = look, Margin = new Thickness(12, 0, 0, 0) };
            AutomationProperties.SetName(find, $"{look} {file.Name}");
            find.Click += (_, _) => openOne();
            var both = new StackPanel { Spacing = 4 };
            both.Children.Add(name);
            both.Children.Add(find);
            row.Children.Add(both);
        }
        else
        {
            row.Children.Add(name);
        }
        Grid.SetColumn(away, 1);
        row.Children.Add(away);
        return row;
    }

    // The button pressed goes with what it stood beside, so the keyboard is given a place.
    private void Forgets(string what, Func<string> forgets) => guard(what, () =>
    {
        string said = forgets();
        pressed = -1;
        Show();
        TakeKeyboard(FocusState.Programmatic);
        forgotten(said);
    });

    // The sentence beside the button that ends what is being made.
    private StackPanel Working()
    {
        var line = new StackPanel { Spacing = 4, Visibility = works ? Visibility.Visible : Visibility.Collapsed };
        TextBlock says = Sentence(ErrandTable.Words(Native.QUORRA_ERRAND_WORKS), HorizontalAlignment.Left);
        AutomationProperties.SetLiveSetting(says, AutomationLiveSetting.Polite);
        line.Children.Add(says);
        var ends = new Button { Content = ErrandTable.Words(Native.QUORRA_ERRAND_STOP) };
        ends.Click += (_, _) => stop();
        line.Children.Add(ends);
        return line;
    }

    private static TextBlock Heading(string text)
    {
        var over = new TextBlock
        {
            Text = text,
            FontWeight = Microsoft.UI.Text.FontWeights.SemiBold,
            FontSize = 16,
            TextWrapping = TextWrapping.Wrap,
            Margin = new Thickness(0, 24, 0, 0),
        };
        AutomationProperties.SetHeadingLevel(over, AutomationHeadingLevel.Level2);
        return over;
    }

    private TextBlock Sentence(string text, HorizontalAlignment at) =>
        new() { Text = text, Style = look("SettingSentence"), HorizontalAlignment = at };
}
