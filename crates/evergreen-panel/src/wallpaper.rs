// SPDX-License-Identifier: GPL-3.0-or-later
//! Static background planes for supervised sessions. One immutable pixel store
//! backs every output. Panel redraws and pointer motion never repaint it.
use calloop::{EventLoop, channel};
use calloop_wayland_source::WaylandSource;
use rustix::fs::{MemfdFlags, memfd_create};
use std::{collections::HashMap, error::Error, fs::File, io::Write, os::fd::AsFd};
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle, delegate_noop,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{
        wl_buffer::WlBuffer,
        wl_compositor::WlCompositor,
        wl_output::WlOutput,
        wl_region::WlRegion,
        wl_registry,
        wl_shm::{Format, WlShm},
        wl_shm_pool::WlShmPool,
        wl_surface::WlSurface,
    },
};
use wayland_protocols::wp::viewporter::client::{
    wp_viewport::WpViewport, wp_viewporter::WpViewporter,
};
use wayland_protocols_wlr::layer_shell::v1::client::{
    zwlr_layer_shell_v1::{Layer, ZwlrLayerShellV1},
    zwlr_layer_surface_v1::{self as layer, Anchor, ZwlrLayerSurfaceV1},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Wallpaper {
    #[default]
    Daybreak,
    Drift,
    Canopy,
    Lagoon,
    Summit,
}

impl Wallpaper {
    fn png(self) -> &'static [u8] {
        match self {
            Self::Daybreak => include_bytes!("../wallpapers/evergreen-daybreak.png"),
            Self::Drift => include_bytes!("../wallpapers/evergreen-drift.png"),
            Self::Canopy => include_bytes!("../wallpapers/evergreen-canopy.png"),
            Self::Lagoon => include_bytes!("../wallpapers/evergreen-lagoon.png"),
            Self::Summit => include_bytes!("../wallpapers/evergreen-summit.png"),
        }
    }
}

pub struct Background {
    selected: Wallpaper,
    changes: channel::Sender<Wallpaper>,
}

impl Background {
    pub fn new(selected: Wallpaper) -> Option<Self> {
        let (changes, rx) = channel::channel();
        std::thread::Builder::new()
            .name("wallpaper".into())
            .spawn(move || {
                if let Err(error) = run(selected, rx) {
                    eprintln!("evergreen-panel: wallpaper unavailable: {error}");
                }
            })
            .map_err(|error| eprintln!("evergreen-panel: starting wallpaper: {error}"))
            .ok()?;
        Some(Self { selected, changes })
    }

    pub fn show(&mut self, next: Wallpaper) {
        if next != self.selected && self.changes.send(next).is_ok() {
            self.selected = next;
        }
    }
}

struct Picture {
    pool: WlShmPool,
    width: i32,
    height: i32,
}

impl Picture {
    fn load(
        wallpaper: Wallpaper,
        shm: &WlShm,
        qh: &QueueHandle<State>,
    ) -> Result<Self, Box<dyn Error>> {
        let mut pixels =
            image::load_from_memory_with_format(wallpaper.png(), image::ImageFormat::Png)?
                .into_rgba8();
        let (width, height) = pixels.dimensions();
        for pixel in pixels.pixels_mut() {
            let [r, g, b, a] = pixel.0;
            pixel.0 = u32::from_be_bytes([a, r, g, b]).to_ne_bytes();
        }
        let mut file = File::from(memfd_create("evergreen-wallpaper", MemfdFlags::CLOEXEC)?);
        file.write_all(&pixels)?;
        let pool = shm.create_pool(file.as_fd(), pixels.len().try_into()?, qh, ());
        Ok(Self {
            pool,
            width: width.try_into()?,
            height: height.try_into()?,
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
            .create_buffer(0, w, h, w * 4, Format::Xrgb8888, qh, ());
        self.surface.attach(Some(&buffer), 0, 0);
        self.surface.damage(0, 0, size.0, size.1);
        self.surface.commit();
        // Immutable storage remains valid for the compositor after commit.
        buffer.destroy();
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

struct State {
    compositor: WlCompositor,
    shell: ZwlrLayerShellV1,
    viewporter: WpViewporter,
    screens: HashMap<u32, Screen>,
    picture: Picture,
}

impl State {
    fn add(&mut self, registry: &wl_registry::WlRegistry, name: u32, qh: &QueueHandle<Self>) {
        let output = registry.bind(name, 3, qh, ());
        let surface = self.compositor.create_surface(qh, ());
        let empty = self.compositor.create_region(qh, ());
        surface.set_input_region(Some(&empty));
        empty.destroy();
        let viewport = self.viewporter.get_viewport(&surface, qh, ());
        let layer = self.shell.get_layer_surface(
            &surface,
            Some(&output),
            // The menu's desktop click target lives on Background and can
            // be opaque on the software renderer. Keep the picture above
            // that target but below windows. Its empty input region lets
            // clicks through regardless of the order the surfaces map.
            Layer::Bottom,
            "evergreen-wallpaper".into(),
            qh,
            name,
        );
        layer.set_anchor(Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right);
        layer.set_exclusive_zone(-1);
        surface.commit();
        self.screens.insert(
            name,
            Screen {
                output,
                surface,
                viewport,
                layer,
                size: None,
            },
        );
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
            } if interface == WlOutput::interface().name && version >= 3 => {
                state.add(registry, name, qh)
            }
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

fn run(first: Wallpaper, rx: channel::Channel<Wallpaper>) -> Result<(), Box<dyn Error>> {
    let conn = Connection::connect_to_env()?;
    let (globals, queue) = registry_queue_init::<State>(&conn)?;
    let qh = queue.handle();
    let shm = globals.bind(&qh, 1..=1, ())?;
    let mut state = State {
        compositor: globals.bind(&qh, 1..=1, ())?,
        shell: globals.bind(&qh, 1..=1, ())?,
        viewporter: globals.bind(&qh, 1..=1, ())?,
        screens: HashMap::new(),
        picture: Picture::load(first, &shm, &qh)?,
    };
    for global in globals.contents().clone_list() {
        if global.interface == WlOutput::interface().name && global.version >= 3 {
            state.add(globals.registry(), global.name, &qh);
        }
    }
    let mut events = EventLoop::<State>::try_new()?;
    WaylandSource::new(conn, queue).insert(events.handle())?;
    let stop = events.get_signal();
    events.handle().insert_source(rx, move |event, _, state| {
        let channel::Event::Msg(next) = event else {
            stop.stop();
            return;
        };
        match Picture::load(next, &shm, &qh) {
            Ok(picture) => {
                state.picture = picture;
                for screen in state.screens.values() {
                    screen.paint(&state.picture, &qh);
                }
            }
            Err(error) => eprintln!("evergreen-panel: keeping previous wallpaper: {error}"),
        }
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
