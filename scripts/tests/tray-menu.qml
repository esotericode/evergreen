// SPDX-License-Identifier: GPL-3.0-or-later
// A tray icon with the menu of a real toolkit. Every choice goes to the log.
import QtQuick
import Qt.labs.platform as Native

QtObject {
    property Native.SystemTrayIcon icon: Native.SystemTrayIcon {
        visible: true
        icon.name: "messenger"
        tooltip: "Messenger"
        onActivated: reason => console.log("activated")
        menu: Native.Menu {
            onAboutToShow: console.log("about to show")
            Native.MenuItem { text: "Signed in as Sam"; enabled: false }
            Native.MenuItem { text: "&Open Messenger"; onTriggered: console.log("chose open") }
            Native.MenuSeparator {}
            Native.MenuItem {
                id: mute
                text: "Mute"
                checkable: true
                onTriggered: console.log("chose mute " + checked)
            }
            Native.Menu {
                title: "Status"
                Native.MenuItem { text: "Online"; onTriggered: console.log("chose online") }
                Native.MenuItem { text: "Away"; onTriggered: console.log("chose away") }
            }
            Native.MenuSeparator {}
            Native.MenuItem { text: "Quit"; onTriggered: Qt.quit() }
        }
    }
}
