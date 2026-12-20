// SPDX-License-Identifier: GPL-3.0-or-later
//! Keep one private keyboard attached while the test verifies the overlay.
use evergreen_test_support::{keyboard::Keys, pointer::private_socket};
use std::io;
fn main() {
    let mut keys = Keys::new(&private_socket());
    for command in io::stdin().lines() {
        match command.unwrap().as_str() {
            "next" => keys.tab(false),
            "back" => keys.tab(true),
            "cancel" => keys.escape(),
            "release" => keys.release(),
            _ => panic!("unknown switch command"),
        }
        println!("sent");
    }
}
