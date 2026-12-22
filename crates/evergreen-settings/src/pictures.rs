// SPDX-License-Identifier: GPL-3.0-or-later
use super::{WRITE_FAILED, path, save_at};
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits};
use rustix::fs::OFlags;
use std::{
    fs,
    io::{Cursor, Read, Write},
    os::unix::fs::OpenOptionsExt,
    path::Path,
};

// Imported references are names minted in our own directory. A TOML edit
// must never cause the shell to open an arbitrary path or a URL.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(try_from = "String")]
pub enum Wallpaper {
    #[default]
    Daybreak,
    Drift,
    Canopy,
    Lagoon,
    Summit,
    Custom([u8; 12]),
}

impl TryFrom<String> for Wallpaper {
    type Error = &'static str;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        if let Some(picture) = Self::ALL.into_iter().find(|p| p.key() == value) {
            return Ok(picture);
        }
        value
            .strip_prefix("custom-")
            .filter(|id| id.bytes().all(|c| c.is_ascii_alphanumeric()))
            .and_then(|id| id.as_bytes().try_into().ok())
            .map(Self::Custom)
            .ok_or("Unknown wallpaper")
    }
}

impl Wallpaper {
    pub const ALL: [Self; 5] = [
        Self::Daybreak,
        Self::Drift,
        Self::Canopy,
        Self::Lagoon,
        Self::Summit,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Daybreak => "Daybreak",
            Self::Drift => "Drift",
            Self::Canopy => "Canopy",
            Self::Lagoon => "Lagoon",
            Self::Summit => "Summit",
            Self::Custom(_) => "Custom",
        }
    }

    pub(super) fn key(self) -> String {
        match self {
            Self::Custom(id) => format!("custom-{}", String::from_utf8_lossy(&id)),
            _ => self.label().to_ascii_lowercase(),
        }
    }

    pub fn decode(self) -> Result<DynamicImage, &'static str> {
        let data: &[u8] = match self {
            Self::Daybreak => include_bytes!("../wallpapers/evergreen-daybreak.png"),
            Self::Drift => include_bytes!("../wallpapers/evergreen-drift.png"),
            Self::Canopy => include_bytes!("../wallpapers/evergreen-canopy.png"),
            Self::Lagoon => include_bytes!("../wallpapers/evergreen-lagoon.png"),
            Self::Summit => include_bytes!("../wallpapers/evergreen-summit.png"),
            Self::Custom(_) => {
                let config = path().ok_or(WRITE_FAILED)?;
                return self.custom_at(&config);
            }
        };
        image::load_from_memory_with_format(data, ImageFormat::Png).map_err(|_| INVALID)
    }

    fn custom_at(self, config: &Path) -> Result<DynamicImage, &'static str> {
        let file = config.with_file_name("wallpapers").join(self.key());
        decode(&read(&file)?)
    }
}

const INVALID: &str = "Choose a valid PNG, JPEG or WebP image.";
const LARGE: &str = "Image exceeds 32 MiB or 24 megapixels.";
const MAX: u64 = 32 * 1024 * 1024;

fn read(path: &Path) -> Result<Vec<u8>, &'static str> {
    let file = fs::File::options()
        .read(true)
        .custom_flags((OFlags::NOFOLLOW | OFlags::NONBLOCK).bits() as i32)
        .open(path)
        .map_err(|_| "Cannot open image")?;
    if !file.metadata().is_ok_and(|m| m.is_file()) {
        return Err(INVALID);
    }
    let mut bytes = Vec::new();
    file.take(MAX + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| INVALID)?;
    if bytes.len() as u64 > MAX {
        return Err(LARGE);
    }
    Ok(bytes)
}

fn decode(bytes: &[u8]) -> Result<DynamicImage, &'static str> {
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| INVALID)?;
    if !matches!(
        reader.format(),
        Some(ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP)
    ) {
        return Err(INVALID);
    }
    let mut limits = Limits::default();
    limits.max_alloc = Some(192 * 1024 * 1024);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(|_| INVALID)?;
    let (w, h) = decoder.dimensions();
    if w == 0 || h == 0 || w.max(h) > 16384 || u64::from(w) * u64::from(h) > 24_000_000 {
        return Err(LARGE);
    }
    let orientation = decoder.orientation().map_err(|_| INVALID)?;
    let mut picture = DynamicImage::from_decoder(decoder).map_err(|_| INVALID)?;
    picture.apply_orientation(orientation);
    // Preview and opaque XRGB surface use the same neutral matte.
    if picture.color().has_alpha() {
        let mut rgba = picture.into_rgba8();
        for p in rgba.pixels_mut() {
            let alpha = u16::from(p[3]);
            for v in &mut p.0[..3] {
                *v = ((u16::from(*v) * alpha + 32 * (255 - alpha) + 127) / 255) as u8;
            }
            p[3] = 255;
        }
        picture = DynamicImage::ImageRgba8(rgba);
    }
    Ok(picture)
}

