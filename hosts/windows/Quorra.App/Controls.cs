// The controls over the page: one platform control for each widget quorra_window hands over,
// placed over the widget's rectangle, showing what its field holds and handing back what a person
// does to it, and measured against the rectangle it was given (RFC 0010 step N3a, ADRs 2104, 2153,
// 2169). The window opens with the widgets' appearances
// delegated, so a text, check box, radio button or choice field's widget is drawn by its control
// here and by nothing else; a push-button, a signature and a field stating no /FT keep their
// appearance on the page, which is why they get no control.

using System;
using System.Collections.Generic;
using System.Globalization;
using System.Linq;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Data;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Quorra.Interop;
using VirtualKey = Windows.System.VirtualKey;

namespace Quorra.App;

/// <summary>What a person did to a control, which MainWindow carries to quorra_window.</summary>
/// <param name="Typed">Characters typed into a text control, the whole text as it now stands.</param>
/// <param name="Finished">A text or a choice control finished with: the keyboard taken elsewhere.</param>
/// <param name="Entered">A text control finished with by Enter, which XFA 3.3 page 402 numbers (ADR 2755).</param>
/// <param name="Abandoned">Escape in a text control: what was typed is abandoned, XFA 3.3 page 402's
/// example of a value "not committed" (ADR 2756).</param>
/// <param name="Toggled">A check box or radio button clicked, and whether that turns it on.</param>
/// <param name="Chose">A choice control's options chosen, by their index in /Opt.</param>
/// <param name="Opening">A combo box's drop-down list asked for, which is displayed at
/// QUORRA_OWED_LIST_OPENS: XFA 3.3 page 392's preOpen runs first (ADR 2791).</param>
/// <param name="Opened">The list granted is displayed: page 392's postOpen (ADR 2791).</param>
/// <param name="ChooseFile">The button in a file field pressed: a file to be chosen (ADR 11756).</param>
internal sealed record Commits(
    Action<Placed, string> Typed,
    Action<Placed> Finished,
    Action<Placed> Entered,
    Action<Placed> Abandoned,
    Action<Placed, bool> Toggled,
    Action<Placed, IReadOnlyList<nuint>> Chose,
    Action<Placed> Opening,
    Action<Placed> Opened,
    Action<Placed> ChooseFile);

/// <summary>The controls placed over the page, rebuilt when the set changes and moved with the page.</summary>
internal sealed class PageControls
{
    // The side of the box or the dot WinUI draws in its CheckBox and RadioButton, in logical pixels.
    private const double GlyphSide = 20;

    private readonly Canvas layer;
    private readonly Commits commits;
    private readonly Action toPage;
    private readonly List<Placed> fields = new();
    private readonly List<FrameworkElement?> elements = new();
    // The device pixels to one of the layer's at the last placing, zero before it.
    private double placedScale;
    // The text this window last wrote into each text control, null for the other kinds. WinUI
    // raises TextChanged after the call that set the text has returned, so a change is told apart
    // from this window's own write by its text rather than by a flag raised around the write.
    private readonly List<Written?> written = new();
    // What the last click on each check box or radio button asked for, null before the first.
    private readonly List<bool?> asked = new();
    // Whether this window is writing a choice control's selection, whose change XAML raises inside
    // the write, one option at a time: a list of several chosen passes through selections nobody
    // made on its way to the field's.
    private bool writing;
    // The mark on a control another was made in place of, whose lost focus is no commit.
    private static readonly object Replaced = new();
    // The combo box whose drop-down list the core granted and this window is opening, so that its
    // DropDownOpened is the display rather than a person asking for one (ADR 2791).
    private ComboBox? granted;

    /// <summary>Controls in <paramref name="layer"/>, their commits <paramref name="commits"/>'.</summary>
    /// <param name="layer">The page area's layer over the marks.</param>
    /// <param name="commits">Where what a person does to a control goes.</param>
    /// <param name="toPage">Gives the keyboard back to the page, as Enter in a single-line field does.</param>
    internal PageControls(Canvas layer, Commits commits, Action toPage)
    {
        this.layer = layer;
        this.commits = commits;
        this.toPage = toPage;
    }

    /// <summary>The drop-down list of <paramref name="field"/>'s combo box displayed, as
    /// QUORRA_OWED_LIST_OPENS grants; false where no combo box stands for it now.</summary>
    internal bool OpenList(string field)
    {
        for (int index = 0; index < fields.Count; index++)
        {
            if (fields[index].Field == field && elements[index] is ComboBox combo)
            {
                granted = combo;
                combo.IsDropDownOpen = true;
                return true;
            }
        }
        return false;
    }

    /// <summary>The control over the annotation <paramref name="number"/>, null where the page draws it.</summary>
    internal Control? Over(uint number, uint generation)
    {
        int index = fields.FindIndex(field => field.Number == number && field.Generation == generation);
        return index >= 0 && elements[index] is FrameworkElement element ? TypedInto(element) : null;
    }

