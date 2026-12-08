//! WordCraft for iPhone and iPad.
//!
//! Runs the same [`wordcraft_ui_egui::WordApp`] as the desktop and browser apps, in one full-screen
//! UIKit window through eframe (wgpu on Metal). Built as an `.app` bundle and packed into an `.ipa`
//! by `packaging/ios/package.sh`.
//!
//! Touch: a swipe scrolls, a tap clicks, a press and hold selects, and pinching zooms (`touch`). The
//! document opens at page width, and the rulers start hidden.
//!
//! Differences from the desktop app: one window (documents are drawn inside it, as in the browser);
//! Open and Save use WordCraft's own file chooser, which starts in the app's Documents folder (shown in
//! the Files app under On My iPhone › WordCraft); the clipboard is WordCraft's own; no control
//! channel, agent link, updates or printing.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

#[cfg(any(target_os = "ios", test))]
mod paths;
#[cfg(target_os = "ios")]
mod shell;
#[cfg(any(target_os = "ios", test))]
mod touch;

#[cfg(target_os = "ios")]
fn main() -> eframe::Result {
    shell::run()
}

#[cfg(not(target_os = "ios"))]
fn main() {
    eprintln!("wordcraft-ios only runs on iPhone and iPad: build it with packaging/ios/package.sh on a Mac");
}