// Pin the bytes that were actually previewed, even if the original changes
// or the user disconnects its device before clicking Apply.
pub struct Import(Vec<u8>);
impl std::fmt::Debug for Import {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Import")
    }
}

impl Import {
    pub fn open(file: &Path) -> Result<(Self, DynamicImage), &'static str> {
        let data = read(file)?;
        let picture = decode(&data)?;
        Ok((Self(data), picture))
    }

    pub fn save(&self, expected: Wallpaper) -> Result<Wallpaper, &'static str> {
        self.save_in(&path().ok_or(WRITE_FAILED)?, expected)
    }

    fn save_in(&self, config: &Path, expected: Wallpaper) -> Result<Wallpaper, &'static str> {
        let dir = config.with_file_name("wallpapers");
        fs::create_dir_all(&dir).map_err(|_| WRITE_FAILED)?;
        let mut stage = tempfile::Builder::new()
            .prefix("custom-")
            .rand_bytes(12)
            .tempfile_in(&dir)
            .map_err(|_| WRITE_FAILED)?;
        let name = stage
            .path()
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or(WRITE_FAILED)?;
        let picture = Wallpaper::try_from(name.to_string())?;
        stage.write_all(&self.0).map_err(|_| WRITE_FAILED)?;
        stage.as_file().sync_all().map_err(|_| WRITE_FAILED)?;
        fs::File::open(&dir)
            .and_then(|dir| dir.sync_all())
            .map_err(|_| WRITE_FAILED)?;
        // The image must outlive the reference, including a sync failure
        // after the settings rename. Roll back failed, unpublished imports.
        let (_, saved) = stage.keep().map_err(|_| WRITE_FAILED)?;
        if let Err(error) = save_at(config, expected, picture) {
            if error != super::SYNC_FAILED {
                let _ = fs::remove_file(saved);
            }
            return Err(error);
        }
        Ok(picture)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};
    use std::os::unix::fs::{MetadataExt, symlink};

    #[test]
    fn custom_preview_and_restart_use_the_same_private_copy() {
        for format in [ImageFormat::Png, ImageFormat::Jpeg, ImageFormat::WebP] {
            let dir = tempfile::tempdir().unwrap();
            let config = dir.path().join("settings.toml");
            let original = dir.path().join("my original");
            let mut data = Cursor::new(Vec::new());
            DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
                23,
                7,
                image::Rgb([255, 62, 88]),
            ))
            .write_to(&mut data, format)
            .unwrap();
            fs::write(&original, data.into_inner()).unwrap();
            let (import, preview) = Import::open(&original).unwrap();
            fs::remove_file(&original).unwrap();
            assert!(!config.exists());
            let id = import.save_in(&config, Wallpaper::Daybreak).unwrap();
            assert!(matches!(id, Wallpaper::Custom(_)));
            let file = dir.path().join("wallpapers").join(id.key());
            assert_eq!(fs::metadata(&file).unwrap().mode() & 0o077, 0);
            let text = fs::read_to_string(&config).unwrap();
            assert!(!text.contains("original"));
            let after = crate::Settings::parse(&text).unwrap().picture();
            assert_eq!(after.custom_at(&config).unwrap(), preview);
            // No extra copies on a conflict and no replacement of the active one.
            assert!(import.save_in(&config, Wallpaper::Daybreak).is_err());
            assert_eq!(fs::read_dir(file.parent().unwrap()).unwrap().count(), 1);
            fs::remove_file(&file).unwrap();
            assert!(after.custom_at(&config).is_err());
        }
    }

    #[test]
    fn malformed_images_and_nonlocal_references_are_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let image = dir.path().join("image.png");
        for bytes in [b"not a picture".as_slice(), b"\x89PNG\r\n\x1a\n"] {
            fs::write(&image, bytes).unwrap();
            assert!(Import::open(&image).is_err());
        }
        RgbaImage::from_pixel(3, 2, Rgba([255, 0, 0, 0]))
            .save(&image)
            .unwrap();
        assert_eq!(
            Import::open(&image).unwrap().1.to_rgba8().get_pixel(0, 0).0,
            [32, 32, 32, 255]
        );
        let link = dir.path().join("link");
        symlink(&image, &link).unwrap();
        assert!(Import::open(&link).is_err());
        assert!(Import::open(dir.path()).is_err());
        for value in [
            "/tmp/image",
            "custom-../../test12",
            "custom-",
            "https://site/foo.png",
        ] {
            assert!(Wallpaper::try_from(value.to_owned()).is_err());
        }
        RgbaImage::new(16385, 1).save(&image).unwrap();
        assert!(matches!(Import::open(&image), Err(LARGE)));
    }
}