    /// <summary>How many widgets the controls stand for, a push-button's among them.</summary>
    internal int Count => fields.Count;

    /// <summary>The controls made again for <paramref name="wanted"/>, as QUORRA_OWED_CONTROLS asks.</summary>
    /// <param name="wanted">Every widget the page's fields have, in the library's order.</param>
    /// <param name="scale">Device pixels a logical pixel.</param>
    /// <param name="remade">Whether each control, counted among the widgets that have one, is made
    /// again. The others stay where they are, with the keyboard and what was typed in them (ADR 9750).</param>
    internal void Rebuild(IReadOnlyList<Placed> wanted, double scale, IReadOnlyList<bool> remade)
    {
        bool others = wanted.Count != fields.Count;
        if (others)
        {
            layer.Children.Clear();
            fields.Clear();
            elements.Clear();
            written.Clear();
            asked.Clear();
            foreach (Placed field in wanted)
            {
                fields.Add(field);
                elements.Add(null);
                written.Add(null);
                asked.Add(null);
            }
        }
        // The layer holds the controls and nothing else, in the order they are counted in.
        int control = 0;
        for (int index = 0; index < wanted.Count; index++)
        {
            fields[index] = wanted[index];
            FrameworkElement? was = elements[index];
            bool again = others || control >= remade.Count || remade[control];
            if (was is not null && !again)
            {
                control++;
                continue;
            }
            // A widget the page draws itself is asked again and has none again.
            FrameworkElement? now = Make(index, wanted[index]);
            elements[index] = now;
            if (now is not null)
            {
                int at = index;
                now.GotFocus += (_, _) => StandAgain(at);
                now.LostFocus += (_, _) => StandAgain(at);
                Show(index, now, wanted[index], made: true);
            }
            if (was is not null)
            {
                // All of them made again is another page's controls or another file's, however alike
                // its fields, and what was typed into those is not carried into these (ADR 9603).
                // Before the old one leaves the tree, which takes the keyboard from it.
                if (now is not null && remade.Contains(false))
                {
                    TakesOver(was, now, written[index]);
                }
                layer.Children.RemoveAt(control);
            }
            if (now is null)
            {
                continue;
            }
            HoldsItsValue(now, wanted[index]);
            // §14.9.3: the name "shall be used in place of the actual field name when an
            // interactive PDF processor identifies the field in a user-interface".
            ToolTipService.SetToolTip(now, wanted[index].Shown);
            AutomationProperties.SetName(TypedInto(now), wanted[index].Shown);
            // The page tells of the field in its place among the words, and its content is not read twice.
            AutomationProperties.SetAccessibilityView(TypedInto(now), AccessibilityView.Control);
            layer.Children.Insert(control, now);
            control++;
        }
        Place(wanted, scale);
    }

    // What the person had in the control that stood here, given to the one made in its place: the
    // characters, the caret and the keyboard. The person did not leave the field, so the lost focus
    // WinUI raises for the old one is no commit, which the mark on it says.
    private static void TakesOver(FrameworkElement was, FrameworkElement now, Written? mine)
    {
        Control from = TypedInto(was);
        Control into = TypedInto(now);
        from.Tag = Replaced;
        if (from is TextBox had && into is TextBox has && mine is not null)
        {
            mine.Text = had.Text;
            has.Text = had.Text;
            has.SelectionStart = had.SelectionStart;
        }
        else if (from is PasswordBox hidden && into is PasswordBox hides && mine is not null)
        {
            mine.Text = hidden.Password;
            hides.Password = hidden.Password;
        }
        else if (from is ToggleButton turned && into is ToggleButton turns)
        {
            // The field's own state follows where it is not behind this one.
            turns.IsChecked = turned.IsChecked;
        }
        if (from.FocusState == FocusState.Unfocused)
        {
            return;
        }
        // A control takes the keyboard once it is in the tree and loaded, and not before.
        void TakeIt(object sender, RoutedEventArgs loaded)
        {
            into.Loaded -= TakeIt;
            into.Focus(FocusState.Programmatic);
        }

        into.Loaded += TakeIt;
    }

    // The control a person types into or chooses in, which a comb keeps under its cells and a file's
    // field beside its button.
    private static Control TypedInto(FrameworkElement element) => element switch
    {
        CombBox comb => comb.Box,
        FileBox file => file.Box,
        _ => (Control)element,
    };

