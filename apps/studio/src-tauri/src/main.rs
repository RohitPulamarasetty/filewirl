// No console window behind the app on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#[cfg(test)]
mod colour;
mod history;
mod performance;
mod platform;
mod runner;
mod updater;
mod updates;
mod workspace;
fn main() {
    workspace::start();
}
