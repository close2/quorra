// The page area on the processor lane: each picture quorra_window hands over shown in an Image, at
// the place and the extent the window states, the marks over them drawn in the platform's colours,
// the controls over the page above both, and §12.5.6.14's popup windows above everything (RFC 0010
// step N3a, ADRs 2136, 2153, 2168, 2169). The device's SwapChainPanel replaces the Images in step
// N3c; the area's input and the layers over it stay.

using System;
using System.Collections.Generic;
using System.Runtime.InteropServices.WindowsRuntime;
using Microsoft.UI.Input;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using Microsoft.UI.Xaml.Shapes;
using Windows.Foundation;
using Windows.UI.ViewManagement;

namespace Quorra.App;

/// <summary>The page area: the window's pictures, the marks and controls over them, its keyboard focus and its pointer.</summary>
/// <remarks>
/// A control rather than a bare panel, because a panel takes no keyboard focus and the cursor over
/// a link is <c>ProtectedCursor</c>, which only a subclass can set. Six layers, in the order they
/// are drawn: the pictures, the marks, which the pointer passes through to the page, the controls,
/// which take the pointer and the keyboard themselves, the popup windows, which do too, what is drawn for
/// the signatures, which the pointer passes through, and what lies over all of them.
/// </remarks>
public sealed partial class PageArea : ContentControl
{
    // The weights of the platform's one highlight colour, which are viewer-qt's choice, so the four
    // windows draw the three kinds of mark alike: Annex O's highlight is how the document was
    // opened, the find bar's other occurrences are where else the needle is, and the selection is
    // what a person is doing, so the three are one hue and never one weight (ADR 2153).
    private const double HighlightWeight = 0.18;
    private const double MatchWeight = 0.12;
    private const double SelectionWeight = 0.35;

    // §12.5.1's focus ring, in logical pixels.
    private const double RingThickness = 2.0;
    // The side of the square drawn at each corner of a held annotation, in device pixels: twice
    // the reach within which a press takes the corner rather than the body, as quorra.h states
    // for quorra_window_held_annotation (ADR 8389's GRIP).
    private const double HandleSide = 10.0;

    private readonly Canvas canvas = new();
    private readonly Canvas pictures = new();
    private readonly Image clipImage = new() { Stretch = Stretch.Fill, Visibility = Visibility.Collapsed };
    private readonly Canvas marks = new() { IsHitTestVisible = false };
    private readonly Canvas controls = new();
    private readonly Canvas notes = new();
    private readonly Canvas signed = new() { IsHitTestVisible = false };
    private readonly Canvas over = new();
    private readonly UISettings colours = new();
    private readonly RectangleGeometry clip = new();
    private readonly List<Image> images = new();
    private InputSystemCursorShape cursor = InputSystemCursorShape.Arrow;

    /// <summary>An empty page area that takes the keyboard.</summary>
    public PageArea()
    {
        IsTabStop = true;
        HorizontalContentAlignment = HorizontalAlignment.Stretch;
        VerticalContentAlignment = VerticalAlignment.Stretch;
        // A Canvas draws its children wherever they are placed, so a page scrolled past the area's
        // edge would draw over the status line without the clip.
        canvas.Clip = clip;
        canvas.Children.Add(pictures);
        // A clip's picture goes over the pages and under the marks and the controls (ADR 3578).
        canvas.Children.Add(clipImage);
        canvas.Children.Add(marks);
        canvas.Children.Add(controls);
        canvas.Children.Add(notes);
        canvas.Children.Add(signed);
        canvas.Children.Add(over);
        // The page keeps its white in every look, and what lies on it as a field is a part of the page. High
        // contrast has its own colours whatever is asked for here.
        controls.RequestedTheme = ElementTheme.Light;
        Content = canvas;
        // The Canvas carries the area's background, because an element with none is transparent to
        // the pointer and a press between two pages would reach nothing.
        canvas.Background = Background;
        RegisterPropertyChangedCallback(BackgroundProperty, (_, _) => canvas.Background = Background);
        SizeChanged += (_, resized) => clip.Rect = new Rect(0, 0, resized.NewSize.Width, resized.NewSize.Height);
    }

