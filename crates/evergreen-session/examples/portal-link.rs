// SPDX-License-Identifier: GPL-3.0-or-later
//! Single-request client for scripts/check-apps. Runs inside its test Flatpak.
use futures_util::StreamExt;
use std::{collections::HashMap, env, error::Error, path::Path};
use zbus::{Connection, MessageStream, OwnedObjectPath, OwnedVariant, Variant};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    assert_eq!(env::var("FLATPAK_ID")?, "org.example.EvergreenLinks");
    assert!(Path::new("/.flatpak-info").is_file());
    assert!(!Path::new("/check/test.py").exists());
    let mut args = env::args().skip(1);
    let url = args.next().expect("missing loopback URL");
    assert!(url.starts_with("http://127.0.0.1:") || url.starts_with("https://127.0.0.1:"));
    let bus = Connection::session().await?;
    let sender = bus.unique_name().unwrap().as_str()[1..].replace('.', "_");
    let path = format!("/org/freedesktop/portal/desktop/request/{sender}/evergreen");
    // Subscribe before calling OpenURI. The portal can answer immediately.
    let rule = format!(
        "type='signal',interface='org.freedesktop.portal.Request',member='Response',path='{path}'"
    );
    let mut responses = MessageStream::for_match_rule(rule.as_str(), &bus, None).await?;
    let mut options = HashMap::from([("handle_token", Variant::from("evergreen"))]);
    if args.next().as_deref() == Some("--ask") {
        options.insert("ask", Variant::from(true));
    }
    let result = bus
        .call_method(
            Some("org.freedesktop.portal.Desktop"),
            "/org/freedesktop/portal/desktop",
            Some("org.freedesktop.portal.OpenURI"),
            "OpenURI",
            &("", url, options),
        )
        .await;
    let reply = match result {
        Err(zbus::Error::FDO(error)) if matches!(*error, zbus::fdo::Error::UnknownMethod(_)) => {
            println!("UnknownMethod");
            return Ok(());
        }
        other => other?,
    };
    let handle: OwnedObjectPath = reply.body().deserialize()?;
    assert_eq!(handle.as_str(), path);
    let response = responses.next().await.ok_or("portal disconnected")??;
    assert_eq!(response.header().sender(), reply.header().sender());
    let (code, _): (u32, HashMap<String, OwnedVariant>) = response.body().deserialize()?;
    println!("Response {code}");
    Ok(())
}
