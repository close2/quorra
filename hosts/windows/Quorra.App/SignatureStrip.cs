// The strip beside the page that says who signed, what only looks signed and what was changed since, and what
// is drawn over the page for it (ADRs 11427, 11463, 11471). What stands in it, where and in which colours is the library's; here are
// WinUI's buttons, the keyboard and what a screen reader hears. Every line is drawn as it was read, so that
// a new kind of plate needs nothing here.

using System;
using System.Collections.Generic;
using System.Globalization;
using System.Linq;
using System.Text;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Shapes;
using Quorra.Interop;
using Windows.Foundation;
using Windows.UI.ViewManagement;

namespace Quorra.App;

/// <summary>A line as the library has it drawn, in the unit of its points.</summary>
internal sealed record SignedLine(float[] Points, bool Closed, float Width, float Dash, uint Colour);

/// <summary>A plate of the strip.</summary>
/// <param name="Top">How far down the strip it stands, in logical pixels.</param>
/// <param name="Height">How tall it is.</param>
/// <param name="Heading">Its upper line.</param>
/// <param name="Under">Its lower one.</param>
/// <param name="Sentence">The whole of it, for a tip and a screen reader.</param>
/// <param name="Edge">Its outline, from the strip's left side and its own top.</param>
/// <param name="Symbol">The shape that says how it stands, in a square of one by one.</param>
internal sealed record SignedPlate(double Top, double Height, string Heading, string Under, string Sentence,
    SignedLine Edge, IReadOnlyList<SignedLine> Symbol)
{
    /// <summary>All that is seen of it but the place, so that a plate that only moved is not made again.</summary>
    internal string Says { get; } = string.Join('\n',
        new[] { Heading, Under, Sentence, Height.ToString(CultureInfo.InvariantCulture) }
            .Concat(Symbol.Prepend(Edge).Select(Written)));

    private static string Written(SignedLine line)
    {
        var all = new StringBuilder();
        all.Append(CultureInfo.InvariantCulture, $"{line.Closed} {line.Width} {line.Dash} {line.Colour}");
        foreach (float point in line.Points)
        {
            all.Append(CultureInfo.InvariantCulture, $" {point}");
        }
        return all.ToString();
    }
}

/// <summary>What the library has for the signatures, held so that a plate that is pressed is one of these.</summary>
internal sealed unsafe class SignaturesRead : IDisposable
{
    private nint handle;

    internal SignaturesRead(nint read)
    {
        handle = read;
        float width = 0;
        byte words = 0;
        nuint plates = 0;
        nuint over = 0;
        Library.Check("quorra_signature_strip_shape", Native.quorra_signature_strip_shape(read, &width, &words, &plates, &over));
        Width = width;
        Words = words != 0;
        Name = Text(Native.QUORRA_SIGNATURE_STRIP_NAME);
        News = Text(Native.QUORRA_SIGNATURE_STRIP_NEWS);
        var all = new List<SignedPlate>(checked((int)plates));
        for (nuint index = 0; index < plates; index++)
        {
            float top = 0;
            float height = 0;
            nuint lines = 0;
            Library.Check("quorra_signature_strip_plate",
                Native.quorra_signature_strip_plate(read, index, &top, &height, &lines));
            var symbol = new List<SignedLine>(checked((int)lines));
            for (nuint line = 0; line < lines; line++)
            {
                symbol.Add(Line(Native.QUORRA_SIGNATURE_STRIP_LINES_SYMBOL, index, line));
            }
            all.Add(new SignedPlate(top, height, Text(Native.QUORRA_SIGNATURE_STRIP_HEADING, index),
                Text(Native.QUORRA_SIGNATURE_STRIP_UNDER, index), Text(Native.QUORRA_SIGNATURE_STRIP_SENTENCE, index),
                Line(Native.QUORRA_SIGNATURE_STRIP_LINES_EDGE, index, 0), symbol));
        }
        Plates = all;
        var strokes = new List<SignedLine>(checked((int)over));
        for (nuint index = 0; index < over; index++)
        {
            strokes.Add(Line(Native.QUORRA_SIGNATURE_STRIP_LINES_OVER, index, 0));
        }
        Over = strokes;
        uint dark = 0;
        byte hasPlace = 0;
        float* quad = stackalloc float[8];
        int status = Native.quorra_signature_strip_shade(read, &dark, &hasPlace, quad);
        if (status != Native.QUORRA_NO_ANSWER)
        {
            Library.Check("quorra_signature_strip_shade", status);
            Shade = (byte)Math.Min(dark, 255);
            Light = hasPlace != 0 ? new ReadOnlySpan<float>(quad, 8).ToArray() : null;
        }
    }