    /// <summary>
    /// Each placed control against the rectangle it was given, four logical pixels a control: the
    /// width and height it was asked to occupy, then the least it can be (ADR 2169).
    /// </summary>
    /// <remarks>
    /// A XAML control states no least width of its own once its style's MinWidth is set aside, which
    /// <see cref="Fitted"/> does because the rectangle is the document's: a text or a choice control
    /// scrolls what does not fit across. What it cannot be less than is the height its font's line
    /// and its chrome take, and a check box or radio button its glyph, so those are what is measured.
    /// </remarks>
    internal List<int> Measure()
    {
        var sizes = new List<int>();
        foreach (FrameworkElement? element in elements)
        {
            if (element is null)
            {
                continue;
            }
            // The widget's own room, which a box made smaller was laid out beyond.
            double shown = (element.RenderTransform as ScaleTransform)?.ScaleX ?? 1;
            double width = element.Width * shown;
            double height = element.Height * shown;
            (double leastWidth, double leastHeight) = Least(element, width);
            sizes.Add((int)Math.Round(width));
            sizes.Add((int)Math.Round(height));
            sizes.Add((int)Math.Ceiling(leastWidth));
            sizes.Add((int)Math.Ceiling(leastHeight));
        }
        return sizes;
    }

    // What one control cannot be smaller than, measured with its rectangle's size set aside and put
    // back after: a glyph's both ways, and for the rest the height at the width it was given.
    private static (double Width, double Height) Least(FrameworkElement element, double width)
    {
        FrameworkElement measured = element switch
        {
            CombBox or FileBox => TypedInto(element),
            ListBox { Items.Count: > 0 } list when list.ContainerFromIndex(0) is ListBoxItem row => row,
            _ => element,
        };
        double keptWidth = measured.Width;
        double keptHeight = measured.Height;
        try
        {
            measured.Width = double.NaN;
            measured.Height = double.NaN;
            bool glyph = element is CheckBox or RadioButton;
            measured.Measure(new Windows.Foundation.Size(glyph ? double.PositiveInfinity : width, double.PositiveInfinity));
            return (glyph ? measured.DesiredSize.Width : width, measured.DesiredSize.Height);
        }
        finally
        {
            measured.Width = keptWidth;
            measured.Height = keptHeight;
        }
    }

    /// <summary>
    /// Each control moved to where its widget now is and showing what its field now holds; false,
    /// and nothing moved, where <paramref name="wanted"/> is not the set built, which is a
    /// QUORRA_OWED_CONTROLS still to come.
    /// </summary>
    internal bool Place(IReadOnlyList<Placed> wanted, double scale)
    {
        if (wanted.Count != fields.Count || scale <= 0)
        {
            return false;
        }
        placedScale = scale;
        for (int index = 0; index < wanted.Count; index++)
        {
            fields[index] = wanted[index];
            if (elements[index] is not FrameworkElement element)
            {
                continue;
            }
            Stand(element, wanted[index]);
            Show(index, element, wanted[index]);
        }
        return true;
    }

    // One control put over its widget.
    private void Stand(FrameworkElement element, Placed field)
    {
        float[] quad = field.Quad;
        double left = Math.Min(Math.Min(quad[0], quad[2]), Math.Min(quad[4], quad[6]));
        double right = Math.Max(Math.Max(quad[0], quad[2]), Math.Max(quad[4], quad[6]));
        double top = Math.Min(Math.Min(quad[1], quad[3]), Math.Min(quad[5], quad[7]));
        double bottom = Math.Max(Math.Max(quad[1], quad[3]), Math.Max(quad[5], quad[7]));
        Canvas.SetLeft(element, left / placedScale);
        Canvas.SetTop(element, top / placedScale);
        // Words that lie turned are the page's to draw, and the control is there for the
        // keyboard: seen while it has it, upright, as wide as the longer side (ADR 11251).
        bool turned = field.WordsTurned;
        bool used = turned
            && (HoldsTheKeyboard(TypedInto(element)) || element is ComboBox { IsDropDownOpen: true });
        element.Opacity = turned && !used ? 0 : 1;
        Canvas.SetZIndex(element, used ? 1 : 0);
        if (element is CheckBox or RadioButton)
        {
            StandWhole(element, (right - left) / placedScale, (bottom - top) / placedScale);
            return;
        }
        double width = used ? Math.Max(right - left, bottom - top) : right - left;
        element.Width = width / placedScale;
        element.Height = (used ? Math.Min(right - left, bottom - top) : bottom - top) / placedScale;
        (element as CombBox)?.Divide(width);
        (element as FileBox)?.Divide();
    }

    // A box to tick or a dot is drawn at one size, and in less room WinUI cuts it at the edges. Laid out with
    // the room it needs and then made smaller, it is whole on a page shown small.
    private static void StandWhole(FrameworkElement element, double width, double height)
    {
        double shown = Math.Min(1, Math.Min(width, height) / GlyphSide);
        element.RenderTransform = shown < 1 ? new ScaleTransform { ScaleX = shown, ScaleY = shown } : null;
        element.Width = width / shown;
        element.Height = height / shown;
    }

    // The keyboard came to a control or left it: one over turned words is seen or unseen by that.
    private void StandAgain(int index)
    {
        if (placedScale > 0 && index < fields.Count && fields[index].WordsTurned
            && elements[index] is FrameworkElement element)
        {
            Stand(element, fields[index]);
        }
    }

