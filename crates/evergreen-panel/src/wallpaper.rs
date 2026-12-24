// SPDX-License-Identifier: GPL-3.0-or-later
//! The desktop behind the windows. One immutable pixel store backs every
//! output. Panel redraws and pointer motion never repaint it. A panel without a
//! session shows no picture, but still catches clicks beside an open menu.
use calloop::{EventLoop, channel};
use calloop_wayland_source::WaylandSource;
use iced::{
    futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded},
    window::Id,
};
use rustix::fs::{MemfdFlags, memfd_create};
use std::{collections::HashMap, error::Error, fs::File, io::Write, os::fd::AsFd};
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle, WEnum, delegate_noop,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{
        wl_buffer::WlBuffer,
        wl_compositor::WlCompositor,
        wl_output::WlOutput,
        wl_pointer::{self, WlPointer},
        wl_region::WlRegion,
        wl_registry,
        wl_seat::{self, WlSeat},
        wl_shm::{Format, WlShm},
        wl_shm_pool::WlShmPool,
        wl_surface::WlSurface,
    },
};
use wayland_protocols::wp::{
    cursor_shape::v1::client::{
        wp_cursor_shape_device_v1::{Shape, WpCursorShapeDeviceV1 as CursorDevice},
        wp_cursor_shape_manager_v1::WpCursorShapeManagerV1 as Cursors,
    },
    viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter},
};
use wayland_protocols_wlr::layer_shell::v1::client::{
    zwlr_layer_shell_v1::{Layer, ZwlrLayerShellV1},
    zwlr_layer_surface_v1::{self as layer, Anchor, ZwlrLayerSurfaceV1},
};

pub use evergreen_settings::Wallpaper;

enum Change {
    Picture(Wallpaper),
    Catch(Option<Id>),
}

pub struct Background {
    selected: Option<Wallpaper>,
    catching: Option<Id>,
    changes: channel::Sender<Change>,
}

impl Background {
    /// Also returns the menus that clicks on the desktop ask to close.
    pub fn new(selected: Option<Wallpaper>) -> Option<(Self, UnboundedReceiver<Id>)> {
        let (changes, rx) = channel::channel();
        let (outside, clicks) = unbounded();
        std::thread::Builder::new()
            .name("wallpaper".into())
            .spawn(move || {
                if let Err(error) = run(selected, rx, outside) {
                    eprintln!("evergreen-panel: wallpaper unavailable: {error}");
                }
            })
            .map_err(|error| eprintln!("evergreen-panel: starting wallpaper: {error}"))
            .ok()?;
        let background = Self {
            selected,
            catching: None,
            changes,
        };
        Some((background, clicks))
    }

    pub fn show(&mut self, next: Wallpaper) {
        if self.selected.is_some_and(|last| last != next)
            && self.changes.send(Change::Picture(next)).is_ok()
        {
            self.selected = Some(next);
        }
    }

    /// Take the clicks beside the windows while this menu is open. Without a
    /// client there, nothing else would tell that the user clicked away.
    pub fn catch(&mut self, menu: Option<Id>) {
        if menu != self.catching && self.changes.send(Change::Catch(menu)).is_ok() {
            self.catching = menu;
        }
    }
}

struct Picture {
    pool: WlShmPool,
    format: Format,
    width: i32,
    height: i32,
}

impl Picture {
    fn load(
        wallpaper: Wallpaper,
        shm: &WlShm,
        qh: &QueueHandle<State>,
    ) -> Result<Self, Box<dyn Error>> {
        let mut pixels = wallpaper.decode()?.into_rgba8();
        let (width, height) = pixels.dimensions();
        for pixel in pixels.pixels_mut() {
            let [r, g, b, a] = pixel.0;
            pixel.0 = u32::from_be_bytes([a, r, g, b]).to_ne_bytes();
        }
        let size = (width.try_into()?, height.try_into()?);
        Self::store(&pixels, size, Format::Xrgb8888, shm, qh)
    }

    /// A single transparent pixel.
    fn nothing(shm: &WlShm, qh: &QueueHandle<State>) -> Result<Self, Box<dyn Error>> {
        Self::store(&[0; 4], (1, 1), Format::Argb8888, shm, qh)
    }

    fn store(
        pixels: &[u8],
        (width, height): (i32, i32),
        format: Format,
        shm: &WlShm,
        qh: &QueueHandle<State>,
    ) -> Result<Self, Box<dyn Error>> {
        let mut file = File::from(memfd_create("evergreen-wallpaper", MemfdFlags::CLOEXEC)?);
        file.write_all(pixels)?;
        let pool = shm.create_pool(file.as_fd(), pixels.len().try_into()?, qh, ());
        Ok(Self {
            pool,
            format,
            width,
            height,
        })
    }
}

