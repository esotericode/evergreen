// SPDX-License-Identifier: GPL-3.0-or-later
//! Text probe for scripts/tests/audio.py, using the panel's actual stream.
use evergreen_panel::audio::{Reading, observe};
use iced::futures::StreamExt;

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let mut updates = std::pin::pin!(observe());
    while let Some(snapshot) = updates.next().await {
        let reading = snapshot.reading;
        match &reading {
            Reading::Unavailable => println!("offline"),
            Reading::NoOutput => println!("none"),
            Reading::Output { name, muted, .. } => {
                println!("{name} {} {muted}", reading.percent().unwrap());
            }
        }
    }
}