    /// <summary>Shows <paramref name="shown"/>, in device pixels at <paramref name="scale"/> to a logical one.</summary>
    /// <remarks>
    /// Each picture's pixels are converted in place, so a picture is shown once. The Images and
    /// their bitmaps are kept from one repaint to the next and a bitmap is made again only where a
    /// picture's size changed; a picture with no pixels is the one this area already holds at that
    /// index, which the repaint said, and is only moved (ADR 2168).
    /// </remarks>
    internal void Show(IReadOnlyList<Picture> shown, double scale)
    {
        for (int index = 0; index < shown.Count; index++)
        {
            Picture picture = shown[index];
            if (index == images.Count)
            {
                var made = new Image { Stretch = Stretch.Fill };
                // What is on it is told by what is on the page, and the picture of it is nothing beside that.
                AutomationProperties.SetAccessibilityView(made, AccessibilityView.Raw);
                images.Add(made);
                pictures.Children.Add(made);
            }
            Image image = images[index];
            if (picture.Pixels is byte[] pixels)
            {
                image.Source = Bitmap(image.Source as WriteableBitmap, picture, pixels);
            }
            else if (image.Source is not WriteableBitmap { } held
                || held.PixelWidth != picture.Width
                || held.PixelHeight != picture.Height)
            {
                throw new QuorraException(
                    $"picture {index} was said to be unchanged, and this window holds no picture of {picture.Width} by {picture.Height} pixels there");
            }
            // Logical pixels, which layout rounding puts on the display's own pixel grid, so a
            // picture shown at its raster's extent is drawn one pixel for one.
            Canvas.SetLeft(image, picture.OriginX / scale);
            Canvas.SetTop(image, picture.OriginY / scale);
            image.Width = picture.ShownWidth / scale;
            image.Height = picture.ShownHeight / scale;
        }
        while (images.Count > shown.Count)
        {
            pictures.Children.Remove(images[^1]);
            images.RemoveAt(images.Count - 1);
        }
    }

    /// <summary>
    /// Shows a clip's picture over its screen annotation, or takes it down where
    /// <paramref name="shown"/> is null (ADR 3578); the bitmap is kept while the picture's size is.
    /// </summary>
    internal void ShowClip(Picture? shown, double scale)
    {
        if (shown is null || shown.Pixels is not byte[] pixels)
        {
            clipImage.Visibility = Visibility.Collapsed;
            clipImage.Source = null;
            return;
        }
        clipImage.Source = Bitmap(clipImage.Source as WriteableBitmap, shown, pixels);
        Canvas.SetLeft(clipImage, shown.OriginX / scale);
        Canvas.SetTop(clipImage, shown.OriginY / scale);
        clipImage.Width = shown.ShownWidth / scale;
        clipImage.Height = shown.ShownHeight / scale;
        clipImage.Visibility = Visibility.Visible;
    }

    /// <summary>The layer the controls over the page are placed in, above the pictures and the marks.</summary>
    internal Canvas ControlLayer => controls;

    /// <summary>The layer §12.5.6.14's popup windows are placed in, above the controls.</summary>
    internal Canvas NoteLayer => notes;

    /// <summary>The layer of the box of a note and the bar at the marked words, above everything else.</summary>
    internal Canvas OverLayer => over;

    /// <summary>What a screen reader is told of the pages, which the window sets before anything can ask.</summary>
    internal PageTelling? Telling { get; set; }

    /// <inheritdoc/>
    protected override AutomationPeer OnCreateAutomationPeer() => Telling?.Peer() ?? base.OnCreateAutomationPeer();

    /// <summary>Whether <paramref name="source"/>, an event's original source, is the page rather than a control over it.</summary>
    /// <remarks>
    /// A key typed into a control placed over the page, or a press on one, bubbles up to this area
    /// as well, and it is the control's: the page is told of what reached the page alone.
    /// </remarks>
    internal bool IsPage(object source)
    {
        for (DependencyObject? at = source as DependencyObject; at is not null; at = VisualTreeHelper.GetParent(at))
        {
            if (ReferenceEquals(at, controls) || ReferenceEquals(at, notes) || ReferenceEquals(at, over))
            {
                return false;
            }
            if (ReferenceEquals(at, this))
            {
                return true;
            }
        }
        return false;
    }

    /// <summary>Whether <paramref name="source"/> is this area or anything in it.</summary>
    internal bool Holds(object source)
    {
        DependencyObject? at = source as DependencyObject;
        while (at is not null && !ReferenceEquals(at, this))
        {
            at = VisualTreeHelper.GetParent(at);
        }
        return at is not null;
    }

