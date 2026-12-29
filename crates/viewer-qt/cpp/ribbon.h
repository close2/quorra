// The widgets of the tools' large form: a line of tabs, and beneath it the groups of the open tab.
//
// Which tabs and groups there are, what gives way in a narrow window and what a letter reaches are
// `viewer_host::ribbon`'s; what is here is Qt's half (ADRs 11127, 11188).

#pragma once

#include <functional>
#include <vector>

#include <QObject>
#include <QPointer>
#include <QString>
#include <QWidget>

#include "tools.h"

class QFrame;
class QLabel;
class QLineEdit;
class QTabBar;

namespace quorra_qt {

class MainWindow;

/// The tabs, or in a narrow window the one button that names the open one.
class Tabs : public QWidget
{
public:
    explicit Tabs(QWidget* parent);

    /// Shows the button in place of the tabs, or the tabs again. Answers how wide that is.
    int setOne(bool one);

    QTabBar* bar;
    ToolButton* one;

    QSize sizeHint() const override;

protected:
    void resizeEvent(QResizeEvent* event) override;
};

/// The letters over what they reach, each in a small sign in the window's colours turned round. It
/// covers its parent and takes no press.
class Letters : public QWidget
{
public:
    explicit Letters(QWidget* parent);

    struct Sign
    {
        QPointer<QWidget> over;
        QString letter;
    };

    void show(std::vector<Sign> signs);

protected:
    bool eventFilter(QObject* watched, QEvent* event) override;
    void paintEvent(QPaintEvent* event) override;

private:
    std::vector<Sign> signs_;
};

/// The shapes of a group, as `Host::ribbon_fit` says them.
enum class Shape : std::uint8_t { Large, Small, One, More };

/// One group of the open tab, in each of the shapes it can have.
struct Shown
{
    QString name;
    /// None for a group that is one button in every width.
    QWidget* large;
    QWidget* small;
    ToolButton* one;
    QFrame* line;
    Shape shape = Shape::Large;

    /// The one that is seen, or none where the group is behind *more*.
    QWidget* seen() const;
};

/// The groups of the open tab, from its start to its end.
class RibbonBody : public QWidget
{
public:
    /// The shape of each group, for three widths of each, the room and what *more* takes.
    using Fit = std::function<std::vector<Shape>(const std::vector<int>&, int, int)>;

    RibbonBody(QWidget* parent, Fit fit);

    /// Puts `groups` in place of what stands here, whose widgets are let go.
    void setGroups(std::vector<Shown> groups);
    void arrange();

    const std::vector<Shown>& groups() const { return groups_; }
    ToolButton* more() const { return more_; }
    Letters* letters() const { return letters_; }

    QSize sizeHint() const override;
    QSize minimumSizeHint() const override;

protected:
    void resizeEvent(QResizeEvent* event) override;
    void changeEvent(QEvent* event) override;
    void paintEvent(QPaintEvent* event) override;

private:
    std::vector<Shown> groups_;
    Fit fit_;
    ToolButton* more_;
    Letters* letters_;
    bool arranging_ = false;
};

/// What stands in the ribbon's bar once a person has chosen that form.
struct Ribbon
{
    /// Holds the line of tabs, and the groups beneath it unless they are over the page.
    QWidget* room;
    ToolStrip* line;
    Letters* lineLetters;
    Tabs* tabs;
    ToolButton* file;
    QLineEdit* search;
    /// The list beneath the field, over the page.
    QFrame* found;
    RibbonBody* body;
    /// The places of the line there is no room for, which *File* takes.
    std::vector<std::size_t> lost;
    /// The tab and the place of the groups that are shown, or -1.
    int tab = -1;
    int where = -1;
};

/// Hands the tools each key and each press of the window before anything else in it has them.
class ToolKeys : public QObject
{
public:
    explicit ToolKeys(MainWindow* window);

protected:
    bool eventFilter(QObject* watched, QEvent* event) override;

private:
    MainWindow* window_;
};

} // namespace quorra_qt
