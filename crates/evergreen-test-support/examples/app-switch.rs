// SPDX-License-Identifier: GPL-3.0-or-later
//! Keep one standard keyboard attached through window and workspace switches.
use evergreen_test_support::{keyboard::Keys, pointer::private_socket};
use std::io;
fn main() {
    let mut keys = Keys::new(&private_socket());
    for command in io::stdin().lines() {
        match command.unwrap().as_str() {
            "alt" => keys.alt(false),
            "alt-shift" => keys.alt(true),
            "next" => keys.tab(false),
            "back" => keys.tab(true),
            "cancel" => keys.escape(),
            "release" => keys.release(),
            // XWayland needs actual key positions even when the virtual
            // keyboard advertises a custom symbol map.
            "a" => keys.chord(0, 30),
            "b" => keys.chord(0, 48),
            "c" => keys.chord(0, 46),
            "r" => keys.chord(0, 19),
            "enter" => keys.chord(0, 28),
            "all" => keys.chord(4, 30),   // Ctrl+A
            "copy" => keys.chord(4, 46),  // Ctrl+C
            "paste" => keys.chord(4, 47), // Ctrl+V
            "path" => keys.chord(4, 38),  // Ctrl+L
            "slash" => keys.chord(0, 53),
            "m" => keys.chord(0, 50),
            "save" => keys.chord(4, 31),        // Ctrl+S
            "save-as" => keys.chord(4 | 1, 31), // Ctrl+Shift+S
            "close" => keys.chord(8, 62),       // Alt+F4
            "right" => keys.chord(64, 106),     // Super+Right
            "restore" => keys.chord(64, 108),   // Super+Down
            "workspace" => keys.chord(64, 109), // Super+Page Down
            "send" => keys.chord(64 | 1, 109),  // Super+Shift+Page Down
            // Move a dialog group to the next output with Super+Shift+Right.
            "send-right" => keys.chord(64 | 1, 106),
            "menu" => keys.chord(8, 59), // Alt+F1
            "previous-entry" => keys.chord(0, 103),
            "next-column" => keys.chord(0, 106),
            "lock-query" => {
                for code in [38, 24, 46, 37] {
                    keys.chord(0, code);
                }
            }
            "f8" => keys.chord(0, 66),
            "f9" => keys.chord(0, 67),
            "f10" => keys.chord(0, 68),
            "fullscreen" => keys.chord(0, 87),
            "send-key" => keys.chord(0, 88), // F12
            layout @ ("us" | "de") => keys.layout(layout),
            // Browser tab checks use one keyboard across both data drags.
            "position-z" | "z" => keys.chord(0, 44),
            "q" => keys.chord(0, 16),
            "t" => keys.chord(0, 20),
            "y" => keys.chord(0, 21),
            "u" => keys.chord(0, 22),
            "p" => keys.chord(0, 25),
            "s" => keys.chord(0, 31),
            "x" => keys.chord(0, 45),
            "v" => keys.chord(0, 47),
            "left" => keys.chord(64, 105),
            "up" => keys.chord(64, 103),
            "select-task" => keys.chord(64, 20), // Super+T
            "first" => keys.chord(64, 2),        // Super+1
            "second" => keys.chord(64, 3),
            "third" => keys.chord(64, 4),
            "start" => keys.chord(4, 102),    // Ctrl+Home
            "bookmark" => keys.chord(4, 32),  // Ctrl+D
            "quit" => keys.chord(4, 16),      // Ctrl+Q
            "exit" => keys.chord(64 | 4, 1),  // Ctrl+Super+Escape
            "close-tab" => keys.chord(4, 17), // Ctrl+W
            // Any other key, as "modifiers code".
            other => {
                let (mask, code) = other.split_once(' ').expect("unknown switch command");
                keys.chord(mask.parse().unwrap(), code.parse().unwrap());
            }
        }
        println!("sent");
    }
}