    /// <summary>
    /// Draws <paramref name="shown"/> over the pictures, in device pixels at <paramref name="scale"/>
    /// to a logical one: the marks cross as shapes so that they are drawn in Windows' own highlight
    /// and accent colours (doc/ui-boundary.md, ADR 2153).
    /// </summary>
    internal void ShowMarks(Marks shown, double scale)
    {
        marks.Children.Clear();
        Windows.UI.Color highlight = colours.UIElementColor(UIElementType.Highlight);
        Fill(shown.Highlights, Weighted(highlight, HighlightWeight), scale);
        Fill(shown.Matches, Weighted(highlight, MatchWeight), scale);
        Fill(shown.Selection, Weighted(highlight, SelectionWeight), scale);
        // What a focus ring looks like is the platform's, which is why it crosses as one
        // quadrilateral and not as pixels; the accent is the colour Windows draws its own in.
        if (shown.Focus is float[] focus)
        {
            Polygon ring = PolygonOf(focus, scale);
            ring.Stroke = new SolidColorBrush(colours.GetColorValue(UIColorType.Accent));
            ring.StrokeThickness = RingThickness;
            marks.Children.Add(ring);
        }
        // The comment the page has just gone to from the list of them, for a moment.
        if (shown.Ringed is float[] ringed)
        {
            Polygon ring = PolygonOf(ringed, scale);
            ring.Stroke = new SolidColorBrush(colours.GetColorValue(UIColorType.Accent));
            ring.StrokeThickness = RingThickness;
            marks.Children.Add(ring);
        }
        // §12.9's traced path, the points a person has put down while measuring: a rubber band in
        // the accent, which is chrome and not the page's (ADR 1264).
        if (shown.Traced.Length >= 4)
        {
            var points = new PointCollection();
            for (int at = 0; at + 1 < shown.Traced.Length; at += 2)
            {
                points.Add(new Point(shown.Traced[at] / scale, shown.Traced[at + 1] / scale));
            }
            marks.Children.Add(new Polyline
            {
                Points = points,
                Stroke = new SolidColorBrush(colours.GetColorValue(UIColorType.Accent)),
                StrokeThickness = RingThickness,
            });
        }
        // The annotation held in `e`'s mode: its outline, and a square at each corner where a drag
        // resizes it. The window carries the gesture out; drawing it is this platform's (ADR 8398).
        if (shown.Held is float[] held)
        {
            var accent = new SolidColorBrush(colours.GetColorValue(UIColorType.Accent));
            Polygon outline = PolygonOf(held, scale);
            outline.Stroke = accent;
            outline.StrokeThickness = 1.0;
            marks.Children.Add(outline);
            double side = HandleSide / scale;
            for (int corner = 0; corner + 1 < held.Length; corner += 2)
            {
                var handle = new Rectangle { Width = side, Height = side, Fill = accent };
                Canvas.SetLeft(handle, held[corner] / scale - side / 2);
                Canvas.SetTop(handle, held[corner + 1] / scale - side / 2);
                marks.Children.Add(handle);
            }
        }
    }

    /// <summary>
    /// Draws the frames round what is signed or looks it and the lines that tie them to the strip; and, while
    /// a card is up, everything darker but the place it is about and the card itself, which lies above this
    /// (ADRs 11428, 11471).
    /// </summary>
    internal void ShowSignatures(SignaturesRead shown, double scale)
    {
        signed.Children.Clear();
        if (scale <= 0)
        {
            return;
        }
        if (shown.Shade > 0)
        {
            // Larger than any window, so that one that grows is dark to its edge; the area cuts it off.
            var dark = new GeometryGroup { FillRule = FillRule.EvenOdd };
            dark.Children.Add(new RectangleGeometry { Rect = new Rect(0, 0, 16384, 16384) });
            if (shown.Light is float[] light)
            {
                double Least(int from) => Math.Min(Math.Min(light[from], light[from + 2]), Math.Min(light[from + 4], light[from + 6]));
                double Most(int from) => Math.Max(Math.Max(light[from], light[from + 2]), Math.Max(light[from + 4], light[from + 6]));
                var place = new Rect(new Point(Least(0) / scale, Least(1) / scale), new Point(Most(0) / scale, Most(1) / scale));
                place.Intersect(new Rect(0, 0, 16384, 16384));
                if (!place.IsEmpty)
                {
                    dark.Children.Add(new RectangleGeometry { Rect = place });
                }
            }
            signed.Children.Add(new Path
            {
                Data = dark,
                Fill = new SolidColorBrush(Microsoft.UI.ColorHelper.FromArgb(shown.Shade, 0, 0, 0)),
            });
        }
        foreach (SignedLine line in shown.Over)
        {
            signed.Children.Add(SignatureStrip.Drawn(line, 1 / scale, 0, 0, new SolidColorBrush(Coloured(line.Colour))));
        }
    }