    /// <summary>The strip's width in logical pixels, 0 where there is none.</summary>
    internal double Width { get; }

    /// <summary>Whether it has room for words.</summary>
    internal bool Words { get; }

    internal string Name { get; }

    /// <summary>What came to it and is to be said once; empty for most reads.</summary>
    internal string News { get; }

    internal IReadOnlyList<SignedPlate> Plates { get; }

    /// <summary>The frames on the page and what ties them to the strip, in device pixels.</summary>
    internal IReadOnlyList<SignedLine> Over { get; }

    /// <summary>How dark the page is while a card is up, of 255.</summary>
    internal byte Shade { get; }

    /// <summary>The place left light, four corners in device pixels.</summary>
    internal float[]? Light { get; }

    /// <summary>The library's own of it, for the plate that is pressed.</summary>
    internal nint Handle => handle;

    /// <inheritdoc/>
    public void Dispose()
    {
        Native.quorra_signature_strip_free(handle);
        handle = 0;
    }

    private string Text(uint part, nuint index = 0) => Library.ReadText("quorra_signature_strip_text",
        (into, cap, needed) => Native.quorra_signature_strip_text(handle, part, index, into, cap, needed));

    private SignedLine Line(uint of, nuint index, nuint line)
    {
        quorra_signature_strip_line how = default;
        Library.Check("quorra_signature_strip_line_read",
            Native.quorra_signature_strip_line_read(handle, of, index, line, &how, null, 0));
        var points = new float[checked((int)how.points * 2)];
        fixed (float* into = points)
        {
            Library.Check("quorra_signature_strip_line_read",
                Native.quorra_signature_strip_line_read(handle, of, index, line, &how, into, (nuint)points.Length));
        }
        return new SignedLine(points, how.closed != 0, how.width, how.dash, how.colour);
    }
}

internal sealed unsafe partial class QuorraWindow
{
    /// <summary>The strip and what lies over the page as they are now, in the colours of a window that is dark or not.</summary>
    internal SignaturesRead Signatures(bool dark)
    {
        nint read = 0;
        Library.Check("quorra_window_signature_strip_read",
            Native.quorra_window_signature_strip_read(handle, dark, &read));
        return new SignaturesRead(read);
    }

    /// <summary>The plate at <paramref name="index"/> of <paramref name="read"/> was pressed.</summary>
    internal void PressAPlate(SignaturesRead read, int index) => Library.Check("quorra_window_signature_strip_press",
        Native.quorra_window_signature_strip_press(handle, read.Handle, (nuint)index));
}

/// <summary>The strip beside the page and the lines over the page.</summary>
internal sealed class SignatureStrip
{
    // How large the shape on a plate is, and the room round it and the words, all in logical pixels.
    private const double Side = 22;
    private const double Gap = 7;

    // The words' size where Windows' own size of text stands, and from which size of text the lower line has
    // one line of the plate, and from which none: the plate keeps its height, and its tip has all of it.
    private const double Letters = 12;
    private const double OneLineFrom = 1.25;
    private const double NoneFrom = 1.6;

    private readonly Border holder;
    private readonly PageArea area;
    private readonly Func<string, Style> look;
    private readonly Func<double> textScale;
    private readonly Action<string, Action<QuorraWindow>> commit;
    private readonly AccessibilitySettings contrast = new();
    private readonly List<Button> buttons = new();

    private SignaturesRead? read;
    private NamedLine? group;
    private Canvas? plates;
    private string stands = "";

