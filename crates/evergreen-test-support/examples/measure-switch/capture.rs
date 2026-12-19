// SPDX-License-Identifier: GPL-3.0-or-later
//! Observe the fill of both tasks in a single row, without the cursor.
use super::{Probe, X};
use std::{
    os::{fd::AsFd, unix::fs::FileExt},
    time::Instant,
};
use wayland_client::{Connection, Dispatch, QueueHandle, WEnum, protocol::wl_shm::Format};
use wayland_protocols_wlr::screencopy::v1::client::zwlr_screencopy_frame_v1::{
    Event, ZwlrScreencopyFrameV1 as Frame,
};

const WIDTH: u32 = X[1] - X[0] + 1;

impl Probe {
    pub fn observe(&mut self, target: usize, qh: &QueueHandle<Self>) {
        self.feedback = None;
        self.capture.capture_output_region(
            0,
            &self.output,
            X[0] as i32,
            687,
            WIDTH as i32,
            1,
            qh,
            target,
        );
    }
}

fn matches_tasks(pixels: &[u8], target: usize) -> bool {
    // Same plain fill above the labels as the private recovery tests.
    X.iter().enumerate().all(|(i, x)| {
        let offset = ((x - X[0]) * 4) as usize;
        let expected = if i == target { 62 } else { 43 };
        pixels[offset..offset + 3]
            .iter()
            .all(|v| v.abs_diff(expected) <= 2)
    })
}

impl Dispatch<Frame, usize> for Probe {
    fn event(
        state: &mut Self,
        frame: &Frame,
        event: Event,
        target: &usize,
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        match event {
            Event::Buffer {
                format,
                width,
                height,
                stride,
            } => {
                assert_eq!((width, height), (WIDTH, 1));
                assert!((WIDTH * 4..=65536).contains(&stride));
                let WEnum::Value(
                    format @ (Format::Argb8888
                    | Format::Xrgb8888
                    | Format::Abgr8888
                    | Format::Xbgr8888),
                ) = format
                else {
                    panic!("unsupported screencopy format {format:?}");
                };
                let file = tempfile::tempfile().unwrap();
                file.set_len(stride.into()).unwrap();
                let pool = state.shm.create_pool(file.as_fd(), stride as i32, qh, ());
                let buffer = pool.create_buffer(0, width as i32, 1, stride as i32, format, qh, ());
                pool.destroy();
                if state.eager {
                    frame.copy(&buffer);
                } else {
                    frame.copy_with_damage(&buffer);
                }
                state.pixels = Some((file, buffer));
            }
            Event::Ready { .. } => {
                // Same monotonic clock as the press and keyboard events.
                // The protocol timestamp may use a different time origin.
                let at = Instant::now();
                state.first_frame.get_or_insert(at);
                state.frames += 1;
                let (file, buffer) = state.pixels.take().unwrap();
                let mut pixels = [0; WIDTH as usize * 4];
                file.read_exact_at(&mut pixels, 0).unwrap();
                buffer.destroy();
                frame.destroy();
                if matches_tasks(&pixels, *target) {
                    state.feedback = Some(at);
                } else {
                    state.observe(*target, qh);
                }
            }
            Event::Failed => panic!("taskbar capture failed"),
            _ => {}
        }
    }
}