    /// <summary>The colour <paramref name="colour"/> names, 0xRRGGBB.</summary>
    internal static Windows.UI.Color Coloured(uint colour) =>
        Microsoft.UI.ColorHelper.FromArgb(255, (byte)(colour >> 16), (byte)(colour >> 8), (byte)colour);

    /// <summary>The cursor every window changes over §12.5.6.5's activation region, and while a tool
    /// is in the hand: <paramref name="aim"/> 1 is a cross for a point, 2 a hand for a thing.</summary>
    internal void ShowCursor(bool overLink, uint aim)
    {
        InputSystemCursorShape wanted = aim switch
        {
            1 => InputSystemCursorShape.Cross,
            2 => InputSystemCursorShape.Hand,
            _ => overLink ? InputSystemCursorShape.Hand : InputSystemCursorShape.Arrow,
        };
        if (wanted == cursor)
        {
            return;
        }
        cursor = wanted;
        ProtectedCursor = InputSystemCursor.Create(wanted);
    }

    // The picture's pixels in a bitmap of its size, the one passed in where its size already is.
    private static WriteableBitmap Bitmap(WriteableBitmap? kept, Picture picture, byte[] pixels)
    {
        if ((ulong)pixels.Length != (ulong)picture.Width * picture.Height * 4)
        {
            throw new QuorraException(
                $"a picture of {picture.Width} by {picture.Height} pixels came with {pixels.Length} bytes");
        }
        WriteableBitmap bitmap = kept is not null
            && kept.PixelWidth == picture.Width
            && kept.PixelHeight == picture.Height
                ? kept
                : new WriteableBitmap(checked((int)picture.Width), checked((int)picture.Height));
        ToPremultipliedBgra(pixels);
        pixels.CopyTo(bitmap.PixelBuffer);
        bitmap.Invalidate();
        return bitmap;
    }

    /// <summary>
    /// QUORRA_FORMAT_RGBA8, straight alpha, as a WriteableBitmap holds it: blue, green, red,
    /// alpha, each colour multiplied by its alpha.
    /// </summary>
    /// <remarks>
    /// A layout change only, made once on the copy the window already owns. The product is rounded
    /// to the nearest whole value; an opaque pixel, which is nearly every pixel of a page, is its
    /// own colour exactly.
    /// </remarks>
    internal static void ToPremultipliedBgra(byte[] pixels)
    {
        for (int at = 0; at + 3 < pixels.Length; at += 4)
        {
            int red = pixels[at];
            int green = pixels[at + 1];
            int blue = pixels[at + 2];
            int alpha = pixels[at + 3];
            pixels[at] = Premultiplied(blue, alpha);
            pixels[at + 1] = Premultiplied(green, alpha);
            pixels[at + 2] = Premultiplied(red, alpha);
        }
    }

    private static byte Premultiplied(int channel, int alpha) => (byte)(((channel * alpha) + 127) / 255);

    private void Fill(IReadOnlyList<float[]> quads, Windows.UI.Color colour, double scale)
    {
        foreach (float[] quad in quads)
        {
            Polygon shape = PolygonOf(quad, scale);
            shape.Fill = new SolidColorBrush(colour);
            marks.Children.Add(shape);
        }
    }

    // A quadrilateral in device pixels as a polygon in this area's logical pixels.
    private static Polygon PolygonOf(float[] quad, double scale)
    {
        var points = new PointCollection();
        for (int corner = 0; corner + 1 < quad.Length; corner += 2)
        {
            points.Add(new Point(quad[corner] / scale, quad[corner + 1] / scale));
        }
        return new Polygon { Points = points };
    }

    // The colour at a fraction of full opacity.
    private static Windows.UI.Color Weighted(Windows.UI.Color colour, double weight) =>
        Microsoft.UI.ColorHelper.FromArgb((byte)Math.Round(255 * weight), colour.R, colour.G, colour.B);
}
