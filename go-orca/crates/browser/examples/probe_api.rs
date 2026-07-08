//! Probe Handler type - confirmed it impl Stream, not Future.
use chromiumoxide::browser::{Browser, BrowserConfig as CdpBrowserConfig};
use futures::StreamExt;

#[tokio::main]
async fn main() {
    let config = CdpBrowserConfig::builder()
        .no_sandbox()
        .with_head()
        .build()
        .expect("build config");

    let (_browser, mut handler) = Browser::launch(config).await.expect("launch");

    // Handler impl Stream — spawn it on a task to drive the CDP event loop
    tokio::spawn(async move {
        while let Some(_event) = handler.next().await {
            // keep the event loop alive
        }
    });

    println!("Handler is a Stream, not a Future. Use .next() in a loop.");
}