    // What the field holds, written into its control where the control shows something else.
    private void Show(int index, FrameworkElement element, Placed field, bool made = false)
    {
        // The control shows what the person did last, and the field's answer is from before it.
        if (!WaitingFields.Writes(Waits(field), made))
        {
            return;
        }
        writing = true;
        try
        {
            Write(index, element, field);
        }
        finally
        {
            writing = false;
        }
    }

    private void Write(int index, FrameworkElement element, Placed field)
    {
        switch (element)
        {
            case TextBox box:
                WriteText(index, box, field);
                break;
            case FileBox file:
                WriteText(index, file.Box, field);
                break;
            case CombBox comb:
                WriteText(index, comb.Box, field);
                comb.ShowCells();
                break;
            // Table 231 bit 14's field answers with its echo, which written back would be sent as
            // the next value, so a password control is never written to (ADR 0244 finding 3).
            case PasswordBox:
                break;
            case CheckBox check:
                check.IsChecked = field.On;
                break;
            case RadioButton radio:
                radio.IsChecked = field.On;
                break;
            case ComboBox combo:
                int first = FirstChosen(field.Selected);
                if (combo.SelectedIndex != first)
                {
                    combo.SelectedIndex = first;
                }
                // Table 233 bit 19 lets a person type "a value other than the predefined choices",
                // and such a value is the box's text rather than an option.
                if (combo.IsEditable && first < 0 && combo.FocusState == FocusState.Unfocused)
                {
                    combo.Text = field.Displayed ?? field.Value ?? string.Empty;
                }
                // Without that box, a value the file states that is none of the options is what the
                // box shows while nothing is chosen, which an empty one would not tell of (ADR 9929).
                if (!combo.IsEditable)
                {
                    combo.PlaceholderText = field.Displayed ?? field.Value ?? string.Empty;
                }
                break;
            case ListBox list:
                for (int option = 0; option < list.Items.Count && option < field.Selected.Count; option++)
                {
                    if (list.Items[option] is ListBoxItem item && item.IsSelected != field.Selected[option])
                    {
                        item.IsSelected = field.Selected[option];
                    }
                }
                break;
        }
    }

    // A control holding the keyboard shows the field's characters, so typing starts from what the
    // format was made of; one that does not shows what Table 199's /F displays, which is what the
    // page shows under it everywhere else (ADR 1604).
    private void WriteText(int index, TextBox box, Placed field)
    {
        bool holds = box.FocusState != FocusState.Unfocused;
        string shows = (holds ? field.Value : field.Displayed) ?? string.Empty;
        if (box.AcceptsReturn)
        {
            // A XAML text box spells each line break a carriage return, whatever the file writes,
            // and text spelled another way would be written back, caret and all, on every update.
            shows = shows.ReplaceLineEndings("\r");
        }
        if (box.Text != shows && written[index] is Written mine)
        {
            mine.Text = shows;
            box.Text = shows;
            box.SelectionStart = shows.Length;
        }
    }

    // The platform's control for one widget, or null where the page draws the widget itself.
    private FrameworkElement? Make(int index, Placed field)
    {
        bool readOnly = Has(field, Native.QUORRA_FIELD_READ_ONLY);
        switch (field.Kind)
        {
            case Native.QUORRA_CONTROL_ENTRY when Has(field, Native.QUORRA_FIELD_PASSWORD):
                return PasswordControl(index, field, readOnly);
            // ISO 32000-2 §12.7.5.3, Table 231 bit 25, may be set "only if the MaxLen entry is
            // present ... and if the Multiline, Password, and FileSelect flags are clear"; a field
            // that breaks the rule keeps its plain control (a password field took its own above).
            case Native.QUORRA_CONTROL_ENTRY when Has(field, Native.QUORRA_FIELD_COMB)
                && field.Cells > 0
                && !Has(field, Native.QUORRA_FIELD_MULTILINE)
                && !Has(field, Native.QUORRA_FIELD_FILE_SELECT):
                return new CombBox(TextControl(index, field, readOnly), field.Cells);
            // Table 231 bit 21: the field's text is a file's pathname, which a chooser can give. A
            // field whose value may not be changed offers none.
            case Native.QUORRA_CONTROL_ENTRY when Has(field, Native.QUORRA_FIELD_FILE_SELECT) && !readOnly:
                return FileControl(index, field);
            case Native.QUORRA_CONTROL_ENTRY:
                return TextControl(index, field, readOnly);
            case Native.QUORRA_CONTROL_CHECK:
                var check = new CheckBox { IsThreeState = false };
                check.Click += (_, _) => Toggled(index, check, field, readOnly);
                return Fitted(check);
            case Native.QUORRA_CONTROL_RADIO:
                // XAML puts every radio button of one parent into one group, which is not
                // §12.7.5.2.4's: a PDF's set is the widgets of one field, and Table 229 bit 15
                // decides what a second click does. So each button is a group of its own and the
                // clause's rule is the library's, as it is in the toolkit windows.
                var radio = new RadioButton
                {
                    GroupName = $"{field.Number} {field.Generation}",
                };
                radio.Click += (_, _) => Toggled(index, radio, field, readOnly);
                return Fitted(radio);
            case Native.QUORRA_CONTROL_COMBO:
                return ComboControl(index, field, readOnly);
            case Native.QUORRA_CONTROL_LIST:
                return ListControl(index, field, readOnly);
            default:
                return null;
        }
    }

