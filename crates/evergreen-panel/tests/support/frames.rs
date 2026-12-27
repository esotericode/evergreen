// SPDX-License-Identifier: GPL-3.0-or-later
//! Two real xdg-toplevels with independently changeable frame preferences.
//! Use distinctive colors so the captured output can reveal duplicate frames.
use super::{
    start_panel,
    support::{Session, wait_for, with_river},
};
use evergreen_test_support::pointer::Mouse;
use std::{
    io::Write,
    os::{fd::AsFd, unix::net::UnixStream},
};
use wayland_client::{
    Connection, Dispatch, EventQueue, QueueHandle, WEnum, delegate_noop,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{
        wl_buffer, wl_compositor, wl_keyboard, wl_pointer, wl_registry, wl_seat, wl_shm,
        wl_shm_pool, wl_surface,
    },
};
use wayland_protocols::xdg::{
    decoration::zv1::client::{
        zxdg_decoration_manager_v1::ZxdgDecorationManagerV1 as Decorations,
        zxdg_toplevel_decoration_v1::{
            self as decoration, Mode, ZxdgToplevelDecorationV1 as Decoration,
        },
    },
    shell::client::{xdg_surface, xdg_toplevel, xdg_wm_base},
};
use wayland_protocols_wlr::layer_shell::v1::client::{
    zwlr_layer_shell_v1::{Layer, ZwlrLayerShellV1 as Layers},
    zwlr_layer_surface_v1::{
        self as layer_surface, KeyboardInteractivity, ZwlrLayerSurfaceV1 as LayerSurface,
    },
};

struct App {
    surface: wl_surface::WlSurface,
    toplevel: xdg_toplevel::XdgToplevel,
    decoration: Decoration,
    mode: Option<Mode>,
    width: i32,
    height: i32,
    maximized: bool,
    fullscreen: bool,
    tiled: bool,
    active: bool,
    closes: usize,
    presses: usize,
    hold: bool,
    waiting: bool,
}

struct Pair {
    compositor: wl_compositor::WlCompositor,
    shm: wl_shm::WlShm,
    manager: Decorations,
    shell: xdg_wm_base::XdgWmBase,
    layers: Layers,
    seat: wl_seat::WlSeat,
    apps: Vec<App>,
    over: Option<usize>,
    keyboard: Option<usize>,
    typed: Option<usize>,
    position: (f64, f64),
}

impl Pair {
    fn new(session: &Session) -> (Self, EventQueue<Self>) {
        let connection =
            Connection::from_socket(UnixStream::connect(&session.socket).unwrap()).unwrap();
        let (globals, queue) = registry_queue_init::<Self>(&connection).unwrap();
        let qh = queue.handle();
        let seat: wl_seat::WlSeat = globals.bind(&qh, 1..=7, ()).unwrap();
        seat.get_pointer(&qh, ());
        (
            Self {
                compositor: globals.bind(&qh, 1..=4, ()).unwrap(),
                shm: globals.bind(&qh, 1..=1, ()).unwrap(),
                manager: globals.bind(&qh, 1..=1, ()).unwrap(),
                shell: globals.bind(&qh, 2..=2, ()).unwrap(),
                layers: globals.bind(&qh, 1..=1, ()).unwrap(),
                seat,
                apps: vec![],
                over: None,
                keyboard: None,
                typed: None,
                position: (0., 0.),
            },
            queue,
        )
    }

    fn open(&mut self, qh: &QueueHandle<Self>, mode: Mode) {
        self.open_with(qh, mode, |_| {});
    }

    fn open_with(
        &mut self,
        qh: &QueueHandle<Self>,
        mode: Mode,
        setup: impl FnOnce(&xdg_toplevel::XdgToplevel),
    ) {
        let index = self.apps.len();
        let surface = self.compositor.create_surface(qh, ());
        let xdg = self.shell.get_xdg_surface(&surface, qh, index);
        let toplevel = xdg.get_toplevel(qh, index);
        let decoration = self.manager.get_toplevel_decoration(&toplevel, qh, index);
        decoration.set_mode(mode);
        toplevel.set_title("Two windows".into());
        setup(&toplevel);
        surface.commit();
        self.apps.push(App {
            surface,
            toplevel,
            decoration,
            mode: None,
            width: 320,
            height: 200,
            maximized: false,
            fullscreen: false,
            tiled: false,
            active: false,
            closes: 0,
            presses: 0,
            hold: false,
            waiting: false,
        });
    }
}

delegate_noop!(Pair: ignore wl_compositor::WlCompositor);
delegate_noop!(Pair: ignore wl_surface::WlSurface);
delegate_noop!(Pair: ignore wl_seat::WlSeat);
delegate_noop!(Pair: ignore wl_shm::WlShm);
delegate_noop!(Pair: ignore wl_shm_pool::WlShmPool);
delegate_noop!(Pair: ignore wl_buffer::WlBuffer);
delegate_noop!(Pair: ignore Decorations);
delegate_noop!(Pair: ignore Layers);

// A small exclusive layer can take focus while a pointer grab prevents a
// normal taskbar press. Keep the dragged window alive for the rollback check.
impl Dispatch<LayerSurface, wl_surface::WlSurface> for Pair {
    fn event(
        state: &mut Self,
        layer: &LayerSurface,
        event: layer_surface::Event,
        surface: &wl_surface::WlSurface,
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let layer_surface::Event::Configure { serial, .. } = event {
            layer.ack_configure(serial);
            let file = tempfile::tempfile().unwrap();
            file.set_len(4).unwrap();
            let pool = state.shm.create_pool(file.as_fd(), 4, qh, ());
            let buffer = pool.create_buffer(0, 1, 1, 4, wl_shm::Format::Xrgb8888, qh, ());
            surface.attach(Some(&buffer), 0, 0);
            surface.commit();
            buffer.destroy();
            pool.destroy();
        }
    }
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Pair {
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
impl Dispatch<xdg_wm_base::XdgWmBase, ()> for Pair {
    fn event(
        _: &mut Self,
        shell: &xdg_wm_base::XdgWmBase,
        event: xdg_wm_base::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_wm_base::Event::Ping { serial } = event {
            shell.pong(serial);
        }
    }
}
impl Dispatch<Decoration, usize> for Pair {
    fn event(
        state: &mut Self,
        _: &Decoration,
        event: decoration::Event,
        index: &usize,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let decoration::Event::Configure {
            mode: WEnum::Value(mode),
        } = event
        {
            state.apps[*index].mode = Some(mode);
        }
    }
}
impl Dispatch<xdg_toplevel::XdgToplevel, usize> for Pair {
    fn event(
        state: &mut Self,
        _: &xdg_toplevel::XdgToplevel,
        event: xdg_toplevel::Event,
        index: &usize,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let app = &mut state.apps[*index];
        match event {
            xdg_toplevel::Event::Close => app.closes += 1,
            xdg_toplevel::Event::Configure {
                width,
                height,
                states,
            } => {
                use xdg_toplevel::State;
                let has = |state: State| {
                    states
                        .as_chunks::<4>()
                        .0
                        .contains(&(state as u32).to_ne_bytes())
                };
                app.maximized = has(State::Maximized);
                app.fullscreen = has(State::Fullscreen);
                app.active = has(State::Activated);
                app.tiled = [
                    State::TiledLeft,
                    State::TiledRight,
                    State::TiledTop,
                    State::TiledBottom,
                ]
                .into_iter()
                .all(has);
                if width > 0 && height > 0 {
                    app.width = width;
                    app.height = height;
                }
            }
            _ => {}
        }
    }
}

const CONTENT: [u8; 3] = [112, 170, 230];
const HEADER: [u8; 3] = [20, 126, 105];

impl Dispatch<xdg_surface::XdgSurface, usize> for Pair {
    fn event(
        state: &mut Self,
        xdg: &xdg_surface::XdgSurface,
        event: xdg_surface::Event,
        index: &usize,
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        let xdg_surface::Event::Configure { serial } = event else {
            return;
        };
        xdg.ack_configure(serial);
        if state.apps[*index].hold {
            state.apps[*index].waiting = true;
            return;
        }
        state.draw(*index, qh);
    }
}

impl Pair {
    fn draw(&self, index: usize, qh: &QueueHandle<Self>) {
        let app = &self.apps[index];
        let (w, h) = (app.width, app.height);
        let pixel = |[r, g, b]: [u8; 3]| [b, g, r, 255];
        let mut pixels = pixel(CONTENT).repeat((w * h) as usize);
        if !app.fullscreen && app.mode == Some(Mode::ClientSide) {
            for row in pixels.chunks_exact_mut(w as usize * 4).take(36) {
                for (x, p) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                    p.copy_from_slice(&pixel(if (x as i32) < w - 36 {
                        HEADER
                    } else {
                        [192, 60, 60]
                    }));
                }
            }
        }
        if !app.fullscreen && app.mode == Some(Mode::ClientSide) && app.tiled {
            // Reproduce a transparent column at a fractional client edge.
            for row in pixels.chunks_exact_mut(w as usize * 4).skip(120).take(24) {
                row[..4].fill(0);
            }
        }
        let mut file = tempfile::tempfile().unwrap();
        file.write_all(&pixels).unwrap();
        let pool = self.shm.create_pool(file.as_fd(), w * h * 4, qh, ());
        let buffer = pool.create_buffer(0, w, h, w * 4, wl_shm::Format::Argb8888, qh, ());
        app.surface.attach(Some(&buffer), 0, 0);
        app.surface.damage(0, 0, w, h);
        app.surface.commit();
        buffer.destroy();
        pool.destroy();
    }
}

impl Dispatch<wl_keyboard::WlKeyboard, ()> for Pair {
    fn event(
        state: &mut Self,
        _: &wl_keyboard::WlKeyboard,
        event: wl_keyboard::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_keyboard::Event::Enter { surface, .. } => {
                state.keyboard = state.apps.iter().position(|a| a.surface == surface);
            }
            wl_keyboard::Event::Leave { .. } => state.keyboard = None,
            wl_keyboard::Event::Key {
                key: 44,
                state: WEnum::Value(wl_keyboard::KeyState::Pressed),
                ..
            } => state.typed = state.keyboard,
            _ => {}
        }
    }
}

