#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

#[cfg(any(windows, test))]
mod model;
#[cfg(windows)]
mod paint;
#[cfg(any(windows, test))]
mod strings;
#[cfg(windows)]
mod system;
#[cfg(windows)]
mod ui;
#[cfg(windows)]
mod view;

#[cfg(windows)]
fn main() {
    ui::run();
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Quiet Switch runs on Windows.");
}
