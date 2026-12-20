// SPDX-License-Identifier: GPL-3.0-or-later
//! Decode local installed icons on a worker. Renderers only see bounded RGBA buffers.
use crate::{
    Message,
    applications::{Application, Catalog},
};
use iced::{Task, widget::image::Handle};
use image::{ImageFormat, ImageReader, Limits};
use resvg::{tiny_skia, usvg};
use std::collections::{HashMap, HashSet};
use std::{
    fs::File,
    io::{Cursor, Read},
    path::Path,
};

const MAX_BYTES: u64 = 2 * 1024 * 1024;
const SIZE: u32 = 48;

const LIMIT: usize = 256;
type Loaded = Vec<(String, Option<Handle>)>;

// One batch at a time, independent of menu opening, scrolling and edits.
// Stale batches may populate only names still requested by the new catalog.
#[derive(Default)]
pub struct Cache {
    apps: HashMap<String, std::sync::Arc<Application>>,
    wanted: HashSet<String>,
    pending: Vec<String>,
    loaded: HashMap<String, Option<Handle>>,
    busy: bool,
}

impl Cache {
    pub fn refresh(&mut self, catalog: &Catalog) -> Task<Message> {
        self.wanted.clear();
        self.pending.clear();
        let quick = super::targets(catalog);
        for name in quick
            .iter()
            .flatten()
            .chain(catalog.terminal.iter())
            .chain(catalog.apps.iter())
            .filter_map(|app| app.icon.as_ref())
        {
            if self.wanted.insert(name.clone()) && !self.loaded.contains_key(name) {
                self.pending.push(name.clone());
            }
            if self.wanted.len() == LIMIT {
                break;
            }
        }
        // Match native Wayland app IDs to desktop files. A client-supplied
        // ID is only a lookup key here, never a path or icon name.
        self.apps = catalog
            .apps
            .iter()
            .filter_map(|app| {
                let icon = app.icon.as_ref()?;
                let id = app.id.strip_suffix(".desktop")?;
                self.wanted
                    .contains(icon)
                    .then(|| (id.to_owned(), app.clone()))
            })
            .collect();
        self.loaded.retain(|name, _| self.wanted.contains(name));
        self.pending.reverse();
        self.next()
    }

    fn next(&mut self) -> Task<Message> {
        if self.busy || self.pending.is_empty() {
            return Task::none();
        }
        let mut batch = Vec::new();
        while batch.len() < 8
            && let Some(name) = self.pending.pop()
        {
            if !self.loaded.contains_key(&name) {
                batch.push(name);
            }
        }
        if batch.is_empty() {
            return Task::none();
        }
        self.busy = true;
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || {
                    batch
                        .into_iter()
                        .map(|name| {
                            let handle = load(&name);
                            (name, handle)
                        })
                        .collect::<Loaded>()
                })
                .await
                .unwrap_or_default()
            },
            Message::Icons,
        )
    }

    pub fn receive(&mut self, batch: Loaded) -> Task<Message> {
        self.busy = false;
        self.loaded.extend(
            batch
                .into_iter()
                .filter(|(name, _)| self.wanted.contains(name)),
        );
        self.next()
    }

    pub fn window_app(&self, app_id: &str) -> Option<&Application> {
        self.apps.get(app_id).map(AsRef::as_ref)
    }

    pub fn window_icon(&self, app_id: &str) -> Option<&Option<Handle>> {
        let name = self.apps.get(app_id)?.icon.as_ref()?;
        Some(self.loaded.get(name).unwrap_or(&None))
    }

    pub fn get(&self, app: &Application) -> Option<Handle> {
        self.loaded.get(app.icon.as_ref()?)?.clone()
    }
}

pub fn load(name: &str) -> Option<Handle> {
    let path = if Path::new(name).is_absolute() {
        Path::new(name).to_owned()
    } else {
        if name.is_empty() || name.contains('/') {
            return None;
        }
        freedesktop_icons::lookup(name)
            .with_size(SIZE as u16)
            .find()?
    };
    if !path.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    File::open(&path)
        .ok()?
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() > MAX_BYTES as usize {
        return None;
    }
    match path.extension()?.to_str()? {
        "png" => png(&bytes),
        "svg" => svg(&bytes),
        _ => None,
    }
}