impl Dispatch<wl_pointer::WlPointer, ()> for Pair {
    fn event(
        state: &mut Self,
        _: &wl_pointer::WlPointer,
        event: wl_pointer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use wl_pointer::{ButtonState, Event};
        match event {
            Event::Enter {
                surface,
                surface_x,
                surface_y,
                ..
            } => {
                state.over = state.apps.iter().position(|a| a.surface == surface);
                state.position = (surface_x, surface_y);
            }
            Event::Leave { .. } => state.over = None,
            Event::Motion {
                surface_x,
                surface_y,
                ..
            } => state.position = (surface_x, surface_y),
            Event::Button {
                serial,
                state: WEnum::Value(ButtonState::Pressed),
                ..
            } => {
                let app = &mut state.apps[state.over.unwrap()];
                app.presses += 1;
                let (x, y) = (state.position.0 as i32, state.position.1 as i32);
                if app.mode == Some(Mode::ClientSide) {
                    if y < 36 && x >= app.width - 36 {
                        app.closes += 1;
                    } else if y < 36 {
                        app.toplevel._move(&state.seat, serial);
                    } else if x >= app.width - 8 && y >= app.height - 8 {
                        app.toplevel.resize(
                            &state.seat,
                            serial,
                            xdg_toplevel::ResizeEdge::BottomRight,
                        );
                    }
                }
            }
            _ => {}
        }
    }
}

struct Driver<'a> {
    pair: Pair,
    queue: EventQueue<Pair>,
    mouse: Mouse,
    session: &'a Session,
    scale: f64,
}

impl<'a> Driver<'a> {
    fn new(session: &'a Session) -> Self {
        let mouse = Mouse::new(&session.socket);
        let (pair, queue) = Pair::new(session);
        Self {
            pair,
            queue,
            mouse,
            session,
            scale: 1.,
        }
    }

    fn hold_title(&mut self, x: i32, y: i32) {
        let mark = self.session.read("wm").len();
        self.point(x, y);
        self.mouse.button(0x110, true);
        self.trace(mark, "drag begin move");
    }

    fn release_move(&mut self, expected: &str) {
        let mark = self.session.read("wm").len();
        self.mouse.button(0x110, false);
        self.trace(mark, "drag commit");
        self.frame(mark, expected);
    }

    fn until(&mut self, label: &str, mut ready: impl FnMut(&Pair) -> bool) {
        wait_for(label, || {
            self.queue.roundtrip(&mut self.pair).unwrap();
            ready(&self.pair)
        });
    }

    fn trace(&mut self, offset: usize, event: &str) {
        let session = self.session;
        self.until(event, |_| session.read("wm")[offset..].contains(event));
    }

    // A maximized client can have exactly the work area's coordinates.
    // Wait for the window's render event, not the earlier area report.
    fn frame(&mut self, offset: usize, rect: &str) {
        let session = self.session;
        self.until(rect, |_| {
            session.read("wm")[offset..]
                .lines()
                .any(|line| line.starts_with("frame ") && line.ends_with(rect))
        });
    }

    fn point(&mut self, x: i32, y: i32) {
        let physical = |v: i32| (v as f64 * self.scale).round() as u32;
        self.mouse.move_to(physical(x), physical(y));
        self.queue.roundtrip(&mut self.pair).unwrap();
    }

    fn drag(&mut self, at: (i32, i32), by: (i32, i32), kind: &str, result: &str) {
        let mark = self.session.read("wm").len();
        self.point(at.0, at.1);
        self.mouse.button(0x110, true);
        self.trace(mark, &format!("drag begin {kind}"));
        self.mouse.drag_by(by.0, by.1);
        self.trace(mark, result);
        self.mouse.button(0x110, false);
        self.trace(mark, "drag commit");
    }

    fn click(&mut self, x: i32, y: i32) {
        self.point(x, y);
        self.mouse.button(0x110, true);
        self.mouse.button(0x110, false);
    }

    // Read pixels only from this test's private socket. Check on both sides
    // of each boundary so a missing, misplaced or second frame fails.
    fn pixels(&mut self, samples: &[(i32, i32, [u8; 3])]) -> Vec<u8> {
        self.output_pixels(1280, samples)
    }

    fn output_pixels(&mut self, width: usize, samples: &[(i32, i32, [u8; 3])]) -> Vec<u8> {
        let session = self.session;
        let scale = self.scale;
        let mut frame = Vec::new();
        self.until("frame pixels", |_| {
            let shot = session
                .cmd("grim")
                .args(["-s", &scale.to_string(), "-t", "ppm", "-"])
                .output()
                .unwrap();
            assert!(shot.status.success(), "grim: {:?}", shot.stderr);
            let mut parts = shot.stdout.splitn(4, |&b| b == b'\n');
            assert_eq!(parts.next(), Some(&b"P6"[..]));
            // A capture can still use the previous scale while River applies it.
            if parts.next() != Some(format!("{width} 720").as_bytes()) {
                return false;
            }
            assert_eq!(parts.next(), Some(&b"255"[..]));
            let data = parts.next().unwrap();
            let pixel = |v: i32| ((v as f64 + 0.5) * scale) as usize;
            let ready = samples.iter().all(|&(x, y, rgb)| {
                let i = (pixel(y) * width + pixel(x)) * 3;
                data[i..i + 3]
                    .iter()
                    .zip(rgb)
                    .all(|(a, b)| a.abs_diff(b) <= 2)
            });
            if ready {
                frame = data.to_vec();
            }
            ready
        });
        frame
    }

    // Sample the first captured frame with the requested content width,
    // without waiting for a new title paint or releasing the pointer.
    fn title_ink(&mut self, x: i32, y: i32, width: i32) -> [Vec<u8>; 2] {
        let frame = self.pixels(&[
            (x + width - 3, y + 20, CONTENT),
            (x + width + 6, y + 20, [0; 3]),
        ]);
        let pixel = |v: i32| (v as f64 * self.scale).round() as usize;
        [(x + 4, x + 72), (x + width - 24, x + width - 4)].map(|(start, end)| {
            let mut ink = Vec::new();
            for row in pixel(y - 36)..pixel(y) {
                for col in pixel(start)..pixel(end) {
                    ink.push(frame[3 * (1280 * row + col)]);
                }
            }
            // A stable but misplaced baseline would pass a comparison
            // against the resting image. Check its position independently.
            let rows = ink.chunks_exact(pixel(end) - pixel(start));
            let visible = |row: &[u8]| row.iter().any(|&v| v > 150);
            let top = rows
                .clone()
                .position(visible)
                .expect("missing title or close mark");
            let bottom = rows.rev().position(visible).unwrap();
            // Allow three logical pixels of optical variation across fonts.
            assert!(
                top.abs_diff(bottom) as f64 <= 6. * self.scale,
                "off-center title or close mark at scale {}: {top}px above, {bottom}px below",
                self.scale
            );
            ink
        })
    }