impl Drop for Picture {
    fn drop(&mut self) {
        self.pool.destroy();
    }
}

// Center the largest rectangle with the output's aspect ratio. The compositor
// samples the original pixels even at fractional scales and on rotated outputs.
fn crop((w, h): (i32, i32), (dest_w, dest_h): (i32, i32)) -> (f64, f64, f64, f64) {
    let (w, h) = (f64::from(w), f64::from(h));
    let aspect = f64::from(dest_w) / f64::from(dest_h);
    let width = w.min(h * aspect);
    let height = h.min(w / aspect);
    ((w - width) / 2., (h - height) / 2., width, height)
}

struct Screen {
    output: WlOutput,
    surface: WlSurface,
    layer: ZwlrLayerSurfaceV1,
    viewport: WpViewport,
    size: Option<(i32, i32)>,
}

impl Screen {
    fn paint(&self, picture: &Picture, qh: &QueueHandle<State>) {
        let Some(size) = self.size else { return };
        let (w, h) = (picture.width, picture.height);
        let (x, y, width, height) = crop((w, h), size);
        self.viewport.set_source(x, y, width, height);
        self.viewport.set_destination(size.0, size.1);
        let buffer = picture
            .pool
            .create_buffer(0, w, h, w * 4, picture.format, qh, ());
        self.surface.attach(Some(&buffer), 0, 0);
        self.surface.damage(0, 0, size.0, size.1);
        self.surface.commit();
        // Immutable storage remains valid for the compositor after commit.
        buffer.destroy();
    }

    /// The region applies with the next commit.
    fn catch(&self, catching: bool, compositor: &WlCompositor, qh: &QueueHandle<State>) {
        if catching {
            self.surface.set_input_region(None);
        } else {
            let empty = compositor.create_region(qh, ());
            self.surface.set_input_region(Some(&empty));
            empty.destroy();
        }
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        self.layer.destroy();
        self.viewport.destroy();
        self.surface.destroy();
        self.output.release();
    }
}

struct Pointer {
    pointer: WlPointer,
    cursor: Option<CursorDevice>,
}

impl Drop for Pointer {
    fn drop(&mut self) {
        if let Some(cursor) = &self.cursor {
            cursor.destroy();
        }
        self.pointer.release();
    }
}

struct State {
    compositor: WlCompositor,
    shell: ZwlrLayerShellV1,
    viewporter: WpViewporter,
    cursors: Option<Cursors>,
    screens: HashMap<u32, Screen>,
    pointers: HashMap<WlSeat, Pointer>,
    picture: Picture,
    catching: Option<Id>,
    outside: UnboundedSender<Id>,
}

impl State {
    fn bind(
        &mut self,
        registry: &wl_registry::WlRegistry,
        name: u32,
        interface: &str,
        version: u32,
        qh: &QueueHandle<Self>,
    ) {
        if interface == WlOutput::interface().name && version >= 3 {
            self.add(registry, name, qh);
        } else if interface == WlSeat::interface().name && version >= 3 {
            registry.bind::<WlSeat, _, _>(name, 3, qh, ());
        }
    }

    fn add(&mut self, registry: &wl_registry::WlRegistry, name: u32, qh: &QueueHandle<Self>) {
        let output = registry.bind(name, 3, qh, ());
        let surface = self.compositor.create_surface(qh, ());
        let viewport = self.viewporter.get_viewport(&surface, qh, ());
        let layer = self.shell.get_layer_surface(
            &surface,
            Some(&output),
            // Below the windows, so they still get their own clicks.
            Layer::Bottom,
            "evergreen-wallpaper".into(),
            qh,
            name,
        );
        layer.set_anchor(Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right);
        layer.set_exclusive_zone(-1);
        let screen = Screen {
            output,
            surface,
            viewport,
            layer,
            size: None,
        };
        screen.catch(self.catching.is_some(), &self.compositor, qh);
        screen.surface.commit();
        self.screens.insert(name, screen);
    }
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        match event {
            wl_registry::Event::Global {
                name,
                interface,
                version,
            } => state.bind(registry, name, &interface, version, qh),
            wl_registry::Event::GlobalRemove { name } => {
                state.screens.remove(&name);
            }
            _ => (),
        }
    }
}

impl Dispatch<ZwlrLayerSurfaceV1, u32> for State {
    fn event(
        state: &mut Self,
        layer: &ZwlrLayerSurfaceV1,
        event: layer::Event,
        name: &u32,
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        let Some(screen) = state.screens.get_mut(name) else {
            return;
        };
        match event {
            layer::Event::Configure {
                serial,
                width,
                height,
            } => {
                layer.ack_configure(serial);
                if width > 0 && height > 0 {
                    screen.size = Some((width as i32, height as i32));
                    screen.paint(&state.picture, qh);
                }
            }
            layer::Event::Closed => {
                state.screens.remove(name);
            }
            _ => (),
        }
    }
}

