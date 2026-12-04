#[cfg(test)]
mod colour;
mod history;
mod platform;
mod runner;
mod workspace;
fn main() {
    workspace::start();
}