    // ISO 32000-2 §12.7.4.1, Table 227 bit 1: "an interactive PDF processor shall not allow a user
    // to change the value of the field. Additionally, any associated widget annotations should not
    // interact with the user; that is, they should not respond to mouse clicks nor change their
    // appearance in response to mouse motions." So a read-only control takes no pointer and keeps
    // its look and the keyboard's focus, where a disabled one was drawn dimmed and skipped by the
    // focus a screen reader follows; each control then holds its value against the keyboard its
    // own way (ADR 8273, which the GTK window took first). Bit 2, Required, is stated to UI
    // Automation, where the tooltip alone carried it.
    private static void HoldsItsValue(FrameworkElement element, Placed field)
    {
        if (Has(field, Native.QUORRA_FIELD_READ_ONLY))
        {
            element.IsHitTestVisible = false;
        }
        AutomationProperties.SetIsRequiredForForm(
            TypedInto(element), Has(field, Native.QUORRA_FIELD_REQUIRED));
    }

    // A toggle's click, sent; or, where Table 227 bit 1 is set, put back with nothing sent — the
    // keyboard's Space still reaches a control that takes no pointer (ADR 8273).
    private void Toggled(int index, FrameworkElement toggle, Placed field, bool readOnly)
    {
        if (readOnly)
        {
            Show(index, toggle, Current(field));
            return;
        }
        Placed now = Current(field);
        bool on = WaitingFields.Turns(now.On, Waits(now), asked[index]);
        asked[index] = on;
        // The button shows what was asked for until the field answers, and the others of a radio
        // button's set go off beside it, as they will in the file (ISO 32000-2 §12.7.5.2.4).
        if (toggle is ToggleButton button)
        {
            button.IsChecked = on;
        }
        for (int other = 0; on && toggle is RadioButton && other < fields.Count; other++)
        {
            if (other != index && fields[other].Field == now.Field && elements[other] is RadioButton beside)
            {
                beside.IsChecked = false;
                asked[other] = false;
            }
        }
        commits.Toggled(now, on);
    }

    // Table 231 bit 26's rich text field is shown by its plain value, as every toolkit window shows
    // it: what /RV's formatting would change is the widget's appearance, which a delegated control
    // stands in for, and no window of this tree draws it yet.
    private TextBox TextControl(int index, Placed field, bool readOnly)
    {
        // Table 231 bit 13: "the field may contain multiple lines of text"; without it Enter is
        // the commit rather than a character.
        bool multiline = Has(field, Native.QUORRA_FIELD_MULTILINE);
        var box = new TextBox
        {
            AcceptsReturn = multiline,
            TextWrapping = multiline ? TextWrapping.Wrap : TextWrapping.NoWrap,
            IsReadOnly = readOnly,
            IsSpellCheckEnabled = !Has(field, Native.QUORRA_FIELD_DO_NOT_SPELL_CHECK),
        };
        var mine = new Written();
        written[index] = mine;
        void Takes()
        {
            if (box.Text == mine.Text)
            {
                return;
            }
            string before = mine.Text ?? string.Empty;
            (string kept, int caret) = TextLimits.Kept(before, box.Text, box.SelectionStart, field.MaxLength);
            mine.Text = kept;
            if (box.Text != kept)
            {
                box.Text = kept;
                box.SelectionStart = caret;
            }
            if (kept != before)
            {
                commits.Typed(Current(field), kept);
            }
        }
        box.TextChanged += (_, _) => Takes();
        // The keyboard leaving a field is Table 197's /Bl, and Enter gives the keyboard back to the
        // page, so the two end in one commit; in a multi-line field Enter is a character, and
        // Escape abandons what was typed as it does in one line (ADRs 2756, 9751).
        box.LostFocus += (_, _) => Left(box, field, Takes);
        box.KeyDown += (_, pressed) => ToPageOnEnter(field, pressed, Takes, multiline);
        if (!multiline)
        {
            // In the middle, where the page draws it: WinUI's box does not hear VerticalContentAlignment.
            box.Loaded += (_, _) =>
            {
                if (CommentsPanel.Beneath<ScrollViewer>(box) is ScrollViewer room)
                {
                    room.VerticalAlignment = VerticalAlignment.Center;
                }
            };
        }
        return Fitted(box);
    }

