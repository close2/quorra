// What a person comes for with a file in the hand (ADRs 11657, 11685): a tile each in a window without a
// document. Which there are, their names, pictures and sentences are the library's.
using System;
using System.Collections.Generic;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Quorra.Interop;
using Windows.ApplicationModel.DataTransfer;
using Windows.System;

namespace Quorra.App;

/// <summary>One of them.</summary>
/// <param name="Place">Its place among them, which every call names it by.</param>
/// <param name="Name">Its command's name.</param>
/// <param name="Sentence">What stands under the name.</param>
/// <param name="Word">Its word after <c>--errand</c>.</param>
/// <param name="OnThePages">Whether it is done on the pages, so that the document is opened for it.</param>
/// <param name="Picture">Its command's large picture, as path data.</param>
internal sealed record Errand(int Place, string Name, string Sentence, string Word, bool OnThePages, string Picture);

/// <summary>The library's table of them, which no window changes.</summary>
internal static unsafe class ErrandTable
{
    /// <summary>The word of a command line that begins one with the file named after it.</summary>
    internal const string CommandWord = "--errand";

    /// <summary>Every one, in the order the tiles stand in.</summary>
    internal static IReadOnlyList<Errand> Read()
    {
        int count = checked((int)Native.quorra_errand_count());
        var all = new List<Errand>(count);
        for (int place = 0; place < count; place++)
        {
            nuint row = 0;
            byte pages = 0;
            Library.Check("quorra_errand_read", Native.quorra_errand_read((nuint)place, &row, &pages));
            int command = checked((int)row);
            all.Add(new Errand(place, CommandTable.Part(command, Native.QUORRA_MENU_LABEL),
                Words(Native.QUORRA_ERRAND_SENTENCE, place), Words(Native.QUORRA_ERRAND_WORD, place), pages != 0,
                CommandTable.Part(command, Native.QUORRA_MENU_LARGE_PICTURE)));
        }
        return all;
    }

    /// <summary>The words of <paramref name="part"/>, a QUORRA_ERRAND_*.</summary>
    internal static string Words(uint part, int place = 0) => Library.ReadText("quorra_errand_text",
        (into, cap, needed) => Native.quorra_errand_text((nuint)place, part, into, cap, needed));
}

/// <summary>The tiles: side by side where there is room for their words, beneath each other where there is not.
/// They are one stop of the Tab key, with the arrows between them.</summary>
internal sealed class ErrandTiles
{
    // The narrowest a tile is beside others, for words of the ordinary size.
    private const double Narrowest = 170;
    private const double Gap = 8;
    private const double PictureSide = 32;

    private readonly Grid room = new()
    {
        ColumnSpacing = Gap,
        RowSpacing = Gap,
        TabFocusNavigation = KeyboardNavigationMode.Once,
    };
    private readonly List<(Button Tile, Grid Face)> tiles = new();
    private readonly double least;
    private bool? beside;

    /// <param name="textScale">How many times the ordinary size the person's letters are.</param>
    /// <param name="chosen">A tile was pressed.</param>
    /// <param name="dropped">Something was let go on one.</param>
    internal ErrandTiles(IReadOnlyList<Errand> errands, Func<string, Style> look, double textScale,
        Action<Errand> chosen, Action<Errand, DragEventArgs> dropped)
    {
        least = Narrowest * textScale;
        foreach (Errand errand in errands)
        {
            tiles.Add(Tile(errand, look, chosen, dropped));
            room.Children.Add(tiles[^1].Tile);
        }
        // How wide the room is hangs on the window alone, so what is laid out here does not change it.
        room.SizeChanged += (_, size) => Lay(size.NewSize.Width);
        room.KeyDown += (_, pressed) => pressed.Handled |= Goes(pressed.Key);
        Lay(0);
    }

    /// <summary>What to put into the page.</summary>
    internal FrameworkElement Element => room;

    /// <summary>The tile at <paramref name="place"/>.</summary>
    internal Button At(int place) => tiles[place].Tile;

