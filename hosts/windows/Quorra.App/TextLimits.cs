// What ISO 32000-2 §12.7.5.3's /MaxLen and Table 231 bit 25's combs ask of a text control, apart
// from the control: XAML counts UTF-16 units and reads zero as no limit, and neither is the
// standard's count. No XAML here, so that hosts/windows/Quorra.Chrome.Tests runs it on any host.
using System;
using System.Linq;
using System.Text;

namespace Quorra.App;

/// <summary>The limits a text field states, as this window's controls keep them (ADR 9753).</summary>
internal static class TextLimits
{
    // Wider than any display is in device pixels. A rectangle magnified past the window has room
    // for more positions than a person can see, and each position is four objects of the toolkit's.
    private const uint MostCells = 8192;

    /// <summary>
    /// Whether a field of <paramref name="cells"/> combs is shown divided over a rectangle of this
    /// many device pixels: a position narrower than one pixel shows nothing, and the number is the
    /// file's, so it does not decide what is allocated.
    /// </summary>
    internal static bool Divides(uint cells, double devicePixels) =>
        cells > 0 && cells <= MostCells && cells <= devicePixels;

    /// <summary>
    /// The text a control holds after a person's change, Table 232's "maximum length of the field's
    /// text, in characters" kept, and where the caret then is.
    /// </summary>
    /// <remarks>
    /// What was put in is cut to what there is room for, and what was there stays, as in the GTK
    /// and Qt windows. A text the file states past its own limit can still be shortened.
    /// </remarks>
    /// <param name="before">What the control held.</param>
    /// <param name="after">What it holds now.</param>
    /// <param name="caret">Where the caret is now, which ends what was put in; the text's length
    /// where the control does not say.</param>
    /// <param name="limit">/MaxLen, or null where the field states none.</param>
    internal static (string Text, int Caret) Kept(string before, string after, int caret, uint? limit)
    {
        if (limit is not uint most || Characters(after) <= most)
        {
            return (after, caret);
        }
        int behind = 0;
        int alike = Math.Min(before.Length, after.Length - Math.Clamp(caret, 0, after.Length));
        while (behind < alike && before[^(behind + 1)] == after[^(behind + 1)])
        {
            behind++;
        }
        int ahead = 0;
        alike = Math.Min(before.Length, after.Length) - behind;
        while (ahead < alike && before[ahead] == after[ahead])
        {
            ahead++;
        }
        // Two characters outside the Basic Multilingual Plane can share one half of their pairs.
        if (behind > 0 && char.IsLowSurrogate(after[^behind]))
        {
            behind--;
        }
        if (ahead > 0 && char.IsHighSurrogate(after[ahead - 1]))
        {
            ahead--;
        }
        string head = after[..ahead];
        string tail = after[(after.Length - behind)..];
        long room = Math.Max(0, (long)most - Characters(head) - Characters(tail));
        var kept = new StringBuilder(head);
        foreach (Rune character in after[ahead..(after.Length - behind)].EnumerateRunes())
        {
            if (room-- <= 0)
            {
                break;
            }
            kept.Append(character.ToString());
        }
        return (kept.ToString() + tail, kept.Length);
    }

    /// <summary>
    /// The MaxLength, in UTF-16 units, that has XAML itself refuse a character past the limit, for a
    /// control that does not say where its caret is: one unit is left over while there is room for
    /// a character, which may take two. Zero, XAML's no limit, where the field states none or states
    /// zero, which <see cref="Kept"/> keeps.
    /// </summary>
    internal static int Units(string text, uint? limit)
    {
        if (limit is not uint most || most == 0)
        {
            return 0;
        }
        int characters = Characters(text);
        long units = most + (long)(text.Length - characters) + (characters < most ? 1 : 0);
        return (int)Math.Min(units, int.MaxValue);
    }

    // Unicode characters, a surrogate pair being one.
    private static int Characters(string text) => text.EnumerateRunes().Count();
}
