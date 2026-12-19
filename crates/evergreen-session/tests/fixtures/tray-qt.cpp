// SPDX-License-Identifier: GPL-3.0-or-later
// Optional toolkit probe for the private session. No Qt dependency in the panel.
#include <QApplication>
#include <QPainter>
#include <QSystemTrayIcon>
#include <QTimer>

static QIcon checkmark(QColor color) {
    QPixmap pixmap(36, 36);
    pixmap.fill(Qt::transparent);
    QPainter painter(&pixmap);
    painter.setRenderHint(QPainter::Antialiasing);
    painter.setBrush(color);
    painter.setPen(Qt::NoPen);
    painter.drawRoundedRect(0, 0, 36, 36, 9, 9);
    painter.setPen(QPen(Qt::white, 4, Qt::SolidLine, Qt::RoundCap));
    painter.drawLine(9, 18, 15, 24);
    painter.drawLine(15, 24, 27, 11);
    painter.end();
    return QIcon(pixmap);
}

int main(int argc, char **argv) {
    if (!qgetenv("DBUS_SESSION_BUS_ADDRESS").startsWith("unix:path=/tmp/evergreen-session-"))
        return 2;

    QApplication app(argc, argv);
    app.setQuitOnLastWindowClosed(false);
    QSystemTrayIcon tray(checkmark(QColor("#2077cc")));
    tray.setToolTip("Evergreen Qt status item");
    QObject::connect(&tray, &QSystemTrayIcon::activated, &app, [&](auto reason) {
        if (reason == QSystemTrayIcon::Trigger)
            tray.setIcon(checkmark(QColor("#159259")));
    });
    tray.show();
    QTimer::singleShot(240000, &app, &QCoreApplication::quit);
    return app.exec();
}
