// SPDX-License-Identifier: GPL-3.0-or-later
//! Inspect the first attached buffer. A screenshot may miss a short-lived frame.
use super::{
    keep_keyboard, panel_command,
    support::{wait_for, with_river},
};
use evergreen_test_support::pointer::Mouse;
use std::{collections::HashMap, fs::File};

fn attachments(trace: &str, namespace: &str) -> Vec<(u32, u32)> {
    let mut buffers = HashMap::new();
    let mut surface = None;
    let mut sizes = Vec::new();
    // The client can still be writing the final line while we poll the bar.
    for line in trace
        .split_inclusive('\n')
        .filter(|line| line.ends_with('\n'))
    {
        if line.contains(".get_layer_surface(") && line.contains(namespace) {
            surface = line.split(", ").nth(1);
        } else if let Some((method, args)) = line.split_once("(new id wl_buffer") {
            // wl_shm_pool.create_buffer includes a byte offset before the
            // dimensions. Linux dma-buf create_immed starts with the width.
            let mut fields = args.split(", ");
            let id = fields.next().unwrap();
            if method.ends_with(".create_buffer") {
                fields.next();
            } else if !method.ends_with(".create_immed") {
                continue;
            }
            let width = fields.next().unwrap().parse().unwrap();
            let height = fields.next().unwrap().parse().unwrap();
            buffers.insert(id, (width, height));
        } else if let Some((sender, args)) = line.split_once(".attach(wl_buffer")
            && surface.is_some_and(|s| sender.ends_with(s))
        {
            let id = args.split(',').next().unwrap();
            sizes.push(buffers[id]);
        }
    }
    sizes
}

#[test]
#[ignore = "requires private River, wlr-randr and wtype"]
fn menu_first_buffer_tracks_the_bar() {
    with_river(|session| {
        let _keyboard = keep_keyboard(session);
        let mut mouse = Mouse::new(&session.socket);
        // Only trace this disposable panel. Never use an inherited display.
        let trace = File::create(session.dir.path().join("wire")).unwrap();
        let _panel = session.start(
            panel_command(session)
                .env("WAYLAND_DEBUG", "client")
                .stderr(trace),
            "panel",
        );
        session.area(1280, 676);
        for (factor, height, size) in [
            ("1", 44, (528, 456)),
            ("1.25", 55, (660, 570)),
            ("2", 88, (1056, 552)),
            ("2", 88, (1056, 552)),
            ("1", 44, (528, 456)),
        ] {
            session.run("wlr-randr", &["--output", "HEADLESS-1", "--scale", factor]);
            wait_for("bar at the new scale", || {
                attachments(&session.read("wire"), "\"evergreen-panel\"").last()
                    == Some(&(1280, height))
            });
            let before = session.read("wire").len();
            let wm = session.read("wm").len();
            let panel = session.read("panel").len();
            mouse.move_to(36, 698);
            mouse.button(0x110, true);
            mouse.button(0x110, false);
            session.expect_after("wm", wm, "layer-focus OnDemand");
            session.run("wtype", &["z"]);
            session.expect_after("panel", panel, "menu input accepted");
            let trace = session.read("wire");
            let frames = attachments(&trace[before..], "\"evergreen-menu\"");
            assert_eq!(frames.first(), Some(&size), "menu at {factor}x");
            session.run("wtype", &["-k", "Escape", "-k", "Escape"]);
            session.expect_after("wm", wm, "layer-focus None");
        }
    });
}
