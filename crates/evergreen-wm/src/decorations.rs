// SPDX-License-Identifier: GPL-3.0-or-later
//! The manager owns all four decoration surfaces on its River connection.
//! None overlap the client. Their logical extents also define the input regions.
mod input;
mod paint;

use crate::{
    Client, Manager, Rect, State, Window, river_decoration_v1::RiverDecorationV1 as Role,
    river_window_v1::DecorationHint,
};
pub use input::FrameInput;
use paint::{Image, Painter, Style};
use std::{io, os::fd::AsFd, sync::Arc};
use wayland_client::{
    Connection, Dispatch, QueueHandle, delegate_noop,
    globals::GlobalList,
    protocol::{
        wl_buffer::WlBuffer,
        wl_compositor::WlCompositor,
        wl_shm::{self, WlShm},
        wl_shm_pool::WlShmPool,
        wl_surface::WlSurface as Surface,
    },
};
use wayland_protocols::wp::{
    cursor_shape::v1::client::wp_cursor_shape_manager_v1::WpCursorShapeManagerV1 as Cursors,
    fractional_scale::v1::client::{
        wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1 as Scales,
        wp_fractional_scale_v1::{self, WpFractionalScaleV1 as Scale},
    },
    viewporter::client::{
        wp_viewport::WpViewport as Viewport, wp_viewporter::WpViewporter as Viewporter,
    },
};

const HEIGHT: i32 = 36;
const EDGE: i32 = 4;

pub struct Resources {
    manager: Manager,
    compositor: WlCompositor,
    shm: WlShm,
    viewporter: Option<Viewporter>,
    scales: Option<Scales>,
    cursors: Option<Cursors>,
    registry: wayland_client::protocol::wl_registry::WlRegistry,
    solid: Image,
    painter: Painter,
    qh: QueueHandle<State>,
}

impl Resources {
    pub fn new(
        globals: &GlobalList,
        qh: &QueueHandle<State>,
        manager: Manager,
        connection: &Connection,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        Ok(Self {
            compositor: globals.bind(qh, 1..=6, ())?,
            shm: globals.bind(qh, 1..=1, ())?,
            viewporter: globals.bind(qh, 1..=1, ()).ok(),
            scales: globals.bind(qh, 1..=1, ()).ok(),
            cursors: globals.bind(qh, 1..=1, ()).ok(),
            registry: globals.registry().clone(),
            solid: Image::new(&paint::argb8888([38; 3]), 1, 1)?,
            painter: Painter::new(manager.clone(), connection.clone()),
            manager,
            qh: qh.clone(),
        })
    }

    pub fn receive(&self, clients: &mut [Client]) {
        for (surface, style, result) in self.painter.done.try_iter() {
            if let Some(frame) = clients
                .iter_mut()
                .filter_map(|c| c.chrome.as_mut())
                .find(|f| f.top.surface == surface)
            {
                frame.busy = false;
                frame.ready = Some((style, result));
            }
        }
    }
}

struct Strip {
    surface: Surface,
    role: Role,
    viewport: Viewport,
    rect: Option<Rect>,
}

impl Strip {
    fn new(window: &Window, res: &Resources, viewporter: &Viewporter) -> Self {
        let surface = res.compositor.create_surface(&res.qh, ());
        Self {
            role: window.get_decoration_above(&surface, &res.qh, ()),
            viewport: viewporter.get_viewport(&surface, &res.qh, ()),
            surface,
            rect: None,
        }
    }

    fn commit(&mut self, res: &Resources, rect: Rect, image: Option<&Image>) {
        if self.rect == Some(rect) && image.is_none() {
            return;
        }
        self.role.set_offset(rect.x, rect.y);
        self.viewport.set_destination(rect.width, rect.height);
        // An immutable one-pixel backing covers edges and the initial title
        // while fonts load. A resize can retain the previous title for a frame.
        let buffer = image
            .or_else(|| self.rect.is_none().then_some(&res.solid))
            .map(|image| {
                let stride = image.width * 4;
                let pool =
                    res.shm
                        .create_pool(image.file.as_fd(), stride * image.height, &res.qh, ());
                let buffer = pool.create_buffer(
                    0,
                    image.width,
                    image.height,
                    stride,
                    wl_shm::Format::Argb8888,
                    &res.qh,
                    (),
                );
                pool.destroy();
                self.surface.attach(Some(&buffer), 0, 0);
                self.surface.damage(0, 0, rect.width, rect.height);
                buffer
            });
        self.role.sync_next_commit();
        self.surface.commit();
        // The backing data stays immutable after destroying the proxy.
        if let Some(buffer) = buffer {
            buffer.destroy();
        }
        self.rect = Some(rect);
    }
}

impl Drop for Strip {
    fn drop(&mut self) {
        self.role.destroy();
        self.viewport.destroy();
        self.surface.destroy();
    }
}

pub struct Frame {
    top: Strip,
    left: Strip,
    right: Strip,
    bottom: Strip,
    fractional: Option<Scale>,
    scale: u32,
    current: Option<Style>,
    busy: bool,
    ready: Option<(Style, io::Result<Image>)>,
}

impl Frame {
    fn new(window: &Window, res: &Resources, viewporter: &Viewporter) -> Self {
        let strip = || Strip::new(window, res, viewporter);
        let top = strip();
        let fractional = res
            .scales
            .as_ref()
            .map(|m| m.get_fractional_scale(&top.surface, &res.qh, ()));
        Self {
            top,
            left: strip(),
            right: strip(),
            bottom: strip(),
            fractional,
            scale: 120,
            current: None,
            busy: false,
            ready: None,
        }
    }

