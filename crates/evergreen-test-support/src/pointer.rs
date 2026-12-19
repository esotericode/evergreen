// SPDX-License-Identifier: GPL-3.0-or-later
//! Synthetic input for a socket owned by the current test.
use std::{os::unix::net::UnixStream, path::Path};
use wayland_client::{
    Connection, Dispatch, QueueHandle, delegate_noop, globals::GlobalListContents,
    globals::registry_queue_init, protocol::wl_pointer::ButtonState, protocol::wl_registry,
};
use wayland_protocols_wlr::virtual_pointer::v1::client::zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1 as PointerManager;
pub use wayland_protocols_wlr::virtual_pointer::v1::client::zwlr_virtual_pointer_v1::ZwlrVirtualPointerV1 as Pointer;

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

delegate_noop!(Driver: ignore PointerManager);
delegate_noop!(Driver: ignore Pointer);

pub fn virtual_pointer(socket: &Path) -> (Connection, Pointer) {
    let conn = Connection::from_socket(UnixStream::connect(socket).unwrap()).unwrap();
    let (globals, queue) = registry_queue_init::<Driver>(&conn).unwrap();
    let manager: PointerManager = globals.bind(&queue.handle(), 1..=2, ()).unwrap();
    let pointer = manager.create_virtual_pointer(None, &queue.handle(), ());
    conn.roundtrip().unwrap();

    (conn, pointer)
}

pub fn click(conn: &Connection, pointer: &Pointer, time: u32) {
    pointer.button(time, 0x110, ButtonState::Pressed);
    pointer.frame();
    pointer.button(time + 1, 0x110, ButtonState::Released);
    pointer.frame();
    conn.roundtrip().unwrap();
}
