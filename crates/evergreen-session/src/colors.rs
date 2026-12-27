// SPDX-License-Identifier: GPL-3.0-or-later
//! KDE's, Qt's and GTK 3's programs take their colors from configuration files
//! and never ask the settings portal. Hand them ours through the configuration
//! path. The user's own files stay as they are and Plasma keeps its look.
//! KDE lets entries marked [$i] win over the user's file. GTK 3 has nothing
//! like that, and reads the file only when a program starts.
use evergreen_settings::{AppColors, Settings, Watch};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

const SCHEMES: &str = "/usr/share/color-schemes";
/// A change of colors, in KDE's numbering.
const PALETTE: (i32, i32) = (0, 0);

/// Write the colors for the first program, then follow App colors.
pub async fn follow(
    folder: PathBuf,
    config: PathBuf,
    settings: PathBuf,
    bus: PathBuf,
) -> io::Result<()> {
    let mut colors = Watch::observe(settings, "app colors", Settings::app_colors).await?;
    let first = *colors.borrow_and_update();
    write(&folder, &config, first, Path::new(SCHEMES))?;
    tokio::spawn(async move {
        while colors.changed().await.is_ok() {
            let next = *colors.borrow_and_update();
            let (to, from) = (folder.clone(), config.clone());
            let written =
                tokio::task::spawn_blocking(move || write(&to, &from, next, Path::new(SCHEMES)))
                    .await
                    .unwrap_or_else(|error| Err(io::Error::other(error)));
            let told = match written {
                Ok(()) => tell(&bus).await.map_err(io::Error::other),
                Err(error) => Err(error),
            };
            if let Err(error) = told {
                eprintln!("programs keep their old colors: {error}");
            }
        }
    });
    Ok(())
}

/// Open programs read the file again.
async fn tell(bus: &Path) -> zbus::Result<()> {
    let address = format!("unix:path={}", bus.display());
    let bus = zbus::connection::Builder::address(address.as_str())
        .build()
        .await?;
    bus.emit_signal(
        None::<&str>,
        "/KGlobalSettings",
        "org.kde.KGlobalSettings",
        "notifyChange",
        &PALETTE,
    )
    .await?;
    bus.close().await
}

fn write(folder: &Path, config: &Path, colors: AppColors, schemes: &Path) -> io::Result<()> {
    let dark = colors == AppColors::Dark;
    // A scheme picked in Plasma stays if it is as dark or light as asked.
    let own = ["kdeglobals", "kdedefaults/kdeglobals"]
        .iter()
        .filter_map(|file| fs::read_to_string(config.join(file)).ok())
        .find_map(|text| is_dark(&text));
    let text = if own == Some(dark) {
        String::new()
    } else {
        let name = if dark { "BreezeDark" } else { "BreezeLight" };
        match fs::read_to_string(schemes.join(format!("{name}.colors"))) {
            Ok(scheme) => locked(&scheme, name),
            // Nothing here to color without KDE's files.
            Err(error) if error.kind() == io::ErrorKind::NotFound => String::new(),
            Err(error) => return Err(error),
        }
    };
    let gtk = format!("[Settings]\ngtk-application-prefer-dark-theme={dark}\n");
    replace(&folder.join("gtk-3.0"), "settings.ini", &gtk)?;
    replace(folder, "kdeglobals", &text)
}

/// Programs can start at any time and must never read half a file.
fn replace(folder: &Path, name: &str, text: &str) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    let next = folder.join("next");
    fs::write(&next, text)?;
    fs::rename(next, folder.join(name))
}

/// Only the colors of a scheme, each group closed to later files.
fn locked(scheme: &str, name: &str) -> String {
    let mut text = format!("[General]\nColorScheme[$i]={name}\n");
    let mut wanted = false;
    for line in scheme.lines().map(str::trim) {
        if line.starts_with('[') {
            wanted = ["[Colors:", "[ColorEffects:", "[WM]"]
                .iter()
                .any(|group| line.starts_with(group));
            if wanted {
                text.push_str(&format!("\n{line}[$i]\n"));
            }
        } else if wanted && line.contains('=') {
            text.push_str(line);
            text.push('\n');
        }
    }
    text
}

