// SPDX-License-Identifier: GPL-3.0-or-later
//! Last resort when the authentication client has stalled. Request a real
//! compositor lock, never an overlay. No authentication or unlock path here.
use std::{io, os::fd::AsFd, path::Path};
use tokio::net::UnixStream;
use wayland_client::{
    Connection, Dispatch, QueueHandle, delegate_noop,
    protocol::{
        wl_buffer::WlBuffer, wl_callback::WlCallback, wl_compositor::WlCompositor,
        wl_output::WlOutput, wl_registry, wl_surface::WlSurface,
    },
};
use wayland_protocols::ext::session_lock::v1::client::{
    ext_session_lock_manager_v1::ExtSessionLockManagerV1 as Manager,
    ext_session_lock_surface_v1::{self as lock_surface, ExtSessionLockSurfaceV1 as LockSurface},
    ext_session_lock_v1::{self, ExtSessionLockV1},
};
use wayland_protocols::wp::{
    single_pixel_buffer::v1::client::wp_single_pixel_buffer_manager_v1::WpSinglePixelBufferManagerV1 as Pixels,
    viewporter::client::{
        wp_viewport::WpViewport as Viewport, wp_viewporter::WpViewporter as Viewporter,
    },
};

#[derive(Default)]
struct Cover {
    manager: Option<Manager>,
    compositor: Option<WlCompositor>,
    viewporter: Option<Viewporter>,
    pixels: Option<Pixels>,
    outputs: Vec<(u32, WlOutput)>,
    lock: Option<ExtSessionLockV1>,
    result: Option<bool>,
}

pub async fn lock(path: &Path) -> io::Result<()> {
    let socket = UnixStream::connect(path).await?;
    let conn = Connection::from_socket(socket.as_fd().try_clone_to_owned()?.into())
        .map_err(io::Error::other)?;
    let mut queue = conn.new_event_queue();
    let mut cover = Cover::default();
    conn.display().get_registry(&queue.handle(), ());
    conn.display().sync(&queue.handle(), ());
    while cover.result.is_none() {
        crate::idle::dispatch(&socket, &mut queue, &mut cover).await?;
    }
    if cover.result != Some(true) {
        return Err(io::Error::other("emergency session lock unavailable"));
    }
    // Disconnect without unlocking. River retains the lock, blanks all
    // outputs and permits a new swaylock to take over authentication.
    Ok(())
}

delegate_noop!(Cover: ignore Manager);
delegate_noop!(Cover: ignore WlCompositor);
delegate_noop!(Cover: ignore WlOutput);
delegate_noop!(Cover: ignore Pixels);
delegate_noop!(Cover: ignore Viewporter);
delegate_noop!(Cover: ignore Viewport);
delegate_noop!(Cover: ignore WlSurface);
delegate_noop!(Cover: ignore WlBuffer);

struct Blank {
    surface: WlSurface,
    viewport: Viewport,
    buffer: WlBuffer,
}

impl Cover {
    // River may wait indefinitely for a blank frame on an idle output
    // without a surface. Damage every output, even one with no windows.
    fn blank(&self, output: &WlOutput, qh: &QueueHandle<Self>) {
        if let (Some(lock), Some(compositor), Some(pixels), Some(viewporter)) =
            (&self.lock, &self.compositor, &self.pixels, &self.viewporter)
        {
            let surface = compositor.create_surface(qh, ());
            let viewport = viewporter.get_viewport(&surface, qh, ());
            let buffer = pixels.create_u32_rgba_buffer(0, 0, 0, u32::MAX, qh, ());
            lock.get_lock_surface(
                &surface,
                output,
                qh,
                Blank {
                    surface: surface.clone(),
                    viewport,
                    buffer,
                },
            );
        }
    }
}

impl Dispatch<LockSurface, Blank> for Cover {
    fn event(
        state: &mut Self,
        lock: &LockSurface,
        event: lock_surface::Event,
        blank: &Blank,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let lock_surface::Event::Configure {
            serial,
            width,
            height,
        } = event
        {
            if width == 0 || height == 0 || width > i32::MAX as u32 || height > i32::MAX as u32 {
                state.result = Some(false);
                return;
            }
            lock.ack_configure(serial);
            blank.viewport.set_destination(width as i32, height as i32);
            blank.surface.attach(Some(&blank.buffer), 0, 0);
            blank.surface.damage(0, 0, i32::MAX, i32::MAX);
            blank.surface.commit();
        }
    }
}

impl Dispatch<wl_registry::WlRegistry, ()> for Cover {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        match event {
            wl_registry::Event::Global {
                name, interface, ..
            } => match interface.as_str() {
                "ext_session_lock_manager_v1" => {
                    state.manager = Some(registry.bind(name, 1, qh, ()))
                }
                "wl_compositor" => state.compositor = Some(registry.bind(name, 1, qh, ())),
                "wp_single_pixel_buffer_manager_v1" => {
                    state.pixels = Some(registry.bind(name, 1, qh, ()))
                }
                "wp_viewporter" => state.viewporter = Some(registry.bind(name, 1, qh, ())),
                "wl_output" => {
                    let output = registry.bind(name, 1, qh, ());
                    state.blank(&output, qh);
                    state.outputs.push((name, output));
                }
                _ => {}
            },
            wl_registry::Event::GlobalRemove { name } => state.outputs.retain(|(n, _)| *n != name),
            _ => {}
        }
    }
}

impl Dispatch<WlCallback, ()> for Cover {
    fn event(
        state: &mut Self,
        _: &WlCallback,
        _: wayland_client::protocol::wl_callback::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let Some(manager) = &state.manager {
            state.lock = Some(manager.lock(qh, ()));
            for (_, output) in &state.outputs {
                state.blank(output, qh);
            }
        } else {
            state.result = Some(false);
        }
    }
}

impl Dispatch<ExtSessionLockV1, ()> for Cover {
    fn event(
        state: &mut Self,
        _: &ExtSessionLockV1,
        event: ext_session_lock_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        state.result = Some(matches!(event, ext_session_lock_v1::Event::Locked));
    }
}
