// What a control over a field does while the field's last change waits for a page's read, when the
// library still answers with the value from before it (QUORRA_FIELD_CHANGE_WAITS, ADR 10263). No XAML
// here, so that hosts/windows/Quorra.Chrome.Tests runs it on any host.
namespace Quorra.App;

/// <summary>The values that pass between a field and its control beside a waiting change.</summary>
internal static class WaitingFields
{
    /// <summary>
    /// Whether the field's value is written into its control: not over what the person just did, which
    /// the control shows already, and always into a control newly made, which shows nothing yet.
    /// </summary>
    internal static bool Writes(bool waits, bool made) => made || !waits;

    /// <summary>
    /// What a click turns a check box or radio button to: the other state than the field's, and while
    /// a click waits the other state than that one asked for, or two clicks would ask for one thing.
    /// </summary>
    /// <param name="on">Whether the library answers that the widget is on.</param>
    /// <param name="waits">Whether the field's last change waits.</param>
    /// <param name="asked">What the last click on this button asked for, or null.</param>
    internal static bool Turns(bool on, bool waits, bool? asked) => !(waits && asked is bool last ? last : on);
}
