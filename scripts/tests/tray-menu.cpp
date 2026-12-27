// SPDX-License-Identifier: GPL-3.0-or-later
// A tray icon and menu made the way most Qt programs make them. In a session
// with KDE's theme, KDE's library puts both on the bus. Every choice goes to
// the log.
#include <QtWidgets>

static void say(const QString &text)
{
    fprintf(stderr, "%s\n", qPrintable(text));
}

int main(int argc, char **argv)
{
    QApplication app(argc, argv);
    app.setApplicationName("messenger");
    app.setApplicationDisplayName("Messenger");
    app.setQuitOnLastWindowClosed(false);

    QMenu menu;
    QObject::connect(&menu, &QMenu::aboutToShow, [] { say("about to show"); });
    menu.addAction("Signed in as Sam")->setEnabled(false);
    menu.addAction("&Open Messenger", [] { say("chose open"); });
    menu.addSeparator();
    auto *mute = menu.addAction("Mute");
    mute->setCheckable(true);
    QObject::connect(mute, &QAction::triggered,
                     [](bool on) { say(QString("chose mute ") + (on ? "true" : "false")); });
    auto *status = menu.addMenu("Status");
    status->addAction("Online", [] { say("chose online"); });
    status->addAction("Away", [] { say("chose away"); });
    menu.addSeparator();
    menu.addAction("Quit", &app, &QCoreApplication::quit);

    QSystemTrayIcon icon(QIcon::fromTheme("messenger"));
    icon.setToolTip("Messenger");
    icon.setContextMenu(&menu);
    QObject::connect(&icon, &QSystemTrayIcon::activated, [] { say("activated"); });
    icon.show();
    return app.exec();
}
