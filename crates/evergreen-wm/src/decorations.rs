// SPDX-License-Identifier: GPL-3.0-or-later
//! The manager owns the decoration surfaces on its River connection.
//! Frame strips surround the client. A snapped client's inner edge can have
//! a noninteractive backing strip below it.
mod buttons;
mod input;
mod paint;
mod preview;
pub use preview::Preview;

use crate::{
    Client, Manager, Rect, State, Window, river_decoration_v1::RiverDecorationV1 as Role,
    river_window_v1::DecorationHint,
};
use buttons::{Button, Slots};
use evergreen_state::layout::Placement;
pub use input::FrameInput;
use paint::{Image, Painter, Style};
use std::{io, os::fd::AsFd, sync::Arc};
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle, delegate_noop,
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

pub(crate) const HEIGHT: i32 = 36;
const EDGE: i32 = 4;

// A strip can reattach to its immutable pool after it was too narrow to map.
struct Texture {
    pool: WlShmPool,
    width: i32,
    height: i32,
}

impl Texture {
    fn new(shm: &WlShm, qh: &QueueHandle<State>, image: Image) -> Self {
        let Image {
            file,
            width,
            height,
        } = image;
        let pool = shm.create_pool(file.as_fd(), width * height * 4, qh, ());
        Self {
            pool,
            width,
            height,
        }
    }
}

impl Drop for Texture {
    fn drop(&mut self) {
        self.pool.destroy();
    }
}

pub struct Resources {
    manager: Manager,
    compositor: WlCompositor,
    shm: WlShm,
    viewporter: Option<Viewporter>,
    scales: Option<Scales>,
    cursors: Option<Cursors>,
    registry: wayland_client::protocol::wl_registry::WlRegistry,
    solid: Texture,
    active: Texture,
    sprites: Vec<Texture>,
    painter: Painter,
    pub(super) qh: QueueHandle<State>,
}

impl Resources {
    pub fn new(
        globals: &GlobalList,
        qh: &QueueHandle<State>,
        manager: Manager,
        connection: &Connection,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let shm = globals.bind(qh, 1..=1, ())?;
        let solid = |tone| -> io::Result<Texture> {
            let image = Image::new(&paint::argb8888([tone; 3]), 1, 1)?;
            Ok(Texture::new(&shm, qh, image))
        };
        Ok(Self {
            compositor: globals.bind(qh, 1..=6, ())?,
            viewporter: globals.bind(qh, 1..=1, ()).ok(),
            scales: globals.bind(qh, 1..=1, ()).ok(),
            cursors: globals.bind(qh, 1..=1, ()).ok(),
            registry: globals.registry().clone(),
            solid: solid(38)?,
            active: solid(26)?,
            sprites: buttons::SCALES
                .into_iter()
                .map(|units| Ok(Texture::new(&shm, qh, buttons::sprites(units)?)))
                .collect::<io::Result<_>>()?,
            shm,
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
                .find(|f| f.gap.surface == surface)
            {
                frame.busy = false;
                frame.ready = Some((style, result));
            }
        }
    }
}

pub(super) struct Strip {
    surface: Surface,
    role: Role,
    viewport: Viewport,
    rect: Option<Rect>,
    source: (f64, f64),
    attached: Option<WlShmPool>,
}

impl Strip {
    fn new(window: &Window, res: &Resources, viewporter: &Viewporter, below: bool) -> Self {
        let surface = res.compositor.create_surface(&res.qh, ());
        let role = if below {
            let empty = res.compositor.create_region(&res.qh, ());
            surface.set_input_region(Some(&empty));
            empty.destroy();
            window.get_decoration_below(&surface, &res.qh, ())
        } else {
            window.get_decoration_above(&surface, &res.qh, ())
        };
        Self {
            role,
            viewport: viewporter.get_viewport(&surface, &res.qh, ()),
            surface,
            rect: None,
            source: (0., 0.),
            attached: None,
        }
    }

    fn solid(&mut self, res: &Resources, rect: Rect) {
        self.commit(res, rect, &res.solid, (0., 1.));
    }