    // A path can be typed as in any text field; the button's answer goes the same way and is a commit
    // in itself. The keyboard going between the two stays in the field (see HoldsTheKeyboard).
    private FileBox FileControl(int index, Placed field)
    {
        var file = new FileBox(TextControl(index, field, readOnly: false), field.Shown);
        file.Choose.Click += (_, _) => commits.ChooseFile(Current(field));
        file.Choose.LostFocus += (_, _) => Left(file.Box, field);
        return file;
    }

    // Table 231 bit 14: "a secure password that should not be echoed visibly to the screen", which
    // is the platform's own secure entry.
    private PasswordBox PasswordControl(int index, Placed field, bool readOnly)
    {
        var box = new PasswordBox { MaxLength = TextLimits.Units(string.Empty, field.MaxLength) };
        var mine = new Written { Text = string.Empty };
        written[index] = mine;
        // A PasswordBox has no read-only state, and this one is never written to (see Write), so
        // what is typed into a read-only one is taken back out and nothing is sent (ADR 8273).
        void Takes()
        {
            if (readOnly)
            {
                if (box.Password.Length > 0)
                {
                    box.Password = string.Empty;
                }
                return;
            }
            if (box.Password == mine.Text)
            {
                return;
            }
            string before = mine.Text ?? string.Empty;
            (string kept, _) = TextLimits.Kept(before, box.Password, box.Password.Length, field.MaxLength);
            mine.Text = kept;
            box.MaxLength = TextLimits.Units(kept, field.MaxLength);
            if (box.Password != kept)
            {
                box.Password = kept;
            }
            if (kept != before)
            {
                commits.Typed(Current(field), kept);
            }
        }
        box.PasswordChanged += (_, _) => Takes();
        box.LostFocus += (_, _) => Left(box, field, Takes);
        box.KeyDown += (_, pressed) => ToPageOnEnter(field, pressed, Takes);
        return Fitted(box);
    }

    private ComboBox ComboControl(int index, Placed field, bool readOnly)
    {
        // Table 233 bit 19: if set, "the combo box shall include an editable text box as well as
        // a drop-down list", and only the list where it is clear. A read-only field's box is not
        // editable (Table 227 bit 1, ADR 8273).
        var combo = new ComboBox
        {
            IsEditable = Has(field, Native.QUORRA_FIELD_EDITABLE) && !readOnly,
        };
        foreach (string label in field.Options)
        {
            combo.Items.Add(new ComboBoxItem { Content = label });
        }
        combo.SelectionChanged += (_, _) =>
        {
            if (writing)
            {
                return;
            }
            Placed now = Current(field);
            // Table 227 bit 1: the keyboard's choice is put back where it was, with nothing sent.
            if (readOnly)
            {
                Show(index, combo, now);
                return;
            }
            int chosen = combo.SelectedIndex;
            // The field's own state written back is not a choice.
            if (chosen >= 0 && (Waits(now) || chosen != FirstChosen(now.Selected)))
            {
                commits.Chose(now, new[] { (nuint)chosen });
            }
        };
        // WinUI names no moment before the list shows: DropDownOpened follows the display, in the
        // same press. So the list is closed there and asked for, and opened again at the core's
        // grant, after XFA 3.3 page 392's preOpen has run (ADR 2791).
        combo.DropDownOpened += (_, _) =>
        {
            // A read-only field's list is not offered: no choice can be made from it (ADR 8273).
            if (readOnly)
            {
                combo.IsDropDownOpen = false;
                return;
            }
            if (ReferenceEquals(granted, combo))
            {
                granted = null;
                commits.Opened(Current(field));
                return;
            }
            combo.IsDropDownOpen = false;
            commits.Opening(Current(field));
        };
        // What is typed into the box is characters held until it is submitted, and the field's
        // Table 199 /K in its commit form and /V wait for that moment.
        combo.TextSubmitted += (_, submitted) =>
        {
            submitted.Handled = true;
            commits.Typed(Current(field), submitted.Text);
            commits.Entered(Current(field));
        };
        // A choice whose Table 233 bit 27 is clear is committed when the field is left (ADR 2816),
        // and WinUI raises the lost focus for the combo box's own list too, which is not leaving it.
        combo.LostFocus += (_, _) =>
        {
            if (!combo.IsDropDownOpen)
            {
                Left(combo, field);
            }
        };
        return Fitted(combo);
    }

    private ListBox ListControl(int index, Placed field, bool readOnly)
    {
        // Table 233 bit 22: "more than one of the field's option items may be selected
        // simultaneously".
        var list = new ListBox
        {
            SelectionMode = Has(field, Native.QUORRA_FIELD_MULTI_SELECT)
                ? SelectionMode.Multiple
                : SelectionMode.Single,
        };
        foreach (string label in field.Options)
        {
            list.Items.Add(new ListBoxItem { Content = label });
        }
        list.SelectionChanged += (_, _) =>
        {
            if (writing)
            {
                return;
            }
            Placed now = Current(field);
            // Table 227 bit 1: the keyboard's selection is put back where it was, with nothing
            // sent (ADR 8273).
            if (readOnly)
            {
                Show(index, list, now);
                return;
            }
            var chosen = new List<nuint>();
            bool same = true;
            for (int option = 0; option < list.Items.Count; option++)
            {
                bool selected = list.Items[option] is ListBoxItem { IsSelected: true };
                if (selected)
                {
                    chosen.Add((nuint)option);
                }
                same &= option < now.Selected.Count && now.Selected[option] == selected;
            }
            // The field's own state written back is not a choice.
            if (!same || Waits(now))
            {
                commits.Chose(now, chosen);
            }
        };
        list.LostFocus += (_, _) => Left(list, field);
        return Fitted(list);
    }

