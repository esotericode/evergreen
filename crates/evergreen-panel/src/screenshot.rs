// SPDX-License-Identifier: GPL-3.0-or-later
//! The Print key. It freezes what the displays show, lets the user drag an
//! area on them, and then saves and copies the picture.
mod area;
mod capture;

use crate::{Message, clipboard::Clipboard, notifications::Change};
use area::{Area, Choice, Picker};
use capture::Shot;
use evergreen_settings::folders;
use iced::{
    Alignment::Center,
    Element, Fill, Task,
    widget::{container, image::Handle, stack, text},
    window,
};
use iced_exwlshell::reexport::{
    Anchor, KeyboardInteractivity, Layer, LayerSize, NewLayerShellSettings, OutputOption,
};
use image::{
    ExtendedColorType, GenericImageView, ImageBuffer, ImageEncoder, Pixel, RgbImage, Rgba,
    codecs::png::{CompressionType, FilterType, PngEncoder},
    imageops,
};
use std::{
    fs,
    io::{self, ErrorKind, Write},
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

/// The displays normally answer within one frame.
const PATIENCE: Duration = Duration::from_secs(2);
/// The longer side of the picture on the card.
const THUMBNAIL: u32 = 96;

#[derive(Clone, Debug)]
pub enum Event {
    /// Nothing if the displays could not be copied.
    Copied(Vec<Shot>),
    Choice(window::Id, Choice),
    Saved(Saved),
}

#[derive(Clone, Debug)]
pub struct Saved {
    icon: Handle,
    /// The folder it is in, or why it is in none.
    folder: Result<PathBuf, String>,
}

struct Screen {
    window: window::Id,
    shot: Shot,
}

#[derive(Default)]
enum Stage {
    #[default]
    Idle,
    /// Start is still in the way.
    Waiting,
    Copying,
    Choosing {
        screens: Vec<Screen>,
        /// The display with the pointer.
        over: usize,
        dragging: bool,
    },
}

#[derive(Default)]
pub struct Screenshot {
    stage: Stage,
    clipboard: Clipboard,
    /// Where the last one went.
    pub folder: Option<PathBuf>,
}

impl Screenshot {
    pub fn new(clipboard: Clipboard) -> Self {
        Self {
            clipboard,
            ..Self::default()
        }
    }

    pub fn owns(&self, id: window::Id) -> bool {
        self.screens().iter().any(|screen| screen.window == id)
    }

    pub fn choosing(&self) -> bool {
        matches!(self.stage, Stage::Choosing { .. })
    }

    fn screens(&self) -> &[Screen] {
        match &self.stage {
            Stage::Choosing { screens, .. } => screens,
            _ => &[],
        }
    }

    /// The second press takes the whole display.
    pub fn press(&mut self) -> Task<Message> {
        match self.stage {
            Stage::Idle | Stage::Waiting => {
                self.stage = Stage::Copying;
                Task::perform(copy(), |shots| Message::Screenshot(Event::Copied(shots)))
            }
            Stage::Copying => Task::none(),
            Stage::Choosing { over, .. } => self.take(over, None),
        }
    }

    /// Asked for from Start, which should not be in the picture.
    pub fn wait(&mut self) {
        if matches!(self.stage, Stage::Idle) {
            self.stage = Stage::Waiting;
        }
    }

    /// A lock ends the choice. Once the desktop is available again, Start is
    /// gone from the display.
    pub fn follow(&mut self, unlocked: bool, available: bool) -> Task<Message> {
        match self.stage {
            Stage::Idle => Task::none(),
            _ if !unlocked => self.cancel(),
            Stage::Waiting if available => self.press(),
            _ => Task::none(),
        }
    }

    pub fn cancel(&mut self) -> Task<Message> {
        match std::mem::take(&mut self.stage) {
            Stage::Choosing { screens, .. } => {
                Task::batch(screens.iter().map(|screen| window::close(screen.window)))
            }
            // The answer finds nobody waiting.
            _ => Task::none(),
        }
    }

    pub fn update(&mut self, event: Event, outputs: &[u32]) -> Task<Message> {
        match event {
            Event::Copied(shots) if matches!(self.stage, Stage::Copying) => {
                self.stage = Stage::Idle;
                self.open(shots, outputs)
            }
            Event::Choice(id, choice) => {
                let Stage::Choosing {
                    screens,
                    over,
                    dragging,
                } = &mut self.stage
                else {
                    return Task::none();
                };
                let Some(at) = screens.iter().position(|screen| screen.window == id) else {
                    return Task::none();
                };
                *over = at;
                match choice {
                    Choice::Here => Task::none(),
                    Choice::Started => {
                        *dragging = true;
                        Task::none()
                    }
                    Choice::Taken(area) => self.take(at, area),
                }
            }
            Event::Saved(Saved { icon, folder }) => {
                let (title, body) = match &folder {
                    Ok(folder) => (
                        "Screenshot saved",
                        format!("Paste it, or find it in {}.", short(folder)),
                    ),
                    Err(error) => (
                        "Screenshot not saved",
                        format!("You can still paste it. {error}."),
                    ),
                };
                self.folder = folder.ok();
                show(title, body, Some(icon), self.folder.is_some())
            }
            _ => Task::none(),
        }
    }

    fn open(&mut self, shots: Vec<Shot>, outputs: &[u32]) -> Task<Message> {
        let mut opens = Vec::new();
        let mut screens = Vec::new();
        for shot in shots {
            if !outputs.contains(&shot.output) {
                continue;
            }
            let (id, open) = Message::layershell_open(NewLayerShellSettings {
                size: LayerSize::FILL,
                anchor: Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right,
                layer: Layer::Overlay,
                exclusive_zone: Some(-1),
                keyboard_interactivity: if screens.is_empty() {
                    KeyboardInteractivity::Exclusive
                } else {
                    KeyboardInteractivity::None
                },
                output_option: OutputOption::GlobalName(shot.output),
                namespace: Some("evergreen-screenshot".into()),
                ..Default::default()
            });
            opens.push(open);
            screens.push(Screen { window: id, shot });
        }
        if screens.is_empty() {
            let body = "The displays could not be copied.".into();
            return show("Screenshot failed", body, None, false);
        }
        self.stage = Stage::Choosing {
            screens,
            over: 0,
            dragging: false,
        };
        Task::batch(opens)
    }

    fn take(&mut self, at: usize, area: Option<Area>) -> Task<Message> {
        let Some(shot) = self.screens().get(at).map(|screen| screen.shot.clone()) else {
            return Task::none();
        };
        let (sender, saved) = tokio::sync::oneshot::channel();
        let clipboard = self.clipboard.clone();
        std::thread::spawn(move || {
            let _ = sender.send(keep(&shot, area, &clipboard));
        });
        let save = Task::perform(saved, |saved| match saved {
            Ok(Ok(saved)) => Message::Screenshot(Event::Saved(saved)),
            _ => Message::Screenshot(Event::Copied(Vec::new())),
        });
        Task::batch([self.cancel(), save])
    }

    pub fn view(&self, id: window::Id) -> Option<Element<'_, Message>> {
        let Stage::Choosing {
            screens, dragging, ..
        } = &self.stage
        else {
            return None;
        };
        let screen = screens.iter().find(|screen| screen.window == id)?;
        let size = (screen.shot.width, screen.shot.height);
        let picker = Picker::new(screen.shot.picture.clone(), size, id, |id, choice| {
            Message::Screenshot(Event::Choice(id, choice))
        });
        let hint = (!dragging).then(|| {
            let line = "Drag over an area, or click for the whole screen. Esc cancels.";
            let line = text(line).size(15).wrapping(text::Wrapping::None);
            container(container(line).padding([13, 18]).style(crate::popup_style))
                .align_x(Center)
                .align_bottom(Fill)
                .width(Fill)
                .padding(iced::Padding::ZERO.bottom(86))
        });
        Some(stack![picker].push(hint).into())
    }
}

