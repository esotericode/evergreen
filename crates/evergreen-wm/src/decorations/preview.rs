// SPDX-License-Identifier: GPL-3.0-or-later
//! An outline on the target output. Five non-overlapping, input-transparent
//! surfaces stretch two immutable pixels. No output-sized buffer or repaint.
use super::{Image, Resources, Surface, Texture, Viewport, Viewporter, paint, wl_shm};
use crate::{Node, Rect, State, river_shell_surface_v1::RiverShellSurfaceV1 as Shell};
use std::io;
use wayland_client::delegate_noop;

delegate_noop!(State: ignore Shell);

struct Piece {
    surface: Surface,
    shell: Shell,
    node: Node,
    viewport: Viewport,
}

impl Piece {
    fn new(res: &Resources, viewporter: &Viewporter) -> Self {
        let surface = res.compositor.create_surface(&res.qh, ());
        let region = res.compositor.create_region(&res.qh, ());
        surface.set_input_region(Some(&region));
        region.destroy();
        let shell = res.manager.get_shell_surface(&surface, &res.qh, ());
        let node = shell.get_node(&res.qh, ());
        let viewport = viewporter.get_viewport(&surface, &res.qh, ());
        Self {
            surface,
            shell,
            node,
            viewport,
        }
    }

    fn show(&self, res: &Resources, pixels: &Texture, offset: i32, rect: Rect) {
        self.node.set_position(rect.x, rect.y);
        self.node.place_top();
        self.viewport.set_destination(rect.width, rect.height);
        let pixel =
            pixels
                .pool
                .create_buffer(offset, 1, 1, 4, wl_shm::Format::Argb8888, &res.qh, ());
        self.surface.attach(Some(&pixel), 0, 0);
        self.surface.damage(0, 0, rect.width, rect.height);
        self.shell.sync_next_commit();
        self.surface.commit();
        pixel.destroy();
    }

    fn hide(&self) {
        self.surface.attach(None, 0, 0);
        self.shell.sync_next_commit();
        self.surface.commit();
    }
}

impl Drop for Piece {
    fn drop(&mut self) {
        self.node.destroy();
        self.shell.destroy();
        self.viewport.destroy();
        self.surface.destroy();
    }
}

pub struct Preview {
    pieces: [Piece; 5],
    pixels: Texture,
    shown: Option<Rect>,
}

impl Preview {
    pub fn new(res: &Resources) -> io::Result<Option<Self>> {
        let Some(viewporter) = &res.viewporter else {
            return Ok(None);
        };
        let accent = paint::argb8888([136, 202, 255]);
        // Premultiplied ARGB8888, using the focus color at 24/255 opacity.
        let wash = [24, 19, 13, 24];
        let image = Image::new(&[accent, wash].concat(), 1, 2)?;
        Ok(Some(Self {
            pieces: std::array::from_fn(|_| Piece::new(res, viewporter)),
            pixels: Texture::new(&res.shm, &res.qh, image),
            shown: None,
        }))
    }

    pub fn render(&mut self, res: &Resources, rect: Option<Rect>) {
        if self.shown == rect {
            return;
        }
        self.shown = rect;
        if let Some(rect) = rect {
            for (i, (piece, region)) in self.pieces.iter().zip(regions(rect)).enumerate() {
                if region.width > 0 && region.height > 0 {
                    piece.show(res, &self.pixels, if i == 4 { 4 } else { 0 }, region);
                } else {
                    piece.hide();
                }
            }
        } else {
            for piece in &self.pieces {
                piece.hide();
            }
        }
    }
}

fn regions(r: Rect) -> [Rect; 5] {
    let t = 2.min(r.width / 2).min(r.height / 2);
    let inner = Rect {
        x: r.x.saturating_add(t),
        y: r.y.saturating_add(t),
        width: r.width - 2 * t,
        height: r.height - 2 * t,
    };
    [
        Rect { height: t, ..r },
        Rect {
            y: r.y.saturating_add(r.height - t),
            height: t,
            ..r
        },
        Rect {
            x: r.x,
            width: t,
            ..inner
        },
        Rect {
            x: r.x.saturating_add(r.width - t),
            width: t,
            ..inner
        },
        inner,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn border_and_wash_partition_the_target_even_on_tiny_outputs() {
        for (width, height) in [(1, 3), (2, 2), (4, 11), (17, 9), (549, 573)] {
            let area = Rect {
                x: -100,
                y: 17,
                width,
                height,
            };
            let parts = regions(area);
            let mut covered = 0;
            for (i, a) in parts.iter().enumerate() {
                assert!(a.width >= 0 && a.height >= 0);
                assert_eq!(a.fit(area), *a);
                covered += a.width * a.height;
                for b in &parts[..i] {
                    assert!(
                        a.x + a.width <= b.x
                            || b.x + b.width <= a.x
                            || a.y + a.height <= b.y
                            || b.y + b.height <= a.y
                    );
                }
            }
            assert_eq!(covered, width * height);
        }
    }
}
