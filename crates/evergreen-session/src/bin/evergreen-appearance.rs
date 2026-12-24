// SPDX-License-Identifier: GPL-3.0-or-later
//! D-Bus activated on the trial bus. The public portal forwards *all*
//! providers' signals, even for a key shadowed in Read/ReadAll. Route GTK
//! through this provider so its color changes can't contradict our reads.
use evergreen_settings::{AppColors, Settings, Watch};
use futures_util::StreamExt;
use std::{collections::HashMap, time::Duration};
use tokio::sync::watch;
use zbus::{OwnedVariant, Proxy, fdo, object_server::SignalEmitter};

const PATH: &str = "/org/freedesktop/portal/desktop";
const APPEARANCE: &str = "org.freedesktop.appearance";
const SCHEME: &str = "color-scheme";
type Values = HashMap<String, HashMap<String, OwnedVariant>>;

struct Appearance {
    colors: watch::Receiver<AppColors>,
    gtk: Proxy<'static>,
}

fn matches_appearance(filters: &[&str]) -> bool {
    filters.is_empty()
        || filters.iter().any(|f| {
            f.is_empty()
                || *f == APPEARANCE
                || f.strip_suffix(".*").is_some_and(|prefix| {
                    APPEARANCE
                        .strip_prefix(prefix)
                        .is_some_and(|s| s.starts_with('.'))
                })
        })
}

fn value(colors: AppColors) -> OwnedVariant {
    OwnedVariant::from(match colors {
        AppColors::Dark => 1_u32,
        AppColors::Light => 2,
    })
}

#[zbus::interface(name = "org.freedesktop.impl.portal.Settings")]
impl Appearance {
    #[zbus(property, name = "version")]
    fn version(&self) -> u32 {
        1
    }

    async fn read(&self, namespace: &str, key: &str) -> fdo::Result<OwnedVariant> {
        if (namespace, key) == (APPEARANCE, SCHEME) {
            return Ok(value(*self.colors.borrow()));
        }
        self.gtk
            .call("Read", &(namespace, key))
            .await
            .map_err(|_| fdo::Error::UnknownProperty("Unknown setting".into()))
    }

    async fn read_all(&self, namespaces: Vec<&str>) -> Values {
        let mut values: Values = self
            .gtk
            .call("ReadAll", &(namespaces.as_slice(),))
            .await
            .unwrap_or_default();
        if matches_appearance(&namespaces) {
            values
                .entry(APPEARANCE.into())
                .or_default()
                .insert(SCHEME.into(), value(*self.colors.borrow()));
        }
        values
    }

    #[zbus(signal)]
    async fn setting_changed(
        emitter: &SignalEmitter<'_>,
        namespace: &str,
        key: &str,
        value: OwnedVariant,
    ) -> zbus::Result<()>;
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    evergreen_state::explain(
        "Tells applications to be light or dark. Started when one of them asks.",
    );
    let path = evergreen_settings::path().ok_or("Missing settings directory")?;
    let mut colors = Watch::observe(path, "app colors", Settings::app_colors).await?;
    let bus = zbus::connection::Builder::session()
        .method_timeout(Duration::from_secs(2))
        .build()
        .await?;
    let gtk = Proxy::new_owned(
        bus.clone(),
        "org.freedesktop.impl.portal.desktop.gtk",
        PATH,
        "org.freedesktop.impl.portal.Settings",
    )
    .await?;
    let mut signals = gtk.receive_signal("SettingChanged").await?;
    let emitter = SignalEmitter::new(&bus, PATH)?;
    bus.object_server()
        .at(
            PATH,
            Appearance {
                colors: colors.clone(),
                gtk,
            },
        )
        .await?;
    // By default a second copy would take the name, and applications would miss
    // the next change once that copy ends.
    bus.request_name_with_flags(
        "org.freedesktop.impl.portal.desktop.evergreen",
        fdo::RequestNameFlags::DO_NOT_QUEUE,
    )
    .await?;
    loop {
        tokio::select! {
            _ = bus.closed() => return Ok(()),
            result = colors.changed() => {
                result?;
                let next = value(*colors.borrow_and_update());
                Appearance::setting_changed(&emitter, APPEARANCE, SCHEME, next).await?;
            }
            Some(signal) = signals.next() => {
                let body = signal.body();
                if let Ok((namespace, key, setting)) = body.deserialize::<(&str, &str, OwnedVariant)>()
                    && (namespace, key) != (APPEARANCE, SCHEME)
                {
                    Appearance::setting_changed(&emitter, namespace, key, setting).await?;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn appearance_uses_portal_namespace_filters() {
        for filters in [
            &[][..],
            &[""],
            &["org.*"],
            &["org.test", "org.freedesktop.*"],
            &[APPEARANCE],
        ] {
            assert!(matches_appearance(filters));
        }
        for filters in [
            ["org.free*"],
            ["org.freedesktop"],
            ["org.freedesktop.appearance.*"],
            ["org.gnome.*"],
        ] {
            assert!(!matches_appearance(&filters));
        }
    }
}