    fn resize_title(&mut self, x: i32, y: i32) {
        let original = self.title_ink(x, y, 352);
        let mark = self.session.read("wm").len();
        self.point(x + 354, y + 226);
        self.mouse.button(0x110, true);
        self.trace(mark, "drag begin resize");
        let mut previous = 352;
        // Include partially clipped text and a window too small for a label.
        for width in [496, 132, 133, 134, 135, 624, 36, 16, 216, 352] {
            let step = self.session.read("wm").len();
            self.mouse.drag_by(width - previous, 0);
            self.trace(step, &format!(" {x} {y} {width} 224"));
            previous = width;
            if width <= 36 {
                self.pixels(&[
                    (x + width - 3, y + 20, CONTENT),
                    (x + width / 2, y - 31, [26; 3]),
                    (x + width + 6, y - 18, [0; 3]),
                ]);
                continue;
            }
            let ink = self.title_ink(x, y, width);
            for (i, what) in ["title", "close"].into_iter().enumerate() {
                assert_eq!(ink[i].len(), original[i].len());
                let changed = ink[i]
                    .iter()
                    .zip(&original[i])
                    .filter(|(a, b)| a.abs_diff(**b) > 3)
                    .count();
                assert_eq!(
                    changed, 0,
                    "{what} distorted at width {width} and scale {}",
                    self.scale
                );
            }
        }
        self.mouse.button(0x110, false);
        self.trace(mark, "drag commit");
        assert!(
            !self.session.read("wm")[mark..].contains("decoration "),
            "width-only resize repainted the title"
        );
    }
}

