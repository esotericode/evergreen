// SPDX-License-Identifier: GPL-3.0-or-later
//! Standard XKB layouts for private tests that hold modifiers across assertions.
use std::path::Path;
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

pub struct Keys {
    keyboard: Keyboard,
    conn: Connection,
    modifiers: u32,
    group: u32,
}

impl Keys {
    pub fn new(socket: &Path) -> Self {
        let socket = UnixStream::connect(socket).unwrap();
        let conn = Connection::from_socket(socket).unwrap();
        let (globals, queue) = registry_queue_init::<Driver>(&conn).unwrap();
        let qh = queue.handle();
        let seat: WlSeat = globals.bind(&qh, 1..=1, ()).unwrap();
        let manager: Manager = globals.bind(&qh, 1..=1, ()).unwrap();
        let keyboard = manager.create_virtual_keyboard(&seat, &qh, ());

        let mut keys = Self {
            keyboard,
            conn,
            modifiers: 0,
            group: 0,
        };
        keys.layout("us");
        keys
    }

    pub fn layout(&mut self, layout: &str) {
        assert_eq!(self.modifiers, 0);
        let context = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
        let map = xkb::Keymap::new_from_names(
            &context,
            "",
            "",
            layout,
            "",
            None,
            xkb::KEYMAP_COMPILE_NO_FLAGS,
        )
        .unwrap();
        let mut text = map.get_as_string(xkb::KEYMAP_FORMAT_TEXT_V1);
        text.push('\0');
        let mut file = tempfile::tempfile().unwrap();
        file.write_all(text.as_bytes()).unwrap();
        self.keyboard.keymap(
            KeymapFormat::XkbV1 as u32,
            file.as_fd(),
            text.len().try_into().unwrap(),
        );
        self.group(0);
    }

    pub fn group(&mut self, group: u32) {
        self.group = group;
        self.keyboard.modifiers(self.modifiers, 0, 0, group);
        self.conn.roundtrip().unwrap();
    }

    pub fn press(&self, key: u32) {
        self.keyboard.key(0, key, 1);
        self.conn.roundtrip().unwrap();
    }

    pub fn let_go(&self, key: u32) {
        self.keyboard.key(80, key, 0);
        self.conn.roundtrip().unwrap();
    }

    pub fn tap(&self, key: u32) {
        self.press(key);
        // A press and release in one flush can leave a portal chooser open.
        std::thread::sleep(std::time::Duration::from_millis(80));
        self.let_go(key);
    }

    fn modifiers(&mut self, mask: u32) {
        // Include physical modifier transitions as well as the resulting
        // XKB mask, especially Shift presses during an active switch.
        for (bit, key) in [(8, 56), (1, 42), (4, 29), (64, 125)] {
            if (self.modifiers ^ mask) & bit != 0 {
                self.keyboard.key(0, key, u32::from(mask & bit != 0));
            }
        }
        self.modifiers = mask;
        self.keyboard.modifiers(mask, 0, 0, self.group);
        self.conn.roundtrip().unwrap();
    }

    /// Standard XKB modifier mask and Linux input keycode.
    pub fn chord(&mut self, mask: u32, key: u32) {
        self.modifiers(mask);
        self.tap(key);
        self.release();
    }

    pub fn alt(&mut self, shift: bool) {
        self.modifiers(8 | u32::from(shift));
    }

    pub fn tab(&mut self, reverse: bool) {
        // Standard XKB Mod1 and Shift. Keep Alt down across Tab releases.
        self.alt(reverse);
        self.tap(15);
    }

    pub fn escape(&self) {
        self.tap(1);
    }

    pub fn release(&mut self) {
        self.modifiers(0);
    }
}

impl Drop for Keys {
    fn drop(&mut self) {
        if self.modifiers != 0 {
            self.keyboard.modifiers(0, 0, 0, 0);
        }
        self.keyboard.destroy();
        let _ = self.conn.roundtrip();
    }
}