    // The keyboard left a control, which is Table 197's /Bl and the field's commit — unless it was
    // taken by the control made in this one's place (ADR 9750). `takes` tells what was typed last: WinUI
    // says that a text changed only once it has drawn it, which can be after the keyboard went.
    private void Left(Control control, Placed field, Action? takes = null)
    {
        if (!ReferenceEquals(control.Tag, Replaced) && !HoldsTheKeyboard(control))
        {
            takes?.Invoke();
            commits.Finished(Current(field));
        }
    }

    // Whether the keyboard is in a control or in a part of it: a list's LostFocus is raised as the
    // keyboard goes from one of its rows to the next, and a file's field is its box and its button.
    private static bool HoldsTheKeyboard(Control control)
    {
        DependencyObject whole = control.Parent is FileBox file ? file : control;
        var at = control.XamlRoot is XamlRoot root ? FocusManager.GetFocusedElement(root) as DependencyObject : null;
        while (at is not null && !ReferenceEquals(at, whole))
        {
            at = VisualTreeHelper.GetParent(at);
        }
        return at is not null;
    }

    // Enter commits and Escape abandons what was typed, XFA 3.3 page 402's example of a value
    // "not committed"; either gives the keyboard back to the page, and the commit the control's
    // LostFocus then makes finds nothing typed (ADRs 2755, 2756). `takes` is as in Left.
    private void ToPageOnEnter(Placed field, KeyRoutedEventArgs pressed, Action takes, bool multiline = false)
    {
        if (pressed.Key == VirtualKey.Enter && !multiline)
        {
            pressed.Handled = true;
            takes();
            commits.Entered(Current(field));
            toPage();
        }
        else if (pressed.Key == VirtualKey.Escape)
        {
            pressed.Handled = true;
            takes();
            commits.Abandoned(Current(field));
            toPage();
        }
    }

    // A control sized by the widget's rectangle and not by its style's minimum, which can be
    // larger than a document's /Rect: the rectangle is the document's own (§12.5.2), and a control
    // that grew past it would cover the page around it.
    private static T Fitted<T>(T control)
        where T : Control
    {
        control.MinWidth = 0;
        control.MinHeight = 0;
        control.Padding = new Thickness(2, 0, 2, 0);
        control.VerticalContentAlignment = VerticalAlignment.Center;
        return control;
    }

    private static bool Has(Placed field, uint flag) => (field.Flags & flag) != 0;

    private static bool Waits(Placed field) => Has(field, Native.QUORRA_FIELD_CHANGE_WAITS);

    // The record the window now holds for the widget a control was made for. A control's event can
    // arrive after the set was read again — WinUI raises a lost focus after the call that moved
    // it — and a widget no longer on the page is committed as it was made, so the window's refusal
    // is said rather than the commit dropped.
    private Placed Current(Placed made)
    {
        foreach (Placed field in fields)
        {
            if (field.Number == made.Number && field.Generation == made.Generation)
            {
                return field;
            }
        }
        return made;
    }

    // §12.7.5.3, Table 231 bit 25: "the field shall be automatically divided into as many equally
    // spaced positions, or combs, as the value of MaxLen, and the text is laid out into those
    // combs". The page draws no widget under a delegated control, so the combs are this control's:
    // a cell for each position with a character centred in each, shown while the text box does not
    // hold the keyboard; while it does, the box's own text, which is what a person types into.
    // Where the rectangle has less than a pixel for a position, the box is all there is (ADR 9753).
    private sealed class CombBox : Grid
    {
        private readonly uint count;
        private readonly Grid layout = new() { IsHitTestVisible = false };
        private readonly Border outline;
        private TextBlock[] cells = [];

        internal CombBox(TextBox box, uint count)
        {
            Box = box;
            this.count = count;
            outline = new Border { BorderThickness = new Thickness(1), IsHitTestVisible = false };
            Ruled(outline);
            Children.Add(box);
            Children.Add(layout);
            Children.Add(outline);
            box.GotFocus += (_, _) => ShowCells();
            box.LostFocus += (_, _) => ShowCells();
            box.TextChanged += (_, _) => ShowCells();
            ShowCells();
        }

