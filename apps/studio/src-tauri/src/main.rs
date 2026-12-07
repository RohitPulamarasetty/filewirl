// A release build on Windows is a windowed program, with no console behind it.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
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