// Service configure events while the test peer awaits manager replies.
// A blocked client would force River to time out during a focus change.
pub(super) async fn with_title_client(
    session: &Session,
    test: impl AsyncFnOnce(xdg_toplevel::XdgToplevel),
) {
    let _pointer = Mouse::new(&session.socket);
    let (mut pair, mut queue) = Pair::new(session);
    pair.open(&queue.handle(), Mode::ClientSide);
    let client = pair.apps[0].toplevel.clone();
    let dispatch = async {
        loop {
            queue.roundtrip(&mut pair).unwrap();
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    };
    tokio::select! {
        _ = dispatch => unreachable!(),
        _ = test(client) => {}
    }
}

fn compare(session: &Session, scale: f64) {
    let _panel = start_panel(session);
    let (cx, cy, units) = if scale == 1. {
        (640, 338, 120)
    } else {
        session.run("wlr-randr", &["--output", "HEADLESS-1", "--scale", "1.25"]);
        session.area(1024, 532);
        (512, 266, 150)
    };
    let mouse = Mouse::new(&session.socket);
    let (pair, queue) = Pair::new(session);
    let mut d = Driver {
        pair,
        queue,
        mouse,
        session,
        scale,
    };
    d.pair.open(&d.queue.handle(), Mode::ServerSide);
    d.until("server-side configure", |p| {
        p.apps[0].mode == Some(Mode::ServerSide)
    });
    d.trace(0, &format!(" 320 {units}"));
    let (x, y) = (cx - 359, cy - 188);
    d.drag(
        (cx - 136, cy - 102),
        (-199, -104),
        "move",
        &format!(" {x} {y} 320 200"),
    );
    d.drag(
        (x + 322, y + 202),
        (32, 24),
        "resize",
        &format!(" {x} {y} 352 224"),
    );
    d.pixels(&[
        (x + 160, y - 39, [0; 3]),
        (x + 160, y - 34, [26; 3]),
        (x + 160, y - 2, [26; 3]),
        (x + 160, y + 2, CONTENT),
        (x - 2, y + 30, [38; 3]),
        (x - 6, y + 30, [0; 3]),
        (x + 350, y + 30, CONTENT),
        (x + 354, y + 30, [38; 3]),
        (x + 358, y + 30, [0; 3]),
        (x + 160, y + 226, [38; 3]),
        (x + 160, y + 230, [0; 3]),
    ]);
    d.resize_title(x, y);
    assert_eq!(d.pair.apps[0].presses, 0);
    d.pair.open(&d.queue.handle(), Mode::ClientSide);
    d.until("client-side configure", |p| {
        p.apps[1].mode == Some(Mode::ClientSide)
    });
    d.trace(0, &format!(" {} {} 320 200", cx - 160, cy - 100));
    let (a, b) = (cx + 40, cy - 20);
    d.drag(
        (cx, cy - 82),
        (200, 80),
        "move",
        &format!(" {a} {b} 320 200"),
    );
    d.drag(
        (a + 316, b + 196),
        (32, 24),
        "resize",
        &format!(" {a} {b} 352 224"),
    );
    d.pixels(&[
        (x + 160, y - 18, [38; 3]),
        (a + 160, b - 3, [0; 3]),
        (a + 160, b + 2, HEADER),
        (a + 160, b + 34, HEADER),
        (a + 160, b + 38, CONTENT),
        (a + 350, b + 70, CONTENT),
        (a + 354, b + 70, [0; 3]),
    ]);
    assert_eq!(d.pair.apps[1].presses, 2);

    // Release away from Close. Even a click immediately below the bar must
    // reach the content unchanged.
    let close = (x + 338, y - 18);
    d.point(close.0, close.1);
    d.pixels(&[(x + 326, y - 24, [183, 68, 61])]);
    d.mouse.button(0x110, true);
    d.mouse.drag_by(-80, 0);
    d.mouse.button(0x110, false);
    d.click(close.0, y + 3);
    d.until("content click", |p| p.apps[0].presses == 1);
    assert_eq!(d.pair.apps[0].closes, 0);
    d.click(close.0, close.1);
    d.until("normal close request", |p| p.apps[0].closes == 1);
    assert_eq!(d.pair.apps[1].closes, 0);
    d.click(a + 334, b + 18);
    d.until("client close control", |p| p.apps[1].closes == 1);

    // The application declines close, changes its preference twice and
    // continues using the same live window.
    d.pair.apps[0].decoration.set_mode(Mode::ClientSide);
    d.until("switch to client frame", |p| {
        p.apps[0].mode == Some(Mode::ClientSide)
    });
    d.pixels(&[
        (x + 160, y - 18, [0; 3]),
        (x + 160, y + 18, HEADER),
        (x + 160, y + 38, CONTENT),
    ]);
    d.pair.apps[0].decoration.set_mode(Mode::ServerSide);
    d.until("restore server frame", |p| {
        p.apps[0].mode == Some(Mode::ServerSide)
    });
    d.pixels(&[(x + 160, y - 18, [38; 3]), (x + 160, y + 18, CONTENT)]);
    assert_eq!(d.pair.apps[0].closes, 1);

    // Scale changes arrive on the existing decoration, independently of
    // xdg configure. Moving from 1.25 to 1 leaves both windows visible.
    if units == 150 {
        let mark = session.read("wm").len();
        // Keep servicing xdg configure events while River changes the output.
        // Waiting synchronously for the work area can stall the very clients
        // River needs to hear from before completing that change.
        let mut change = session.start(
            session
                .cmd("wlr-randr")
                .args(["--output", "HEADLESS-1", "--scale", "1"]),
            "scale",
        );
        d.until("scale change", |_| {
            change.0.try_wait().unwrap().is_some_and(|status| {
                assert!(status.success());
                true
            })
        });
        d.trace(mark, " 0 0 1280 676");
        d.trace(mark, " 352 120");
        d.scale = 1.;
        d.pixels(&[(x + 160, y - 18, [38; 3]), (x + 160, y + 18, CONTENT)]);
    }
    let mark = session.read("wm").len();
    d.pair.apps[0]
        .toplevel
        .set_title("Private test label".repeat(10));
    d.trace(mark, " 352 120");
    assert!(!session.read("wm").contains("Private test label"));
}

// Compare the actual cursor against the desktop's initial arrow. Keep the
// sample on empty desktop so no artwork or cursor theme is hard-coded.
fn desktop_cursor(session: &Session) -> Vec<u8> {
    let shot = session
        .cmd("grim")
        .args(["-c", "-g", "928,488 64x64", "-t", "ppm", "-"])
        .output()
        .unwrap();
    assert!(shot.status.success(), "grim: {:?}", shot.stderr);
    shot.stdout
        .strip_prefix(b"P6\n64 64\n255\n")
        .unwrap()
        .to_vec()
}

#[test]
#[ignore = "requires private River, grim and wtype"]
fn cursor_returns_to_arrow_off_the_frame() {
    with_river(|session| {
        let _panel = start_panel(session);
        let _keyboard = super::keep_keyboard(session);
        let mut d = Driver::new(session);
        d.point(960, 520);
        let arrow = desktop_cursor(session);
        assert!(arrow.iter().any(|&v| v > 0), "missing cursor");
        d.pair
            .open_with(&d.queue.handle(), Mode::ServerSide, |window| {
                window.set_max_size(320, 200);
            });
        d.frame(0, " 480 254 320 200");

        // Jump over the border in one motion so no other surface gets
        // an opportunity to replace a stale shape.
        for (x, y, sample) in [
            (802, 456, (802, 456, [38; 3])),
            (802, 340, (802, 340, [38; 3])),
            (786, 236, (774, 230, [183, 68, 61])),
        ] {
            d.point(x, y);
            d.pixels(&[sample]);
            d.point(960, 520);
            d.until(&format!("arrow after leaving {x}, {y}"), |_| {
                desktop_cursor(session) == arrow
            });
        }

        // A size limit leaves the pointer over bare desktop during the
        // resize. Keep the diagonal cursor until the operation really ends.
        for cancel in [false, true] {
            let mark = session.read("wm").len();
            d.point(802, 456);
            d.mouse.button(0x110, true);
            d.trace(mark, "drag begin resize");
            d.point(960, 520);
            d.until("resize cursor during grab", |_| {
                let image = desktop_cursor(session);
                image != arrow && image.iter().any(|&v| v > 0)
            });
            if cancel {
                super::press(session, "Escape");
                d.trace(mark, "drag cancel");
            }
            d.mouse.button(0x110, false);
            if !cancel {
                d.trace(mark, "drag commit");
            }
            d.until("arrow after resize", |_| desktop_cursor(session) == arrow);
        }

        // The window may disappear while the pointer stays on Close.
        d.point(786, 236);
        d.pixels(&[(774, 230, [183, 68, 61])]);
        let surface = &d.pair.apps[0].surface;
        surface.attach(None, 0, 0);
        surface.commit();
        d.trace(0, "window closed");
        d.point(960, 520);
        d.until("arrow after unmap", |_| desktop_cursor(session) == arrow);
    });
}

#[test]
#[ignore = "requires private River, grim and wlr-randr"]
fn frame_ownership_and_input() {
    for scale in [1., 1.25] {
        with_river(|session| compare(session, scale));
    }
}

#[test]
#[ignore = "requires private River and wtype"]
fn dialogs_follow_the_active_parent_and_a_new_window_cannot_interrupt_a_drag() {
    with_river(|session| {
        let _panel = start_panel(session);
        let _keyboard = super::keep_keyboard(session);
        let mut d = Driver::new(session);
        let qh = d.queue.handle();
        d.pair.open(&qh, Mode::ServerSide);
        d.until("first active", |p| p.apps[0].active);
        d.pair.open(&qh, Mode::ServerSide);
        d.until("second active", |p| p.apps[1].active && !p.apps[0].active);

        let first = d.pair.apps[0].toplevel.clone();
        let second = d.pair.apps[1].toplevel.clone();
        let mark = session.read("wm").len();
        d.pair.open_with(&qh, Mode::ClientSide, |child| {
            child.set_parent(Some(&first))
        });
        // In the middle of its owner, which has a title from Evergreen.
        d.frame(mark, " 480 254 320 200");
        assert!(d.pair.apps[1].active && !d.pair.apps[2].active);

        d.pair.open_with(&qh, Mode::ClientSide, |child| {
            child.set_parent(Some(&second))
        });
        d.until("active parent's dialog", |p| {
            p.apps[3].active && !p.apps[1].active
        });
        d.hold_title(640, 272);
        let mark = session.read("wm").len();
        d.pair.open(&qh, Mode::ClientSide);
        d.until("new window configured during drag", |p| {
            p.apps[4].mode.is_some()
        });
        d.point(710, 302);
        d.frame(mark, " 550 284 320 200");
        d.release_move(" 550 284 320 200");
        assert!(d.pair.apps[3].active && !d.pair.apps[4].active);
    });
}

#[test]
#[ignore = "requires private River"]
fn cascade_starts_independently_on_each_output() {
    super::support::with_outputs(2, |session| {
        session.expect("wm", " 1280 0 1280 720");
        let mut d = Driver::new(session);
        let qh = d.queue.handle();
        // The virtual pointer's normalized width is 1280 across both
        // outputs. Alternate between their centers with the same app ID.
        for (x, expected) in [
            (320, " 480 260 320 200"),
            (960, " 1760 260 320 200"),
            (320, " 492 296 320 200"),
            (960, " 1772 296 320 200"),
        ] {
            d.point(x, 360);
            // The pointer and the test client have separate connections.
            // Wait for entry on the previous window (or empty desktop).
            let previous = d.pair.apps.len().checked_sub(2);
            d.until("pointer crossed to target output", |p| p.over == previous);
            let mark = session.read("wm").len();
            d.pair.open_with(&qh, Mode::ClientSide, |app| {
                app.set_app_id("terminal".into())
            });
            d.frame(mark, expected);
            // A traced frame is a request. Wait for River to present it
            // under the pointer before crossing to the other output.
            let index = d.pair.apps.len() - 1;
            d.until("pointer on new window", |p| p.over == Some(index));
        }
    });
}

#[test]
#[ignore = "requires private River and grim"]
fn cascade_separates_new_tasks_and_preserves_their_restore_points() {
    let (_control, manager) = std::os::unix::net::UnixDatagram::pair().unwrap();
    super::support::with_manager(1, Some(manager), |session| {
        let _panel = start_panel(session);
        let mut keys = evergreen_test_support::keyboard::Keys::new(&session.socket);
        let mut d = Driver::new(session);
        let qh = d.queue.handle();
        d.pair.seat.get_keyboard(&qh, ());
        let terminal = |app: &xdg_toplevel::XdgToplevel| app.set_app_id("terminal".into());
        // Commit three initial buffers together. The titles vary but size
        // and application match. All three need independent grab targets.
        for title in ["Shell", "Editor", "Build"] {
            d.pair.open_with(&qh, Mode::ServerSide, |app| {
                terminal(app);
                app.set_title(title.into());
            });
        }
        d.until("newest task active", |p| p.keyboard == Some(2));
        d.frame(0, " 480 254 320 200");
        d.frame(0, " 492 290 320 200");
        d.frame(0, " 504 326 320 200");

        let selected = d.pair.apps[2].toplevel.clone();
        let mark = session.read("wm").len();
        selected.set_maximized();
        d.frame(mark, " 4 36 1272 636");
        let mark = session.read("wm").len();
        selected.unset_maximized();
        d.frame(mark, " 504 326 320 200");
        d.click(575, 272);
        d.until("second exposed title", |p| p.keyboard == Some(1));
        d.click(575, 236);
        d.until("first exposed title", |p| p.keyboard == Some(0));

        // A new workspace has its own center. A minimized window should
        // likewise leave the center free for the next instance.
        keys.chord(64, 109); // Super+PageDown
        d.until("empty workspace", |p| p.keyboard.is_none());
        d.pair.open_with(&qh, Mode::ServerSide, terminal);
        d.until("first task here", |p| p.keyboard == Some(3));
        d.pixels(&[(482, 256, CONTENT)]);
        d.click(714, 236);
        d.until("no visible task", |p| p.keyboard.is_none());
        d.pair.open_with(&qh, Mode::ServerSide, terminal);
        d.until("new task over a minimized one", |p| p.keyboard == Some(4));
        d.pixels(&[(482, 256, CONTENT)]);
        // A different application and a child of the same application both
        // keep their normal placement even over a matching-size terminal.
        d.pair
            .open_with(&qh, Mode::ServerSide, |app| app.set_app_id("other".into()));
        d.until("other application", |p| p.keyboard == Some(5));
        d.point(482, 256);
        d.until("other application at center", |p| p.over == Some(5));
        let parent = d.pair.apps[5].toplevel.clone();
        d.pair.open_with(&qh, Mode::ServerSide, |app| {
            app.set_app_id("other".into());
            app.set_parent(Some(&parent));
        });
        d.until("dialog active", |p| p.keyboard == Some(6));
        d.point(484, 258);
        d.until("centered dialog", |p| p.over == Some(6));
    });
}

#[test]
#[ignore = "requires private River and grim"]
fn title_buttons_cancel_restore_and_share_client_minimize() {
    let (_control, manager) = std::os::unix::net::UnixDatagram::pair().unwrap();
    super::support::with_manager(1, Some(manager), |session| {
        let _panel = start_panel(session);
        let mut keys = evergreen_test_support::keyboard::Keys::new(&session.socket);
        let mut d = Driver::new(session);
        let qh = d.queue.handle();
        d.pair.seat.get_keyboard(&qh, ());
        d.pair.open(&qh, Mode::ServerSide);
        let normal = " 480 254 320 200";
        d.frame(0, normal);
        d.until("first focus", |p| p.keyboard == Some(0));

        // The outer right edge is 804. Each button occupies 36 pixels.
        // Drag off Maximize onto Close. Neither action should fire.
        d.point(750, 236);
        d.pixels(&[(738, 228, [60; 3])]);
        d.mouse.button(0x110, true);
        d.pixels(&[(738, 228, [82; 3])]);
        d.mouse.drag_by(36, 0);
        d.mouse.button(0x110, false);
        d.pixels(&[(774, 228, [183, 68, 61]), (738, 228, [26; 3])]);
        assert!(!d.pair.apps[0].maximized);
        assert_eq!(d.pair.apps[0].closes, 0);

        let mark = session.read("wm").len();
        d.click(750, 236);
        d.frame(mark, " 4 36 1272 636");
        assert!(d.pair.apps[0].maximized);
        // Minimize directly from maximized. Alt+Tab must recover the
        // same placement, and Restore at the screen edge the old size.
        d.click(1190, 0);
        d.pixels(&[(640, 200, [0; 3])]);
        d.until("minimized", |p| p.keyboard.is_none());
        keys.tab(false);
        keys.release();
        d.until("maximized task restored", |p| {
            p.keyboard == Some(0) && p.apps[0].maximized
        });
        let mark = session.read("wm").len();
        d.click(1226, 0);
        d.frame(mark, normal);
        assert!(!d.pair.apps[0].maximized);

        // A client changing to its own title bar can request minimize.
        d.pair.apps[0].decoration.set_mode(Mode::ClientSide);
        d.until("client draws controls", |p| {
            p.apps[0].mode == Some(Mode::ClientSide)
        });
        d.pixels(&[(640, 236, [0; 3]), (640, 262, HEADER)]);
        d.pair.apps[0].toplevel.set_minimized();
        d.until("client minimized", |p| p.keyboard.is_none());
        d.pixels(&[(640, 334, [0; 3])]);
        keys.tab(false);
        keys.release();
        d.until("client restored", |p| p.keyboard == Some(0));
        d.pixels(&[(640, 236, [0; 3]), (640, 262, HEADER)]);
        assert_eq!(d.pair.apps[0].closes, 0);
    });
}

#[test]
#[ignore = "requires private River and grim"]
fn tiny_titles_keep_a_grip_and_cancel_a_disappearing_control() {
    let (_control, manager) = std::os::unix::net::UnixDatagram::pair().unwrap();
    super::support::with_manager(1, Some(manager), |session| {
        let _panel = start_panel(session);
        let mut d = Driver::new(session);
        let qh = d.queue.handle();
        d.pair.open(&qh, Mode::ServerSide);
        d.frame(0, " 480 254 320 200");
        d.point(786, 236);
        d.mouse.button(0x110, true);
        d.pixels(&[(774, 228, [150, 51, 46])]);

        // A client can change its own width with a button held. Close
        // disappears entirely before the release, leaving just a grip.
        let mark = session.read("wm").len();
        d.pair.apps[0].width = 24;
        d.pair.draw(0, &qh);
        d.frame(mark, " 480 254 24 200");
        d.mouse.button(0x110, false);
        d.drag((492, 236), (48, 0), "move", " 528 254 24 200");
        assert_eq!(d.pair.apps[0].closes, 0);

        let mark = session.read("wm").len();
        d.pair.apps[0].width = 88;
        d.pair.draw(0, &qh);
        d.frame(mark, " 528 254 88 200");
        d.drag((564, 236), (40, 0), "move", " 568 254 88 200");
        d.click(642, 236);
        d.until("compact Close", |p| p.apps[0].closes == 1);
    });
}

#[test]
#[ignore = "requires private River and grim"]
fn fixed_title_has_no_maximize_and_a_dialog_keeps_a_grip() {
    let (_control, manager) = std::os::unix::net::UnixDatagram::pair().unwrap();
    super::support::with_manager(1, Some(manager), |session| {
        let _panel = start_panel(session);
        let mut d = Driver::new(session);
        let qh = d.queue.handle();
        d.pair.open_with(&qh, Mode::ServerSide, |app| {
            app.set_min_size(320, 200);
            app.set_max_size(320, 200);
        });
        d.frame(0, " 480 254 320 200");
        d.point(714, 236);
        d.pixels(&[(714, 236, [26; 3])]);
        d.drag((714, 236), (-100, 0), "move", " 380 254 320 200");
        let parent = d.pair.apps[0].toplevel.clone();
        d.pair.open_with(&qh, Mode::ServerSide, |app| {
            app.set_parent(Some(&parent));
            app.set_min_size(320, 200);
            app.set_max_size(320, 200);
        });
        d.until("dialog active", |p| p.apps[1].active);
        // It opened on its owner.
        d.point(650, 236);
        d.pixels(&[(650, 236, [26; 3])]);
        d.drag((650, 236), (40, 0), "move", " 420 254 320 200");
        d.click(726, 236);
        d.until("only dialog receives close", |p| p.apps[1].closes == 1);
        assert_eq!(d.pair.apps[0].closes, 0);
    });
}

#[test]
#[ignore = "requires private River, grim and wtype"]
fn maximize_restore_and_cancel_a_title_pull() {
    for mode in [Mode::ServerSide, Mode::ClientSide] {
        with_river(|session| {
            let _panel = start_panel(session);
            let _keyboard = super::keep_keyboard(session);
            let mut d = Driver::new(session);
            d.pair.open(&d.queue.handle(), mode);
            let server = mode == Mode::ServerSide;
            let (normal, full, y) = if server {
                (" 529 296 320 200", " 4 36 1272 636", 254)
            } else {
                (" 529 280 320 200", " 0 0 1280 676", 238)
            };
            d.trace(0, &format!(" 480 {y} 320 200"));
            d.drag(
                (640, if server { y - 18 } else { y + 18 }),
                (49, 42),
                "move",
                normal,
            );
            let shortcut = |key| {
                session.run(
                    "wtype",
                    &["-s", "150", "-M", "logo", "-k", key, "-m", "logo"],
                )
            };
            let app = d.pair.apps[0].toplevel.clone();
            let mark = session.read("wm").len();
            shortcut("Up");
            d.frame(mark, full);
            assert!(d.pair.apps[0].maximized);
            d.pixels(&[
                (640, 18, if server { [26; 3] } else { HEADER }),
                (640, 670, CONTENT),
            ]);
            shortcut("Up");
            app.set_maximized();
            d.queue.roundtrip(&mut d.pair).unwrap();

            // Escape after the restored buffer is visible must keep the
            // original floating position, even if the title was pulled far.
            let mark = session.read("wm").len();
            d.point(640, 18);
            d.mouse.button(0x110, true);
            d.trace(mark, "drag begin move");
            d.mouse.drag_by(0, 96);
            d.trace(mark, " 320 200");
            assert!(!d.pair.apps[0].maximized);
            let cancel = session.read("wm").len();
            super::press(session, "Escape");
            d.trace(cancel, "drag cancel");
            d.mouse.button(0x110, false);
            d.frame(cancel, full);
            assert!(d.pair.apps[0].maximized);
            let mark = session.read("wm").len();
            shortcut("Down");
            d.frame(mark, normal);
            assert!(!d.pair.apps[0].maximized);

            let mark = session.read("wm").len();
            app.set_maximized();
            d.frame(mark, full);
            assert!(d.pair.apps[0].maximized);
            let mark = session.read("wm").len();
            app.unset_maximized();
            d.frame(mark, normal);
            assert!(!d.pair.apps[0].maximized);

            let mark = session.read("wm").len();
            if server {
                d.click(640, 278);
                d.trace(mark, "drag commit");
                d.click(640, 278);
            } else {
                shortcut("Up");
            }
            d.frame(mark, full);
            let pulled = if server {
                " 480 132 320 200"
            } else {
                " 480 109 320 200"
            };
            d.drag((640, 18), (0, 96), "move", pulled);
            assert!(!d.pair.apps[0].maximized);
            let mark = session.read("wm").len();
            shortcut("Up");
            d.frame(mark, full);
            let mark = session.read("wm").len();
            if server {
                d.click(640, 1);
                d.trace(mark, "drag commit");
                d.click(640, 1);
            } else {
                shortcut("Down");
            }
            d.frame(mark, pulled);
            assert!(!d.pair.apps[0].maximized);
        });
    }
}

#[test]
#[ignore = "requires private River and a panel"]
fn stalled_first_frame_keeps_keyboard_and_switching_on_displayed_windows() {
    with_river(|session| {
        let _panel = start_panel(session);
        let mut keys = evergreen_test_support::keyboard::Keys::new(&session.socket);
        let mut d = Driver::new(session);
        let qh = d.queue.handle();
        d.pair.seat.get_keyboard(&qh, ());
        for index in 0..2 {
            d.pair.open(&qh, Mode::ServerSide);
            d.until("visible window focused", |p| {
                p.keyboard == Some(index) && p.apps[index].active
            });
        }

        // Accept the configure, but withhold the first buffer indefinitely.
        d.pair.open(&qh, Mode::ServerSide);
        d.pair.apps[2].hold = true;
        d.until("third configure", |p| p.apps[2].waiting);
        keys.chord(0, 44); // Z
        d.until("visible window received Z", |p| p.typed == Some(1));
        assert!(!d.pair.apps[2].active);
        for (reverse, target) in [(false, 0), (true, 1)] {
            keys.tab(reverse);
            keys.release();
            d.until("switch between visible tasks", |p| {
                p.keyboard == Some(target) && p.apps[target].active
            });
            assert!(!d.pair.apps[2].active);
        }

        // A late first buffer is still a normal launch.
        d.pair.apps[2].hold = false;
        d.pair.draw(2, &qh);
        d.until("newly drawn task focused", |p| {
            p.keyboard == Some(2) && p.apps[2].active
        });
        keys.tab(false);
        keys.release();
        d.until("previous task remained most recent", |p| {
            p.keyboard == Some(1)
        });
    });
}

#[test]
#[ignore = "requires private River and wtype"]
fn application_can_start_maximized_and_later_require_a_fixed_size() {
    with_river(|session| {
        let _panel = start_panel(session);
        let _keyboard = super::keep_keyboard(session);
        let mut d = Driver::new(session);
        d.pair
            .open_with(&d.queue.handle(), Mode::ClientSide, |app| {
                app.set_maximized()
            });
        d.frame(0, " 0 0 1280 676");
        assert!(d.pair.apps[0].maximized);
        let app = d.pair.apps[0].toplevel.clone();
        let mark = session.read("wm").len();
        app.unset_maximized();
        d.frame(mark, " 160 84 960 507");
        assert!(!d.pair.apps[0].maximized);

        let mark = session.read("wm").len();
        app.set_maximized();
        d.frame(mark, " 0 0 1280 676");
        let mark = session.read("wm").len();
        app.set_min_size(320, 200);
        app.set_max_size(320, 200);
        d.pair.apps[0].surface.commit();
        d.frame(mark, " 160 84 320 200");
        assert!(!d.pair.apps[0].maximized);
    });
}

#[test]
#[ignore = "requires private River, wlr-randr, grim and wtype"]
fn snap_mixed_frames_on_an_odd_output_and_restore_after_cancel() {
    with_river(|session| {
        let _panel = start_panel(session);
        let _keyboard = super::keep_keyboard(session);
        session.run(
            "wlr-randr",
            &["--output", "HEADLESS-1", "--custom-mode", "1279x720"],
        );
        session.area(1279, 676);
        let mut d = Driver::new(session);
        let shortcut = |d: &mut Driver<'_>, key: &str, rect: &str| {
            let mark = session.read("wm").len();
            session.run(
                "wtype",
                &["-s", "150", "-M", "logo", "-k", key, "-m", "logo"],
            );
            d.frame(mark, rect);
        };
        d.pair.open(&d.queue.handle(), Mode::ServerSide);
        d.frame(0, " 479 254 320 200");
        shortcut(&mut d, "Left", " 4 36 631 636");
        assert!(d.pair.apps[0].tiled && !d.pair.apps[0].maximized);

        d.pair.open(&d.queue.handle(), Mode::ClientSide);
        d.frame(0, " 479 238 320 200");
        d.until("new client focused", |p| {
            p.apps[1].active && !p.apps[0].active
        });
        shortcut(&mut d, "Right", " 639 0 640 676");
        assert!(d.pair.apps[1].tiled && !d.pair.apps[1].maximized);
        // The border ends at x=638. The next pixel belongs to the other
        // client. Both windows stop immediately above the reserved panel.
        d.output_pixels(
            1279,
            &[
                (634, 220, CONTENT),
                (635, 220, [38; 3]),
                (638, 220, [38; 3]),
                (639, 220, CONTENT),
                (639, 125, [38; 3]),
                (640, 125, CONTENT),
                (639, 10, HEADER),
                (1278, 675, CONTENT),
                (200, 675, [38; 3]),
            ],
        );

        let mark = session.read("wm").len();
        d.point(820, 18);
        d.mouse.button(0x110, true);
        d.trace(mark, "drag begin move");
        d.mouse.drag_by(40, 120);
        d.trace(mark, " 320 200");
        assert!(!d.pair.apps[1].tiled);
        let cancel = session.read("wm").len();
        super::press(session, "Escape");
        d.trace(cancel, "drag cancel");
        d.mouse.button(0x110, false);
        d.frame(cancel, " 639 0 640 676");
        assert!(d.pair.apps[1].tiled);

        shortcut(&mut d, "Left", " 0 0 639 676");
        shortcut(&mut d, "Up", " 0 0 1279 676");
        assert!(d.pair.apps[1].maximized && !d.pair.apps[1].tiled);
        shortcut(&mut d, "Right", " 639 0 640 676");
        shortcut(&mut d, "Down", " 479 238 320 200");
        assert!(!d.pair.apps[1].tiled && !d.pair.apps[1].maximized);
        d.click(220, 320);
        d.until("first client selected", |p| p.apps[0].active);
        shortcut(&mut d, "Down", " 479 254 320 200");
        assert!(!d.pair.apps[0].tiled);
    });
}

