// SPDX-License-Identifier: GPL-3.0-or-later
//! F01. Use only the test compositor and clients created here.
mod support;
use std::{
    collections::BTreeMap,
    os::{
        fd::AsFd,
        unix::net::{UnixListener, UnixStream},
    },
    path::Path,
    process::{Command, Output},
};
use support::{Session, wait_for, with_river};
use wayland_client::{
    Connection, Dispatch, QueueHandle, globals::GlobalListContents, protocol::wl_registry,
};
use wayland_client::{delegate_noop, globals::registry_queue_init};

use wayland_protocols::wp::security_context::v1::client::{
    wp_security_context_manager_v1::WpSecurityContextManagerV1 as Manager,
    wp_security_context_v1::WpSecurityContextV1 as Context,
};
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

delegate_noop!(Driver: ignore Manager);
delegate_noop!(Driver: ignore Context);

type Interfaces = BTreeMap<String, u32>;

fn connect(path: &Path) -> Connection {
    Connection::from_socket(UnixStream::connect(path).unwrap()).unwrap()
}

fn interfaces(client: &Connection) -> Interfaces {
    let (globals, _) = registry_queue_init::<Driver>(client).unwrap();
    globals.contents().with_list(|list| {
        list.iter()
            .map(|g| (g.interface.clone(), g.version))
            .collect()
    })
}

// River owns the listening socket after commit. Dropping the returned end
// of the close channel tells River to stop accepting new clients.
fn restricted_listener(client: &Connection, path: &Path) -> UnixStream {
    let (globals, queue) = registry_queue_init::<Driver>(client).unwrap();
    let manager: Manager = globals.bind(&queue.handle(), 1..=1, ()).unwrap();
    let listener = UnixListener::bind(path).unwrap();
    let (close, keep_alive) = UnixStream::pair().unwrap();
    let context = manager.create_listener(listener.as_fd(), close.as_fd(), &queue.handle(), ());
    context.set_sandbox_engine("org.evergreen.test".into());
    context.set_app_id("org.evergreen.test.Client".into());
    context.commit();
    context.destroy();
    manager.destroy();
    client.roundtrip().unwrap();
    keep_alive
}

fn compare(native: &Interfaces, restricted: &Interfaces) {
    println!("interface,ordinary,context");
    for (name, version) in native {
        let other = restricted.get(name).map(u32::to_string).unwrap_or_default();
        println!("{name},{version},{other}");
    }
    assert!(restricted.keys().all(|key| native.contains_key(key)));
    for name in [
        "wl_compositor",
        "wl_output",
        "wl_seat",
        "wl_shm",
        "xdg_wm_base",
    ] {
        assert!(restricted.contains_key(name), "missing {name} on context");
    }
    for name in [
        "wp_security_context_manager_v1",
        "river_window_manager_v1",
        "zwlr_screencopy_manager_v1",
        "ext_image_copy_capture_manager_v1",
        "zwlr_export_dmabuf_manager_v1",
        "zwlr_virtual_pointer_manager_v1",
        "zwp_virtual_keyboard_manager_v1",
        "zwlr_data_control_manager_v1",
        "ext_data_control_manager_v1",
    ] {
        assert!(native.contains_key(name), "missing native control {name}");
        assert!(
            !restricted.contains_key(name),
            "unexpected context interface {name}"
        );
    }
    println!(
        "{} ordinary interfaces, {} on the context",
        native.len(),
        restricted.len()
    );
}

