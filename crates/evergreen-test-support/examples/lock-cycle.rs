// SPDX-License-Identifier: GPL-3.0-or-later
//! Drive one lock/unlock transition on check-apps' disposable headless River.
//! Deliberately create no surfaces. River must blank the virtual outputs.
//! Never connect to an existing locker or handle credentials.
use evergreen_test_support::pointer::private_socket;
use std::{env, io, os::unix::net::UnixStream, path::Path};
use wayland_client::{
    Connection, Dispatch, QueueHandle, delegate_noop,
    globals::{GlobalListContents, registry_queue_init},
    protocol::wl_registry,
};
use wayland_protocols::ext::session_lock::v1::client::{
    ext_session_lock_manager_v1::ExtSessionLockManagerV1 as Manager,
    ext_session_lock_v1::{self, ExtSessionLockV1},
};

struct Cycle {
    locked: bool,
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Cycle {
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

delegate_noop!(Cycle: ignore Manager);

impl Dispatch<ExtSessionLockV1, ()> for Cycle {
    fn event(
        state: &mut Self,
        _: &ExtSessionLockV1,
        event: ext_session_lock_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            ext_session_lock_v1::Event::Locked => state.locked = true,
            _ => panic!("test lock refused or lost"),
        }
    }
}

fn main() {
    assert_eq!(env::current_exe().unwrap(), Path::new("/check/lock-cycle"));
    let conn = Connection::from_socket(UnixStream::connect(private_socket()).unwrap()).unwrap();
    let (globals, mut queue) = registry_queue_init::<Cycle>(&conn).unwrap();
    let qh = queue.handle();
    let manager: Manager = globals.bind(&qh, 1..=1, ()).unwrap();
    let lock = manager.lock(&qh, ());
    let mut state = Cycle { locked: false };
    while !state.locked {
        queue.blocking_dispatch(&mut state).unwrap();
    }
    println!("locked");
    let mut command = String::new();
    io::stdin().read_line(&mut command).unwrap();
    assert_eq!(command, "finish\n");
    lock.unlock_and_destroy();
    conn.roundtrip().unwrap();
}