const OUTLINE: [u8; 3] = [136, 202, 255];

#[test]
#[ignore = "requires private River, grim, wtype and wlr-randr"]
fn free_drag_keeps_the_grip_then_leaves_a_usable_title_above_the_panel() {
    with_river(|session| {
        let _panel = start_panel(session);
        let _keyboard = super::keep_keyboard(session);
        let mut d = Driver::new(session);
        d.pair.open(&d.queue.handle(), Mode::ServerSide);
        d.frame(0, " 480 254 320 200");
        d.hold_title(730, 236);
        let mark = session.read("wm").len();
        d.point(8, 300);
        d.frame(mark, " -242 318 320 200");
        d.pixels(&[(0, 100, [0; 3]), (60, 350, CONTENT), (90, 350, [0; 3])]);
        d.release_move(" -156 318 320 200");
        d.pixels(&[(145, 350, CONTENT), (178, 350, [0; 3])]);

        // Resize from the exposed edge and drag back using the remaining title.
        d.drag((166, 348), (32, 0), "resize", " -156 318 352 200");
        d.hold_title(32, 300);
        d.point(668, 236);
        d.release_move(" 480 254 352 200");

        // Over the panel no outline is offered. Release must lift the title
        // and bring enough of the right-hand window back to grab it again.
        d.hold_title(520, 236);
        let mark = session.read("wm").len();
        d.point(1279, 719);
        d.frame(mark, " 1239 737 352 200");
        d.pixels(&[(1279, 100, [0; 3])]);
        let partial = " 1116 624 352 200";
        d.release_move(partial);
        d.pixels(&[(1240, 606, [26; 3]), (1240, 655, CONTENT)]);
        d.hold_title(1156, 606);
        d.point(0, 260);
        d.pixels(&[(0, 100, OUTLINE)]);
        let cancel = session.read("wm").len();
        super::press(session, "Escape");
        d.trace(cancel, "drag cancel");
        d.mouse.button(0x110, false);
        d.frame(cancel, partial);

        for (key, rect) in [("Left", " 4 36 632 636"), ("Down", partial)] {
            let mark = session.read("wm").len();
            session.run(
                "wtype",
                &["-s", "150", "-M", "logo", "-k", key, "-m", "logo"],
            );
            d.frame(mark, rect);
        }
        let mark = session.read("wm").len();
        session.run("wlr-randr", &["--output", "HEADLESS-1", "--scale", "1.25"]);
        d.frame(mark, " 668 328 352 200");
    });
}

