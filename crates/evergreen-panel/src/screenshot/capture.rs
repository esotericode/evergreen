// SPDX-License-Identifier: GPL-3.0-or-later
//! Copy what each display shows right now. Uses a connection of its own, so
//! that a menu stays in the picture and the panel stays responsive.
use iced::widget::image::Handle;
use image::{RgbaImage, imageops};
use rustix::fs::{MemfdFlags, ftruncate, memfd_create};
use std::{error::Error, fs::File, os::fd::AsFd, os::unix::fs::FileExt};
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle, WEnum, delegate_noop,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{
        wl_buffer::WlBuffer,
        wl_output::{Transform, WlOutput},
        wl_registry::{self, WlRegistry},
        wl_shm::{Format, WlShm},
        wl_shm_pool::WlShmPool,
    },
};
use wayland_protocols::ext::{
    image_capture_source::v1::client::{
        ext_image_capture_source_v1::ExtImageCaptureSourceV1 as Source,
        ext_output_image_capture_source_manager_v1::ExtOutputImageCaptureSourceManagerV1 as Sources,
    },
    image_copy_capture::v1::client::{
        ext_image_copy_capture_frame_v1::{self as frame, ExtImageCopyCaptureFrameV1 as Frame},
        ext_image_copy_capture_manager_v1::{ExtImageCopyCaptureManagerV1 as Manager, Options},
        ext_image_copy_capture_session_v1::{
            self as session, ExtImageCopyCaptureSessionV1 as Session,
        },
    },
};

/// One display, in its own pixels and the right way up.
#[derive(Clone)]
pub struct Shot {
    pub output: u32,
    pub width: u32,
    pub height: u32,
    pub picture: Handle,
}

impl Shot {
    pub fn new(output: u32, picture: RgbaImage) -> Self {
        let (width, height) = picture.dimensions();
        Self {
            output,
            width,
            height,
            picture: Handle::from_rgba(width, height, picture.into_raw()),
        }
    }

    pub fn pixels(&self) -> &[u8] {
        match &self.picture {
            Handle::Rgba { pixels, .. } => pixels,
            _ => &[],
        }
    }
}

// The contents belong to the user alone.
impl std::fmt::Debug for Shot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Shot({}×{})", self.width, self.height)
    }
}

