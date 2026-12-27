// SPDX-License-Identifier: GPL-3.0-or-later
//! Decode local installed icons on a worker. Renderers only see bounded RGBA buffers.
use iced::{Task, widget::image::Handle};
use image::{ImageFormat, ImageReader, Limits};
use resvg::{tiny_skia, usvg};
use std::collections::{HashMap, HashSet};
use std::{
    env,
    fs::File,
    io::{Cursor, Read},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

const MAX_BYTES: u64 = 2 * 1024 * 1024;
const SIZE: u32 = 48;

const LIMIT: usize = 256;
pub type Loaded = Vec<(String, Option<Handle>)>;

// One batch at a time, independent of menu opening, scrolling and edits.
// Stale batches may populate only names still requested by the new catalog.
#[derive(Default)]
pub struct Cache {
    wanted: HashSet<String>,
    pending: Vec<String>,
    loaded: HashMap<String, Option<Handle>>,
    busy: bool,
}

impl Cache {
    pub fn refresh<'a>(&mut self, names: impl Iterator<Item = &'a String>) -> Task<Loaded> {
        self.wanted.clear();
        self.pending.clear();
        for name in names {
            // Ask again for a missing one. Its file may have come since.
            let missing = !matches!(self.loaded.get(name), Some(Some(_)));
            if self.wanted.insert(name.clone()) && missing {
                self.pending.push(name.clone());
            }
            if self.wanted.len() == LIMIT {
                break;
            }
        }
        self.loaded.retain(|name, _| self.wanted.contains(name));
        self.pending.reverse();
        self.next()
    }

    fn next(&mut self) -> Task<Loaded> {
        if self.busy || self.pending.is_empty() {
            return Task::none();
        }
        let mut batch = Vec::new();
        while batch.len() < 8
            && let Some(name) = self.pending.pop()
        {
            if !matches!(self.loaded.get(&name), Some(Some(_))) {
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
            std::convert::identity,
        )
    }

    pub fn receive(&mut self, batch: Loaded) -> Task<Loaded> {
        self.busy = false;
        self.loaded.extend(
            batch
                .into_iter()
                .filter(|(name, _)| self.wanted.contains(name)),
        );
        self.next()
    }

    pub fn wants(&self, name: &str) -> bool {
        self.wanted.contains(name)
    }
    pub fn get(&self, name: &str) -> Option<&Option<Handle>> {
        self.loaded.get(name)
    }
}

/// Many applications name an icon that only a full theme provides. Try
/// whichever are installed before falling back to a letter.
const THEMES: [&str; 5] = [
    "hicolor",
    "breeze-dark",
    "breeze",
    "Adwaita",
    "AdwaitaLegacy",
];

/// The data folders, the user's first. Look every time. The first program that
/// installs itself for one user creates its folder while the desktop runs.
fn data_dirs() -> Vec<PathBuf> {
    let home = env::var_os("HOME").map(PathBuf::from);
    let user = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
        .or_else(|| Some(home?.join(".local/share")));
    let system = env::var_os("XDG_DATA_DIRS")
        .filter(|dirs| !dirs.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    user.into_iter()
        .chain(env::split_paths(&system))
        .filter(|dir| dir.is_absolute())
        .collect()
}

/// The folders of a theme, best size first, by the rules of the icon theme
/// specification. Too large is as far away as too small.
fn sizes(index: &str) -> Vec<&str> {
    let mut dirs = Vec::new();
    for section in index.split("\n[").skip(1) {
        let Some((name, body)) = section.split_once(']') else {
            continue;
        };
        let value = |key: &str| {
            body.lines().find_map(|line| {
                let (found, value) = line.split_once('=')?;
                (found.trim() == key).then(|| value.trim())
            })
        };
        let number = |key: &str| value(key).and_then(|text| text.parse::<u32>().ok());
        let Some(size) = number("Size") else {
            continue;
        };
        let scale = number("Scale").unwrap_or(1);
        let (least, most) = match value("Type") {
            Some("Fixed") => (size, size),
            Some("Scalable") => (
                number("MinSize").unwrap_or(size),
                number("MaxSize").unwrap_or(size),
            ),
            _ => {
                let near = number("Threshold").unwrap_or(2);
                (size.saturating_sub(near), size.saturating_add(near))
            }
        };
        let (least, most) = (least.saturating_mul(scale), most.saturating_mul(scale));
        let distance = least.saturating_sub(SIZE).max(SIZE.saturating_sub(most));
        // The same number of pixels for a denser screen is a simpler drawing.
        dirs.push((distance, scale, name));
    }
    dirs.sort_by_key(|&(distance, scale, _)| (distance, scale));
    dirs.into_iter().map(|(.., name)| name).collect()
}

// Files from a theme may be links. Check what we opened and do not
// wait for a writer if a pipe took the place of a regular file.
fn read(path: &Path) -> Option<Vec<u8>> {
    let file = File::options()
        .read(true)
        .custom_flags(rustix::fs::OFlags::NONBLOCK.bits() as i32)
        .open(path)
        .ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file() || meta.len() > MAX_BYTES {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(MAX_BYTES + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() <= MAX_BYTES as usize).then_some(bytes)
}

fn picture(dir: &Path, name: &str) -> Option<PathBuf> {
    ["png", "svg"]
        .into_iter()
        .map(|kind| dir.join(format!("{name}.{kind}")))
        .find(|path| path.is_file())
}

/// `own` is a folder that the application brings along.
fn find(name: &str, own: Option<&Path>, data: &[PathBuf]) -> Option<PathBuf> {
    // Files may lie there without the structure of a theme.
    if let Some(path) = own.and_then(|dir| picture(dir, name)) {
        return Some(path);
    }
    let bases: Vec<PathBuf> = own
        .map(Path::to_owned)
        .into_iter()
        .chain(data.iter().map(|dir| dir.join("icons")))
        .collect();
    let themed = THEMES.into_iter().find_map(|theme| {
        let roots: Vec<_> = bases.iter().map(|dir| dir.join(theme)).collect();
        // Only one copy describes the theme. The other folders add files.
        let roots: Vec<_> = roots.into_iter().filter(|root| root.is_dir()).collect();
        for index in roots
            .iter()
            .filter_map(|root| String::from_utf8(read(&root.join("index.theme"))?).ok())
        {
            let dirs = sizes(&index);
            if !dirs.is_empty() {
                return dirs.into_iter().find_map(|size| {
                    roots
                        .iter()
                        .find_map(|root| picture(&root.join(size), name))
                });
            }
        }
        None
    });
    themed.or_else(|| {
        let loose = bases.iter().cloned();
        loose
            .chain(data.iter().map(|dir| dir.join("pixmaps")))
            .find_map(|dir| picture(&dir, name))
    })
}

pub fn load(name: &str) -> Option<Handle> {
    load_with(name, None)
}

/// Like `load`, but look first in a folder that the application names.
pub fn load_with(name: &str, own: Option<&Path>) -> Option<Handle> {
    let path = if Path::new(name).is_absolute() {
        Path::new(name).to_owned()
    } else {
        if name.is_empty() || name.contains('/') {
            return None;
        }
        let own = own.filter(|dir| dir.is_absolute());
        find(name, own, &data_dirs())?
    };
    if !path.is_file() {
        return None;
    }
    let bytes = read(&path)?;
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

pub fn svg(data: &[u8]) -> Option<Handle> {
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
    use std::fs;

    #[test]
    fn discard_late_icons_after_a_refresh() {
        let mut cache = Cache::default();
        let _ = cache.refresh(std::iter::once(&"old-icon".to_owned()));
        assert!(cache.busy);
        let _ = cache.refresh(std::iter::once(&"new-icon".to_owned()));
        let _ = cache.receive(vec![("old-icon".into(), None)]);
        assert!(!cache.loaded.contains_key("old-icon"));
        assert!(cache.busy);
        let icon = Handle::from_rgba(1, 1, vec![255; 4]);
        let _ = cache.receive(vec![("new-icon".into(), Some(icon))]);
        assert!(!cache.busy);
        assert!(cache.get("new-icon").unwrap().is_some());
    }

    #[test]
    fn ask_again_for_a_missing_icon() {
        let mut cache = Cache::default();
        let name = "late-icon".to_owned();
        let _ = cache.refresh(std::iter::once(&name));
        let _ = cache.receive(vec![(name.clone(), None)]);
        assert!(!cache.busy);
        let _ = cache.refresh(std::iter::once(&name));
        assert!(cache.busy);
        let icon = Handle::from_rgba(1, 1, vec![255; 4]);
        let _ = cache.receive(vec![(name.clone(), Some(icon))]);
        let _ = cache.refresh(std::iter::once(&name));
        assert!(!cache.busy);
    }

    #[test]
    fn follow_folders_that_appear_later_and_folders_of_applications() {
        let root = tempfile::tempdir().unwrap();
        let data = ["user", "system"].map(|name| root.path().join(name));
        let own = root.path().join("own");
        let put = |path: PathBuf| {
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, "").unwrap();
            path
        };
        let theme = data[1].join("icons/hicolor");
        put(theme.join("index.theme"));
        let sizes = "[Icon Theme]\nName=Test\n\n[16/apps]\nSize=16\nType=Fixed\n\n\
                     [16@3/apps]\nSize=16\nScale=3\nType=Fixed\n\n\
                     [256/apps]\nSize=256\nType=Fixed\n\n[32/apps]\nSize=32\n\n\
                     [any/apps]\nSize=128\nType=Scalable\nMinSize=8\nMaxSize=512\n";
        fs::write(theme.join("index.theme"), sizes).unwrap();
        let look = |name: &str| find(name, Some(&own), &data);
        assert_eq!(look("app"), None);
        let small = put(theme.join("16/apps/app.png"));
        assert_eq!(look("app"), Some(small));
        put(theme.join("256/apps/app.png"));
        // The user's folder has no index of its own.
        let near = put(data[0].join("icons/hicolor/32/apps/app.png"));
        assert_eq!(look("app"), Some(near));
        let any = put(theme.join("any/apps/app.svg"));
        assert_eq!(look("app"), Some(any));
        put(theme.join("16@3/apps/app.png"));
        assert_eq!(look("app"), Some(theme.join("any/apps/app.svg")));
        let brought = put(own.join("hicolor/any/apps/app.svg"));
        assert_eq!(look("app"), Some(brought));
        let plain = put(own.join("app.png"));
        assert_eq!(look("app"), Some(plain));
        let old = put(data[1].join("pixmaps/old.png"));
        assert_eq!(look("old"), Some(old));
    }

    #[test]
    fn a_bad_theme_index_does_not_block_other_icons() {
        use rustix::fs::{CWD, Mode, mkfifoat};
        use std::os::unix::fs::symlink;
        let root = tempfile::tempdir().unwrap();
        let data = ["user", "system"].map(|dir| root.path().join(dir));
        let [own, theme] = data.each_ref().map(|dir| dir.join("icons/hicolor"));
        fs::create_dir_all(&own).unwrap();
        fs::create_dir_all(theme.join("48/apps")).unwrap();
        let icon = theme.join("48/apps/app.png");
        let index = own.join("index.theme");
        fs::write(&icon, "").unwrap();
        fs::write(
            theme.join("index.theme"),
            "[Icon Theme]\n[48/apps]\nSize=48\n",
        )
        .unwrap();
        let look = || find("app", None, &data);
        assert_eq!(look().as_ref(), Some(&icon));
        for broken in ["", "[Icon Theme]\nName=Test", "broken"] {
            fs::write(&index, broken).unwrap();
            assert_eq!(look().as_ref(), Some(&icon));
        }
        File::create(&index)
            .unwrap()
            .set_len(MAX_BYTES + 1)
            .unwrap();
        assert_eq!(look().as_ref(), Some(&icon));
        fs::remove_file(&index).unwrap();
        let pipe = own.join("pipe");
        mkfifoat(CWD, &pipe, Mode::RUSR | Mode::WUSR).unwrap();
        symlink(&pipe, &index).unwrap();
        let (send, result) = std::sync::mpsc::channel();
        let paths = data.clone();
        std::thread::spawn(move || {
            let _ = send.send(find("app", None, &paths));
        });
        let found = result
            .recv_timeout(std::time::Duration::from_secs(3))
            .unwrap();
        assert_eq!(found.as_ref(), Some(&icon));
        fs::remove_file(&index).unwrap();
        symlink(theme.join("index.theme"), &index).unwrap();
        assert_eq!(look(), Some(icon));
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
