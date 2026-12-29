// Two controls that say to a screen reader what they are, which no control of WinUI's says for them: a
// tab that can also be pressed while it is open, and a row of buttons with a name.

using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Automation.Provider;
using Microsoft.UI.Xaml.Controls;

namespace Quorra.App;

/// <summary>Things side by side under one name: a toolbar, or the list the tabs are in.</summary>
internal sealed partial class NamedLine : StackPanel
{
    private readonly AutomationControlType kind;

    /// <summary>An empty line that is a <paramref name="kind"/> called <paramref name="name"/>.</summary>
    internal NamedLine(string name, AutomationControlType kind)
    {
        this.kind = kind;
        Orientation = Orientation.Horizontal;
        AutomationProperties.SetName(this, name);
    }

    /// <inheritdoc/>
    protected override AutomationPeer OnCreateAutomationPeer() => new Peer(this);

    private sealed partial class Peer(NamedLine line) : FrameworkElementAutomationPeer(line)
    {
        protected override AutomationControlType GetAutomationControlTypeCore() => line.kind;

        protected override bool IsControlElementCore() => true;

        protected override bool IsContentElementCore() => true;
    }
}

/// <summary>A tab of the ribbon: pressed it opens, and pressed again it folds the tools away.</summary>
internal sealed partial class RibbonTab : Button
{
    private bool open;

    /// <summary>Whether its groups are the ones shown, which a screen reader hears as chosen.</summary>
    internal bool Open
    {
        get => open;
        set
        {
            if (open == value)
            {
                return;
            }
            open = value;
            FrameworkElementAutomationPeer.FromElement(this)?.RaisePropertyChangedEvent(
                SelectionItemPatternIdentifiers.IsSelectedProperty, !value, value);
        }
    }

    /// <inheritdoc/>
    protected override AutomationPeer OnCreateAutomationPeer() => new Peer(this);

    private sealed partial class Peer(RibbonTab tab) : ButtonAutomationPeer(tab), ISelectionItemProvider
    {
        public bool IsSelected => tab.Open;

        public IRawElementProviderSimple? SelectionContainer =>
            tab.Parent is UIElement line && CreatePeerForElement(line) is AutomationPeer peer
                ? ProviderFromPeer(peer)
                : null;

        // One tab is always open, so none is taken from what is chosen, and choosing the open one
        // folds nothing away.
        public void AddToSelection() => Select();

        public void RemoveFromSelection()
        {
        }

        public void Select()
        {
            if (!tab.Open)
            {
                Invoke();
            }
        }

        protected override AutomationControlType GetAutomationControlTypeCore() => AutomationControlType.TabItem;

        protected override object GetPatternCore(PatternInterface patternInterface) =>
            patternInterface == PatternInterface.SelectionItem ? this : base.GetPatternCore(patternInterface);
    }
}