#[test]
#[ignore = "requires private River, grim and wtype"]
fn free_drag_withdraws_preview_before_drop_and_recovers_a_clipped_client_header() {
    with_river(|session| {
        let _panel = start_panel(session);
        let _keyboard = super::keep_keyboard(session);
        let mut d = Driver::new(session);
        d.pair.open(&d.queue.handle(), Mode::ClientSide);
        d.frame(0, " 480 238 320 200");
        d.hold_title(640, 256);
        d.point(0, 300);
        d.pixels(&[(0, 100, OUTLINE)]);
        d.point(4, 300);
        d.pixels(&[(0, 100, [0; 3]), (160, 350, CONTENT)]);
        d.release_move(" -156 282 320 200");
        d.hold_title(48, 300);
        let mark = session.read("wm").len();
        d.point(580, 1);
        d.frame(mark, " 376 -17 320 200");
        d.pixels(&[(450, 2, HEADER), (450, 24, CONTENT), (0, 0, [0; 3])]);
        d.release_move(" 376 0 320 200");
        d.pixels(&[(450, 24, HEADER)]);
        d.hold_title(580, 18);
        d.point(684, 256);
        d.release_move(" 480 238 320 200");
    });
}

#[test]
#[ignore = "requires private River, grim and wtype"]
fn drag_preview_commits_the_indicated_half_or_maximize_and_keeps_restore_point() {
    for mode in [Mode::ServerSide, Mode::ClientSide] {
        with_river(|session| {
            let _panel = start_panel(session);
            let _keyboard = super::keep_keyboard(session);
            let mut d = Driver::new(session);
            d.pair.open(&d.queue.handle(), mode);
            let (normal, title, left, right, full) = if mode == Mode::ServerSide {
                (
                    " 480 254 320 200",
                    236,
                    " 4 36 632 636",
                    " 644 36 632 636",
                    " 4 36 1272 636",
                )
            } else {
                (
                    " 480 238 320 200",
                    256,
                    " 0 0 640 676",
                    " 640 0 640 676",
                    " 0 0 1280 676",
                )
            };
            d.frame(0, normal);
            d.hold_title(640, title);
            let mark = session.read("wm").len();
            d.point(1, 300);
            let y = if mode == Mode::ServerSide { 318 } else { 282 };
            d.frame(mark, &format!(" -159 {y} 320 200"));
            d.pixels(&[(0, 100, [0; 3]), (80, 370, CONTENT), (180, 370, [0; 3])]);
            d.point(0, 300);
            d.pixels(&[
                (0, 100, OUTLINE),
                (639, 500, OUTLINE),
                (510, 675, OUTLINE),
                (480, 450, [13, 19, 24]),
                (640, 500, [0; 3]),
            ]);
            assert!(!d.pair.apps[0].tiled);
            d.release_move(left);
            assert!(d.pair.apps[0].tiled);
            d.hold_title(240, 18);
            d.point(1279, 180);
            d.pixels(&[
                (640, 200, OUTLINE),
                (1279, 600, OUTLINE),
                (639, 540, [0; 3]),
            ]);
            d.release_move(right);
            d.hold_title(900, 18);
            d.point(610, 0);
            d.pixels(&[
                (0, 0, OUTLINE),
                (1279, 675, OUTLINE),
                (640, 540, [13, 19, 24]),
            ]);
            d.release_move(full);
            assert!(d.pair.apps[0].maximized);
            let mark = session.read("wm").len();
            session.run(
                "wtype",
                &["-s", "150", "-M", "logo", "-k", "Down", "-m", "logo"],
            );
            // Simulate a slow client by withholding its response across
            // River's redraw deadline. The old dimensions can arrive first.
            if mode == Mode::ClientSide {
                std::thread::sleep(std::time::Duration::from_millis(250));
            }
            d.frame(mark, normal);
            d.pixels(&[(0, 0, [0; 3]), (1279, 675, [0; 3]), (640, 340, CONTENT)]);
        });
    }
}