/// Our own card. The battery has the next ones.
pub const CARD: u32 = 0;

fn show(title: &str, body: String, icon: Option<Handle>, opens: bool) -> Task<Message> {
    let card = Change::own(CARD, title, body, icon, opens);
    Task::done(Message::Notifications(card))
}

/// The end of the path is enough to find it.
fn short(folder: &Path) -> String {
    let parts: Vec<_> = folder.iter().map(|part| part.to_string_lossy()).collect();
    parts[parts.len().saturating_sub(2)..].join("/")
}

async fn copy() -> Vec<Shot> {
    let (sender, shots) = tokio::sync::oneshot::channel();
    std::thread::spawn(move || {
        let shots = capture::displays();
        let _ = sender.send(shots.unwrap_or_else(|error| {
            eprintln!("evergreen-panel: screenshot failed: {error}");
            Vec::new()
        }));
    });
    let shots = tokio::time::timeout(PATIENCE, shots).await;
    shots.ok().and_then(Result::ok).unwrap_or_default()
}

type View<'a> = ImageBuffer<Rgba<u8>, &'a [u8]>;

fn encode(shot: &Shot, area: Option<Area>) -> io::Result<(Vec<u8>, Handle)> {
    let bad = |error| io::Error::new(ErrorKind::InvalidData, error);
    let whole = View::from_raw(shot.width, shot.height, shot.pixels())
        .ok_or_else(|| bad("Unexpected size".to_owned()))?;
    let area = area.unwrap_or(Area {
        x: 0,
        y: 0,
        width: shot.width,
        height: shot.height,
    });
    let part = imageops::crop_imm(&whole, area.x, area.y, area.width, area.height);
    let picture = RgbImage::from_fn(area.width, area.height, |x, y| {
        part.get_pixel(x, y).to_rgb()
    });
    let mut png = Vec::new();
    PngEncoder::new_with_quality(&mut png, CompressionType::Fast, FilterType::Adaptive)
        .write_image(&picture, area.width, area.height, ExtendedColorType::Rgb8)
        .map_err(|error| bad(error.to_string()))?;
    let shrink = f64::from(THUMBNAIL) / f64::from(area.width.max(area.height));
    let side = |side: u32| ((f64::from(side) * shrink.min(1.)) as u32).max(1);
    let small = imageops::thumbnail(&picture, side(area.width), side(area.height));
    let (width, height) = small.dimensions();
    let small = image::DynamicImage::ImageRgb8(small)
        .into_rgba8()
        .into_raw();
    Ok((png, Handle::from_rgba(width, height, small)))
}