    /// <summary>Nothing in <paramref name="holder"/> yet, beside the page in <paramref name="area"/>.</summary>
    internal SignatureStrip(Border holder, PageArea area, Func<string, Style> look, Func<double> textScale,
        Action<string, Action<QuorraWindow>> commit)
    {
        this.holder = holder;
        this.area = area;
        this.look = look;
        this.textScale = textScale;
        this.commit = commit;
        // The plates stand as far down as what they are tied to: where the line above the page leaves the page
        // less room, they begin with it.
        area.RegisterPropertyChangedCallback(FrameworkElement.MarginProperty, (_, _) => Beside());
    }

    /// <summary>The strip, for whoever asks where the keyboard is.</summary>
    internal FrameworkElement Element => holder;

    /// <summary>The keyboard put on the first plate; whether there is one.</summary>
    internal bool TakeKeyboard() => holder.Visibility == Visibility.Visible && buttons.Count > 0
        && buttons[0].Focus(FocusState.Keyboard);

    /// <summary>All of it as the library has it now, at <paramref name="scale"/> device pixels to a logical one.</summary>
    internal void Show(QuorraWindow open, double scale)
    {
        SignaturesRead now = open.Signatures(holder.ActualTheme == ElementTheme.Dark);
        read?.Dispose();
        read = now;
        area.ShowSignatures(now, scale);
        if (now.Width <= 0)
        {
            Leave();
            return;
        }
        // What is as it was is only moved, so that a page that scrolls makes no button.
        string says = string.Join('\n', now.Plates.Select(plate => plate.Says)
            .Append($"{now.Words} {contrast.HighContrast} {textScale()}"));
        if (group is null || plates is null || says != stands)
        {
            stands = says;
            Make(now);
        }
        for (int index = 0; index < buttons.Count; index++)
        {
            Canvas.SetTop(buttons[index], now.Plates[index].Top);
        }
        holder.Width = now.Width;
        holder.Visibility = Visibility.Visible;
        Say(now.News);
    }

    /// <summary>Nothing of it stands any more, as in a window without a document.</summary>
    internal void Leave()
    {
        holder.Visibility = Visibility.Collapsed;
        holder.Child = null;
        group = null;
        plates = null;
        buttons.Clear();
        stands = "";
    }

    // Read out wherever the keyboard is, which stays there, and after what is being read; from the queue, since a
    // screen reader hears nothing of an element that has not been laid out.
    private void Say(string news)
    {
        if (news.Length == 0 || group is not NamedLine from)
        {
            return;
        }
        from.DispatcherQueue.TryEnqueue(() =>
            FrameworkElementAutomationPeer.CreatePeerForElement(from)?.RaiseNotificationEvent(
                AutomationNotificationKind.Other, AutomationNotificationProcessing.All, news, "quorra.signatures"));
    }

    private void Beside()
    {
        if (group is not null)
        {
            group.Margin = new Thickness(0, area.Margin.Top, 0, 0);
        }
    }

    private void Make(SignaturesRead now)
    {
        object? focused = holder.XamlRoot is null ? null : FocusManager.GetFocusedElement(holder.XamlRoot);
        int held = buttons.FindIndex(button => ReferenceEquals(button, focused));
        buttons.Clear();
        plates = new Canvas();
        for (int index = 0; index < now.Plates.Count; index++)
        {
            Button made = Plate(now.Plates[index], now, index);
            AutomationProperties.SetPositionInSet(made, index + 1);
            AutomationProperties.SetSizeOfSet(made, now.Plates.Count);
            buttons.Add(made);
            plates.Children.Add(made);
        }
        group = new NamedLine(now.Name, AutomationControlType.Group)
        {
            Orientation = Orientation.Vertical,
            // The arrows go from plate to plate, as Tab does.
            XYFocusKeyboardNavigation = XYFocusKeyboardNavigationMode.Enabled,
        };
        AutomationProperties.SetAutomationId(group, "SignatureStrip");
        group.Children.Add(plates);
        Beside();
        holder.Child = group;
        if (held >= 0 && held < buttons.Count)
        {
            Button again = buttons[held];
            // Once it is laid out: a button that was just made takes no keyboard.
            again.Loaded += (_, _) => again.Focus(FocusState.Programmatic);
        }
    }