        /// <summary>The combs made for a rectangle this many device pixels wide, or taken away where
        /// it has no room for them; nothing where they stand as they should.</summary>
        internal void Divide(double devicePixels)
        {
            bool divided = TextLimits.Divides(count, devicePixels);
            if (divided == cells.Length > 0)
            {
                return;
            }
            layout.Children.Clear();
            layout.ColumnDefinitions.Clear();
            cells = divided ? new TextBlock[count] : [];
            for (int at = 0; at < cells.Length; at++)
            {
                layout.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
                cells[at] = new TextBlock
                {
                    HorizontalAlignment = HorizontalAlignment.Center,
                    VerticalAlignment = VerticalAlignment.Center,
                };
                // Equally spaced positions, a rule between each and the next.
                var cell = new Border
                {
                    BorderThickness = new Thickness(at == 0 ? 0 : 1, 0, 0, 0),
                    Child = cells[at],
                };
                Ruled(cell);
                Grid.SetColumn(cell, at);
                layout.Children.Add(cell);
            }
            ShowCells();
        }

        // A rule in the ink of the box, which is the page's look and not the window's.
        private void Ruled(Border border) => border.SetBinding(
            Border.BorderBrushProperty, new Binding { Source = Box, Path = new PropertyPath("Foreground") });

        /// <summary>The text box a person types into.</summary>
        internal TextBox Box { get; }

        /// <summary>The cells drawn from the box's text, or the box itself while it holds the keyboard.</summary>
        internal void ShowCells()
        {
            bool holds = cells.Length == 0 || Box.FocusState != FocusState.Unfocused;
            outline.Visibility = cells.Length == 0 ? Visibility.Collapsed : Visibility.Visible;
            Box.Opacity = holds ? 1 : 0;
            layout.Visibility = holds ? Visibility.Collapsed : Visibility.Visible;
            // A position holds one character as a reader sees one, which is a text element rather
            // than a UTF-16 unit.
            TextElementEnumerator characters = StringInfo.GetTextElementEnumerator(Box.Text);
            for (int at = 0; at < cells.Length; at++)
            {
                cells[at].Text = characters.MoveNext() ? characters.GetTextElement() : string.Empty;
            }
        }
    }

    // ISO 32000-2 §12.7.5.3, Table 231 bit 21: "the text entered in the field represents the pathname
    // of a file whose contents shall be submitted as the value of the field". The button stands inside
    // the widget's own rectangle, which is the document's and not this window's to widen (ADR 11756).
    private sealed class FileBox : Grid
    {
        // The side of the folder the button shows where there is room for it, in logical pixels.
        private const double Folder = 14;

        private readonly FontIcon folder = new() { Glyph = "\uE8E5", FontSize = Folder };

        internal FileBox(TextBox box, string field)
        {
            Box = box;
            Choose = Fitted(new Button { Content = folder, VerticalAlignment = VerticalAlignment.Stretch });
            Choose.Padding = new Thickness(0);
            ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
            SetColumn(Choose, 1);
            Children.Add(box);
            Children.Add(Choose);
            // The end of a path is the file's name, and that is what the other windows show of it too. Only what
            // is in sight moves, and not under a hand that types (ADR 11801).
            box.Loaded += (_, _) => ShowTheEnd();
            box.TextChanged += (_, _) => ShowTheEnd();
            box.SizeChanged += (_, _) => ShowTheEnd();
            box.LostFocus += (_, _) => ShowTheEnd();
            AutomationProperties.SetName(Choose, $"Choose a file for {field}");
            AutomationProperties.SetAutomationId(Choose, "FieldChooseFile");
            ToolTipService.SetToolTip(Choose, "Choose the file this field submits");
        }

        /// <summary>The button as high as the field and square, and no more than half of it.</summary>
        internal void Divide()
        {
            Choose.Width = Math.Min(Height, Width / 2);
            // A font of no size is refused, and the rectangle can be next to nothing far out.
            folder.FontSize = Math.Clamp(Choose.Width * 0.7, 1, Folder);
        }

        // From the queue: what the text needs is known once it is laid out.
        private void ShowTheEnd() => DispatcherQueue.TryEnqueue(DispatcherQueuePriority.Low, () =>
        {
            if (Box.FocusState == FocusState.Unfocused && CommentsPanel.Beneath<ScrollViewer>(Box) is ScrollViewer room)
            {
                room.UpdateLayout();
                _ = room.ChangeView(room.ScrollableWidth, null, null, disableAnimation: true);
            }
        });

        /// <summary>The text box the path is typed into.</summary>
        internal TextBox Box { get; }

        /// <summary>The button that asks for the chooser.</summary>
        internal Button Choose { get; }
    }

    // What this window last wrote into one text control.
    private sealed class Written
    {
        internal string? Text { get; set; }
    }

    // The first option chosen, or -1 where none is.
    private static int FirstChosen(IReadOnlyList<bool> selected)
    {
        for (int option = 0; option < selected.Count; option++)
        {
            if (selected[option])
            {
                return option;
            }
        }
        return -1;
    }
}