    pub fn render(
        &mut self,
        res: &Resources,
        rect: Rect,
        title: Arc<str>,
        active: bool,
        hover: bool,
    ) -> bool {
        let w = rect.width.saturating_add(EDGE * 2);
        let style = Style {
            title,
            width: w,
            scale: self.scale,
            active,
            hover,
        };
        let mut image = None;
        if let Some((key, result)) = self.ready.take()
            && key == style
        {
            self.current = Some(key);
            match result {
                Ok(value) => image = Some(value),
                Err(err) => eprintln!("Could not paint a window title bar ({err})"),
            }
        }
        if self.current.as_ref() != Some(&style) && !self.busy {
            self.busy = res
                .painter
                .jobs
                .try_send((self.top.surface.clone(), style))
                .is_ok();
        }
        self.top.commit(
            res,
            Rect {
                x: -EDGE,
                y: -HEIGHT,
                width: w,
                height: HEIGHT,
            },
            image.as_ref(),
        );
        self.left.commit(
            res,
            Rect {
                x: -EDGE,
                y: 0,
                width: EDGE,
                height: rect.height,
            },
            None,
        );
        self.right.commit(
            res,
            Rect {
                x: rect.width,
                y: 0,
                width: EDGE,
                height: rect.height,
            },
            None,
        );
        self.bottom.commit(
            res,
            Rect {
                x: -EDGE,
                y: rect.height,
                width: w,
                height: EDGE,
            },
            None,
        );
        image.is_some()
    }

    pub fn scale(&self) -> u32 {
        self.scale
    }
}

impl Drop for Frame {
    fn drop(&mut self) {
        if let Some(fractional) = self.fractional.take() {
            fractional.destroy();
        }
    }
}

pub fn server_frame(hint: wayland_client::WEnum<DecorationHint>) -> bool {
    matches!(
        hint,
        wayland_client::WEnum::Value(DecorationHint::PrefersSsd | DecorationHint::NoPreference)
    )
}

fn inset(area: Rect) -> Rect {
    Rect {
        x: area.x.saturating_add(EDGE),
        y: area.y.saturating_add(HEIGHT),
        width: area.width.saturating_sub(2 * EDGE).max(1),
        height: area.height.saturating_sub(HEIGHT + EDGE).max(1),
    }
}

impl Client {
    pub fn content_area(&self, area: Rect) -> Rect {
        if self.chrome.is_some() {
            inset(area)
        } else {
            area
        }
    }

    pub fn negotiate(&mut self, res: &Resources) {
        if self.wants_frame
            && let Some(viewporter) = &res.viewporter
        {
            if self.chrome.is_none() {
                self.window.use_ssd();
                self.chrome = Some(Frame::new(&self.window, res, viewporter));
            }
        } else if self.chrome.take().is_some() {
            self.window.use_csd();
        }
    }
}

impl Dispatch<Scale, ()> for State {
    fn event(
        state: &mut Self,
        scale: &Scale,
        event: wp_fractional_scale_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wp_fractional_scale_v1::Event::PreferredScale { scale: units } = event
            && let Some(frame) = state
                .clients
                .iter_mut()
                .filter_map(|c| c.chrome.as_mut())
                .find(|frame| frame.fractional.as_ref() == Some(scale))
            && units != frame.scale
        {
            frame.scale = units;
            state.decorations.manager.manage_dirty();
        }
    }
}

delegate_noop!(State: ignore WlCompositor);
delegate_noop!(State: ignore WlShm);
delegate_noop!(State: ignore WlShmPool);
delegate_noop!(State: ignore WlBuffer);
delegate_noop!(State: ignore Surface);
delegate_noop!(State: ignore Role);
delegate_noop!(State: ignore Viewporter);
delegate_noop!(State: ignore Viewport);
delegate_noop!(State: ignore Scales);
delegate_noop!(State: ignore Cursors);

#[cfg(test)]
mod tests {
    use super::*;
    use wayland_client::WEnum::{Unknown, Value};

    #[test]
    fn only_decorate_windows_that_allow_it() {
        assert!(!server_frame(Value(DecorationHint::OnlySupportsCsd)));
        assert!(!server_frame(Value(DecorationHint::PrefersCsd)));
        assert!(!server_frame(Unknown(99)));
        assert!(server_frame(Value(DecorationHint::PrefersSsd)));
        assert!(server_frame(Value(DecorationHint::NoPreference)));
    }

    #[test]
    fn all_edges_fit_inside_an_offset_work_area() {
        let work = Rect {
            x: -800,
            y: 40,
            width: 800,
            height: 480,
        };
        let area = inset(work);
        assert_eq!(
            area,
            Rect {
                x: -796,
                y: 76,
                width: 792,
                height: 440
            }
        );
        let (x, y) = area.center(320, 200);
        let rect = Rect {
            x,
            y,
            width: 320,
            height: 200,
        };
        assert_eq!(
            rect.x - EDGE - work.x,
            work.x + work.width - (rect.x + rect.width + EDGE)
        );
        assert_eq!(
            rect.y - HEIGHT - work.y,
            work.y + work.height - (rect.y + rect.height + EDGE)
        );
        let tiny = inset(Rect {
            width: 1,
            height: 1,
            ..work
        });
        assert_eq!((tiny.width, tiny.height), (1, 1));
    }
}
