// SPDX-License-Identifier: GPL-3.0-or-later
//! Click or drag on the private launcher's virtual 1280×720 display.
use evergreen_test_support::pointer::{Mouse, private_socket};
use std::{io, thread::sleep, time::Duration};

fn main() {
    // Keep the device attached between gestures. Removing the last pointer
    // during a River transaction can drop a pending release.
    let mut mouse = Mouse::new(&private_socket());
    let pause = Duration::from_millis(100);
    for command in io::stdin().lines() {
        let line = command.unwrap();
        let mut coords = line.split_whitespace().map(|n| n.parse::<u32>().unwrap());
        let [x, y, end_x, end_y] = std::array::from_fn(|_| coords.next().unwrap());
        assert!(coords.next().is_none());
        assert!(x < 1280 && end_x < 1280 && y < 720 && end_y < 720);

        mouse.move_to(x, y);
        sleep(pause);
        mouse.button(0x110, true);
        if (x, y) != (end_x, end_y) {
            sleep(pause);
            mouse.move_to(end_x, end_y);
            sleep(pause);
        }
        mouse.button(0x110, false);
        println!("sent");
    }
}
