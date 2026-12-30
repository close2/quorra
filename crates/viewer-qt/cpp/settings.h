// The dialogue of settings in Qt's own controls (ADR 11346). What it holds is
// `viewer_host::settings_dialogue`'s; a change holds as it is made, so nothing here takes them in.

#pragma once

#include <functional>
#include <vector>

#include <QDialog>
#include <QString>

#include "viewer-qt/src/bridge.cxx.h"

class QCheckBox;
class QComboBox;
class QLabel;
class QLineEdit;
class QListWidget;
class QStackedWidget;
class QVBoxLayout;

namespace quorra_qt {

/// What the dialogue asks of the window it stands over.
struct SettingsAsks {
    /// The dialogue as it stands now.
    std::function<QtSettings()> now;
    /// What a person did in a row, answered with why it was not taken, or nothing.
    std::function<QString(std::size_t page, std::size_t row, std::size_t at, const QString& text)> done;
    /// The page is to be as it was before anybody changed it.
    std::function<void(std::size_t page)> back;
    /// The settings are wanted, at this page.
    std::function<void(std::size_t page)> leads;
    /// A sentence is to be said by the window.
    std::function<void(const QString& said)> say;
};

class SettingsDialog : public QDialog
{
public:
    SettingsDialog(QWidget* parent, SettingsAsks asks, std::size_t page);

    /// Shows what holds now, save in the entry a person is writing in.
    void showAgain();
    /// Turns to the page at `page`.
    void turnTo(std::size_t page);

protected:
    void done(int result) override;
    void resizeEvent(QResizeEvent* event) override;

private:
    struct Shown {
        std::size_t page;
        std::size_t row;
        QComboBox* choice = nullptr;
        QCheckBox* on = nullptr;
        QLineEdit* written = nullptr;
        QLabel* fixed = nullptr;
        QLabel* refused = nullptr;
    };

    QWidget* pageOf(const QtSettings& settings, std::size_t page);
    void rowOf(QVBoxLayout* column, const QtSettings& settings, std::size_t page, std::size_t row);
    void give(std::size_t index, std::size_t at, const QString& text);
    bool write(std::size_t index);

    SettingsAsks asks_;
    std::vector<Shown> rows_;
    QListWidget* names_ = nullptr;
    QComboBox* list_ = nullptr;
    QStackedWidget* pages_ = nullptr;
    /// Whether the controls are being set to what holds, which is nothing a person did.
    bool showing_ = false;
};

} // namespace quorra_qt
