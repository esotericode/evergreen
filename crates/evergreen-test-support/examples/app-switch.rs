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
            "save" => keys.chord(4, 31),        // Ctrl+S
            "save-as" => keys.chord(4 | 1, 31), // Ctrl+Shift+S
            "close" => keys.chord(8, 62),       // Alt+F4
            "right" => keys.chord(64, 106),     // Super+Right
            "restore" => keys.chord(64, 108),   // Super+Down
            "workspace" => keys.chord(64, 109), // Super+Page Down
            "send" => keys.chord(64 | 1, 109),  // Super+Shift+Page Down
            "f8" => keys.chord(0, 66),
            "f9" => keys.chord(0, 67),
            "f10" => keys.chord(0, 68),
            "fullscreen" => keys.chord(0, 87),
            "send-key" => keys.chord(0, 88), // F12
            layout @ ("us" | "de") => keys.layout(layout),
            "position-z" => keys.chord(0, 44),
            _ => panic!("unknown switch command"),
        }
        println!("sent");
    }
}
