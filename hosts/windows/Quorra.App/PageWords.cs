// Whether the words in the page's field are half typed. That is a fact of the field, and does not follow
// from who has the keyboard: a menu takes it, a button may, and the field itself goes from one form of the
// tools to the other (ADR 11204). No XAML here, so that hosts/windows/Quorra.Chrome.Tests runs it on any
// host.
namespace Quorra.App;

/// <summary>What a person typed in the page's field, told from what the window wrote there.</summary>
internal sealed class PageWords
{
    // The words the field had when nobody was typing: the last the window wrote, or those that were done with.
    private string settled = string.Empty;

    /// <summary>Whether <paramref name="field"/>, the words in the field now, are a person's and neither
    /// given nor given up yet.</summary>
    internal bool HalfTyped(string field) => field != settled;

    /// <summary>Whether <paramref name="page"/>, the name of the page shown, may stand in the field: not
    /// over half typed words, unless they say the same.</summary>
    internal bool MayWrite(string field, string page) => !HalfTyped(field) || field == page;

    /// <summary>The words <paramref name="field"/> are nobody's: the window wrote them, the page was
    /// turned by them, or the person gave them up. A field may hold other words than were written to it,
    /// so it is the field that is read.</summary>
    internal void Settled(string field) => settled = field;
}
