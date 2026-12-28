// No console window behind the app on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#[cfg(test)]
mod colour;
mod drag;
#[cfg(feature = "ui-driver")]
mod driver;
mod handoff;
mod history;
mod install;
mod integrate;
mod notify;
mod performance;
mod place;
mod platform;
mod runner;
mod startup;
mod tray;
#[cfg(feature = "update-testing")]
mod update_testing;
mod updater;
mod updates;
mod workspace;
fn main() {
    // Before anything else: this process may be a picture decoder child.
    filewirl_core::isolate_decoders();
    workspace::start();
}