/// Never replaces a file that is already there.
fn store(folder: &Path, name: &str, png: &[u8]) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    // Another writer may replace the public name at any time. On a
    // failed write only the private file is ours to clean up.
    use std::os::unix::fs::PermissionsExt;
    let mut stage = tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o666))
        .tempfile_in(folder)?;
    stage.write_all(png)?;
    stage.as_file().sync_all()?;
    publish(folder, name, png, Some(stage))
}

fn publish(
    folder: &Path,
    name: &str,
    png: &[u8],
    mut staged: Option<tempfile::NamedTempFile>,
) -> io::Result<()> {
    for count in 1..=1000 {
        let suffix = if count == 1 {
            String::new()
        } else {
            format!(" ({count})")
        };
        let path = folder.join(format!("{name}{suffix}.png"));
        if let Some(stage) = staged.take() {
            match stage.persist_noclobber(&path) {
                Ok(_) => return Ok(()),
                Err(error) => match error.error.kind() {
                    ErrorKind::AlreadyExists => {
                        staged = Some(error.file);
                        continue;
                    }
                    ErrorKind::StorageFull | ErrorKind::QuotaExceeded => return Err(error.error),
                    _ => drop(error.file),
                },
            }
        }
        // Some mounts support exclusive creation but neither a no-replace
        // rename nor hard links. Never unlink a public name on failure.
        match fs::File::create_new(path) {
            Ok(mut file) => {
                file.write_all(png)?;
                return file.sync_all();
            }
            Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    Err(ErrorKind::AlreadyExists.into())
}

/// Copy first. A full disk then costs only the file.
fn keep(shot: &Shot, area: Option<Area>, clipboard: &Clipboard) -> io::Result<Saved> {
    let (png, icon) = encode(shot, area)?;
    let png: Arc<[u8]> = png.into();
    clipboard.offer(png.clone());
    let name = jiff::ZonedDateTime::now().strftime("Screenshot %Y-%m-%d %H-%M-%S");
    let folder = folders::pictures()
        .ok_or_else(|| io::Error::from(ErrorKind::NotFound))
        .map(|pictures| pictures.join("Screenshots"))
        .and_then(|folder| store(&folder, &name.to_string(), &png).map(|()| folder))
        .map_err(|error| match error.kind() {
            ErrorKind::StorageFull | ErrorKind::QuotaExceeded => "The disk is full".into(),
            ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => {
                "The folder is not writable".into()
            }
            _ => "The folder is not available".into(),
        });
    Ok(Saved { icon, folder })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shot() -> Shot {
        // Red grows to the right and green downwards.
        let pixels: Vec<u8> = (0..60u8)
            .flat_map(|y| (0..200u8).flat_map(move |x| [x, y, 7, 255]))
            .collect();
        Shot::new(1, image::RgbaImage::from_raw(200, 60, pixels).unwrap())
    }

    #[test]
    fn a_lock_or_a_missing_display_ends_the_choice() {
        let mut state = Screenshot::default();
        let copied = || Event::Copied(vec![shot()]);
        // Nobody asked for it.
        let _ = state.update(copied(), &[1]);
        assert!(!state.choosing());
        for unlocked in [true, false] {
            let _ = state.press();
            let _ = state.update(copied(), &[1, 2]);
            assert!(state.choosing());
            let _ = state.follow(unlocked, false);
            assert_eq!(state.choosing(), unlocked);
            let _ = state.cancel();
        }
        // The lock came before the pictures did.
        let _ = state.press();
        let _ = state.follow(false, false);
        let _ = state.update(copied(), &[1]);
        assert!(!state.choosing());
        // That display is gone.
        let _ = state.press();
        let _ = state.update(copied(), &[2]);
        assert!(!state.choosing());
        // From Start, wait until it has closed.
        state.wait();
        let _ = state.follow(true, false);
        assert!(matches!(state.stage, Stage::Waiting));
        let _ = state.follow(true, true);
        assert!(matches!(state.stage, Stage::Copying));
    }

    #[test]
    fn the_file_has_exactly_the_chosen_pixels() {
        let read = |png: &[u8]| image::load_from_memory(png).unwrap().into_rgb8();
        let (whole, icon) = encode(&shot(), None).unwrap();
        let whole = read(&whole);
        assert_eq!(whole.dimensions(), (200, 60));
        assert_eq!(whole.get_pixel(199, 59).0, [199, 59, 7]);
        let Handle::Rgba { width, height, .. } = icon else {
            panic!("expected pixels")
        };
        assert_eq!((width, height), (96, 28));
        let area = Area {
            x: 30,
            y: 20,
            width: 50,
            height: 3,
        };
        let part = read(&encode(&shot(), Some(area)).unwrap().0);
        assert_eq!(part.dimensions(), (50, 3));
        assert_eq!(part.get_pixel(0, 0).0, [30, 20, 7]);
        assert_eq!(part.get_pixel(49, 2).0, [79, 22, 7]);
    }

    #[test]
    fn a_staged_picture_is_complete_when_its_name_appears() {
        use rustix::fs::inotify::{self, CreateFlags, Reader, WatchFlags};
        let folder = tempfile::tempdir().unwrap();
        let watch = inotify::init(CreateFlags::NONBLOCK).unwrap();
        inotify::add_watch(&watch, folder.path(), WatchFlags::MODIFY).unwrap();

        store(folder.path(), "Screenshot", b"complete").unwrap();
        assert_eq!(
            fs::read(folder.path().join("Screenshot.png")).unwrap(),
            b"complete"
        );
        // A write under the public name would expose a partial picture.
        let mut buf = [std::mem::MaybeUninit::uninit(); 512];
        let mut events = Reader::new(watch, &mut buf);
        loop {
            match events.next() {
                Ok(event) => assert_ne!(event.file_name(), Some(c"Screenshot.png")),
                Err(rustix::io::Errno::WOULDBLOCK) => break,
                Err(error) => panic!("{error}"),
            }
        }
    }

    #[test]
    fn exclusive_creation_also_skips_existing_names() {
        let home = tempfile::tempdir().unwrap();
        let folder = home.path();
        fs::write(folder.join("Shot.png"), b"original").unwrap();
        publish(folder, "Shot", b"new", None).unwrap();
        assert_eq!(fs::read(folder.join("Shot.png")).unwrap(), b"original");
        assert_eq!(fs::read(folder.join("Shot (2).png")).unwrap(), b"new");
    }

    #[test]
    fn two_in_one_second_do_not_replace_each_other() {
        let home = tempfile::tempdir().unwrap();
        let folder = home.path().join("Pictures/Screenshots");
        for png in [b"one", b"two"] {
            store(&folder, "Screenshot", png).unwrap();
        }
        let read = |name: &str| fs::read(folder.join(name)).unwrap();
        assert_eq!(read("Screenshot.png"), b"one");
        assert_eq!(read("Screenshot (2).png"), b"two");
        // Match a regular creation under the process's actual umask.
        let other = folder.join("ordinary");
        let ordinary = fs::File::create_new(other).unwrap().metadata().unwrap();
        assert_eq!(
            fs::metadata(folder.join("Screenshot.png"))
                .unwrap()
                .permissions(),
            ordinary.permissions()
        );
        assert_eq!(short(&folder), "Pictures/Screenshots");
        fs::write(home.path().join("file"), "").unwrap();
        assert!(store(&home.path().join("file"), "Screenshot", b"three").is_err());
    }
}
