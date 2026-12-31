// One modal dialogue at a time; the library's timer continues while ShowAsync yields.
using System;
using System.Collections.Generic;
using System.Threading.Tasks;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Quorra.Interop;

namespace Quorra.App;

/// <summary>The cards a window owes, queued without blocking its timer or retaining native data.</summary>
internal sealed class WindowDialogs
{
    private sealed class Pending
    {
        internal readonly Owed Record;
        internal bool Withdrawn;
        internal Pending(Owed record) => Record = record;
    }

    private readonly Func<XamlRoot?> root;
    private readonly Action<string, Action<QuorraWindow>> commit;
    private readonly Action<uint> next;
    private readonly Action<string> broke;
    private readonly Queue<Pending> queue = new();
    private Pending? showing;
    private ContentDialog? dialog;
    private bool running;
    private bool closed;
    // Done when what is up now has gone: another dialogue of this window is put up after it.
    private TaskCompletionSource rested = new();

    internal WindowDialogs(Func<XamlRoot?> root, Action<string, Action<QuorraWindow>> commit, Action<uint> next,
        Action<string> broke)
    {
        this.root = root;
        this.commit = commit;
        this.next = next;
        this.broke = broke;
    }

    internal void Enqueue(Owed record)
    {
        if (closed) return;
        // Each native card kind has one outstanding answer slot. A newer record replaces
        // that slot, so an older visible card must never answer the replacement.
        foreach (Pending pending in queue)
            if (pending.Record.Kind == record.Kind) pending.Withdrawn = true;
        if (showing is Pending active && active.Record.Kind == record.Kind)
        {
            active.Withdrawn = true;
            dialog?.Hide();
        }
        queue.Enqueue(new Pending(record));
        Start();
    }

    /// <summary>A script can withdraw while its dialogue is queued or visible.</summary>
    internal void Withdraw(ulong document)
    {
        foreach (Pending pending in queue)
        {
            if (pending.Record.Kind == Native.QUORRA_OWED_SCRIPT && pending.Record.Document == document)
                pending.Withdrawn = true;
        }
        if (showing is Pending active && active.Record.Kind == Native.QUORRA_OWED_SCRIPT
            && active.Record.Document == document)
        {
            active.Withdrawn = true;
            dialog?.Hide();
        }
    }

    internal void Close()
    {
        closed = true;
        queue.Clear();
        dialog?.Hide();
    }

    /// <summary>A dialogue that is no card of this queue, shown when none is up and with the cards waiting
    /// for it: WinUI has room for one. Nothing is shown once the window closes.</summary>
    internal async Task Alone(Func<Task> show)
    {
        while (running) await rested.Task;
        if (closed) return;
        running = true;
        try
        {
            await show();
        }
        finally
        {
            Rest();
        }
        Start();
    }

    private void Rest()
    {
        running = false;
        TaskCompletionSource over = rested;
        rested = new TaskCompletionSource();
        over.SetResult();
    }

    // The event-facing async void contains its exceptions. A failed card is declined explicitly,
    // so an SDK refusal does not strand a question whose window never appeared.
    internal async void Start()
    {
        if (closed || running || root() is null) return;
        running = true;
        try
        {
            while (!closed && queue.TryDequeue(out Pending? pending))
            {
                if (pending.Withdrawn) continue;
                showing = pending;
                try
                {
                    await Show(pending);
                }
                catch (Exception error)
                {
                    broke($"a dialogue shown: {MainWindow.Inner(error)}");
                    if (!closed && !pending.Withdrawn)
                        commit("a dialogue declined after a window error", open => Decline(open, pending.Record));
                }
                finally
                {
                    dialog = null;
                    showing = null;
                }
            }
        }
        finally
        {
            Rest();
        }
    }

