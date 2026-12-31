// What the files of this window's C++ share: a Rust string as Qt has it, a document's words in a
// label and in a tooltip, and the guard on a call into the host.

#pragma once

#include <utility>

#include <QGuiApplication>
#include <QKeyEvent>
#include <QLabel>
#include <QPlainTextEdit>
#include <QString>
#include <Qt>
#include <QTextDocument>

#include "rust/cxx.h"

namespace quorra_qt {

/// A `rust::String` as Qt spells one. Both are UTF-8, so this is a length and a pointer.
inline QString text(const rust::String& from)
{
    return QString::fromUtf8(from.data(), static_cast<qsizetype>(from.size()));
}

/// A label that shows `said` as the characters it is, never as markup.
///
/// A `QLabel` left at its default, `Qt::AutoText`, is read as HTML whenever `Qt::mightBeRichText`
/// guesses it is, and the guess looks only at the text. Much of what this window says quotes the
/// document — a field's `/T` or `/TU`, a script's `app.alert`, a name in a refusal — so a document
/// would decide how a sentence about it is drawn: a `<!--` hides the rest of a refusal, an `<img>`
/// has the unconfined process read a local file. Every label this window fills is made here; the
/// one rich label, a popup's reply thread escaped by `viewer_host::popup::thread_html`, says so
/// where it is made (review 2392-Q02, ADR 4044).
inline QLabel* plainLabel(const QString& said, QWidget* parent)
{
    auto* label = new QLabel(parent);
    label->setTextFormat(Qt::PlainText);
    label->setText(said);
    return label;
}

/// `said` as a tooltip, which shows it as the characters it is.
///
/// A tooltip has no format setting and is always read as `Qt::AutoText`, so plain text reaches it
/// as the rich text that draws exactly those characters (ADR 4044).
inline QString plainTip(const QString& said)
{
    return said.isEmpty() ? said : Qt::convertFromPlainText(said, Qt::WhiteSpaceNormal);
}

/// Where the key of `event` is on the board: which kind of number the platform names it by, and that
/// number, for a letter of another script. Qt reports the layout's own letter, and the table's Latin
/// rows are read at the key's place (review 2392-Q10, ADR 4139).
inline std::pair<unsigned char, quint32> placeOf(const QKeyEvent* event)
{
    const QString platform = QGuiApplication::platformName();
    if (platform == QLatin1String("xcb") || platform.startsWith(QLatin1String("wayland"))) {
        return {1, event->nativeScanCode()};
    }
    if (platform == QLatin1String("windows")) {
        return {2, event->nativeVirtualKey()};
    }
    return {0, 0};
}

/// `held` with every break between its lines a line feed, which is how `typedIn` spells them.
///
/// A value keeps the breaks its file states, so the two are compared in the editor's spelling: a
/// value written back because it differs takes the caret, the selection and the scrolling with it.
inline QString asPlainText(QString held)
{
    held.replace(QStringLiteral("\r\n"), QStringLiteral("\n"));
    for (const QChar ends : {QChar(u'\r'), QChar(QChar::LineSeparator), QChar(QChar::ParagraphSeparator),
                             QChar(u'\uFDD0'), QChar(u'\uFDD1')}) {
        held.replace(ends, QChar(u'\n'));
    }
    return held;
}

/// What a text editor holds, its lines ended by line feeds.
///
/// Not `toPlainText`, which answers a no-break space as a space: a key pressed anywhere in a value
/// would then write every one of the file's over (ADR 10547).
inline QString typedIn(const QPlainTextEdit* editor)
{
    return asPlainText(editor->document()->toRawText());
}

/// Refuses a call into the host that arrives while another one is running.
///
/// Two `&mut Host` at once is undefined behaviour and nothing here would say so, and Qt delivers
/// events from nested event loops. See `MainWindow::busy_`. A guard gives back the value it found,
/// so one taken inside another (the print dialogue's `applyUpdates` reaching `syncDocuments`)
/// leaves the outer one held (ADR 4379).
struct Busy
{
    explicit Busy(bool& flag) : flag_(flag), was_(flag) { flag_ = true; }
    ~Busy() { flag_ = was_; }
    Busy(const Busy&) = delete;
    Busy& operator=(const Busy&) = delete;

private:
    bool& flag_;
    bool was_;
};

} // namespace quorra_qt
