#pragma once

// The list of every find of the words in the find bar (ADR 11481).
//
// What it holds and says is `viewer_host::find_list`'s; these are the widgets. A row is asked for as it is
// drawn.

#include <functional>

#include <QStyledItemDelegate>
#include <QString>
#include <QWidget>

class QLabel;
class QTimer;
class QTreeView;

namespace quorra_qt {

class RowModel;
struct Host;
struct QtFinds;

/// Draws a row: the name of a page, or a find in bold and underlined among its words.
class FindDelegate : public QStyledItemDelegate
{
public:
    FindDelegate(const Host& host, QTreeView* view);

    void paint(QPainter* painter, const QStyleOptionViewItem& option,
               const QModelIndex& index) const override;
    QSize sizeHint(const QStyleOptionViewItem& option, const QModelIndex& index) const override;

private:
    /// Lays the row out in `in`, drawing it where there is a painter. How tall it is.
    int lay(QPainter* painter, const QStyleOptionViewItem& option, int row, const QRect& in) const;

    const Host& host_;
    QTreeView* view_;
};

/// The panel: what was looked for and how far, the list, and what could not be searched.
class FindsPanel : public QWidget
{
public:
    /// `act` runs what a person did against the host and shows what came of it.
    FindsPanel(Host& host, std::function<void(std::function<void()>)> act, QWidget* parent);

    /// Another document is in front: everything begins again.
    void startOver();
    /// The window has done something: the finds are looked at soon, seen or not, since their number
    /// stands in the bar.
    void lookSoon();
    /// The keyboard to the list, on the find a person is on.
    void takeTheKeyboard();

    /// What stands beside the words changed, or what the panel's name is dimmed for.
    std::function<void(const QString&)> told;
    /// The keyboard goes back to the page.
    std::function<void()> left;

protected:
    bool eventFilter(QObject* watched, QEvent* event) override;
    void showEvent(QShowEvent* event) override;

private:
    void look();
    void show(bool whole);
    /// Row `row` is the one a person is on; -1 for none.
    void choose(int row);
    bool keyInTheList(class QKeyEvent* event);

    Host& host_;
    std::function<void(std::function<void()>)> act_;
    QLabel* status_;
    QTreeView* list_;
    QLabel* lastLine_;
    RowModel* model_;
    FindDelegate* delegate_;
    QTimer* timer_;
    /// What stood beside the words when it was last told.
    QString beside_;
    /// The panel is changing its own widgets, which is nobody's doing.
    bool quiet_ = false;
    /// It is being looked at, which the window's own updates do not ask for again.
    bool looking_ = false;
};

} // namespace quorra_qt
