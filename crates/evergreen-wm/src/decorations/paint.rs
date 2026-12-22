// SPDX-License-Identifier: GPL-3.0-or-later
//! Rasterize bounded title bars away from River transactions. Each surface has
//! at most one job in flight. Resizing only changes the visible crop.
use super::{HEIGHT, Surface};
use crate::Manager;
use iced_tiny_skia::{
    Renderer,
    core::{
        Color, Font, Pixels, Point, Rectangle, Renderer as _, Size, Text, alignment, font,
        text::{self, Paragraph as _, Renderer as _},
    },
    graphics::{Viewport, text::Paragraph},
};
use rustix::fs::{MemfdFlags, memfd_create};
use std::{
    fs::File,
    io::{self, Write},
    sync::{
        Arc,
        mpsc::{self, Receiver, SyncSender},
    },
};
use wayland_client::{Connection, Proxy};

#[derive(Clone, PartialEq)]
pub(super) struct Style {
    pub title: Arc<str>,
    pub scale: u32,
    pub active: bool,
}

pub(super) struct Image {
    pub file: File,
    pub width: i32,
    pub height: i32,
}

impl Image {
    pub fn new(bytes: &[u8], width: i32, height: i32) -> io::Result<Self> {
        let mut file = File::from(memfd_create("evergreen-frame", MemfdFlags::CLOEXEC)?);
        file.write_all(bytes)?;
        Ok(Self {
            file,
            width,
            height,
        })
    }
}

// Iced's tiny-skia backend already swaps red and blue for its framebuffer.
// Match it for direct pixel writes and tiny-skia primitives on wl_shm.
pub(super) fn argb8888([r, g, b]: [u8; 3]) -> [u8; 4] {
    [b, g, r, 255]
}

impl Style {
    pub fn factor(&self) -> f32 {
        self.scale.clamp(60, 480) as f32 / 120.
    }

    fn draw(&self, renderer: &mut Renderer) -> io::Result<Image> {
        let scale = self.factor();
        // Shape once at the natural width, even for a clipped label.
        let paragraph = Paragraph::with_text(Text {
            content: &self.title,
            bounds: Size::new(16384. / scale, HEIGHT as f32),
            size: Pixels(13.),
            line_height: text::LineHeight::Absolute(Pixels(18.)),
            font: Font {
                weight: font::Weight::Semibold,
                ..Font::DEFAULT
            },
            align_x: text::Alignment::Left,
            align_y: alignment::Vertical::Top,
            shaping: text::Shaping::Advanced,
            wrapping: text::Wrapping::None,
        });
        let height = (HEIGHT as f32 * scale).round() as u32;
        let label = ((paragraph.min_width() + 24.) * scale).ceil() as u32;
        let width = label.min(16384);
        let viewport = Viewport::with_physical_size(Size::new(width, height), scale);
        let size = viewport.logical_size();
        let bounds = Rectangle::with_size(size);
        renderer.reset(bounds);
        let text_width = size.width - 24.;
        if text_width > 0. {
            let clip = Rectangle {
                x: 12.,
                width: text_width,
                ..bounds
            };
            renderer.start_layer(clip);
            // tiny-skia draws a shaped paragraph at its top-left origin.
            // Center the measured line box inside the actual scaled bar.
            renderer.fill_paragraph(
                &paragraph,
                Point::new(12., (size.height - paragraph.min_height()) / 2.),
                if self.active {
                    Color::WHITE
                } else {
                    Color::from_rgb8(190, 190, 190)
                },
                clip,
            );
            renderer.end_layer();
        }

        let mut pixels = tiny_skia::Pixmap::new(width, height).unwrap();
        let mut mask = tiny_skia::Mask::new(width, height).unwrap();
        let tone = if self.active { 26 } else { 38 };
        renderer.draw(
            &mut pixels.as_mut(),
            &mut mask,
            &viewport,
            &[bounds],
            Color::from_rgb8(tone, tone, tone),
        );

        Image::new(pixels.data(), width as i32, height as i32)
    }
}

pub(super) struct Painter {
    pub jobs: SyncSender<(Surface, Style)>,
    pub done: Receiver<(Surface, Style, io::Result<Image>)>,
}

impl Painter {
    pub fn new(manager: Manager, connection: Connection) -> Self {
        let (jobs, requests) = mpsc::sync_channel::<(Surface, Style)>(8);
        let (results, done) = mpsc::sync_channel(8);
        std::thread::spawn(move || {
            let mut renderer = Renderer::new(Font::DEFAULT, Pixels(13.));
            for (surface, style) in requests {
                if surface.is_alive() {
                    let image = style.draw(&mut renderer);
                    if results.send((surface, style, image)).is_err() {
                        break;
                    }
                }
                // Free queue space also matters when an old surface went away.
                if !manager.is_alive() {
                    break;
                }
                manager.manage_dirty();
                let _ = connection.flush();
            }
        });
        Self { jobs, done }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::FileExt;

    #[test]
    fn a_long_label_keeps_its_own_bounded_raster() {
        let mut renderer = Renderer::new(Font::DEFAULT, Pixels(13.));
        let style = Style {
            title: "Window title ".repeat(20).into(),
            scale: 150,
            active: true,
        };
        let image = style.draw(&mut renderer).unwrap();
        assert_eq!(image.height, 45);
        assert!((400..=16384).contains(&image.width));
        let read = |image: &Image| {
            let mut bytes = vec![0; (image.width * image.height * 4) as usize];
            image.file.read_exact_at(&mut bytes, 0).unwrap();
            bytes
        };
        let actual = read(&image);
        assert!(actual.as_chunks::<4>().0.iter().any(|pixel| pixel[0] > 150));
        assert_eq!(argb8888([183, 68, 61]), [61, 68, 183, 255]);
    }
}