    private async Task Show(Pending pending)
    {
        Owed record = pending.Record;
        var card = new ContentDialog
        {
            XamlRoot = root(), Title = record.Text, CloseButtonText = "Cancel",
            DefaultButton = ContentDialogButton.Close
        };
        Action<QuorraWindow, ContentDialogResult> answer;
        switch (record.Kind)
        {
            case Native.QUORRA_OWED_PASSWORD:
                Secrets.KeepOutOfReports();
                var password = new PasswordBox { Header = "Password" };
                card.Content = password;
                card.PrimaryButtonText = "Open";
                // Enter sends what was typed: a password card whose Enter cancelled would count an
                // empty attempt against the bound (review 2396, I05). QUESTION keeps Close, where
                // declining is the safe answer.
                card.DefaultButton = ContentDialogButton.Primary;
                answer = (open, result) => open.Password(record.Document,
                    result == ContentDialogResult.Primary ? password.Password : null);
                break;
            case Native.QUORRA_OWED_QUESTION:
                QuestionLabels labels = record.Labels ?? throw new QuorraException("a question has no labels");
                card.Title = labels.Title;
                card.Content = Text(record.Text);
                card.PrimaryButtonText = labels.GoAhead;
                card.CloseButtonText = labels.DoNot;
                if (labels.Instead.Length > 0)
                {
                    card.SecondaryButtonText = labels.Instead;
                }
                answer = (open, result) =>
                {
                    if (result == ContentDialogResult.Secondary)
                    {
                        next(open.AnswerInstead(record.Question));
                    }
                    else
                    {
                        open.Answer(record.Question, result == ContentDialogResult.Primary);
                    }
                };
                break;
            case Native.QUORRA_OWED_ARCHIVE:
                ArchiveChoice choice = record.Archive ?? throw new QuorraException("an archive card has no choices");
                var target = new ComboBox { Header = "Archive format", ItemsSource = choice.Targets,
                    SelectedIndex = choice.Target, HorizontalAlignment = HorizontalAlignment.Stretch };
                var profile = new ComboBox { Header = "Conversion policy", ItemsSource = choice.Profiles,
                    SelectedIndex = choice.Profile, HorizontalAlignment = HorizontalAlignment.Stretch };
                var sentence = Text(string.Empty);
                void Selected()
                {
                    int at = profile.SelectedIndex;
                    sentence.Text = at >= 0 && at < choice.Sentences.Count ? choice.Sentences[at] : string.Empty;
                    card.IsPrimaryButtonEnabled = target.SelectedIndex >= 0 && at >= 0;
                }
                target.SelectionChanged += (_, _) => Selected();
                profile.SelectionChanged += (_, _) => Selected();
                Selected();
                card.Content = Stack(target, profile, sentence);
                card.PrimaryButtonText = "Convert";
                answer = (open, result) => open.Archive(
                    result == ContentDialogResult.Primary ? target.SelectedIndex : -1,
                    result == ContentDialogResult.Primary ? profile.SelectedIndex : -1);
                break;
            case Native.QUORRA_OWED_SCRIPT:
                ScriptQuestion script = record.Script ?? throw new QuorraException("a script card has no question");
                card.Title = script.Title ?? "Document script";
                if (script.Kind == Native.QUORRA_SCRIPT_QUESTION_RESPONSE)
                {
                    var input = new TextBox { Header = script.Label ?? "Response", Text = script.Default };
                    if (script.Password) Secrets.KeepOutOfReports();
                    var secret = new PasswordBox { Header = script.Label ?? "Response", Password = script.Default };
                    card.Content = Stack(Text(script.Message), script.Password ? secret : input);
                    card.PrimaryButtonText = "OK";
                    // Enter answers with what was typed, as the password card's does (review 2396, I05).
                    card.DefaultButton = ContentDialogButton.Primary;
                    answer = (open, result) => open.AnswerScript(record.Document, Native.QUORRA_SCRIPT_ANSWER_TYPED,
                        0, result == ContentDialogResult.Primary ? (script.Password ? secret.Password : input.Text) : null);
                }
                else if (script.Kind == Native.QUORRA_SCRIPT_QUESTION_ALERT)
                {
                    string severity = script.Icon switch
                    {
                        Native.QUORRA_ALERT_ICON_ERROR => "Error",
                        Native.QUORRA_ALERT_ICON_WARNING => "Warning",
                        Native.QUORRA_ALERT_ICON_QUESTION => "Question",
                        _ => "Information"
                    };
                    card.Content = Stack(Text(severity), Text(script.Message));
                    bool yesNo = script.Buttons is Native.QUORRA_ALERT_BUTTONS_YES_NO
                        or Native.QUORRA_ALERT_BUTTONS_YES_NO_CANCEL;
                    card.PrimaryButtonText = yesNo ? "Yes" : "OK";
                    card.DefaultButton = ContentDialogButton.Primary;
                    card.SecondaryButtonText = yesNo ? "No" : string.Empty;
                    card.CloseButtonText = script.Buttons is Native.QUORRA_ALERT_BUTTONS_OK_CANCEL
                        or Native.QUORRA_ALERT_BUTTONS_YES_NO_CANCEL ? "Cancel" : string.Empty;
                    answer = (open, result) => open.AnswerScript(record.Document, Native.QUORRA_SCRIPT_ANSWER_PRESSED,
                        result == ContentDialogResult.Primary ? (yesNo ? Native.QUORRA_ALERT_BUTTON_YES : Native.QUORRA_ALERT_BUTTON_OK)
                        : result == ContentDialogResult.Secondary ? Native.QUORRA_ALERT_BUTTON_NO : script.Dismissed, null);
                }
                else throw new QuorraException($"unknown script question {script.Kind}");
                break;
            case Native.QUORRA_OWED_PRINT:
                PrintGrant print = record.Print ?? throw new QuorraException("a print card has no preview");
                card.Title = "Print preview";
                card.Content = Text($"{print.Pages} page(s). " +
                    (print.Degraded ? "The document restricts printing quality. " : string.Empty) +
                    "The page area shows the print preview. Printer selection and spooling are not available in this window yet.");
                card.CloseButtonText = "Finish preview";
                answer = (open, _) => open.PrintFinished();
                break;
            case Native.QUORRA_OWED_FRESH_COPY:
                // ADRs 4219 and 4331: the refused save's offer. The record is the default answer's
                // label, the revision 6 answer's label and the words, a line feed between each.
                // The copy under the document's own handler is the primary button, one press;
                // the copy at revision 6 is the secondary, enabled once an owner password is typed
                // and each password matches its repetition, as viewer_host::saving::
                // revision6_refusal checks for the Rust windows. Cancel leaves the document unsaved.
                string[] offered = record.Text.Split('\n', 3);
                Secrets.KeepOutOfReports();
                var newUser = new PasswordBox { Header = "User password for the copy" };
                var newUserAgain = new PasswordBox { Header = "User password again" };
                var newOwner = new PasswordBox { Header = "Owner password for the copy" };
                var newOwnerAgain = new PasswordBox { Header = "Owner password again" };
                card.Title = "This file cannot take an update";
                card.Content = Stack(Text(offered.Length > 2 ? offered[2] : record.Text),
                    newUser, newUserAgain, newOwner, newOwnerAgain);
                card.PrimaryButtonText = offered[0];
                card.SecondaryButtonText = offered.Length > 1 ? offered[1] : string.Empty;
                card.CloseButtonText = "Cancel";
                card.DefaultButton = ContentDialogButton.Primary;
                bool ready() => newOwner.Password.Length > 0
                    && newUser.Password == newUserAgain.Password
                    && newOwner.Password == newOwnerAgain.Password;
                card.IsSecondaryButtonEnabled = false;
                foreach (PasswordBox box in new[] { newUser, newUserAgain, newOwner, newOwnerAgain })
                    box.PasswordChanged += (_, _) => card.IsSecondaryButtonEnabled = ready();
                answer = (open, result) =>
                {
                    if (result == ContentDialogResult.Primary) open.FreshCopy();
                    else if (result == ContentDialogResult.Secondary && ready())
                        open.FreshCopyRevision6(newUser.Password, newOwner.Password);
                };
                break;
            case Native.QUORRA_OWED_TYPING_LANGUAGE:
                // ADR 5125: the first save that would state the language the person types in is
                // held for this. The record is the title, the question, the entry's starting text
                // and why it was put again, a line feed between each. State it is the primary
                // button, State none the secondary; Cancel withdraws the question and the save is
                // not made.
                string[] typingQuestion = record.Text.Split('\n', 4);
                string typingRefused = typingQuestion.Length > 3 ? typingQuestion[3] : string.Empty;
                var languageBox = new TextBox
                {
                    Header = typingQuestion.Length > 1 ? typingQuestion[1] : record.Text,
                    Text = typingQuestion.Length > 2 ? typingQuestion[2] : string.Empty,
                };
                // ADR 5181: the library reads no input language on Windows, where it is the
                // keyboard layout's. The first time — no reason given — an empty starting text is
                // this host's to fill, read now, at the save that put the question.
                if (languageBox.Text.Length == 0 && typingRefused.Length == 0)
                    languageBox.Text = KeyboardLanguage.OfThisThread();
                card.Title = typingQuestion[0];
                card.Content = typingRefused.Length > 0 ? Stack(languageBox, Text(typingRefused)) : Stack(languageBox);
                card.PrimaryButtonText = "State this language";
                card.SecondaryButtonText = "State none";
                card.CloseButtonText = "Cancel";
                card.DefaultButton = ContentDialogButton.Primary;
                answer = (open, result) => open.TypingLanguage(result switch
                {
                    ContentDialogResult.Primary => languageBox.Text,
                    ContentDialogResult.Secondary => string.Empty,
                    _ => null,
                });
                break;
            case Native.QUORRA_OWED_FREE_TEXT:
                // ADRs 4148, 8430: the editor on a free text annotation the person drew or pressed
                // on; the record is what it says now. Every way out of it keeps what was typed, Escape
                // among them, and an undo takes it back (ADR 11313).
                var freeTextBox = new TextBox
                {
                    Text = record.Text,
                    AcceptsReturn = true,
                    TextWrapping = TextWrapping.Wrap,
                    MinHeight = 120,
                };
                // What the box makes of it: it spells a line break its own way.
                string began = freeTextBox.Text;
                card.Title = "Text Box";
                card.Content = Stack(Text("What the annotation says:"), freeTextBox);
                card.CloseButtonText = "Done";
                card.DefaultButton = ContentDialogButton.Close;
                answer = (open, _) =>
                    open.SetFreeText(freeTextBox.Text == began ? null : freeTextBox.Text);
                break;
            default:
                throw new QuorraException($"no dialogue for {Library.OwedName(record.Kind)}");
        }
        dialog = card;
        ContentDialogResult result = await Faces.WithWholeWords(card).ShowAsync();
        if (!closed && !pending.Withdrawn)
            commit("a dialogue answered", open => answer(open, result));
    }

    private static void Decline(QuorraWindow open, Owed record)
    {
        switch (record.Kind)
        {
            case Native.QUORRA_OWED_PASSWORD: open.Password(record.Document, null); break;
            case Native.QUORRA_OWED_QUESTION: open.Answer(record.Question, false); break;
            case Native.QUORRA_OWED_ARCHIVE: open.Archive(-1, -1); break;
            case Native.QUORRA_OWED_SCRIPT:
                open.AnswerScript(record.Document, Native.QUORRA_SCRIPT_ANSWER_UNANSWERABLE); break;
            case Native.QUORRA_OWED_PRINT: open.PrintFinished(); break;
            case Native.QUORRA_OWED_TYPING_LANGUAGE: open.TypingLanguage(null); break;
            case Native.QUORRA_OWED_FREE_TEXT: open.SetFreeText(null); break;
        }
    }

    private static TextBlock Text(string text) => new() { Text = text, TextWrapping = TextWrapping.Wrap };

    private static StackPanel Stack(params UIElement[] children)
    {
        var stack = new StackPanel { Spacing = 12 };
        foreach (UIElement child in children) stack.Children.Add(child);
        return stack;
    }
}
