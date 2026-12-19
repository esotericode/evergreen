// SPDX-License-Identifier: GPL-3.0-or-later
//! Synthetic input for a socket owned by the current test.
use std::{
    env,
    os::unix::{fs::FileTypeExt, net::UnixStream},
    path::{Path, PathBuf},
};
use wayland_client::{
    Connection, Dispatch, QueueHandle, delegate_noop, globals::GlobalListContents,
    globals::registry_queue_init, protocol::wl_pointer::ButtonState, protocol::wl_registry,
};
use wayland_protocols_wlr::virtual_pointer::v1::client::zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1 as PointerManager;
pub use wayland_protocols_wlr::virtual_pointer::v1::client::zwlr_virtual_pointer_v1::ZwlrVirtualPointerV1 as Pointer;

/// Reject an inherited login display before attaching any virtual device.
pub fn private_socket() -> PathBuf {
    let socket = PathBuf::from(env::var_os("WAYLAND_DISPLAY").unwrap());
    let run = PathBuf::from(env::var_os("XDG_RUNTIME_DIR").unwrap());
    let root = run.parent().unwrap();
    assert!(
        root.parent() == Some(Path::new("/tmp"))
            && root
                .file_name()
                .unwrap()
                .as_encoded_bytes()
                .starts_with(b"evergreen-session-")
            && run == root.join("run")
            && env::current_dir().unwrap() == root.join("home")
            && socket.parent() == Some(&run)
            && socket.symlink_metadata().unwrap().file_type().is_socket()
            && env::var_os("WAYLAND_SOCKET").is_none()
            && env::var_os("DISPLAY").is_none(),
        "expected an Evergreen private session"
    );
    socket
}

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

/// Drive an individual drag on the private 1280 × 720 test output.
pub struct Mouse {
    connection: Connection,
    pointer: Pointer,
    time: u32,
}

impl Mouse {
    pub fn new(socket: &Path) -> Self {
        let (connection, pointer) = virtual_pointer(socket);
        Self {
            connection,
            pointer,
            time: 0,
        }
    }

    pub fn move_to(&mut self, x: u32, y: u32) {
        self.pointer.motion_absolute(self.time, x, y, 1280, 720);
        self.flush();
    }

    pub fn drag_by(&mut self, dx: i32, dy: i32) {
        self.pointer.motion(self.time, dx.into(), dy.into());
        self.flush();
    }

    pub fn button(&mut self, code: u32, down: bool) {
        let state = if down {
            ButtonState::Pressed
        } else {
            ButtonState::Released
        };
        self.pointer.button(self.time, code, state);
        self.flush();
    }

    fn flush(&mut self) {
        self.pointer.frame();
        self.connection.roundtrip().unwrap();
        self.time += 1;
    }
}
