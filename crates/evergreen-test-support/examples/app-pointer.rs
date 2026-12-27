// SPDX-License-Identifier: GPL-3.0-or-later
//! Click or drag on the private launcher's virtual 1280×720 display.
use evergreen_test_support::pointer::{Mouse, private_socket};
use std::{io, thread::sleep, time::Duration};

fn main() {
    // Keep the device attached between gestures. Removing the last pointer
    // during a River transaction can drop a pending release.
    let mut mouse = Mouse::new(&private_socket());
    let pause = Duration::from_millis(100);
    let mut held = false;
    for command in io::stdin().lines() {
        let line = command.unwrap();
        if held {
            // Keep the button down while the caller inspects a preview,
            // moves away or presses Escape on the private keyboard.
            if line == "release" {
                mouse.button(0x110, false);
                held = false;
            } else {
                let mut pos = line.split_whitespace();
                assert_eq!(pos.next(), Some("move"));
                let [x, y]: [u32; 2] =
                    std::array::from_fn(|_| pos.next().unwrap().parse().unwrap());
                assert!(x < 1280 && y < 720 && pos.next().is_none());
                mouse.move_to(x, y);
            }
            println!("sent");
            continue;
        }
        let mut coords = line.split_whitespace();
        let [x, y, end_x, end_y]: [u32; 4] =
            std::array::from_fn(|_| coords.next().unwrap().parse().unwrap());
        let action = coords.next();
        let button = match action {
            Some("right") => 0x111,
            Some("middle") => 0x112,
            None | Some("left" | "sweep" | "carry" | "hold" | "move") => 0x110,
            _ => panic!("unexpected pointer button"),
        };
        assert!(coords.next().is_none());
        assert!(x < 1280 && end_x < 1280 && y < 720 && end_y < 720);

        mouse.move_to(x, y);
        if action == Some("move") {
            println!("sent");
            continue;
        }
        sleep(pause);
        mouse.button(button, true);
        if action == Some("sweep") {
            // Hold one edge throughout. The caller samples while we are moving.
            assert_eq!(y, end_y);
            sleep(pause);
            println!("held");
            for _ in 0..4 {
                for (from, to) in [(x, end_x), (end_x, x)] {
                    for step in 1..=32 {
                        mouse.move_to((from * (32 - step) + to * step) / 32, y);
                        sleep(Duration::from_millis(10));
                    }
                }
            }
        } else if action == Some("carry") {
            // Like a hand. Applications start a drag after a few pixels.
            for step in 1..=60 {
                let at = |from: u32, to: u32| (from * (60 - step) + to * step) / 60;
                mouse.move_to(at(x, end_x), at(y, end_y));
                sleep(Duration::from_millis(12));
            }
            sleep(pause);
        } else if (x, y) != (end_x, end_y) {
            sleep(pause);
            mouse.move_to(end_x, end_y);
            sleep(pause);
        }
        if action == Some("hold") {
            held = true;
        } else {
            mouse.button(button, false);
        }
        println!("sent");
    }
}