/// Where the red, green and blue bytes of a pixel are.
fn order(format: Format) -> Option<[usize; 3]> {
    match format {
        Format::Xrgb8888 | Format::Argb8888 => Some([2, 1, 0]),
        Format::Xbgr8888 | Format::Abgr8888 => Some([0, 1, 2]),
        _ => None,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Progress {
    Waiting,
    Ready,
    Failed,
}

struct Display {
    output: u32,
    size: (u32, u32),
    format: Option<Format>,
    transform: Transform,
    /// The session has told its size and formats.
    known: bool,
    copied: Progress,
}

struct State(Vec<Display>);

impl Dispatch<Session, usize> for State {
    fn event(
        state: &mut Self,
        _: &Session,
        event: session::Event,
        &at: &usize,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let display = &mut state.0[at];
        match event {
            session::Event::BufferSize { width, height } => display.size = (width, height),
            session::Event::ShmFormat {
                format: WEnum::Value(format),
            } if display.format.is_none() && order(format).is_some() => {
                display.format = Some(format);
            }
            session::Event::Done => display.known = true,
            session::Event::Stopped => display.copied = Progress::Failed,
            _ => (),
        }
    }
}

impl Dispatch<Frame, usize> for State {
    fn event(
        state: &mut Self,
        _: &Frame,
        event: frame::Event,
        &at: &usize,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let display = &mut state.0[at];
        match event {
            frame::Event::Transform {
                transform: WEnum::Value(transform),
            } => display.transform = transform,
            frame::Event::Ready => display.copied = Progress::Ready,
            frame::Event::Failed { .. } => display.copied = Progress::Failed,
            _ => (),
        }
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(State: ignore WlOutput);
delegate_noop!(State: ignore WlShm);
delegate_noop!(State: ignore WlShmPool);
delegate_noop!(State: ignore WlBuffer);
delegate_noop!(State: Sources);
delegate_noop!(State: Source);
delegate_noop!(State: Manager);

/// Undo the turn that the display applies to its picture.
fn upright(picture: RgbaImage, transform: Transform) -> RgbaImage {
    match transform {
        Transform::_90 => imageops::rotate90(&picture),
        Transform::_180 => imageops::rotate180(&picture),
        Transform::_270 => imageops::rotate270(&picture),
        Transform::Flipped => imageops::flip_horizontal(&picture),
        Transform::Flipped90 => imageops::rotate90(&imageops::flip_horizontal(&picture)),
        Transform::Flipped180 => imageops::flip_vertical(&picture),
        Transform::Flipped270 => imageops::rotate270(&imageops::flip_horizontal(&picture)),
        _ => picture,
    }
}

/// Blocks until every display has answered. Leaves out one that cannot be
/// copied, unless no other is left.
pub fn displays() -> Result<Vec<Shot>, Box<dyn Error + Send + Sync>> {
    let conn = Connection::connect_to_env()?;
    let (globals, mut queue) = registry_queue_init::<State>(&conn)?;
    let qh = queue.handle();
    let shm: WlShm = globals.bind(&qh, 1..=1, ())?;
    let sources: Sources = globals.bind(&qh, 1..=1, ())?;
    let manager: Manager = globals.bind(&qh, 1..=1, ())?;
    let mut state = State(Vec::new());
    let mut sessions = Vec::new();
    for global in globals.contents().clone_list() {
        if global.interface != WlOutput::interface().name {
            continue;
        }
        let output: WlOutput = globals.registry().bind(global.name, 1, &qh, ());
        let source = sources.create_source(&output, &qh, ());
        let at = state.0.len();
        sessions.push(manager.create_session(&source, Options::empty(), &qh, at));
        source.destroy();
        state.0.push(Display {
            output: global.name,
            size: (0, 0),
            format: None,
            transform: Transform::Normal,
            known: false,
            copied: Progress::Waiting,
        });
    }
    while (state.0.iter()).any(|d| !d.known && d.copied == Progress::Waiting) {
        queue.blocking_dispatch(&mut state)?;
    }
    let mut files = Vec::new();
    for (at, session) in sessions.iter().enumerate() {
        let display = &mut state.0[at];
        let (width, height) = display.size;
        let bytes = u64::from(width) * u64::from(height) * 4;
        let (Some(format), Ok(size)) = (display.format, i32::try_from(bytes)) else {
            display.copied = Progress::Failed;
            files.push(None);
            continue;
        };
        if display.copied == Progress::Failed || size == 0 {
            display.copied = Progress::Failed;
            files.push(None);
            continue;
        }
        let file = File::from(memfd_create("evergreen-screenshot", MemfdFlags::CLOEXEC)?);
        ftruncate(&file, bytes)?;
        let (width, height) = (width as i32, height as i32);
        let pool = shm.create_pool(file.as_fd(), size, &qh, ());
        let buffer = pool.create_buffer(0, width, height, width * 4, format, &qh, ());
        let frame = session.create_frame(&qh, at);
        frame.attach_buffer(&buffer);
        frame.damage_buffer(0, 0, width, height);
        frame.capture();
        pool.destroy();
        files.push(Some(file));
    }
    while (state.0.iter()).any(|d| d.copied == Progress::Waiting) {
        queue.blocking_dispatch(&mut state)?;
    }
    let mut shots = Vec::new();
    for (display, file) in state.0.into_iter().zip(files) {
        let (Progress::Ready, Some(file), Some(order)) =
            (display.copied, file, display.format.and_then(order))
        else {
            continue;
        };
        let (width, height) = display.size;
        let mut pixels = vec![0; width as usize * height as usize * 4];
        file.read_exact_at(&mut pixels, 0)?;
        for pixel in pixels.as_chunks_mut::<4>().0 {
            let [red, green, blue] = order.map(|at| pixel[at]);
            *pixel = [red, green, blue, u8::MAX];
        }
        let picture = RgbaImage::from_raw(width, height, pixels).ok_or("Unexpected size")?;
        shots.push(Shot::new(
            display.output,
            upright(picture, display.transform),
        ));
    }
    if shots.is_empty() {
        return Err("No display could be copied".into());
    }
    Ok(shots)
}
