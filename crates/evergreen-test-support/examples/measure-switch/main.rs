// SPDX-License-Identifier: GPL-3.0-or-later
//! Two synthetic windows in a real private session. See scripts/measure-session.
mod capture;
mod windows;

use evergreen_test_support::pointer::{private_socket, virtual_pointer};
use rustix::event::{PollFd, PollFlags, poll};
use std::{
    env,
    fs::File,
    os::unix::net::UnixStream,
    process::{Command, Stdio},
    thread::sleep,
    time::{Duration, Instant},
};
use wayland_client::{
    Connection, Dispatch, EventQueue, QueueHandle, delegate_noop,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{
        wl_buffer, wl_compositor, wl_output, wl_pointer::ButtonState, wl_registry, wl_seat, wl_shm,
        wl_shm_pool, wl_surface,
    },
};
use wayland_protocols::xdg::shell::client::xdg_wm_base;
use wayland_protocols_wlr::screencopy::v1::client::zwlr_screencopy_manager_v1::ZwlrScreencopyManagerV1 as Capture;

const WARMUP: usize = 8;
const X: [u32; 2] = [320, 500];

struct Probe {
    compositor: wl_compositor::WlCompositor,
    shell: xdg_wm_base::XdgWmBase,
    shm: wl_shm::WlShm,
    output: wl_output::WlOutput,
    capture: Capture,
    eager: bool,
    windows: Vec<wl_surface::WlSurface>,
    mapped: [bool; 2],
    keyboard: Option<wayland_client::protocol::wl_keyboard::WlKeyboard>,
    focus: Option<(usize, Instant)>,
    pixels: Option<(File, wl_buffer::WlBuffer)>,
    first_frame: Option<Instant>,
    frames: usize,
    feedback: Option<Instant>,
}

impl Probe {
    // Keep acknowledging configures even while waiting for the panel's frame.
    fn wait(&mut self, queue: &mut EventQueue<Self>, target: usize, check_pixels: bool) {
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            queue.dispatch_pending(self).unwrap();
            queue.flush().unwrap();
            let focused = self.focus.is_some_and(|(id, _)| id == target);
            if focused && (!check_pixels || self.feedback.is_some()) {
                return;
            }
            let left = deadline.saturating_duration_since(Instant::now());
            assert!(
                !left.is_zero(),
                "timeout target={target} focus={focused} feedback={}",
                self.feedback.is_some()
            );
            if let Some(read) = queue.prepare_read() {
                let socket = read.connection_fd();
                let mut fds = [PollFd::new(&socket, PollFlags::IN)];
                if poll(&mut fds, Some(&left.try_into().unwrap())).unwrap() != 0 {
                    read.read().unwrap();
                }
            }
        }
    }
}

delegate_noop!(Probe: ignore wl_shm::WlShm);
delegate_noop!(Probe: ignore wl_shm_pool::WlShmPool);
delegate_noop!(Probe: ignore wl_buffer::WlBuffer);
delegate_noop!(Probe: ignore wl_compositor::WlCompositor);
delegate_noop!(Probe: ignore wl_output::WlOutput);
delegate_noop!(Probe: ignore Capture);

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Probe {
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

fn main() {
    let count = env::args().nth(1).unwrap().parse::<usize>().unwrap();
    let mode = env::args().nth(2).unwrap_or_default();
    let socket = private_socket();
    let mut keyboard = Command::new("wtype")
        .arg("-")
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    let (input, pointer) = virtual_pointer(&socket);
    let conn = Connection::from_socket(UnixStream::connect(&socket).unwrap()).unwrap();
    let (globals, mut queue) = registry_queue_init::<Probe>(&conn).unwrap();
    let qh = queue.handle();
    let _seat: wl_seat::WlSeat = globals.bind(&qh, 1..=7, ()).unwrap();
    let mut probe = Probe {
        compositor: globals.bind(&qh, 1..=4, ()).unwrap(),
        shell: globals.bind(&qh, 1..=1, ()).unwrap(),
        shm: globals.bind(&qh, 1..=1, ()).unwrap(),
        output: globals.bind(&qh, 1..=2, ()).unwrap(),
        capture: globals.bind(&qh, 2..=2, ()).unwrap(),
        eager: mode == "eager",
        windows: vec![],
        mapped: [false; 2],
        keyboard: None,
        focus: None,
        pixels: None,
        first_frame: None,
        frames: 0,
        feedback: None,
    };
    for target in 0..2 {
        let title = if mode == "duplicates" { 0 } else { target };
        probe.open(&qh, format!("Window {title}"));
        if target == 1 {
            probe.observe(target, &qh);
        }
        // Each new window comes forward. Start switching from the second.
        probe.wait(&mut queue, target, target == 1);
    }

    let origin = Instant::now();
    for i in 0..WARMUP + count {
        let target = i % 2;
        let time = || origin.elapsed().as_millis() as u32;
        pointer.motion_absolute(time(), X[target], 698, 1280, 720);
        pointer.frame();
        input.roundtrip().unwrap();
        // Move before timing, with a little variation relative to the refresh cycle.
        sleep(Duration::from_millis(100 + (i as u64 * 7) % 17));
        queue.roundtrip(&mut probe).unwrap();
        assert_eq!(probe.focus.unwrap().0, 1 - target);
        probe.first_frame = None;
        probe.frames = 0;
        let start = Instant::now();
        pointer.button(time(), 0x110, ButtonState::Pressed);
        pointer.frame();
        pointer.button(time(), 0x110, ButtonState::Released);
        pointer.frame();
        input.flush().unwrap();

        probe.observe(target, &qh);
        probe.wait(&mut queue, target, true);
        let focus = probe.focus.unwrap().1;
        let captured = probe.feedback.unwrap();
        assert!(focus >= start && captured >= start);
        if i >= WARMUP {
            println!(
                "{}",
                serde_json::json!({
                    "target": target, "focus_us": (focus - start).as_micros(),
                    "first_capture_us": (probe.first_frame.unwrap() - start).as_micros(),
                    "captures": probe.frames,
                    "capture_us": (captured - start).as_micros(),
                })
            );
        }
    }
    drop(keyboard.stdin.take());
    assert!(keyboard.wait().unwrap().success());
}