#[test]
#[ignore = "requires private River, grim, wtype and wlr-randr"]
fn drag_preview_clears_on_escape_focus_loss_and_scale_change() {
    with_river(|session| {
        let _panel = start_panel(session);
        let _keyboard = super::keep_keyboard(session);
        let mut d = Driver::new(session);
        let qh = d.queue.handle();
        d.pair.open(&qh, Mode::ServerSide);
        let normal = " 480 254 320 200";
        d.frame(0, normal);
        for reason in ["escape", "focus", "scale"] {
            d.hold_title(640, 236);
            d.point(0, 270);
            d.pixels(&[(0, 100, OUTLINE)]);
            let mark = session.read("wm").len();
            let mut focus_layer = None;
            match reason {
                "escape" => super::press(session, "Escape"),
                "focus" => {
                    let surface = d.pair.compositor.create_surface(&qh, ());
                    let layer = d.pair.layers.get_layer_surface(
                        &surface,
                        None,
                        Layer::Overlay,
                        "test focus".into(),
                        &qh,
                        surface.clone(),
                    );
                    layer.set_size(1, 1);
                    layer.set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
                    surface.commit();
                    d.trace(mark, "layer-focus Exclusive");
                    focus_layer = Some((layer, surface));
                }
                _ => {
                    let mut change = session.start(
                        session.cmd("wlr-randr").args([
                            "--output",
                            "HEADLESS-1",
                            "--scale",
                            "1.25",
                        ]),
                        "scale",
                    );
                    d.until("new scale", |_| {
                        change.0.try_wait().unwrap().is_some_and(|s| s.success())
                    });
                    d.trace(mark, " 0 0 1024 532");
                    d.scale = 1.25;
                }
            }
            d.trace(mark, "drag cancel");
            d.mouse.button(0x110, false);
            d.frame(mark, normal);
            d.pixels(&[(0, 100, [0; 3]), (638, 400, CONTENT)]);
            if let Some((layer, surface)) = focus_layer {
                layer.destroy();
                surface.destroy();
                d.trace(mark, "layer-focus None");
                d.until("focus restored", |p| p.apps[0].active);
            }
        }
    });
}

#[test]
#[ignore = "requires private River, grim and wtype"]
fn drag_preview_clears_away_from_the_edge_and_rejects_a_fixed_window() {
    with_river(|session| {
        let _panel = start_panel(session);
        let _keyboard = super::keep_keyboard(session);
        let mut d = Driver::new(session);
        d.pair.open(&d.queue.handle(), Mode::ClientSide);
        d.frame(0, " 480 238 320 200");
        d.hold_title(640, 256);
        d.point(1279, 300);
        d.pixels(&[(1279, 100, OUTLINE)]);
        d.point(580, 280);
        d.pixels(&[(1279, 100, [0; 3]), (480, 400, CONTENT)]);
        d.release_move(" 420 262 320 200");
        assert!(!d.pair.apps[0].tiled);

        let app = &d.pair.apps[0];
        app.toplevel.set_min_size(320, 200);
        app.toplevel.set_max_size(320, 200);
        app.surface.commit();
        d.hold_title(580, 280);
        let mark = session.read("wm").len();
        d.point(0, 300);
        d.frame(mark, " -160 282 320 200");
        d.pixels(&[(0, 100, [0; 3]), (80, 352, CONTENT), (170, 352, [0; 3])]);
        d.release_move(" -160 282 320 200");
        assert!(!d.pair.apps[0].tiled);
    });
}

