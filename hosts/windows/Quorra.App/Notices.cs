// Notices: everything the program said, the newest first, with the longer words (ADRs 11213, 11272). The
// list is the library's; the time of day is written as Windows writes one.

using System;
using System.Collections.Generic;
using System.Linq;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Quorra.Interop;

namespace Quorra.App;

/// <summary>One thing that was said.</summary>
/// <param name="Head">When, of which document, and how often in a row; empty where nothing is known.</param>
/// <param name="Sentence">The line it stood as above the page, or empty.</param>
/// <param name="Words">The longer words.</param>
internal sealed record Notice(string Head, string Sentence, string Words);

/// <summary>The list, read and shown.</summary>
internal static unsafe class Notices
{
    /// <summary>Everything said so far.</summary>
    internal static IReadOnlyList<Notice> Read()
    {
        nint taken = 0;
        Library.Check("quorra_notices_read", Native.quorra_notices_read(&taken));
        nint list = taken;
        try
        {
            nuint count = 0;
            Library.Check("quorra_notices_count", Native.quorra_notices_count(list, &count));
            var notices = new List<Notice>(checked((int)count));
            for (nuint index = 0; index < count; index++)
            {
                nuint one = index;
                string Part(uint part) => Library.ReadText("quorra_notices_text",
                    (into, cap, needed) => Native.quorra_notices_text(list, one, part, into, cap, needed));
                long at = -1;
                uint times = 0;
                Library.Check("quorra_notices_when", Native.quorra_notices_when(list, one, &at, &times));
                var head = new List<string>
                {
                    at < 0 ? string.Empty : DateTimeOffset.FromUnixTimeSeconds(at).ToLocalTime().ToString("t"),
                    Part(Native.QUORRA_NOTICE_DOCUMENT),
                    times > 1 ? $"{times} times" : string.Empty,
                };
                notices.Add(new Notice(string.Join(" · ", head.Where(part => part.Length > 0)),
                    Part(Native.QUORRA_NOTICE_SENTENCE), Part(Native.QUORRA_NOTICE_WORDS)));
            }
            return notices;
        }
        finally { Native.quorra_notices_free(list); }
    }

    /// <summary>The list as a page of words, beginning at the newest notice of the line
    /// <paramref name="about"/> where it is one's button that asked.</summary>
    internal static FrameworkElement Page(IReadOnlyList<Notice> notices, string? about, Func<string, Style> look)
    {
        var words = new StackPanel();
        FrameworkElement? asked = null;
        foreach (Notice notice in notices)
        {
            var one = new StackPanel { Margin = new Thickness(0, 0, 12, 16), Spacing = 2 };
            if (notice.Head.Length > 0)
            {
                one.Children.Add(new TextBlock { Text = notice.Head, TextWrapping = TextWrapping.Wrap, Style = look("RibbonGroupName") });
            }
            if (notice.Sentence.Length > 0)
            {
                var sentence = new TextBlock
                {
                    Text = notice.Sentence,
                    TextWrapping = TextWrapping.Wrap,
                    FontWeight = Microsoft.UI.Text.FontWeights.SemiBold,
                };
                AutomationProperties.SetHeadingLevel(sentence, AutomationHeadingLevel.Level2);
                one.Children.Add(sentence);
            }
            one.Children.Add(new TextBlock { Text = notice.Words, TextWrapping = TextWrapping.Wrap, IsTextSelectionEnabled = true });
            if (asked is null && about is not null && notice.Sentence == about)
            {
                asked = one;
            }
            words.Children.Add(one);
        }
        if (words.Children.Count == 0)
        {
            return new TextBlock { Text = "Nothing was said yet.", TextWrapping = TextWrapping.Wrap };
        }
        if (asked is not null)
        {
            words.Loaded += (_, _) => asked.StartBringIntoView(new BringIntoViewOptions { VerticalAlignmentRatio = 0, AnimationDesired = false });
        }
        return new ScrollViewer { Content = words, HorizontalScrollMode = ScrollMode.Disabled };
    }
}