    fn commit(&mut self, res: &Resources, rect: Rect, image: &Texture, source: (f64, f64)) {
        if rect.width == 0 {
            // A narrow window can leave no room for a label or spacer.
            if self.rect.take().is_some() {
                self.attached = None;
                self.surface.attach(None, 0, 0);
                self.role.sync_next_commit();
                self.surface.commit();
            }
            return;
        }
        let attach = self.attached.as_ref() != Some(&image.pool);
        if self.rect == Some(rect) && self.source == source && !attach {
            return;
        }
        self.role.set_offset(rect.x, rect.y);
        self.viewport
            .set_source(source.0, 0., source.1, image.height as f64);
        self.viewport.set_destination(rect.width, rect.height);
        let buffer = attach.then(|| {
            let buffer = image.pool.create_buffer(
                0,
                image.width,
                image.height,
                image.width * 4,
                wl_shm::Format::Argb8888,
                &res.qh,
                (),
            );
            self.surface.attach(Some(&buffer), 0, 0);
            self.attached = Some(image.pool.clone());
            buffer
        });
        self.surface.damage(0, 0, rect.width, rect.height);
        self.role.sync_next_commit();
        self.surface.commit();
        // The backing data stays immutable after destroying the proxy.
        if let Some(buffer) = buffer {
            buffer.destroy();
        }
        self.rect = Some(rect);
        self.source = source;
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
    label: Strip,
    gap: Strip,
    buttons: [Strip; 3],
    slots: Slots,
    left: Strip,
    right: Strip,
    bottom: Strip,
    fractional: Option<Scale>,
    scale: u32,
    current: Option<(Style, Option<Texture>)>,
    busy: bool,
    ready: Option<(Style, io::Result<Image>)>,
}

fn title_rect(x: i32, width: i32) -> Rect {
    Rect {
        x: x - EDGE,
        y: -HEIGHT,
        width,
        height: HEIGHT,
    }
}

impl Frame {
    fn new(window: &Window, res: &Resources, viewporter: &Viewporter) -> Self {
        let strip = || Strip::new(window, res, viewporter, false);
        let gap = strip();
        let fractional = res
            .scales
            .as_ref()
            .map(|m| m.get_fractional_scale(&gap.surface, &res.qh, ()));
        Self {
            label: strip(),
            gap,
            buttons: std::array::from_fn(|_| strip()),
            slots: [None; 3],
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
        slots: Slots,
        feedback: Option<(Button, buttons::State)>,
    ) -> bool {
        let w = rect.width.saturating_add(EDGE * 2);
        let style = Style {
            title,
            scale: self.scale,
            active,
        };
        let mut repaint = false;
        if let Some((key, result)) = self.ready.take()
            && key == style
        {
            let image = result
                .inspect_err(|err| eprintln!("Could not paint a window title bar ({err})"))
                .ok()
                .map(|image| Texture::new(&res.shm, &res.qh, image));
            repaint = image.is_some();
            self.current = Some((key, image));
        }
        if self.current.as_ref().is_none_or(|(key, _)| *key != style) && !self.busy {
            self.busy = res
                .painter
                .jobs
                .try_send((self.gap.surface.clone(), style))
                .is_ok();
        }
        self.slots = slots;
        let sheet = res
            .sprites
            .iter()
            .min_by_key(|image| {
                (image.height * 120).abs_diff(HEIGHT * self.scale.clamp(60, 480) as i32)
            })
            .unwrap();
        let mut left = w;
        for (strip, slot) in self.buttons.iter_mut().zip(slots) {
            if let Some(button) = slot {
                left -= HEIGHT;
                let state = match feedback {
                    Some((hit, state)) if hit == button => state,
                    _ if active => buttons::State::Active,
                    _ => buttons::State::Inactive,
                };
                let origin = button.offset(state, sheet.height);
                strip.commit(
                    res,
                    title_rect(left, HEIGHT),
                    sheet,
                    (origin.into(), sheet.height.into()),
                );
            } else {
                strip.solid(res, title_rect(0, 0));
            }
        }
        self.render_title(res, rect.x.saturating_sub(EDGE), left);
        self.left.solid(
            res,
            Rect {
                x: -EDGE,
                y: 0,
                width: EDGE,
                height: rect.height,
            },
        );
        self.right.solid(
            res,
            Rect {
                x: rect.width,
                y: 0,
                width: EDGE,
                height: rect.height,
            },
        );
        self.bottom.solid(
            res,
            Rect {
                x: -EDGE,
                y: rect.height,
                width: w,
                height: EDGE,
            },
        );
        repaint
    }

    fn render_title(&mut self, res: &Resources, x: i32, left: i32) {
        // Keep the previous label at its own scale until the painter catches up.
        // Only the solid gap stretches. It also tracks the preferred scale.
        let Some((style, Some(image))) = &self.current else {
            self.label.solid(res, title_rect(0, 0));
            self.gap.solid(res, title_rect(0, left));
            return;
        };
        let factor = f64::from(style.factor());
        let capacity = (f64::from(image.width) / factor).floor() as i32;
        // Avoid slivers of letters in the grab area of a tiny utility.
        let label = if left >= 60 {
            capacity.min(left - 12)
        } else {
            0
        };
        // Fractional outputs round the two edges separately. Rounding
        // just the width can resample the entire label by one pixel.
        let start = f64::from(x);
        let pixels = ((start + f64::from(label)) * factor).round() - (start * factor).round();
        self.label.commit(
            res,
            title_rect(0, label),
            image,
            (0., pixels.max(1.).min(f64::from(image.width))),
        );
        let background = if style.active {
            &res.active
        } else {
            &res.solid
        };
        self.gap
            .commit(res, title_rect(label, left - label), background, (0., 1.));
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

pub(super) fn placement_content(area: Rect, framed: bool) -> Option<Rect> {
    if !framed {
        return (area.width > 0 && area.height > 0).then_some(area);
    }
    // The one-pixel fallback used for floating windows cannot fit here.
    (area.width > 2 * EDGE && area.height > HEIGHT + EDGE).then(|| inset(area))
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
    // A tiled client's shadow can otherwise darken its neighbor.
    pub fn render_join(&mut self, res: &Resources, rect: Rect) {
        let snapped = matches!(self.frame.placement(), Placement::Left | Placement::Right);
        let clip = (snapped && self.chrome.is_none()).then_some((rect.width, rect.height));
        if self.clip != clip && self.window.version() >= 3 {
            let (w, h) = clip.unwrap_or_default();
            self.window.set_content_clip_box(0, 0, w, h);
            self.clip = clip;
        }
        // Fractional scaling can leave the first column of client content
        // translucent. Back only the inner edge, without covering any pixels
        // the client actually draws or adding an input surface over it.
        if let Some((width, height)) = clip
            && let Some(viewporter) = &res.viewporter
        {
            let strip = self
                .join
                .get_or_insert_with(|| Strip::new(&self.window, res, viewporter, true));
            let x = if self.frame.placement() == Placement::Left {
                width - 1
            } else {
                0
            };
            strip.solid(
                res,
                Rect {
                    x,
                    y: 0,
                    width: 1,
                    height,
                },
            );
        } else {
            self.join = None;
        }
    }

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
delegate_noop!(State: ignore wayland_client::protocol::wl_region::WlRegion);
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
