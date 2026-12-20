// SPDX-License-Identifier: GPL-3.0-or-later
//! Send Escape with a standard XKB keymap to the private portal chooser.
//! The synthetic keymap from wtype does not dismiss this GTK dialog.
use evergreen_test_support::pointer::private_socket;
use std::{io::Write, os::fd::AsFd, os::unix::net::UnixStream};
use wayland_client::{
    Connection, Dispatch, QueueHandle, delegate_noop,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{wl_keyboard::KeymapFormat, wl_registry, wl_seat::WlSeat},
};
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::{
    zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1 as Manager,
    zwp_virtual_keyboard_v1::ZwpVirtualKeyboardV1 as Keyboard,
};
use xkbcommon::xkb;

struct Driver;
impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Driver {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
delegate_noop!(Driver: ignore WlSeat);
delegate_noop!(Driver: ignore Manager);
delegate_noop!(Driver: ignore Keyboard);

fn main() {
    let socket = UnixStream::connect(private_socket()).unwrap();
    let conn = Connection::from_socket(socket).unwrap();
    let (globals, queue) = registry_queue_init::<Driver>(&conn).unwrap();
    let qh = queue.handle();
    let seat: WlSeat = globals.bind(&qh, 1..=1, ()).unwrap();
    let manager: Manager = globals.bind(&qh, 1..=1, ()).unwrap();
    let keyboard = manager.create_virtual_keyboard(&seat, &qh, ());

    let context = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
    let map = xkb::Keymap::new_from_names(
        &context,
        "",
        "",
        "us",
        "",
        None,
        xkb::KEYMAP_COMPILE_NO_FLAGS,
    )
    .unwrap();
    let mut text = map.get_as_string(xkb::KEYMAP_FORMAT_TEXT_V1);
    text.push('\0');
    let mut file = tempfile::tempfile().unwrap();
    file.write_all(text.as_bytes()).unwrap();
    keyboard.keymap(
        KeymapFormat::XkbV1 as u32,
        file.as_fd(),
        text.len().try_into().unwrap(),
    );
    conn.roundtrip().unwrap();

    // Model an ordinary key hold. Press and release in a single flush
    // left the chooser open even with this keymap.
    const KEY_ESC: u32 = 1;
    keyboard.modifiers(0, 0, 0, 0);
    keyboard.key(0, KEY_ESC, 1);
    conn.roundtrip().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(80));
    keyboard.key(80, KEY_ESC, 0);
    conn.roundtrip().unwrap();
    keyboard.destroy();
    conn.roundtrip().unwrap();
}