// The normal run exercises the context protocol alone. In the additional
// Bubblewrap run, mount only the restricted socket from the test session.
fn restricted_command(session: &Session, socket: &Path, args: &[&str]) -> Command {
    let mut cmd;
    if std::env::var_os("EVERGREEN_TEST_BWRAP").is_some() {
        let tool = std::env::split_paths(&std::env::var_os("PATH").unwrap())
            .map(|dir| dir.join(args[0]))
            .find(|path| path.is_file())
            .expect("missing test tool")
            .canonicalize()
            .unwrap();
        cmd = session.cmd("bwrap");
        cmd.args([
            "--unshare-all",
            "--die-with-parent",
            "--new-session",
            "--clearenv",
        ])
        .args(["--ro-bind", "/usr", "/usr"])
        .args([
            "--symlink",
            "usr/lib",
            "/lib",
            "--symlink",
            "usr/lib",
            "/lib64",
        ])
        .args(["--dev", "/dev", "--proc", "/proc", "--tmpfs", "/tmp"])
        .args(["--chdir", "/tmp", "--dir", "/run"])
        .arg("--ro-bind")
        .arg(socket)
        .arg("/run/context")
        .arg("--ro-bind")
        .arg(tool)
        .arg("/client")
        .args(["--setenv", "XDG_RUNTIME_DIR", "/run"])
        .args(["--setenv", "WAYLAND_DISPLAY", "context"])
        .args(["--setenv", "HOME", "/tmp", "--setenv", "PATH", "/usr/bin"])
        .args([
            "--",
            "/usr/bin/sh",
            "-ec",
            r#"test ! -S "$1"; shift; exec "$@""#,
            "check",
        ])
        .arg(&session.socket);
        // The window lives until the harness drops its Process. Only the
        // one-shot probes need their own deadline.
        if args[0] != "wev" {
            cmd.args(["timeout", "6"]);
        }
        cmd.args(["stdbuf", "-oL", "/client"]);
    } else if args[0] == "wev" {
        cmd = session.cmd("stdbuf");
        cmd.env("WAYLAND_DISPLAY", socket).args(["-oL", "wev"]);
    } else {
        cmd = session.cmd("timeout");
        cmd.env("WAYLAND_DISPLAY", socket).args(["6", args[0]]);
    }
    cmd.args(&args[1..]);
    cmd
}

const CAPTURE: &[&str] = &["grim", "-o", "HEADLESS-1", "-t", "ppm", "-"];

fn frame(session: &Session) -> Vec<u8> {
    let output = session
        .cmd("timeout")
        .arg("6")
        .args(CAPTURE)
        .output()
        .unwrap();
    assert!(output.status.success(), "ordinary capture failed");
    let header = b"P6\n1280 720\n255\n";
    assert!(output.stdout.starts_with(header));
    assert_eq!(output.stdout.len(), header.len() + 1280 * 720 * 3);
    output.stdout
}

fn unavailable(result: Output, reason: &str) {
    assert_eq!(result.status.code(), Some(1), "expected protocol refusal");
    assert!(result.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&result.stderr).contains(reason),
        "missing diagnostic: {reason}"
    );
}

#[test]
#[ignore = "requires headless River, Evergreen WM, wev, grim and wtype"]
fn ordinary_and_context_clients() {
    if std::env::var_os("EVERGREEN_TEST_BWRAP").is_some() {
        println!("Running the three restricted clients in Bubblewrap");
    }
    with_river(|session| {
        let socket = session.dir.path().join("context");
        let ordinary = connect(&session.socket);
        let listener = restricted_listener(&ordinary, &socket);
        let client = connect(&socket);
        compare(&interfaces(&ordinary), &interfaces(&client));

        // Observe a real change on the private output. No frames leave memory.
        let before = frame(session);
        let _window = session.start(
            &mut restricted_command(session, &socket, &["wev"]),
            "client",
        );
        session.expect("client", "activated");
        wait_for("mapped client in captured frame", || {
            frame(session) != before
        });

        unavailable(
            restricted_command(session, &socket, CAPTURE)
                .output()
                .unwrap(),
            "support the screen capture protocol",
        );
        unavailable(
            restricted_command(session, &socket, &["wtype", "-k", "x"])
                .output()
                .unwrap(),
            "support the virtual keyboard protocol",
        );

        session.run("wtype", &["-s", "150", "-k", "a"]);
        session.expect("client", "utf8: 'a'");
        assert!(!session.read("client").contains("utf8: 'x'"));
        println!(
            "Native capture and key delivery passed. Both context tools reported missing protocols."
        );
        drop(listener);
        wait_for(
            "context listener shutdown",
            || matches!(UnixStream::connect(&socket), Err(e) if e.kind() == std::io::ErrorKind::ConnectionRefused),
        );
        // Ending admission is distinct from revoking already connected clients.
        client.roundtrip().unwrap();
        session.run("wtype", &["-s", "150", "-k", "z"]);
        session.expect("client", "utf8: 'z'");
        println!("New connections refused. Existing window still received input.");
    });
}