fn png(data: &[u8]) -> Option<Handle> {
    let mut reader = ImageReader::with_format(Cursor::new(data), ImageFormat::Png);
    let mut limits = Limits::default();
    limits.max_image_width = Some(1024);
    limits.max_image_height = Some(1024);
    limits.max_alloc = Some(16 * 1024 * 1024);
    reader.limits(limits);
    let icon = reader.decode().ok()?.thumbnail(SIZE, SIZE).into_rgba8();
    Some(Handle::from_rgba(
        icon.width(),
        icon.height(),
        icon.into_raw(),
    ))
}

pub(crate) fn svg(data: &[u8]) -> Option<Handle> {
    // Do not follow links to other files or decode embedded images.
    let resolvers = usvg::Resolvers {
        image_href: usvg::ImageHrefResolver {
            resolve_string: Box::new(|_, _, _| None),
            resolve_data: Box::new(|_, _, _, _| None),
        },
    };
    let tree = usvg::Tree::from_data(data, &usvg::Options::default(), &resolvers).ok()?;
    let size = tree
        .size()
        .scale_to(usvg::Size::from_wh(SIZE as f32, SIZE as f32)?);
    let mut pixels =
        tiny_skia::Pixmap::new(size.to_int_size().width(), size.to_int_size().height())?;
    let transform = tiny_skia::Transform::from_scale(
        size.width() / tree.size().width(),
        size.height() / tree.size().height(),
    );
    resvg::render(&tree, transform, &mut pixels.as_mut());
    let rgba: Vec<_> = pixels
        .pixels()
        .iter()
        .flat_map(|pixel| {
            let pixel = pixel.demultiply();
            [pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()]
        })
        .collect();
    Some(Handle::from_rgba(pixels.width(), pixels.height(), rgba))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_follow_the_current_catalog_even_if_a_batch_finishes_late() {
        let dir = tempfile::tempdir().unwrap();
        let read = |icon: &str| {
            std::fs::write(
                dir.path().join("writer.desktop"),
                format!(
                    "[Desktop Entry]\nType=Application\nName=Writer\nIcon={icon}\nExec=/bin/true\n"
                ),
            )
            .unwrap();
            Catalog::read(std::iter::once(dir.path().to_owned()), None)
        };
        let mut cache = Cache::default();
        let _ = cache.refresh(&read("old-icon"));
        assert!(cache.busy);
        let catalog = read("new-icon");
        let _ = cache.refresh(&catalog);
        let _ = cache.receive(vec![("old-icon".into(), None)]);
        assert!(!cache.loaded.contains_key("old-icon"));
        assert!(cache.busy);
        let icon = Handle::from_rgba(1, 1, vec![255; 4]);
        let _ = cache.receive(vec![("new-icon".into(), Some(icon))]);
        assert!(!cache.busy);
        assert!(cache.get(&catalog.apps[0]).is_some());
        assert_eq!(cache.window_app("writer"), Some(catalog.apps[0].as_ref()));
        assert!(cache.window_icon("writer").unwrap().is_some());
        assert!(cache.window_icon("../writer").is_none());
    }

    #[test]
    fn transparent_svg_is_fitted_and_converted_to_straight_alpha() {
        let data = br#"<svg xmlns="http://www.w3.org/2000/svg" width="80" height="40"><rect width="80" height="40" fill="red" opacity=".5"/></svg>"#;
        let Handle::Rgba {
            width,
            height,
            pixels,
            ..
        } = svg(data).unwrap()
        else {
            panic!("expected decoded pixels")
        };
        assert_eq!((width, height), (48, 24));
        assert_eq!(&pixels[..3], &[255, 0, 0]);
        assert!(pixels[3].abs_diff(128) <= 1);
    }

    #[test]
    fn rejects_relative_paths_broken_icons_and_oversized_files() {
        assert!(load("../bad.svg").is_none());
        assert!(png(b"bad").is_none());
        assert!(svg(b"bad").is_none());
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("icon.png");
        let icon = image::RgbaImage::from_pixel(64, 64, image::Rgba([2, 3, 4, 255]));
        icon.save(&path).unwrap();
        assert!(matches!(
            load(path.to_str().unwrap()),
            Some(Handle::Rgba {
                width: 48,
                height: 48,
                ..
            })
        ));
        File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_len(MAX_BYTES + 1)
            .unwrap();
        assert!(load(path.to_str().unwrap()).is_none());
    }
}