    private Button Plate(SignedPlate plate, SignaturesRead now, int index)
    {
        // The button is as wide as the plate's edge, and its lines begin at its own corner.
        double left = plate.Edge.Points.Where((_, at) => at % 2 == 0).DefaultIfEmpty(0).Min();
        double right = plate.Edge.Points.Where((_, at) => at % 2 == 0).DefaultIfEmpty((float)now.Width).Max();
        double wide = Math.Max(1, right - left);
        var all = new Canvas { Width = wide, Height = plate.Height };
        all.Children.Add(Drawn(plate.Edge, 1, -left, 0, Ink(plate.Edge.Colour)));
        double side = now.Words ? Gap : (wide - Side) / 2;
        foreach (SignedLine line in plate.Symbol)
        {
            all.Children.Add(Drawn(line, Side, side, (plate.Height - Side) / 2, Ink(line.Colour)));
        }
        if (now.Words)
        {
            var words = new StackPanel { VerticalAlignment = VerticalAlignment.Center };
            words.Children.Add(Words(plate.Heading, 1, true));
            double large = textScale();
            if (large < NoneFrom)
            {
                words.Children.Add(Words(plate.Under, large < OneLineFrom ? 2 : 1, false));
            }
            double from = side + Side + Gap;
            var held = new Grid { Width = Math.Max(1, wide - from - (Gap / 2)), Height = plate.Height };
            held.Children.Add(words);
            Canvas.SetLeft(held, from);
            all.Children.Add(held);
        }
        var button = new Button { Content = all, Style = look("SignaturePlate"), Width = wide, Height = plate.Height };
        AutomationProperties.SetName(button, plate.Sentence);
        AutomationProperties.SetAutomationId(button, "SignaturePlate");
        ToolTipService.SetToolTip(button, new ToolTip
        {
            Content = new TextBlock { Text = plate.Sentence, TextWrapping = TextWrapping.Wrap },
            Placement = Microsoft.UI.Xaml.Controls.Primitives.PlacementMode.Left,
        });
        button.Click += (_, _) => commit("a plate of the strip", open =>
        {
            if (read is SignaturesRead of && index < of.Plates.Count)
            {
                open.PressAPlate(of, index);
            }
        });
        Canvas.SetLeft(button, left);
        return button;
    }

    // The colour the library gives; in high contrast the system's own for what stands on a button, since the
    // shape alone tells the kinds apart.
    private Brush Ink(uint colour) => contrast.HighContrast
        ? (Brush)Application.Current.Resources["SystemColorButtonTextColorBrush"]
        : new SolidColorBrush(PageArea.Coloured(colour));

    private static TextBlock Words(string words, int lines, bool strong) => new()
    {
        Text = words,
        FontSize = Letters,
        FontWeight = strong ? Microsoft.UI.Text.FontWeights.SemiBold : Microsoft.UI.Text.FontWeights.Normal,
        TextWrapping = lines > 1 ? TextWrapping.Wrap : TextWrapping.NoWrap,
        TextTrimming = TextTrimming.CharacterEllipsis,
        MaxLines = lines,
    };

    /// <summary><paramref name="line"/> made <paramref name="times"/> as large, its corner at a place.</summary>
    internal static Shape Drawn(SignedLine line, double times, double left, double top, Brush ink)
    {
        var points = new PointCollection();
        for (int at = 0; at + 1 < line.Points.Length; at += 2)
        {
            points.Add(new Point(left + (line.Points[at] * times), top + (line.Points[at + 1] * times)));
        }
        Shape shape = line.Closed ? new Polygon { Points = points } : new Polyline { Points = points };
        double thick = Math.Max(1, line.Width * times);
        shape.Stroke = ink;
        shape.StrokeThickness = thick;
        shape.StrokeLineJoin = PenLineJoin.Round;
        if (line.Dash > 0)
        {
            // WinUI counts a dash in thicknesses of its line.
            double dash = line.Dash * times / thick;
            shape.StrokeDashArray = new DoubleCollection { dash, dash };
        }
        return shape;
    }
}
