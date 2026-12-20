// SPDX-License-Identifier: GPL-3.0-or-later
//! Use a complete keymap for the private portal chooser.
use evergreen_test_support::{keyboard::Keys, pointer::private_socket};

fn main() {
    Keys::new(&private_socket()).escape();
}