    private static (Button Tile, Grid Face) Tile(Errand errand, Func<string, Style> look, Action<Errand> chosen,
        Action<Errand, DragEventArgs> dropped)
    {
        var words = new StackPanel { Spacing = 2 };
        words.Children.Add(new TextBlock
        {
            Text = errand.Name,
            FontWeight = Microsoft.UI.Text.FontWeights.SemiBold,
            TextWrapping = TextWrapping.Wrap,
        });
        words.Children.Add(new TextBlock { Text = errand.Sentence, Style = look("SettingSentence") });
        var face = new Grid { ColumnSpacing = 12, RowSpacing = 8 };
        FrameworkElement picture = Faces.Picture(errand.Picture, PictureSide);
        picture.HorizontalAlignment = HorizontalAlignment.Left;
        picture.VerticalAlignment = VerticalAlignment.Top;
        AutomationProperties.SetAccessibilityView(picture, AccessibilityView.Raw);
        face.Children.Add(picture);
        face.Children.Add(words);
        var tile = new Button
        {
            Content = face,
            Padding = new Thickness(12),
            HorizontalAlignment = HorizontalAlignment.Stretch,
            VerticalAlignment = VerticalAlignment.Stretch,
            HorizontalContentAlignment = HorizontalAlignment.Stretch,
            VerticalContentAlignment = VerticalAlignment.Top,
            AllowDrop = true,
        };
        AutomationProperties.SetName(tile, errand.Name);
        AutomationProperties.SetHelpText(tile, errand.Sentence);
        AutomationProperties.SetAutomationId(tile, $"errand-{errand.Word}");
        tile.Click += (_, _) => chosen(errand);
        tile.DragOver += (_, held) =>
        {
            if (held.DataView.Contains(StandardDataFormats.StorageItems))
            {
                held.AcceptedOperation = DataPackageOperation.Copy;
                held.DragUIOverride.Caption = errand.Name;
                held.Handled = true;
            }
        };
        // The page beneath would open what is meant for the tile.
        tile.Drop += (_, let) =>
        {
            let.Handled = true;
            dropped(errand, let);
        };
        return (tile, face);
    }

    private void Lay(double wide)
    {
        bool now = wide >= tiles.Count * least + (tiles.Count - 1) * Gap;
        if (now == beside)
        {
            return;
        }
        beside = now;
        room.ColumnDefinitions.Clear();
        room.RowDefinitions.Clear();
        for (int at = 0; at < tiles.Count; at++)
        {
            if (now)
            {
                room.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            }
            else
            {
                room.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
            }
            (Button tile, Grid face) = tiles[at];
            Grid.SetColumn(tile, now ? at : 0);
            Grid.SetRow(tile, now ? 0 : at);
            // The picture over the words of a narrow tile, and beside those of a wide one.
            face.ColumnDefinitions.Clear();
            face.RowDefinitions.Clear();
            if (now)
            {
                face.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
                face.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
            }
            else
            {
                face.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
                face.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            }
            Grid.SetColumn((FrameworkElement)face.Children[1], now ? 0 : 1);
            Grid.SetRow((FrameworkElement)face.Children[1], now ? 1 : 0);
        }
    }

    // An arrow to the tile before or after the one with the keyboard; whether the key was one.
    private bool Goes(VirtualKey key)
    {
        int step = key switch
        {
            VirtualKey.Left or VirtualKey.Up => -1,
            VirtualKey.Right or VirtualKey.Down => 1,
            _ => 0,
        };
        int at = tiles.FindIndex(one => one.Tile.FocusState != FocusState.Unfocused);
        if (step == 0 || at < 0)
        {
            return false;
        }
        tiles[Math.Clamp(at + step, 0, tiles.Count - 1)].Tile.Focus(FocusState.Keyboard);
        return true;
    }
}

internal sealed unsafe partial class QuorraWindow
{
    /// <summary><paramref name="errand"/> begins with the file this window was opened on, before it has a size.</summary>
    internal void Begin(Errand errand) =>
        Library.Check("quorra_window_begin", Native.quorra_window_begin(handle, (nuint)errand.Place));

    /// <summary>What this program does with a file that was written, as QUORRA_HAND_* bits.</summary>
    internal void Hands(uint does) => Library.Check("quorra_window_hands", Native.quorra_window_hands(handle, does));

    /// <summary>What the title bar says of the document in front.</summary>
    internal string Title => Library.ReadText("quorra_window_title",
        (into, cap, needed) => Native.quorra_window_title(handle, into, cap, needed));

    /// <summary>What is being made, a QUORRA_WORK_*, which ends with the window.</summary>
    internal uint Work
    {
        get
        {
            uint work = Native.QUORRA_WORK_NOTHING;
            Library.Check("quorra_window_work", Native.quorra_window_work(handle, &work));
            return work;
        }
    }
}