#[test]
#[ignore = "requires private River, grim and wtype"]
fn fullscreen_covers_the_bar_then_restores_the_frame_and_placement() {
    for mode in [Mode::ServerSide, Mode::ClientSide] {
        with_river(|session| {
            let _panel = start_panel(session);
            let _keyboard = super::keep_keyboard(session);
            let mut d = Driver::new(session);
            d.pair.open(&d.queue.handle(), mode);
            let server = mode == Mode::ServerSide;
            let (y, normal, max, right) = if server {
                (254, " 529 296 320 200", " 4 36 1272 636", " 644 36 632 636")
            } else {
                (238, " 529 280 320 200", " 0 0 1280 676", " 640 0 640 676")
            };
            d.frame(0, &format!(" 480 {y} 320 200"));
            d.drag(
                (640, if server { y - 18 } else { y + 18 }),
                (49, 42),
                "move",
                normal,
            );
            let app = d.pair.apps[0].toplevel.clone();
            let shortcut = |key| {
                session.run(
                    "wtype",
                    &["-s", "150", "-M", "logo", "-k", key, "-m", "logo"],
                )
            };
            for (key, before) in [("", normal), ("Up", max), ("Right", right)] {
                if !key.is_empty() {
                    let mark = session.read("wm").len();
                    shortcut(key);
                    d.frame(mark, before);
                }
                app.set_fullscreen(None);
                d.until("fullscreen and focused", |p| {
                    let a = &p.apps[0];
                    a.fullscreen && a.active && (a.width, a.height) == (1280, 720)
                });
                d.pixels(&[
                    (0, 0, CONTENT),
                    (640, 18, CONTENT),
                    (500, 687, CONTENT),
                    (1279, 719, CONTENT),
                ]);
                app.set_fullscreen(None);
                d.queue.roundtrip(&mut d.pair).unwrap();
                let mark = session.read("wm").len();
                app.unset_fullscreen();
                if key.is_empty() && !server {
                    d.queue.flush().unwrap();
                    std::thread::sleep(std::time::Duration::from_millis(250));
                }
                d.frame(mark, before);
                let a = &d.pair.apps[0];
                assert!(a.active && !a.fullscreen);
                assert_eq!(a.maximized, key == "Up");
                assert_eq!(a.tiled, key == "Right");
                let title_y = if key.is_empty() {
                    if server { 278 } else { 298 }
                } else {
                    18
                };
                d.pixels(&[
                    (
                        if key.is_empty() { 640 } else { 750 },
                        title_y,
                        if server { [26; 3] } else { HEADER },
                    ),
                    (500, 687, [26; 3]),
                ]);
                if !key.is_empty() {
                    let mark = session.read("wm").len();
                    shortcut("Down");
                    d.frame(mark, normal);
                }
            }
        });
    }
}

#[test]
#[ignore = "requires private River, grim and wtype"]
fn fullscreen_at_start_can_be_escaped_and_cannot_hide_a_dialog() {
    with_river(|session| {
        let _panel = start_panel(session);
        let _keyboard = super::keep_keyboard(session);
        let mut d = Driver::new(session);
        let qh = d.queue.handle();
        d.pair
            .open_with(&qh, Mode::ClientSide, |app| app.set_fullscreen(None));
        d.until("started fullscreen", |p| {
            p.apps[0].fullscreen && p.apps[0].active
        });
        d.pixels(&[(640, 698, CONTENT)]);
        let app = d.pair.apps[0].toplevel.clone();
        let mark = session.read("wm").len();
        session.run(
            "wtype",
            &["-s", "150", "-M", "logo", "-k", "Down", "-m", "logo"],
        );
        d.frame(mark, " 160 84 960 507");
        assert!(!d.pair.apps[0].fullscreen && d.pair.apps[0].active);
        app.set_fullscreen(None);
        d.until("fullscreen again", |p| p.apps[0].fullscreen);
        d.pair
            .open_with(&qh, Mode::ServerSide, |child| child.set_parent(Some(&app)));
        d.until("focused dialog", |p| {
            p.apps[1].active && !p.apps[0].fullscreen
        });
        d.pixels(&[(640, 236, [26; 3]), (500, 687, [26; 3])]);
        // Force a second manage sequence after the background request.
        let mark = session.read("wm").len();
        app.set_fullscreen(None);
        d.pair.apps[1].toplevel.set_maximized();
        d.frame(mark, " 4 36 1272 636");
        assert!(!d.pair.apps[0].fullscreen && d.pair.apps[1].active);
        d.pixels(&[(640, 18, [26; 3]), (500, 687, [26; 3])]);
    });
}

#[test]
#[ignore = "requires private River, wlr-randr, grim and wtype"]
fn fullscreen_tracks_scale_and_returns_to_the_new_half() {
    with_river(|session| {
        let _panel = start_panel(session);
        let _keyboard = super::keep_keyboard(session);
        let mut d = Driver::new(session);
        d.pair.open(&d.queue.handle(), Mode::ServerSide);
        d.frame(0, " 480 254 320 200");
        let shortcut = |key| {
            session.run(
                "wtype",
                &["-s", "150", "-M", "logo", "-k", key, "-m", "logo"],
            )
        };
        shortcut("Right");
        d.frame(0, " 644 36 632 636");
        let app = d.pair.apps[0].toplevel.clone();
        app.set_fullscreen(None);
        d.until("fullscreen", |p| p.apps[0].fullscreen);
        let mut change = session.start(
            session
                .cmd("wlr-randr")
                .args(["--output", "HEADLESS-1", "--scale", "1.25"]),
            "scale",
        );
        d.until("scale applied", |_| {
            change.0.try_wait().unwrap().is_some_and(|s| s.success())
        });
        d.until("fullscreen resized", |p| {
            let a = &p.apps[0];
            a.active && a.fullscreen && (a.width, a.height) == (1024, 576)
        });
        d.scale = 1.25;
        d.pixels(&[(8, 8, CONTENT), (500, 555, CONTENT)]);
        let mark = session.read("wm").len();
        app.unset_fullscreen();
        d.frame(mark, " 516 36 504 492");
        assert!(d.pair.apps[0].tiled);
        d.pixels(&[(640, 18, [26; 3]), (500, 543, [26; 3])]);
        shortcut("Down");
        d.frame(mark, " 480 254 320 200");
    });
}

#[test]
#[ignore = "requires private River and wtype"]
fn selecting_a_document_keeps_its_child_above_it_and_unrelated_windows_in_order() {
    with_river(|session| {
        let _panel = start_panel(session);
        let _keyboard = super::keep_keyboard(session);
        let mut d = Driver::new(session);
        let qh = d.queue.handle();
        d.pair.open(&qh, Mode::ClientSide);
        d.frame(0, " 480 238 320 200");
        d.drag((640, 256), (-160, 0), "move", " 320 238 320 200");
        let owner = d.pair.apps[0].toplevel.clone();
        d.pair.open_with(&qh, Mode::ClientSide, |child| {
            child.set_parent(Some(&owner))
        });
        d.until("active child", |p| p.apps[1].active);
        // It opened on its owner. Uncover that one.
        d.drag((480, 256), (160, 0), "move", " 480 238 320 200");
        for index in 2..=3 {
            d.pair.open(&qh, Mode::ClientSide);
            d.until("unrelated task", |p| p.apps[index].active);
            d.drag((640, 256), (120, 0), "move", " 600 238 320 200");
        }
        // Direct clicks still work on nonmodal owners. Hit-test without
        // clicking again, both over the owner and over the unrelated tasks.
        d.click(400, 340);
        d.until("owner focused", |p| p.apps[0].active);
        for (x, index) in [(550, 1), (700, 1), (860, 3)] {
            d.point(x, 340);
            d.until(&format!("top window at {x} is {index}"), |p| {
                p.over == Some(index)
            });
        }
        d.click(700, 340);
        d.until("child still usable", |p| p.apps[1].active);
        d.point(620, 340);
        d.until("child above owner", |p| p.over == Some(1));

        // Unmapping the owner must leave the surviving child selectable.
        let old = session.read("wm").len();
        let parent = &d.pair.apps[0].surface;
        parent.attach(None, 0, 0);
        parent.commit();
        d.trace(old, "window closed");
        d.click(860, 340);
        d.until("switched away", |p| p.apps[3].active);
        d.click(530, 340);
        d.until("orphan still usable", |p| p.apps[1].active);
        d.point(700, 340);
        d.until("orphan raised", |p| p.over == Some(1));
    });
}