/// By the window color, with the same limit as KDE's portal.
fn is_dark(text: &str) -> Option<bool> {
    let color = text
        .lines()
        .map(str::trim)
        .skip_while(|line| *line != "[Colors:Window]")
        .skip(1)
        .take_while(|line| !line.starts_with('['))
        .find_map(|line| line.strip_prefix("BackgroundNormal="))?;
    let [red, green, blue] = if let Some(hex) = color.strip_prefix('#') {
        // QColor accepts one to four digits per channel, or #AARRGGBB.
        if !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        let rgb = match hex.len() {
            3 | 6 | 9 | 12 => hex,
            8 => &hex[2..],
            _ => return None,
        };
        let width = rgb.len() / 3;
        let max = (1 << (width * 4)) - 1;
        let channel = |at: usize| {
            let digits = &rgb[at * width..(at + 1) * width];
            let value = u32::from_str_radix(digits, 16).ok()?;
            Some((value * 255 + max / 2) / max)
        };
        [channel(0)?, channel(1)?, channel(2)?]
    } else {
        let mut parts = color.split(',').map(|part| part.trim().parse::<u8>().ok());
        let rgb = [parts.next()??, parts.next()??, parts.next()??];
        if let Some(alpha) = parts.next() {
            alpha?;
            if parts.next().is_some() {
                return None;
            }
        }
        rgb.map(u32::from)
    };
    Some((red * 11 + green * 16 + blue * 5) / 32 < 192)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DARK: &str = "[Colors:Window]\nBackgroundNormal=32,35,38\n";
    const LIGHT: &str = "[Colors:Window]\nBackgroundNormal=#eff0f1\n";

    #[test]
    fn colors_win_and_nothing_else_comes_along() {
        let scheme = "[Colors:Header][Inactive]\nBackgroundNormal=1,2,3\n\n[General]\nName=Breeze\n\n[KDE]\ncontrast=4\n\n[WM]\nactiveBackground=4,5,6\n";
        assert_eq!(
            locked(scheme, "BreezeDark"),
            "[General]\nColorScheme[$i]=BreezeDark\n\n[Colors:Header][Inactive][$i]\nBackgroundNormal=1,2,3\n\n[WM][$i]\nactiveBackground=4,5,6\n"
        );
    }

    #[test]
    fn tells_dark_from_light() {
        assert_eq!(is_dark(DARK), Some(true));
        assert_eq!(is_dark(LIGHT), Some(false));
        assert_eq!(is_dark("[General]\nBackgroundNormal=1,2,3\n"), None);
        assert_eq!(is_dark("[Colors:Window]\nBackgroundNormal=none\n"), None);
    }

    #[test]
    fn hex_colors_use_all_three_channels() {
        let dark = |value| is_dark(&format!("[Colors:Window]\nBackgroundNormal={value}\n"));
        for value in [
            "#fff",
            "#ffffff",
            "#80ffffff",
            "#fffffffff",
            "#ffffffffffff",
            "255, 255, 255, 40",
        ] {
            assert_eq!(dark(value), Some(false), "{value}");
        }
        for value in [
            "#000",
            "#000000",
            "#ff000000",
            "#000000000",
            "#000000000000",
        ] {
            assert_eq!(dark(value), Some(true), "{value}");
        }
        assert_eq!(dark("#ff0"), Some(false));
        assert_eq!(dark("#0ff"), Some(true));
        assert_eq!(dark("#f0f"), Some(true));
        assert_eq!(dark("#bfbfbf"), Some(true));
        assert_eq!(dark("#c0c0c0"), Some(false));
    }

    #[test]
    fn damaged_channels_do_not_decide_the_palette() {
        for value in [
            "4294967295,0,0",
            "0,0,256",
            "0,256,0",
            "1,2,3,bad",
            "1,2,3,4,5",
            "1,2,3,999",
            "#12345",
            "#12é45",
        ] {
            let text = format!("[Colors:Window]\nBackgroundNormal={value}\n");
            assert_eq!(is_dark(&text), None, "{value}");
        }
    }

    #[test]
    fn a_plasma_scheme_stays_only_if_it_fits() {
        let temp = tempfile::tempdir().unwrap();
        let path = |name: &str| temp.path().join(name);
        fs::create_dir_all(path("config/kdedefaults")).unwrap();
        fs::write(path("BreezeDark.colors"), DARK).unwrap();
        fs::write(path("BreezeLight.colors"), LIGHT).unwrap();
        let ours = |colors| {
            write(&path("ours"), &path("config"), colors, temp.path()).unwrap();
            fs::read_to_string(path("ours/kdeglobals")).unwrap()
        };
        let gtk = || fs::read_to_string(path("ours/gtk-3.0/settings.ini")).unwrap();
        // No scheme at all, as in an account that never ran Plasma.
        assert!(ours(AppColors::Dark).contains("BreezeDark"));
        assert!(gtk().contains("prefer-dark-theme=true"));
        assert!(ours(AppColors::Light).contains("BreezeLight"));
        assert!(gtk().contains("prefer-dark-theme=false"));
        fs::write(path("config/kdedefaults/kdeglobals"), DARK).unwrap();
        assert_eq!(ours(AppColors::Dark), "");
        // The user's own choice counts before the global theme's.
        fs::write(
            path("config/kdeglobals"),
            "[Colors:Window]\nBackgroundNormal=#fff\n",
        )
        .unwrap();
        assert!(ours(AppColors::Dark).contains("BreezeDark"));
        assert_eq!(ours(AppColors::Light), "");
        fs::write(path("config/kdeglobals"), LIGHT).unwrap();
        assert!(ours(AppColors::Dark).contains("BreezeDark"));
        assert_eq!(ours(AppColors::Light), "");
        assert_eq!(
            fs::read_to_string(path("config/kdeglobals")).unwrap(),
            LIGHT
        );
        fs::remove_file(path("BreezeDark.colors")).unwrap();
        assert_eq!(ours(AppColors::Dark), "");
    }
}
