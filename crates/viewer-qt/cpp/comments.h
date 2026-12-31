#pragma once

// The list of every comment (ADR 11378).
//
// What it holds, finds and does is `viewer_host::comment_list`'s; these are the widgets. The model holds
// how many rows there are and nothing of them: a row is asked for as it is drawn.

#include <functional>

#include <QAbstractListModel>
#include <QStyledItemDelegate>
#include <QString>
#include <QWidget>

class QCheckBox;
class QHBoxLayout;
class QLabel;
class QLineEdit;
class QTreeView;
class QTimer;
class QToolButton;
class QVBoxLayout;

namespace quorra_qt {

struct Host;
struct QtComments;

/// What a row is to a screen reader, and whether it is the name of a page.
struct RowName {
    QString spoken;
    bool heading = false;
};

/// The rows of a long list, by number.
class RowModel : public QAbstractListModel
{
public:
    RowModel(std::function<RowName(int)> name, QObject* parent);

    int rowCount(const QModelIndex& parent = {}) const override;
    QVariant data(const QModelIndex& index, int role) const override;
    Qt::ItemFlags flags(const QModelIndex& index) const override;

    /// Begins again with this many rows.
    void startOver(int rows);
    /// At `at`, `removed` rows go and `added` come.
    void replace(int at, int removed, int added);

private:
    std::function<RowName(int)> name_;
    int rows_ = 0;
};

/// Draws a row: a strip in the comment's colour, who and when, the words, the marked words pale, and
/// what was said of it.
class CommentDelegate : public QStyledItemDelegate
{
public:
    CommentDelegate(const Host& host, QTreeView* view);

    void paint(QPainter* painter, const QStyleOptionViewItem& option,
               const QModelIndex& index) const override;
    QSize sizeHint(const QStyleOptionViewItem& option, const QModelIndex& index) const override;

    /// The row with the acts in it, and how tall they are.
    void roomForActs(int row, int tall);

private:
    /// Lays the row out in `width`, drawing it where there is a painter. How tall it is.
    int lay(QPainter* painter, const QStyleOptionViewItem& option, int row, const QRect& in) const;

    const Host& host_;
    QTreeView* view_;
    int row_ = -1;
    int tall_ = 0;
};

/// The panel: the search with what it offers, the two switches, the acts for several, and the list.
class CommentsPanel : public QWidget
{
public:
    /// `act` runs what a person did against the host and shows what came of it.
    CommentsPanel(Host& host, std::function<void(std::function<void()>)> act, QWidget* parent);

    /// Another document is in front: everything begins again.
    void startOver();
    /// The window has done something: the list is looked at soon, if it is seen.
    void lookSoon();
    /// The keyboard to the search, whose arrow down goes on into the list.
    void takeTheKeyboard();
    /// The list, which has the keyboard where the panel is given it.
    QTreeView* list() const { return list_; }

    /// What the panel's name is dimmed for changed.
    std::function<void()> told;
    /// The keyboard goes back to the page.
    std::function<void()> left;

protected:
    bool eventFilter(QObject* watched, QEvent* event) override;
    void showEvent(QShowEvent* event) override;
    void hideEvent(QHideEvent* event) override;

private:
    void look();
    void show(const QtComments& now, bool whole);
    void showOffers(const QtComments& now);
    void showActs(const QtComments& now);
    QWidget* button(const struct QtCommentAct& act, QWidget* parent);
    void step(int by, bool extends);
    void hold();
    bool keyInTheList(class QKeyEvent* event);

    Host& host_;
    std::function<void(std::function<void()>)> act_;
    QLineEdit* search_;
    QVBoxLayout* offers_;
    QCheckBox* pale_;
    QToolButton* pin_;
    QLabel* status_;
    QHBoxLayout* several_;
    QTreeView* list_;
    RowModel* model_;
    CommentDelegate* delegate_;
    QTimer* timer_;
    /// The row the acts stand in, or -1; and what they are, so that they are built again only when they
    /// differ.
    int actsIn_ = -1;
    QString acts_;
    QString offered_;
    /// The panel is changing its own widgets, which is nobody's doing.
    bool quiet_ = false;
    /// It is being looked at, which the window's own updates do not ask for again.
    bool looking_ = false;
};

} // namespace quorra_qt