impl Dispatch<WlSeat, ()> for State {
    fn event(
        state: &mut Self,
        seat: &WlSeat,
        event: wl_seat::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        let wl_seat::Event::Capabilities {
            capabilities: WEnum::Value(capabilities),
        } = event
        else {
            return;
        };
        if !capabilities.contains(wl_seat::Capability::Pointer) {
            state.pointers.remove(seat);
        } else if !state.pointers.contains_key(seat) {
            let pointer = seat.get_pointer(qh, ());
            let cursors = state.cursors.as_ref();
            let cursor = cursors.map(|cursors| cursors.get_pointer(&pointer, qh, ()));
            state
                .pointers
                .insert(seat.clone(), Pointer { pointer, cursor });
        }
    }
}

impl Dispatch<WlPointer, ()> for State {
    fn event(
        state: &mut Self,
        pointer: &WlPointer,
        event: wl_pointer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_pointer::Event::Enter { serial, .. } => {
                let mut pointers = state.pointers.values();
                if let Some(Pointer {
                    cursor: Some(cursor),
                    ..
                }) = pointers.find(|entry| entry.pointer == *pointer)
                {
                    cursor.set_shape(serial, Shape::Default);
                }
            }
            wl_pointer::Event::Button {
                state: WEnum::Value(wl_pointer::ButtonState::Pressed),
                ..
            } => {
                if let Some(menu) = state.catching {
                    let _ = state.outside.unbounded_send(menu);
                }
            }
            _ => (),
        }
    }
}

delegate_noop!(State: ignore WlCompositor);
delegate_noop!(State: ignore WlSurface);
delegate_noop!(State: ignore WlRegion);
delegate_noop!(State: ignore WlOutput);
delegate_noop!(State: ignore WlBuffer);
delegate_noop!(State: ignore WlShm);
delegate_noop!(State: ignore WlShmPool);
delegate_noop!(State: ignore WpViewporter);
delegate_noop!(State: ignore WpViewport);
delegate_noop!(State: ignore ZwlrLayerShellV1);
delegate_noop!(State: ignore Cursors);
delegate_noop!(State: ignore CursorDevice);

fn run(
    first: Option<Wallpaper>,
    rx: channel::Channel<Change>,
    outside: UnboundedSender<Id>,
) -> Result<(), Box<dyn Error>> {
    let conn = Connection::connect_to_env()?;
    let (globals, queue) = registry_queue_init::<State>(&conn)?;
    let qh = queue.handle();
    let shm = globals.bind(&qh, 1..=1, ())?;
    let mut state = State {
        compositor: globals.bind(&qh, 1..=1, ())?,
        shell: globals.bind(&qh, 1..=1, ())?,
        viewporter: globals.bind(&qh, 1..=1, ())?,
        cursors: globals.bind(&qh, 1..=1, ()).ok(),
        screens: HashMap::new(),
        pointers: HashMap::new(),
        picture: match first {
            Some(first) => Picture::load(first, &shm, &qh).or_else(|error| {
                eprintln!("evergreen-panel: using default wallpaper: {error}");
                Picture::load(Wallpaper::default(), &shm, &qh)
            }),
            None => Picture::nothing(&shm, &qh),
        }?,
        catching: None,
        outside,
    };
    for global in globals.contents().clone_list() {
        state.bind(
            globals.registry(),
            global.name,
            &global.interface,
            global.version,
            &qh,
        );
    }
    let mut events = EventLoop::<State>::try_new()?;
    WaylandSource::new(conn, queue).insert(events.handle())?;
    let stop = events.get_signal();
    events
        .handle()
        .insert_source(rx, move |event, _, state| match event {
            channel::Event::Msg(Change::Picture(next)) => match Picture::load(next, &shm, &qh) {
                Ok(picture) => {
                    state.picture = picture;
                    for screen in state.screens.values() {
                        screen.paint(&state.picture, &qh);
                    }
                }
                Err(error) => eprintln!("evergreen-panel: keeping previous wallpaper: {error}"),
            },
            channel::Event::Msg(Change::Catch(menu)) => {
                state.catching = menu;
                for screen in state.screens.values() {
                    screen.catch(menu.is_some(), &state.compositor, &qh);
                    screen.surface.commit();
                }
            }
            channel::Event::Closed => stop.stop(),
        })?;
    events.run(None, &mut state, |_| {})?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cover_centres_portrait_ultrawide_and_matching_outputs() {
        let source = (1600, 900);
        assert_eq!(crop(source, (500, 900)), (550., 0., 500., 900.));
        assert_eq!(crop(source, (3200, 1000)), (0., 200., 1600., 500.));
        assert_eq!(crop(source, (1280, 720)), (0., 0., 1600., 900.));
    }
}
