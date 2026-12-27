// SPDX-License-Identifier: GPL-3.0-or-later
//! Read only the properties we draw. A provider controls the contents,
//! including dimensions and icon names. A supplied path is only ever opened
//! as a picture: a regular file of limited size, in one of two formats.
use super::{ITEM, watcher::Item};
use evergreen_settings::icons;
use iced::widget::image::Handle;
use std::path::Path;
use zbus::{Connection, as_variant::Deserialize};

type Pixmap = (i32, i32, Vec<u8>);
const SIDE: i32 = 256;
const MAX_BYTES: usize = 512 * 1024;

#[derive(Clone, Debug, Default)]
pub struct Icon {
    pub image: Option<Handle>,
    pub attention: bool,
    pub passive: bool,
    pub title: String,
    pub unavailable: bool,
    /// A click opens its menu. There is nothing else to activate.
    pub menu_only: bool,
    /// The same after a restart of the application.
    pub identity: Option<String>,
    /// The user keeps it behind the arrow.
    pub tucked: bool,
}

fn pixmap(frames: Vec<Pixmap>) -> Option<Handle> {
    let (w, h, mut pixels) = frames
        .into_iter()
        .filter(|(w, h, data)| {
            (1..=SIDE).contains(w) && (1..=SIDE).contains(h) && data.len() == (w * h * 4) as usize
        })
        .min_by_key(|(w, h, _)| w.abs_diff(40) + h.abs_diff(40))?;
    // The SNI wire order is ARGB, independent of host endianness.
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.rotate_left(1);
    }
    Some(Handle::from_rgba(w as u32, h as u32, pixels))
}

pub fn installed(name: &str) -> bool {
    (1..=128).contains(&name.len())
        && !name.starts_with('.')
        && name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
}

pub(super) async fn get<T: zbus::Type + serde::de::DeserializeOwned>(
    conn: &Connection,
    item: &Item,
    key: &str,
    limit: usize,
) -> Option<T> {
    let reply = conn
        .call_method(
            Some(item.owner.as_str()),
            item.path.as_str(),
            Some("org.freedesktop.DBus.Properties"),
            "Get",
            &(ITEM, key),
        )
        .await
        .ok()?;
    let body = reply.body();
    if body.len() > limit {
        return None;
    }
    Some(body.deserialize::<Deserialize<'_, T>>().ok()?.0)
}

async fn image(conn: &Connection, item: &Item) -> Option<Handle> {
    if let Some(icon) = get(conn, item, "IconPixmap", MAX_BYTES)
        .await
        .and_then(pixmap)
    {
        return Some(icon);
    }
    let name = get::<String>(conn, item, "IconName", 4096).await?;
    // Some applications give the whole path of a file.
    if !installed(&name) && !Path::new(&name).is_absolute() {
        return None;
    }
    let own = get::<String>(conn, item, "IconThemePath", 4096).await;
    let own = own.filter(|dir| !dir.is_empty());
    tokio::task::spawn_blocking(move || icons::load_with(&name, own.as_deref().map(Path::new)))
        .await
        .ok()?
}

// Plain text only. Keep strong RTL characters but reject line breaks and
// directional overrides. A missing optional title must not stall a good icon.
fn title(value: &str) -> String {
    value
        .trim()
        .chars()
        .filter(|c| {
            !c.is_control() && !matches!(c,'\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
        .take(96)
        .collect()
}

type ToolTip = (String, Vec<Pixmap>, String, String);

/// Chrome and apps like it leave the title empty and only name themselves in
/// the tool tip.
async fn name(conn: &Connection, item: &Item) -> Option<String> {
    let label = get::<String>(conn, item, "Title", 1024).await;
    let label = label.map(|value| title(&value));
    if label.as_ref().is_some_and(|value| !value.is_empty()) {
        return label;
    }
    let (_, _, tip, _) = get::<ToolTip>(conn, item, "ToolTip", MAX_BYTES).await?;
    Some(title(&tip))
}

pub async fn read(conn: &Connection, item: &Item) -> Icon {
    let (status, image, menu_only, label) = tokio::join!(
        get::<String>(conn, item, "Status", 128),
        image(conn, item),
        get::<bool>(conn, item, "ItemIsMenu", 64),
        tokio::time::timeout(std::time::Duration::from_millis(180), name(conn, item))
    );
    Icon {
        attention: status.as_deref() == Some("NeedsAttention"),
        passive: status.as_deref() == Some("Passive"),
        title: label.ok().flatten().unwrap_or_default(),
        menu_only: menu_only.unwrap_or_default(),
        unavailable: image.is_none(),
        image,
        ..Icon::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn captions_stay_single_line_and_bounded() {
        assert_eq!(title(" text\n\u{202e}سلام\t"), "textسلام");
        assert_eq!(title(&"水".repeat(500)).chars().count(), 96);
    }

    #[test]
    fn only_local_theme_names() {
        assert!(installed("org.example.App-symbolic"));
        for bad in [
            "",
            "..",
            "/tmp/item.png",
            "foo/bar",
            "../test",
            "data:,a",
            &"z".repeat(129),
        ] {
            assert!(!installed(bad));
        }
    }

    #[test]
    fn reject_invalid_frames_and_convert_argb() {
        assert!(
            pixmap(vec![
                (-1, 1, vec![]),
                (i32::MAX, i32::MAX, vec![]),
                (257, 1, vec![0; 1028]),
                (2, 1, vec![0; 4])
            ])
            .is_none()
        );
        let image = pixmap(vec![(0, 0, vec![]), (1, 1, vec![128, 23, 45, 67])]).unwrap();
        let Handle::Rgba { pixels, .. } = image else {
            panic!("raw pixels expected")
        };
        assert_eq!(&pixels[..], &[23, 45, 67, 128]);
    }
}
