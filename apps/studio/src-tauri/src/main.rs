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
